//! Task dispatch with native container results and atomic publication.
//!
//! Shell and side-effect tasks return text; prompt documents delegate their
//! lifecycle to the provider wrapper. Nested sequences and concurrent groups
//! use the shared container lifecycle driver and return arrays or dictionaries.
//! A result is published only after successful cleanup. Group legs keep private
//! runtime branches until the owning group's terminal events and finalize settle.
//!
//! The injected prompt and shell runners let tests observe public outcomes
//! without launching providers. Internal setup/teardown fields remain available
//! to legacy execution fixtures; authored task grammar rejects those keys.

mod group;
mod shell;
use crate::composition::LifecycleErrorInfoExt;
pub(crate) use shell::run_owned_lifecycle_command;
mod sequence;
mod templates;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::{EffectiveState, SharedFrontmatter};
use darkmatter::markdown::compose::expression::Expr;
use darkmatter::markdown::compose::subtree::SubtreeCompose;

use super::super::lifecycle::action_value_to_expr;
use super::super::lifecycle::bindings::{LifecycleScope, LifecycleValues, runtime_bindings_in_loop};
use serde_json::{Map, Value};

use super::super::error::CompositionError;
use super::super::lifecycle::actions::{
    LifecycleAction, LifecycleActionKind, LifecycleNode, for_each_action_mut, is_known_side_effect,
};
use super::super::lifecycle::context::{LifecycleCause, LifecycleErrorInfo};
use super::super::lifecycle::executor::{LifecycleExprError, StackExecutionContext};
use super::super::lifecycle::{
    LifecycleSignal, parse_single_action_with_order, parse_task_action_stack_with_order,
};
use super::super::runtime_state::{
    LayeredOverrides, RuntimeState, sequence_value_of, trim_transport_newline,
};
use super::model::RuntimeMutation;
use super::preflight::{PreflightAction, PreflightGraph, PreflightGroup, PreflightTask, property_child};
use super::reserved;
use crate::harness::parse_timeout;
use crate::render::{TaskLiveOutput, TaskStreamOutcome, TaskStreamSink};

pub use group::GroupTaskResult;
pub use shell::{
    DEFAULT_COMMAND_TIMEOUT, RunawayTrip, RunawayTripKind, ShellCommandOutput, SystemTaskShell,
    TaskShellError, TaskShellRunner,
};

/// The settings a sequence task's `setup:`/`teardown:` stacks play speech
/// with, for a top-level task and every group member alike.
///
/// Task stacks do not read the user's `config.yaml`: their `say` uses the
/// auto-detected provider and no requested voice. Task playback and TTS
/// pre-warm of task stacks both take their settings from here, so a prepared
/// phrase matches the configuration it later plays with.
#[must_use]
pub fn task_playback_settings() -> crate::events::GlobalSettings {
    crate::events::GlobalSettings::default()
}

/// Which stage of a task produced a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStage {
    /// The `setup:` action stack.
    Setup,
    /// The task's executable field.
    Primary,
    /// The `teardown:` action stack.
    Teardown,
}

impl TaskStage {
    /// The authoring key this stage corresponds to.
    pub fn key(self) -> &'static str {
        match self {
            TaskStage::Setup => "setup",
            TaskStage::Primary => "primary",
            TaskStage::Teardown => "teardown",
        }
    }
}

/// How a task finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    /// Every stage that ran succeeded.
    Succeeded,
    /// A stage failed. The primary diagnostic names which.
    Failed,
    /// Ctrl+C was observed at a stage boundary, or the primary action reported
    /// an interruption. Distinct from failure: no work is owed a retry and the
    /// sequence exits `130`.
    Interrupted,
}

impl From<TaskStatus> for TaskStreamOutcome {
    fn from(status: TaskStatus) -> Self {
        match status {
            TaskStatus::Succeeded => Self::Succeeded,
            TaskStatus::Failed => Self::Failed,
            TaskStatus::Interrupted => Self::Interrupted,
        }
    }
}

/// One stage failure, with the diagnostic snapshot the `err` global projects.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskDiagnostic {
    /// Where it happened.
    pub stage: TaskStage,
    /// The projected error, shared with `err.*` rendering and machine output.
    pub info: LifecycleErrorInfo,
}

impl TaskDiagnostic {
    /// Build from any typed composition error.
    fn from_composition(stage: TaskStage, error: &CompositionError) -> Self {
        Self {
            stage,
            info: LifecycleErrorInfo::from_composition_error(error),
        }
    }

    /// The normalized, unshortened message, as `err.message` reads it.
    pub fn message(&self) -> &str {
        &self.info.msg
    }
}

/// The structured result of running one task.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskOutcome {
    /// Native task result; containers retain arrays and named objects.
    pub result: Value,
    /// Success, failure, or interruption.
    pub status: TaskStatus,
    /// The task's captured stdout — provider final text, concatenated command
    /// stdout, or a side effect's textual return. Empty for successful work
    /// that produced none.
    ///
    /// One trailing transport newline is removed per producing command, so a
    /// multi-command task reads as its results one per line and a blank line
    /// the command actually wrote survives.
    pub stdout: String,
    /// `true` when this outcome's native `result` was committed to `seq.outputs`.
    pub output_committed: bool,
    /// `true` when the task's `when:` guard was false: nothing was composed or
    /// launched, no event fired, and nothing was published. A skipped task
    /// succeeded.
    pub skipped: bool,
    /// Runtime state written by this task's stages, in first-write order.
    pub mutations: Vec<RuntimeMutation>,
    /// Wall-clock time across all three stages.
    pub duration: Duration,
    /// The failure that decided the outcome, if any.
    pub error: Option<TaskDiagnostic>,
    /// Failures that did not decide the outcome — a teardown error behind a
    /// primary error, most often.
    pub secondary_errors: Vec<TaskDiagnostic>,
    /// For a `group:` task, one entry per member task that *ran*, in
    /// declaration order. Empty for every other task variant.
    pub group_tasks: Vec<GroupTaskResult>,
}

impl TaskOutcome {
    /// Whether the task succeeded.
    pub fn succeeded(&self) -> bool {
        self.status == TaskStatus::Succeeded
    }
}

/// What a `prompt:` task asks its runner to do.
///
/// The executor resolves everything statically knowable — which document, which
/// composition mode, the fully layered overrides — so the runner's only job is
/// to compose and launch.
#[derive(Debug, Clone)]
pub struct PromptTaskRequest {
    /// Compose only the body; the enclosing sequence owns lifecycle events.
    pub body_only: bool,
    /// The captured Markdown sequence document for one of its own rows.
    pub authored_sequence: Option<crate::composition::ResolvedCompositionSource>,
    /// Origin records for the caller layers used to prepare the sequence.
    pub sequence_caller_inputs: Option<darkmatter::markdown::compose::CallerInputRecords>,
    /// Default data for this call, below defined and document-authored values.
    pub data_defaults: darkmatter::markdown::compose::CallerInputRecords,
    /// The calling scope's live state, merged beneath the document's own
    /// frontmatter.
    pub inherited: Option<crate::composition::InheritedInputs>,
    /// The tier of each key of [`Self::set_overrides`].
    pub value_tiers: std::collections::BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
    /// The shell approvals for this occurrence's resolved graph.
    pub approved_shell_commands: Option<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    /// Established lexical group variables; absent outside groups.
    pub lifecycle_group: Option<Map<String, Value>>,
    /// The context captured by the document barrier, reused without a second capture.
    pub prepared_context: std::sync::Arc<std::sync::Mutex<Option<darkmatter::markdown::compose::ComposeContext>>>,
    /// The prompt document's captured epoch, shared by its entry barrier and execution.
    pub document_epoch: std::sync::Arc<std::sync::Mutex<Option<crate::invocation_context::DocumentEpoch>>>,
    /// Fresh per-execution snapshot filled before task setup.
    pub document_shell_values: darkmatter::markdown::compose::shell_expansion::template::DocumentShellValues,
    /// The `shell` call bytes the graph audit resolved for this occurrence,
    /// as `(bytes, property)`; `None` before approval.
    pub shell_call_stamps: Option<Vec<(String, String)>>,
    /// Static position and late roots retained from graph discovery.
    pub deferred_shell_roots: darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots,
    /// The canonical document path resolved at preflight.
    pub path: std::path::PathBuf,
    /// The reference as authored, for diagnostics.
    pub reference: String,
    /// The executable as authored at the task site.
    pub executable: super::model::ExecutableField,
    /// `true` when the document's own frontmatter carries a string `prompt:`,
    /// making this an inline-compose run that rewrites the document's body.
    pub inline_compose: bool,
    /// The fully layered overrides: task `with` < sequence user setters <
    /// accumulated runtime mutations < the reserved overlay. Only the user
    /// setters are authored; evaluated `with` and every later layer are data.
    pub set_overrides: LayeredOverrides,
    /// The evaluated `with` alone, which the runner anchors at
    /// `with_origin_path` so a relative file value resolves from its author.
    pub with: Map<String, Value>,
    /// Source document that authored `with`, used to retain its file origin.
    pub with_origin_path: std::path::PathBuf,
    /// Effective operation after group defaults and task overrides.
    pub operation: Option<String>,
    /// Effective flow after group defaults and task overrides.
    pub flow: Option<String>,
    /// The cell the launched document's own lifecycle `set` accumulates into.
    ///
    /// A parallel group member passes its private buffer here, so a sibling's
    /// mutation is not observable mid-group (spec → *Snapshot Isolation*).
    pub runtime: Option<std::sync::Arc<RuntimeState>>,
    /// Frames the launched provider's live stdout under this task's bar.
    ///
    /// The runner hands it to the wrapper pipeline, which carries it to the
    /// thread draining the child's stdout. `None` leaves the stream
    /// undecorated, which is what a `--silent` run selects.
    pub frame_writer: Option<crate::render::TaskFrameWriter>,
    /// The composition run the task executes as.
    ///
    /// The document's first preparation joins it, so the task's own fields
    /// and its document observe one view of Git working state. `None` lets the
    /// document open a run of its own. A handoff, retry, or resume inside the
    /// document is a new run regardless.
    pub run_evidence: Option<crate::invocation_context::RunEvidence>,
    /// The invocation view of the document the task runs in: the step's, or
    /// a group leg's own. The runner composes and launches the prompt
    /// document under its environment. `None` leaves the choice to the runner.
    pub document: Option<crate::invocation_context::InvocationContext>,
    /// The `loop` values of the innermost looping container around the task,
    /// which the document reads as `loop.*` unless it loops itself. `None`
    /// outside every loop.
    pub loop_values: Option<crate::composition::LoopAmbient>,
    /// The task's place in the preflight graph, which its per-task provider
    /// choice is keyed by.
    pub task_identity: super::preflight::TaskIdentity,
    /// The task's authored `name`, else its generated label.
    pub task_name: String,
}

/// A composition run opened for a group member or a whole parallel group.
#[derive(Debug, Clone)]
pub struct TaskRun {
    /// The run's prepared `ctx.*` snapshot, for the member's own fields.
    pub context: darkmatter::markdown::compose::ComposeContext,
    /// The run a member's prompt document joins.
    pub run: crate::invocation_context::RunEvidence,
    /// The document a group leg entered, with the environment it captured.
    /// `None` for a run that is not a document of its own (a parallel
    /// group's shared run).
    pub document: Option<crate::invocation_context::InvocationContext>,
}

/// What a `prompt:` task's runner reports back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PromptRunOutcome {
    /// The provider's final assistant text, undecorated.
    ///
    /// The runner must **not** commit this to `outputs`: the task executor owns
    /// output timing, because only it knows whether teardown converted the task
    /// to failure.
    pub stdout: String,
    /// The provider's exit code. Non-zero fails the task.
    pub exit_code: i32,
    /// `true` when the run ended because the user interrupted it.
    pub interrupted: bool,
    /// `true` when the document produced no result to publish: its
    /// `initialize` skipped, or a `break` ended it before it launched. A
    /// withheld success appends nothing to `seq.outputs`.
    pub withheld: bool,
    /// The classified occurrence that decided an unsuccessful,
    /// non-interrupted exit, after the document's own recovery and any
    /// handoff. Empty for a success, a cancellation, or a plain exit whose
    /// only verdict is the generic `agent/exited`.
    pub failed_exit_cause: darkmatter::user_events::catalog::EventAttachment,
}

/// Composes and launches a `prompt:` task's document.
///
/// The wrapper implements this; the library never owns provider launch.
pub trait PromptTaskRunner: Sync {
    /// Check the document's late shell inputs before this task's setup runs.
    fn validate(&self, _request: &PromptTaskRequest) -> Result<(), CompositionError> {
        Ok(())
    }

    /// Admit work discovered when a deferred sequence target resolves.
    fn admit_deferred_graph(
        &self, graph: &PreflightGraph, task: &PreflightTask, _state: &EffectiveState,
    ) -> Result<(), CompositionError> {
        if graph.shell_commands.is_empty() && graph.template_candidates.is_empty() && graph.prompt_documents.is_empty() {
            Ok(())
        } else {
            Err(CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::DeferredTargetUnapproved), "deferred target requires command or document approval", task.error_site()))
        }
    }

    /// The runtime cap override (`--max-iterations`, then
    /// `CLAUDINE_MAX_ITERATIONS`) for the loop authored in `source`. It
    /// applies to each loop independently.
    ///
    /// ## Errors
    ///
    /// A malformed environment value, for a loop that would use it.
    fn loop_cap_override(&self, _source: &std::path::Path) -> Result<Option<usize>, CompositionError> {
        Ok(None)
    }
    /// Run one prompt task.
    ///
    /// ## Errors
    ///
    /// Returns a typed [`CompositionError`] when the document could not be
    /// composed or launched at all. A launched provider that failed reports its
    /// code through [`PromptRunOutcome::exit_code`].
    fn run(&self, request: &PromptTaskRequest) -> Result<PromptRunOutcome, CompositionError>;

    /// Expand a sequence's shell source after the caller approved its command.
    fn expand_sequence_source(
        &self, command: &str, path: &std::path::Path,
        _approved: Option<&darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    ) -> Result<String, CompositionError> {
        Err(CompositionError::SequenceShellFailed {
            command: command.to_owned(),
            source: crate::composition::SequenceShellCause::Unavailable,
            site: Box::new(crate::composition::SequenceSite::at(path, "sequence")),
        })
    }

    /// Open the composition run an ordered sequence child executes as.
    ///
    /// Each child is a run and document of its own. Late shell readers
    /// open at the group barrier; other members open at dispatch, observing
    /// what earlier members changed. `None` keeps the group's snapshot for the member's fields,
    /// which is all a runner without launch evidence can offer.
    fn open_member_run(&self, _task: &PreflightTask) -> Option<TaskRun> {
        None
    }

    /// Refresh Git/run observations for an ordered child without late shell inputs,
    /// so ordinary reads see earlier members' changes. Retain the document and its
    /// environment; a new document capture would change the member's input snapshot.
    fn refresh_member_run(&self, _task: &PreflightTask, run: &TaskRun) -> TaskRun {
        run.clone()
    }

    /// Open one parallel group leg: a document of its own, capturing its own
    /// environment, inside the group's shared run (`group`) so siblings still
    /// observe one view of the working tree.
    ///
    /// Called for every leg in declaration order before any leg starts.
    /// `None` keeps the group's snapshot and document.
    fn open_leg_run(&self, _task: &PreflightTask, _group: Option<&TaskRun>) -> Option<TaskRun> {
        None
    }

    /// Open the one composition run every sibling of a parallel group starts
    /// from.
    ///
    /// The run is captured for the union of what the siblings mention before
    /// any of them starts, so concurrent siblings share one view of the
    /// working tree. `None` keeps the group's own snapshot and run.
    fn open_group_run(&self, _group: &PreflightGroup) -> Option<TaskRun> {
        None
    }
}

/// A [`PromptTaskRunner`] that refuses every request.
///
/// The default for callers that execute only `shell`/`side_effect` work, so a
/// prompt task reaching them is a typed refusal rather than a panic.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailablePromptRunner;

impl PromptTaskRunner for UnavailablePromptRunner {
    fn run(&self, request: &PromptTaskRequest) -> Result<PromptRunOutcome, CompositionError> {
        Err(CompositionError::SequenceTaskUnsupported {
            task: request.reference.clone(),
            construct: "a `prompt:` task".to_string(),
            detail: "this caller executes no prompt documents".to_string(),
            fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NoPromptRunner),
            site: Box::new(crate::composition::SequenceSite::file(&request.path)),
        })
    }
}

/// Evaluate `task`'s `when:` guard against `context`'s frontmatter, runtime
/// state, and `seq`/`loop`/`group` roots. A task without a guard runs.
///
/// The guard is read-only: it is evaluated with shells disabled and no live
/// document cell, in the task-setup binding scope.
///
/// ## Errors
///
/// [`CompositionError::TaskWhenEvaluationFailed`], located at the guard,
/// when it raises.
pub fn evaluate_task_guard(task: &PreflightTask, context: &StackExecutionContext<'_>) -> Result<bool, CompositionError> {
    let Some(condition) = &task.when else { return Ok(true) };
    let disabled = super::super::lifecycle::executor::DisabledShellRunner;
    let guard = StackExecutionContext {
        live_frontmatter: None, shell_runner: &disabled,
        ..context.in_scope(LifecycleScope::TaskSetup)
    };
    guard.evaluate_task_guard(condition).map_err(|cause| CompositionError::TaskWhenEvaluationFailed {
        source_path: task.diagnostic.source_path.clone(),
        property: super::grammar::child_property(&task.diagnostic.task_property, "when"),
        cause,
    })
}

/// The values a root sequence step's guard reads before the step composes:
/// the authored frontmatter of the document that declares the step's row,
/// as stored text, under `overrides` (caller setters, runtime writes, and the
/// reserved overlay).
pub fn step_guard_frontmatter<'a>(
    authored: impl IntoIterator<Item = (&'a String, &'a Value)>,
    overrides: &Map<String, Value>,
) -> Map<String, Value> {
    let mut state: Map<String, Value> = authored.into_iter()
        .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value))).collect();
    state.extend(overrides.iter().map(|(key, value)| (key.clone(), value.clone())));
    state
}

/// Everything one task needs to run.
///
/// Every field is a borrow, so the whole wiring is `Copy`: a group scheduler
/// derives a member task's execution by replacing the few fields that differ
/// (`..*self`) rather than re-threading the seams by hand.
#[derive(Clone, Copy)]
pub struct TaskExecution<'a> {
    /// The immutable preflight description of the work.
    pub task: &'a PreflightTask,
    /// The graph the task was discovered in, consulted for the composition mode
    /// of a `prompt:` document.
    pub graph: &'a PreflightGraph,
    /// The lifecycle machinery, already carrying this task's effective
    /// frontmatter, runtime cell, and emitter routes.
    pub stack: &'a StackExecutionContext<'a>,
    /// The state `with` and `timeout` evaluate against.
    pub state: &'a EffectiveState,
    /// Caller input origins established by the running sequence container.
    pub owning_inputs: Option<&'a crate::composition::CallerInputLayers>,
    /// The runtime cell this task accumulates mutations and outputs into.
    ///
    /// A sequence step uses its invocation cell; a concurrent group leg gets
    /// a private buffer, which is what
    /// makes sibling mutations invisible to each other until the merge. Shared as
    /// an `Arc` because a `prompt:` task's runner must hand the *same* cell to the
    /// wrapper pipeline, so the document's own lifecycle `set` lands in the
    /// task's buffer rather than in the sequence's.
    pub runtime: Option<&'a std::sync::Arc<RuntimeState>>,
    /// Sequence user setters (`--set` / `key=value`) used to recover input origins.
    pub user_setters: Option<&'a Value>,
    /// The reserved per-step overlay, which outranks everything.
    pub overlay: Option<&'a Value>,
    /// Runner for `shell:` commands.
    pub shell: &'a dyn TaskShellRunner,
    /// Runner for `prompt:` documents.
    pub prompt: &'a dyn PromptTaskRunner,
    /// Cooperative interrupt flag, checked at every stage boundary.
    pub interrupt: Option<&'a AtomicBool>,
    /// Where a group member's attributed header/footer frames are written.
    ///
    /// `None` silences the framing entirely — that is what `--silent` selects,
    /// and what a caller executing tasks outside a terminal wants. Only group
    /// scheduling reads this: it is the sink a member's [`TaskLiveOutput`] is
    /// bound to.
    pub stream: Option<&'a std::sync::Arc<dyn TaskStreamSink>>,
    /// This task's own attributed output stream.
    ///
    /// Everything the task's primary action produces goes through here, so a
    /// reader can attribute a body line and not just the header and footer that
    /// bracket it. The scheduler owns header/footer timing; this field carries
    /// only the body, which is why a lone sequence step can supply one with an
    /// invisible bar and no header at all.
    ///
    /// Shared as an `Arc` because a shell command's two pipes are drained on
    /// their own threads, which outlive nothing the borrow checker can see: a
    /// reader parked on a descendant's pipe is deliberately detached rather
    /// than joined, so it cannot hold a borrow of this execution.
    pub live: Option<&'a std::sync::Arc<TaskLiveOutput>>,
    /// The composition run this task executes as, handed to its prompt
    /// document's first preparation. A serial group member replaces it with
    /// its own run; a parallel member with the group's.
    pub run_evidence: Option<&'a crate::invocation_context::RunEvidence>,
    /// The document this task runs in, viewed under the environment it
    /// captured: the step's, or a group leg's own.
    ///
    /// Before anything runs, every preflight-approved command is re-resolved
    /// under this document's environment and refused when its text changed.
    /// Its `shell:` commands and its stacks' `shell` actions start from this
    /// document's child-process environment, through the runners'
    /// `for_child_environment`. `None` runs the approved text unchecked, with
    /// the runners as given, for callers whose tasks share the environment
    /// preflight resolved under.
    pub document: Option<&'a crate::invocation_context::InvocationContext>,
}

struct ValidatedTask {
    late: darkmatter::markdown::compose::shell_expansion::template::LateValues,
    prompt: Option<PromptTaskRequest>,
    group: Option<group::ValidatedGroup>,
}

impl TaskExecution<'_> {
    /// Submit `lifecycle`'s pre-warm phrases, classified against a clone of
    /// `frontmatter` that shares its base: a container start never copies
    /// the definitions its state holds.
    pub(super) fn prewarm_container(&self, lifecycle: &crate::composition::LifecycleConfig, frontmatter: &SharedFrontmatter) {
        let Some(document) = self.document else { return };
        let handle = document.prewarm().with_injected_keys(
            reserved::ROOT_OVERLAY_KEYS.iter().map(|key| (*key).to_string())
                .chain(self.user_setters.and_then(Value::as_object).into_iter().flat_map(|map| map.keys().cloned())),
        );
        crate::composition::lifecycle::prewarm::collect_and_submit(&handle, self.stack.settings, lifecycle, || {
            crate::composition::lifecycle::prewarm::PrewarmInputs::shared(
                frontmatter.clone(),
                self.stack.prepared_context.unwrap_or_else(|| self.state.context()).clone(),
            )
        });
    }
}

impl TaskExecution<'_> {
    /// Run the task through setup, its primary action, and teardown.
    ///
    /// Never returns `Err`: every failure is part of the task's reported
    /// outcome, because a scheduler must decide continuation from `fail_fast`
    /// rather than from an error propagating out of one task.
    ///
    /// A `when:` guard is evaluated first: a false guard skips the task with
    /// nothing run and nothing published, and a guard that raises fails it.
    pub fn run(&self) -> TaskOutcome {
        self.run_guarded(None)
    }

    /// Run a task whose `when:` guard the caller already evaluated as true.
    pub fn run_admitted(&self) -> TaskOutcome {
        self.in_task_document(|execution| execution.run_validated(None))
    }

    /// Run `body` in the task's authoring document
    /// ([`Self::in_authoring_document`]): a task read from its own file runs
    /// its guard, stages, and values beside that file, whichever stack the
    /// caller handed it.
    fn in_task_document(&self, body: impl FnOnce(&TaskExecution<'_>) -> TaskOutcome) -> TaskOutcome {
        self.in_authoring_document(&self.task.origin_path, body).unwrap_or_else(|error| {
            self.unstarted_outcome(TaskStatus::Failed, Some(TaskDiagnostic::from_composition(TaskStage::Setup, &error)))
        })
    }

    /// Evaluate the task's `when:` guard at its turn: against the task's
    /// state and its `seq`, `loop`, and `group` roots. A task without a guard
    /// runs.
    ///
    /// ## Errors
    ///
    /// [`CompositionError::TaskWhenEvaluationFailed`], located at the guard,
    /// when it raises.
    pub fn guard(&self) -> Result<bool, CompositionError> {
        // An unguarded task reads no `seq`, so it copies no outputs.
        if self.task.when.is_none() { return Ok(true); }
        let seq = self.sequence_binding();
        let context = StackExecutionContext { frontmatter: self.state.data(), seq: Some(&seq), ..self.stack.with_signal(self.stack.signal) };
        evaluate_task_guard(self.task, &context)
    }

    fn run_guarded(&self, validated: Option<&ValidatedTask>) -> TaskOutcome {
        self.in_task_document(|execution| match execution.guard() {
            Ok(true) => execution.run_validated(validated),
            Ok(false) => execution.unstarted_outcome(TaskStatus::Succeeded, None),
            Err(error) => execution.unstarted_outcome(TaskStatus::Failed,
                Some(TaskDiagnostic::from_composition(TaskStage::Primary, &error))),
        })
    }

    /// The outcome of a task that never started: a skipped one (`error` is
    /// `None`), or one whose guard raised.
    fn unstarted_outcome(&self, status: TaskStatus, error: Option<TaskDiagnostic>) -> TaskOutcome {
        TaskOutcome {
            result: Value::Null,
            status,
            stdout: String::new(),
            output_committed: false,
            skipped: error.is_none(),
            mutations: Vec::new(),
            duration: Duration::ZERO,
            error,
            secondary_errors: Vec::new(),
            group_tasks: Vec::new(),
        }
    }

    fn run_validated(&self, validated: Option<&ValidatedTask>) -> TaskOutcome {
        if let PreflightAction::Deferred(target) = &self.task.action {
            let admitted = (|| {
                let value = self.resolve_value(&target.authored, target.field.key())?;
                if !value.is_string() {
                    return Err(CompositionError::SequenceReferenceInvalid {
                        context: target.field.key().into(), path: self.task.origin_path.clone(),
                        problem: "a task target expression must produce a file reference string".into(),
                        fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TargetNotString).actual_type(crate::composition::json_util::json_type_name(&value)),
                        site: Box::new(self.task.error_site()),
                    });
                }
                let (task, graph) = super::preflight::prepare_deferred_target(
                    self.task, target, &value, self.state, self.graph, self.stack.file_resolution_context,
                    self.document, self.stack.group.is_some(),
                )?;
                self.prompt.admit_deferred_graph(&graph, &task, self.state)?;
                Ok((TaskExecution { task: &task, graph: &graph, ..*self }).run_validated(None))
            })();
            return admitted.unwrap_or_else(|error| self.unstarted_outcome(TaskStatus::Failed,
                Some(TaskDiagnostic::from_composition(TaskStage::Primary, &error))));
        }
        // An inline container's `$schema`, as its file reads now, is judged
        // once its guard admitted it and before its run opens: a refusal
        // starts nothing, not even its `initialize`, and the enclosing
        // container handles a failed task.
        let inline_schema = if let PreflightAction::Sequence(sequence) = &self.task.action {
            match self.admit_inline_container(sequence) {
                Ok(schema) => schema,
                Err(error) => return self.unstarted_outcome(TaskStatus::Failed,
                    Some(TaskDiagnostic::from_composition(TaskStage::Primary, &error))),
            }
        } else { None };
        let started = Instant::now();
        let mutations_before = self.mutation_snapshot();

        let StageOutcome {
            status,
            stdout,
            error,
            secondary_errors,
            group_tasks,
            group_output,
            withheld,
        } = self.run_stages(validated, inline_schema);

        let container = matches!(self.task.action, PreflightAction::Group(_) | PreflightAction::Sequence(_));
        let publishes = !withheld && (group_output.is_some() || !container);
        let result = group_output.unwrap_or_else(|| {
            if container || withheld { Value::Null } else { Value::String(stdout.clone()) }
        });
        let output_committed = status == TaskStatus::Succeeded && publishes && self.runtime.is_some();
        if output_committed {
            self.runtime.expect("commit has a runtime").append_output_entry(result.clone());
        }

        TaskOutcome {
            result,
            status,
            stdout,
            output_committed,
            skipped: false,
            mutations: self.mutation_delta(&mutations_before),
            duration: started.elapsed(),
            error,
            secondary_errors,
            group_tasks,
        }
    }

    /// The stage machine, without output commit or timing bookkeeping.
    fn run_stages(
        &self,
        validated: Option<&ValidatedTask>,
        inline_schema: Option<super::declarations::PreparedSequenceSchema>,
    ) -> StageOutcome {
        if let PreflightAction::Group(group) = &self.task.action {
            let outcome = self.run_group_container(group);
            let (status, error) = match outcome.result {
                PrimaryResult::Succeeded => (TaskStatus::Succeeded, None),
                PrimaryResult::Failed(error) => (TaskStatus::Failed, Some(error)),
                PrimaryResult::Interrupted => (TaskStatus::Interrupted, None),
            };
            return StageOutcome { status, error, stdout: outcome.stdout,
                secondary_errors: outcome.secondary, group_tasks: outcome.group_tasks,
                group_output: outcome.group_output, withheld: outcome.withheld };
        }
        let mut task = self.task.clone();
        if let PreflightAction::Sequence(sequence) = &mut task.action
            && sequence.frontmatter.is_none()
            && matches!(sequence.plan.source, super::model::SequenceSource::Inline)
        {
            sequence.own_isolation = super::caller_values::inline_isolation(inline_schema.as_ref());
            sequence.isolated_call_keys = task.caller_isolation.as_ref().clone();
            sequence.inline_schema = inline_schema;
        }
        self.graph.settle_task_shell_modes(&mut task);
        TaskExecution { task: &task, ..*self }.run_settled_stages(validated)
    }

    fn run_settled_stages(&self, validated: Option<&ValidatedTask>) -> StageOutcome {
        // Parsing precedes setup deliberately: a stack that will not parse is an
        // authoring error, and running teardown for a task that never started is
        // worse than not running it.
        let mut stacks = match self.parse_stacks() {
            Ok(stacks) => stacks,
            Err(error) => {
                return StageOutcome::terminal(
                    TaskStatus::Failed,
                    Some(TaskDiagnostic::from_composition(
                        TaskStage::Setup,
                        &self.with_owning_excerpt(error),
                    )),
                );
            }
        };
        if let Some(refusal) = self.verify_preflight_approvals() {
            return StageOutcome::terminal(TaskStatus::Failed, Some(refusal));
        }
        if let Err(error) = self.verify_template_authorizations() {
            return StageOutcome::terminal(TaskStatus::Failed, Some(TaskDiagnostic::from_composition(TaskStage::Setup, &error)));
        }
        // The step barrier: every late value the task's commands read is read
        // and checked now, before any of them runs, so a missing one fails the
        // task with nothing run and earlier steps' effects intact. Template
        // dispatch fills each late placeholder from these values; every other
        // placeholder is read when its own command runs.
        let owned;
        let validated = match validated {
            Some(validated) => validated,
            None => {
                owned = match self.validate_task() {
                    Ok(validated) => validated,
                    Err(error) => return StageOutcome::terminal(TaskStatus::Failed, Some(TaskDiagnostic::from_composition(TaskStage::Setup, &error))),
                };
                &owned
            }
        };
        let current_prompt;
        let prompt_request = if validated.prompt.is_none()
            && let PreflightAction::Prompt { path, reference } = &self.task.action
        {
            current_prompt = match self.prompt_request(path, reference).and_then(|request| {
                self.prompt.validate(&request)?;
                Ok(request)
            }) {
                Ok(request) => request,
                Err(error) => return StageOutcome::terminal(TaskStatus::Failed, Some(TaskDiagnostic::from_composition(TaskStage::Setup, &error))),
            };
            Some(&current_prompt)
        } else { validated.prompt.as_ref() };
        let late_values = &validated.late;
        if let Err(error) = self.install_template_sites(&mut stacks, late_values) {
            return StageOutcome::terminal(TaskStatus::Failed, Some(TaskDiagnostic::from_composition(TaskStage::Setup, &error)));
        }

        if self.interrupted() {
            return StageOutcome::terminal(TaskStatus::Interrupted, None);
        }

        let mut primary_error: Option<TaskDiagnostic> = None;
        let mut secondary: Vec<TaskDiagnostic> = Vec::new();
        let mut status = TaskStatus::Succeeded;
        let mut stdout = String::new();
        let mut group_tasks: Vec<GroupTaskResult> = Vec::new();
        let mut group_output: Option<Value> = None;
        let mut withheld = false;

        if let Some(items) = &stacks.setup
            && let Some(diagnostic) = self.run_stack(TaskStage::Setup, items, None)
        {
            primary_error = Some(diagnostic);
            status = TaskStatus::Failed;
        }

        if primary_error.is_none() {
            if self.interrupted() {
                status = TaskStatus::Interrupted;
            } else {
                let primary = self.run_primary(late_values, prompt_request, validated.group.as_ref());
                stdout = primary.stdout;
                group_tasks = primary.group_tasks;
                group_output = primary.group_output;
                withheld = primary.withheld;
                secondary.extend(primary.secondary);
                match primary.result {
                    PrimaryResult::Succeeded => {}
                    PrimaryResult::Failed(diagnostic) => {
                        primary_error = Some(diagnostic);
                        status = TaskStatus::Failed;
                    }
                    PrimaryResult::Interrupted => status = TaskStatus::Interrupted,
                }
            }
        }

        // Teardown is owed from the moment setup started, which is right here:
        // parse succeeded and the interrupt check passed.
        if let Some(items) = &stacks.teardown {
            let err = primary_error.as_ref().map(|d| d.info.clone());
            if let Some(diagnostic) = self.run_stack(TaskStage::Teardown, items, err.as_ref()) {
                match primary_error {
                    // A teardown failure behind a primary failure is secondary:
                    // the primary error is what the author must fix first.
                    Some(_) => secondary.push(diagnostic),
                    None => {
                        primary_error = Some(diagnostic);
                        status = TaskStatus::Failed;
                    }
                }
            }
        }

        StageOutcome {
            status,
            stdout,
            error: primary_error,
            secondary_errors: secondary,
            group_tasks,
            group_output,
            withheld,
        }
    }

    /// Run one action stack, returning its failure when it had one.
    ///
    /// The stack is rooted at its source-rooted task property, and a failure is
    /// re-raised against the owning document, so a `setup:`/`teardown:`
    /// diagnostic is indistinguishable in shape from a primary `side_effect:`
    /// one.
    fn run_stack(
        &self,
        stage: TaskStage,
        items: &[LifecycleNode],
        err: Option<&LifecycleErrorInfo>,
    ) -> Option<TaskDiagnostic> {
        // The stack reuses the step's context, so it names its own scope:
        // teardown reads the primary failure as `err` (or `null`), setup has none.
        let scope = match stage {
            TaskStage::Teardown => LifecycleScope::TaskTeardown,
            TaskStage::Setup | TaskStage::Primary => LifecycleScope::TaskSetup,
        };
        // A stack's `shell` actions start from the document's environment.
        let document_runner = self.document.and_then(|document| {
            self.stack
                .shell_runner
                .for_child_environment(&document.env_baseline().shell_child_environment())
        });
        let in_document;
        let stack = match document_runner.as_deref() {
            Some(shell_runner) => {
                in_document = StackExecutionContext {
                    shell_runner,
                    ..self.stack.with_signal(self.stack.signal)
                };
                &in_document
            }
            None => self.stack,
        };
        let with_err;
        let context = match err {
            Some(info) => {
                with_err = stack.with_error(info);
                &with_err
            }
            None => stack,
        };
        let seq = self.sequence_binding();
        let context = StackExecutionContext { seq: Some(&seq), ..context.in_scope(scope) };
        let outcome = context.execute_action_stack(items);
        outcome
            .evaluation_error
            .or(outcome.action_error)
            .map(|info| TaskDiagnostic {
                stage,
                info: self.enrich_from_owning_document(info),
            })
    }

    /// Re-raise a runtime failure as the typed `composition.lifecycle_invalid`
    /// diagnostic, carrying the owning document's frontmatter excerpt.
    ///
    /// `variant`/`property`/`reason` and the typed `cause` are restored onto
    /// the rebuilt snapshot because they are the executor's findings, not the
    /// typed error's: the typed error only widens what a projection can show.
    fn enrich_from_owning_document(&self, info: LifecycleErrorInfo) -> LifecycleErrorInfo {
        let diagnostic = CompositionError::lifecycle_evaluation(
            self.stack.signal.property_name(),
            &self.task.origin_path,
            &info,
        );
        let enriched = self.with_owning_excerpt(diagnostic);
        let mut enriched_info = LifecycleErrorInfo::from_composition_error(&enriched);
        enriched_info.variant = info.variant;
        enriched_info.property = info.property;
        enriched_info.reason = info.reason;
        enriched_info.cause = info.cause;
        enriched_info
    }

    /// Attach the owning document's frontmatter excerpt to `error`.
    ///
    /// The excerpt is read from `origin_path`, which for a group member or an
    /// external task is the document that *authored* the task rather than the
    /// sequence that invoked it — the same document the task's source-rooted
    /// properties are rooted in, so the two always agree. A data document (an
    /// external `kind: task` YAML file) has no frontmatter block, so it yields
    /// no excerpt and `error` is returned unchanged.
    fn with_owning_excerpt(&self, error: CompositionError) -> CompositionError {
        match std::fs::read_to_string(&self.task.origin_path) {
            Ok(source) => error.enrich_frontmatter_text(&source, self.stack.term.is_tty),
            Err(_) => error,
        }
    }

    /// Run the task's executable field.
    fn run_primary(&self, late: &darkmatter::markdown::compose::shell_expansion::template::LateValues, prompt_request: Option<&PromptTaskRequest>, group: Option<&group::ValidatedGroup>) -> PrimaryOutcome {
        match &self.task.action {
            PreflightAction::Prompt { .. } => {
                let mut request = prompt_request.expect("prompt requests pass the step barrier").clone();
                let deferred = self.graph.prompt_references.iter().find(|reference| reference.path == request.path && reference.position == self.task.position)
                    .map(|reference| reference.deferred_with.as_slice()).unwrap_or_default();
                let mut with_files = darkmatter::markdown::compose::FileValueBindings::default();
                for (key, value) in &self.task.with {
                    if !deferred.contains(key) {
                        match self.resolve_with_entry_tracked(key, value) {
                            Ok(value) => {
                                let (value, bound) = value.into_parts();
                                with_files.replace(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())], bound);
                                request.with.insert(key.clone(), value);
                            }
                            Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
                        }
                    }
                }
                // A value the request already held from preflight keeps
                // whatever it was bound to there; only a value resolved now
                // carries a fresh binding.
                with_files.retain(|path, _| matches!(path.first(), Some(darkmatter::markdown::compose::ValuePathSegment::Key(key)) if request.with.contains_key(key)));
                match self.call_layers_bound(&request.with, &with_files, &self.task.isolated_call_keys) {
                    Ok(layers) => {
                        request.set_overrides = self.with_lexical_binding(layers.layered_overrides());
                        request.sequence_caller_inputs = Some(layers.caller_input_records);
                        request.data_defaults = layers.data_defaults;
                        request.inherited = layers.inherited;
                        request.value_tiers = layers.value_tiers;
                    }
                    Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
                }
                request.runtime = self.runtime.cloned();
                request.frame_writer = self.live.map(|live| live.rendered_writer());
                self.run_prompt_request(&request)
            },
            PreflightAction::Deferred(_) => unreachable!("the task turn admits the target before execution"),
            PreflightAction::Shell { commands } => self.run_shell(commands, late),
            PreflightAction::SideEffect {
                action,
                authored_set_order,
            } => self.run_side_effect(action, authored_set_order.as_deref()),
            PreflightAction::Sequence(sequence) => self.run_sequence(sequence),
            PreflightAction::Group(definition) => self.run_group(definition, group.expect("groups pass the step barrier")),
        }
    }

    fn validate_task(&self) -> Result<ValidatedTask, CompositionError> {
        self.in_authoring_document(&self.task.origin_path, |execution| execution.validate_in_document())?
    }

    /// [`Self::validate_task`] against a stack already rebound to the task's
    /// authoring document.
    fn validate_in_document(&self) -> Result<ValidatedTask, CompositionError> {
        let mut task = self.task.clone();
        self.graph.settle_task_shell_modes(&mut task);
        let execution = TaskExecution { task: &task, ..*self };
        execution.verify_template_authorizations()?;
        let late = execution.late_values()?;
        let prompt = if let PreflightAction::Prompt { path, reference } = &task.action {
            let request = execution.prompt_request(path, reference)?;
            execution.prompt.validate(&request)?;
            Some(request)
        } else { None };
        // Containers own their preparation after initialize, including when a
        // parent group freezes its ordinary members' shell inputs.
        Ok(ValidatedTask { late, prompt, group: None })
    }

    /// Allocate a looping container's frame before its `initialize`, or
    /// `None` when it does not loop.
    ///
    /// A templated `max` resolves once, here, against `state` (the
    /// container's values under the runtime writes made so far), and the
    /// runtime cap override replaces the authored one.
    ///
    /// ## Errors
    ///
    /// The cap template's located error, or a malformed override.
    pub(super) fn open_loop(
        &self, preflight: Option<&super::preflight::PreflightLoop>, kind: crate::composition::looping::LoopResultKind,
        state: &SharedFrontmatter, runtime: &RuntimeState,
    ) -> Result<Option<crate::composition::looping::LoopFrame>, CompositionError> {
        let Some(preflight) = preflight else { return Ok(None) };
        let mut config = preflight.config.clone();
        let values = crate::composition::looping::container_state(state, runtime);
        crate::note_work!(ContainerStateNodes, crate::work_counters::value_nodes(values.owned()));
        let ambient = crate::composition::LoopAmbient::new(1, true, false, kind.empty(), 0);
        // A container's cap reads its own provider-free authority.
        let current_state = crate::composition::loop_current_state(
            self.stack.current.clone().unwrap_or_else(|| crate::invocation_context::claudine_current_authority(None, None)),
            self.stack.prepared_context,
        );
        let lookup = crate::composition::LoopExpressionLookup::new(
            &values, &ambient, self.stack.file_resolution_context, &preflight.location.source_path,
        )
        .with_file_ref_fallback_dir(self.stack.ctx_base_dir)
        .with_prepared_context(self.stack.prepared_context)
        .with_runtime_state(Some(runtime))
        .with_current(Some(&current_state));
        crate::composition::resolve_templated_loop_max(&mut config, &lookup, &preflight.location)?;
        let cap = self.prompt.loop_cap_override(&preflight.location.source_path)?;
        let frame = crate::composition::looping::LoopFrame::new(
            &config, cap, kind, &preflight.location.source_path, &preflight.location.property,
        )?;
        Ok(Some(frame))
    }

    fn prompt_request(&self, path: &std::path::Path, reference: &str) -> Result<PromptTaskRequest, CompositionError> {
        let (with, files) = self.evaluate_with_tracked()?;
        let layers = self.call_layers_bound(&with, &files, &self.task.isolated_call_keys)?;
        Ok(self.prompt_request_from(path, reference, with, layers))
    }

    /// The request that composes `path` under `layers`, already built for
    /// this call; `with` is only recorded on the request.
    fn prompt_request_from(
        &self, path: &std::path::Path, reference: &str, with: Map<String, Value>,
        layers: crate::composition::CallerInputLayers,
    ) -> PromptTaskRequest {
        PromptTaskRequest {
            body_only: false, authored_sequence: None, sequence_caller_inputs: Some(layers.caller_input_records.clone()),
            data_defaults: layers.data_defaults.clone(),
            inherited: layers.inherited.clone(),
            value_tiers: layers.value_tiers.clone(),
            approved_shell_commands: self.graph.approved_shell_commands(),
            lifecycle_group: self.stack.group.cloned(),
            prepared_context: Default::default(),
            document_epoch: Default::default(),
            document_shell_values: Default::default(),
            shell_call_stamps: self.graph.call_stamps_for(path, self.task.position, &with),
            deferred_shell_roots: self.graph.prompt_references.iter()
                .find(|candidate| candidate.path == path && candidate.position == self.task.position)
                .map(|candidate| candidate.deferred_shell_roots())
                .unwrap_or_else(super::preflight::sequence_deferred_roots),
            path: path.to_path_buf(),
            reference: reference.to_string(),
            executable: self.task.diagnostic.action_property.rsplit('.').next()
                .and_then(super::model::ExecutableField::from_key).unwrap_or(super::model::ExecutableField::Prompt),
            inline_compose: self.graph.prompt_mode(path) == crate::composition::CompositionMode::InlineFrontmatterPrompt,
            set_overrides: self.with_lexical_binding(layers.layered_overrides()),
            with,
            with_origin_path: self.task.origin_path.clone(),
            operation: self.task.operation.clone(),
            flow: self.task.flow.clone(),
            runtime: self.runtime.map(std::sync::Arc::clone),
            // The provider's text is framed *live*, on its way to the terminal.
            // The final assistant text is deliberately not re-emitted here: the
            // wrapper already wrote it, so a second emission would double-print.
            frame_writer: self.live.map(|live| live.rendered_writer()),
            run_evidence: self.run_evidence.cloned(),
            document: self.document.cloned(),
            loop_values: self.stack.loop_values.cloned(),
            task_identity: self.task.identity.clone(),
            task_name: self.task.name.clone().unwrap_or_else(|| self.task.label.clone()),
        }
    }

    fn run_prompt_request(&self, request: &PromptTaskRequest) -> PrimaryOutcome {
        match self.prompt.run(request) {
            Ok(run) if run.interrupted => {
                PrimaryOutcome::interrupted(trim_transport_newline(&run.stdout).to_string())
            }
            Ok(run) if run.exit_code == 0 => {
                let mut outcome = PrimaryOutcome::succeeded(trim_transport_newline(&run.stdout).to_string());
                outcome.withheld = run.withheld;
                outcome
            }
            Ok(run) => PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                TaskStage::Primary,
                &CompositionError::SequenceTaskPromptFailed {
                    task: self.label(),
                    path: request.path.clone(),
                    code: run.exit_code,
                    cause: run.failed_exit_cause.clone(),
                    site: Box::new(self.task.error_site()),
                },
            )),
            Err(error) => PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                TaskStage::Primary,
                &error,
            )),
        }
    }

    /// Run every command in declaration order.
    ///
    /// Exact commands retain their preflight bytes. Template commands prove
    /// shape membership, then fill against current state and barrier values.
    /// Each command's stdout contributes one
    /// line-terminated block to the task's output, so a two-command task reads
    /// as its two results in declaration order.
    ///
    /// Display and capture diverge here: the runner streams *both* pipes
    /// through the task's live stream as they are read, while only stdout is
    /// collected into the payload below. A command's stderr is therefore
    /// attributed on screen and absent from `outputs`, unless an authored
    /// redirection routes it to the original stdout destination.
    fn run_shell(&self, commands: &[String], late: &darkmatter::markdown::compose::shell_expansion::template::LateValues) -> PrimaryOutcome {
        let timeout = match self.command_timeout() {
            Ok(timeout) => timeout,
            Err(error) => {
                return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                    TaskStage::Primary,
                    &error,
                ));
            }
        };
        // A document's commands start from its own environment.
        let document_shell = self
            .document
            .and_then(|document| self.shell.for_child_environment(document.env_baseline()));
        let shell = document_shell.as_deref().unwrap_or(self.shell);
        let mut collected: Vec<String> = Vec::with_capacity(commands.len());
        for (index, command) in commands.iter().enumerate() {
            if self.interrupted() {
                return PrimaryOutcome::interrupted(collected.join("\n"));
            }
            let chain = match self.prepare_primary_template(index, late) {
                Ok(chain) => chain,
                Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
            };
            let run = match chain {
                Some(chain) => shell.run_structured(&chain, timeout, self.interrupt, self.live),
                None => shell.run(command, timeout, self.interrupt, self.live),
            };
            let output = match run {
                Ok(output) => output,
                Err(TaskShellError::Target { reason, .. }) => {
                    let site = self.task.shell_sites.iter().find(|site| site.id == format!("primary[{index}]")).expect("structured dispatch has an authored site");
                    let error = darkmatter::markdown::compose::ShellExpansionError::TemplateTarget {
                        ctx: Box::new(biscuit_terminal::errors::SourceContext::new(site.source_file.clone(), site.source_file.clone(), site.authored.clone())),
                        command: site.authored.clone(), reason,
                        origin: darkmatter::markdown::compose::ShellCommandOrigin::Frontmatter { key: site.property.clone(), line: None },
                    };
                    return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &CompositionError::SequenceShellResolution {
                        command: site.authored.clone(), task: self.label(), approval_closed: false, message: error.to_string(),
                        source: Some(Box::new(MarkdownError::ShellExpansion(Box::new(error)))),
                        site: Box::new(self.task.error_site()),
                    }));
                }
                Err(error @ TaskShellError::UnsupportedStructured) => {
                    return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                        TaskStage::Primary,
                        &CompositionError::SequenceShellResolution {
                            command: command.clone(), task: self.label(), approval_closed: false, message: error.to_string(), source: None,
                            site: Box::new(self.task.error_site()),
                        },
                    ));
                }
                Err(TaskShellError::Isolation(source)) => {
                    return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                        TaskStage::Primary,
                        &CompositionError::SequenceTaskShellIsolation {
                            task: self.label(),
                            command: command.clone(),
                            source,
                            site: Box::new(self.task.error_site()),
                        },
                    ));
                }
                Err(TaskShellError::Io(source)) => {
                    return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                        TaskStage::Primary,
                        &CompositionError::SequenceTaskShellSpawn {
                            task: self.label(),
                            command: command.clone(),
                            source,
                            site: Box::new(self.task.error_site()),
                        },
                    ));
                }
                // Not folded into the spawn arm: this command *ran* — its
                // output may already be on screen — so "failed to run" would
                // misreport the stage that actually failed.
                Err(TaskShellError::Wait(source)) => {
                    return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                        TaskStage::Primary,
                        &CompositionError::SequenceTaskShellWait {
                            task: self.label(),
                            command: command.clone(),
                            source,
                            site: Box::new(self.task.error_site()),
                        },
                    ));
                }
            };
            // Not emitted here: the runner already streamed both pipes line by
            // line as the command ran, which is what a reader needs while it is
            // still running. Emitting the captured payload again would print
            // every line twice.
            collected.push(trim_transport_newline(&output.stdout).to_string());

            if output.interrupted {
                return PrimaryOutcome::interrupted(collected.join("\n"));
            }
            // Before the timeout check: a command killed for flooding may well
            // have outrun its deadline too, and "produced runaway output" is
            // the diagnosis a reader can act on.
            if let Some(trip) = output.runaway {
                return PrimaryOutcome::failed_with(
                    collected.join("\n"),
                    TaskDiagnostic::from_composition(
                    TaskStage::Primary,
                        &CompositionError::SequenceTaskShellRunaway {
                            task: self.label(),
                            command: command.clone(),
                            trip,
                            site: Box::new(self.task.error_site()),
                        },
                    ),
                );
            }
            if output.timed_out {
                return PrimaryOutcome::failed_with(
                    collected.join("\n"),
                    TaskDiagnostic::from_composition(
                    TaskStage::Primary,
                        &CompositionError::SequenceTaskShellTimeout {
                            task: self.label(),
                            command: command.clone(),
                            seconds: timeout.as_secs_f64(),
                            site: Box::new(self.task.error_site()),
                        },
                    ),
                );
            }
            if output.exit_code != 0 {
                return PrimaryOutcome::failed_with(
                    collected.join("\n"),
                    TaskDiagnostic::from_composition(
                    TaskStage::Primary,
                        &CompositionError::SequenceTaskShellExit {
                            task: self.label(),
                            command: command.clone(),
                            code: output.exit_code,
                            site: Box::new(self.task.error_site()),
                        },
                    ),
                );
            }
        }
        PrimaryOutcome::succeeded(collected.join("\n"))
    }

    /// Dispatch a `side_effect:` action and capture its textual return.
    fn run_side_effect(&self, action: &Value, authored_set_order: Option<&[String]>) -> PrimaryOutcome {
        // A task's action comes from the sequence data as written; no schema
        // completed it, so it is its own authored value.
        let parsed = match parse_single_action_with_order(
            LifecycleSignal::Start,
            action,
            None,
            &self.task.origin_path,
            &self.task.diagnostic.action_property,
            authored_set_order,
        ) {
            Ok(parsed) => parsed,
            Err(error) => {
                return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                    TaskStage::Primary,
                    &self.with_owning_excerpt(error),
                ));
            }
        };

        // The action grammar also admits communication and flow-control verbs;
        // only a side effect is executable work, so the mismatch is named here
        // rather than reported as a generic dispatch failure.
        if !is_side_effect_action(&parsed) {
            return PrimaryOutcome::failed(TaskDiagnostic::from_composition(
                TaskStage::Primary,
                &CompositionError::SequenceTaskInvalidSideEffect {
                    task: self.label(),
                    problem: describe_action(&parsed).1,
                    fault: describe_action(&parsed).0,
                    site: Box::new(self.task.error_site()),
                },
            ));
        }

        let property = format!("{}.set", self.task.diagnostic.action_property);
        match self.stack.dispatch_task_side_effect(&parsed, &property) {
            // A side effect that returns nothing contributes the empty string,
            // keeping one `outputs` entry per executed task.
            Ok(Value::Null) => PrimaryOutcome::succeeded(String::new()),
            Ok(Value::String(text)) => {
                self.emit_live(&text);
                PrimaryOutcome::succeeded(text)
            }
            Ok(Value::Object(values))
                if let LifecycleActionKind::RuntimeSet(set) = &parsed.kind =>
            {
                let ordered: indexmap::IndexMap<_, _> = set
                    .iter()
                    .filter_map(|(key, _)| values.get(key).map(|value| (key, value)))
                    .collect();
                let text = serde_json::to_string(&ordered)
                    .expect("runtime set prior values are JSON-serializable");
                self.emit_live(&text);
                PrimaryOutcome::succeeded(text)
            }
            Ok(other) => {
                let text = other.to_string();
                self.emit_live(&text);
                PrimaryOutcome::succeeded(text)
            }
            Err(info) => PrimaryOutcome::failed(TaskDiagnostic {
                stage: TaskStage::Primary,
                info: self.enrich_from_owning_document(info),
            }),
        }
    }

    /// The source-rooted property of one of the task's action stacks.
    ///
    /// Both the parser and the executor root their diagnostics here, so a
    /// `setup:`/`teardown:` failure names the authored task property rather
    /// than the synthetic signal the stack is parsed and run under.
    fn stack_property(&self, stage: TaskStage) -> String {
        property_child(&self.task.diagnostic.task_property, stage.key())
    }

    /// Parse both action stacks up front.
    fn parse_stacks(&self) -> Result<ParsedStacks, CompositionError> {
        // `setup:`/`teardown:` *are* the stack list, so the task's own pointer
        // plus the property name reaches item `n` — there is no `stack:` key
        // between them the way an event block has one.
        let parse = |raw: Option<&Value>, signal, stage: TaskStage| match raw {
            None | Some(Value::Null) => Ok(None),
            Some(value) => parse_task_action_stack_with_order(
                signal,
                value,
                None,
                &self.task.origin_path,
                &self.stack_property(stage),
                self.task.authored.child(stage.key()).order(),
            )
            .map(|items| (!items.is_empty()).then_some(items)),
        };
        let mut setup = parse(
            self.task.setup.as_ref(),
            LifecycleSignal::Start,
            TaskStage::Setup,
        )?;
        let mut teardown = parse(
            self.task.teardown.as_ref(),
            LifecycleSignal::Finalize,
            TaskStage::Teardown,
        )?;
        for (stage, items) in [(TaskStage::Setup, &mut setup), (TaskStage::Teardown, &mut teardown)] {
            if let Some(items) = items {
                self.apply_approved_commands(stage, items)?;
            }
        }
        Ok(ParsedStacks { setup, teardown })
    }

    /// Refuse the task, before any stage runs, when its document's captured
    /// environment changes the text of a command sequence preflight resolved.
    ///
    /// Resolved-byte sites use the launch environment, and a task captures its
    /// own environment later, so resolved text can only vouch for identical
    /// text. Template-mode sites use their runtime fill instead. Prompt
    /// documents check membership in their upfront approvals when composing.
    fn verify_preflight_approvals(&self) -> Option<TaskDiagnostic> {
        let document = self.document?;
        let environment = document.document_environment();
        let writes = self.runtime.map(|runtime| runtime.mutations()).unwrap_or_default();
        // In the order the stages would run, so the refusal names the first
        // command that would have run changed.
        for stage in [TaskStage::Setup, TaskStage::Primary, TaskStage::Teardown] {
            for approval in self.task.preflight_approvals.iter().filter(|a| a.stage() == stage) {
                if let Err(error) = approval.verify(environment, &writes) {
                    return Some(TaskDiagnostic::from_composition(stage, &error));
                }
            }
        }
        None
    }

    /// The provider-free `current` authority a state rebuilt for this task's
    /// values and children carries: the stack's (the invocation's, with no
    /// attempt), observed afresh. Without it a rebuilt state reads
    /// Darkmatter's default `current`, which refuses Claudine's PID members.
    pub(super) fn current_authority(&self) -> darkmatter::markdown::compose::CurrentAuthority {
        self.stack.current.as_ref().map_or_else(
            || crate::invocation_context::claudine_current_authority(None, None),
            darkmatter::markdown::compose::CurrentAuthority::memoized,
        )
    }

    /// The task's `seq` value as it stands now: the runtime's position (else
    /// the overlay's) with the committed outputs.
    fn sequence_binding(&self) -> Value {
        let overlay_seq = || self.overlay.and_then(|overlay| overlay.get("seq")).cloned();
        // In-process callers may supply an already frozen sequence value.
        let Some(runtime) = self.runtime else {
            return overlay_seq().unwrap_or_else(||
                crate::composition::lifecycle::bindings::SequenceBinding::standalone(Vec::new()).to_value());
        };
        let (seq, outputs) = runtime.sequence_scope();
        sequence_value_of(seq.or_else(overlay_seq), outputs)
    }

    /// Read and validate every late value this task's command sites read
    /// ([`super::preflight::resolve_task_late_values`]), against the task's
    /// state as it stands now: `outputs` and the step's values from
    /// [`Self::state`], `group` from the enclosing group, `loop` from the
    /// innermost looping container around the task.
    ///
    /// [`Self::state`]: TaskExecution::state
    fn late_values(
        &self,
    ) -> Result<darkmatter::markdown::compose::shell_expansion::template::LateValues, CompositionError>
    {
        use darkmatter::markdown::compose::expression::EvaluationSession;
        use darkmatter::markdown::compose::shell_expansion::template::LookupEvaluator;
        if self.task.late_sites().next().is_none() {
            return Ok(Default::default());
        }
        let resolution = super::super::document_expression_resolution_context(
            &self.task.origin_path,
            self.stack.prepared_context,
            self.stack.file_resolution_context,
            self.stack.ctx_base_dir,
        )?;
        let seq = self.sequence_binding();
        let (view, globals) = runtime_bindings_in_loop(
            LifecycleScope::TaskSetup,
            LifecycleValues {
                err: None,
                timing: self.stack.timing,
                group: self.stack.group,
                seq: Some(&seq),
            },
            self.stack.loop_values,
        );
        let session = EvaluationSession::associate(view, self.state, globals)
            .expect("the task scope's view and its runtime entries agree")
            .with_resolution_context(resolution.with_file_values(self.state.data().bindings()));
        super::preflight::resolve_task_late_values(self.task, &LookupEvaluator::new(&session))
    }

    /// Replace each `shell` command and `on_error` in a parsed stack with the
    /// bytes sequence preflight resolved for that site, and each `set`
    /// `$( … )` value with the value it fixed, marking each resolved, so
    /// execution runs exactly those bytes and never evaluates the authored
    /// text again.
    ///
    /// A command with interpolation that preflight did not record fails closed,
    /// unless its template is installed after the late-value barrier.
    fn apply_approved_commands(
        &self,
        stage: TaskStage,
        items: &mut [LifecycleNode],
    ) -> Result<(), CompositionError> {
        let mut result = Ok(());
        for_each_action_mut(items, &mut |action| {
            if result.is_ok() {
                result = self.apply_approved_command(stage, action);
            }
        });
        result
    }

    /// [`Self::apply_approved_commands`] for one action.
    fn apply_approved_command(
        &self,
        stage: TaskStage,
        action: &mut LifecycleAction,
    ) -> Result<(), CompositionError> {
        if let LifecycleActionKind::RuntimeSet(set) = &mut action.kind {
            for (key, shell) in set.shell_values_mut() {
                let fixed = self.task.approved_set_values.iter().find(|approved| {
                    approved.site.stage() == stage
                        && approved.key == *key
                        && approved.site.authored() == shell.authored
                });
                // An unfixed value refuses to run at its turn.
                if let Some(fixed) = fixed {
                    shell.resolved = Some(fixed.value.clone());
                }
            }
            return Ok(());
        }
        let LifecycleActionKind::Shell(shell) = &mut action.kind else {
            return Ok(());
        };
        for expr in std::iter::once(&mut shell.command).chain(shell.on_error.as_mut()) {
            let literal = match expr {
                Expr::StringLiteral(text) => !text.contains("{{"),
                Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => true,
                _ => false,
            };
            if literal {
                continue;
            }
            let approved = self.task.approved_stack_commands.iter().find(|approved| {
                approved.site().stage() == stage
                    && action_value_to_expr(&Value::String(approved.site().authored().to_string()))
                        .is_ok_and(|authored| authored == *expr)
            });
            let template_site = || {
                self.task.shell_sites.iter().any(|site| {
                    site.stage == stage
                        && site.mode == super::preflight::SiteMode::Template
                        && action_value_to_expr(&Value::String(site.authored.clone()))
                            .is_ok_and(|authored| authored == *expr)
                })
            };
            let Some(approved) = approved else {
                if template_site() {
                    continue;
                }
                return Err(CompositionError::SequenceShellResolution {
                    command: expr.to_string(),
                    task: self.label(),
                    approval_closed: false, message: format!(
                        "this `{}` command was not approved at sequence preflight",
                        stage.key()
                    ),
                    source: None,
                    site: Box::new(self.task.error_site()),
                });
            };
            *expr = Expr::StringLiteral(approved.command().to_string());
        }
        shell.pre_resolved = true;
        Ok(())
    }

    /// Evaluate `with` just in time against the caller's effective state.
    ///
    /// Whole-value typing survives: `topic: "{{ seq.index }}"` binds the
    /// number, not its rendering. Evaluation is atomic: the first failing
    /// entry fails the task, so no partial mapping reaches its document.
    ///
    /// Returns the values and the files they copied whole, keyed from the
    /// `with:` root.
    fn evaluate_with_tracked(&self) -> Result<(Map<String, Value>, darkmatter::markdown::compose::FileValueBindings), CompositionError> {
        let mut evaluated = Map::new();
        let mut files = darkmatter::markdown::compose::FileValueBindings::default();
        for (key, value) in &self.task.with {
            if super::grammar::reserved_value_key(key) {
                return Err(CompositionError::SequenceTaskWithReserved {
                    task: self.label(),
                    key: key.clone(),
                    site: Box::new(self.task.error_site()),
                });
            }
            let (value, bound) = self.resolve_with_entry_tracked(key, value)?.into_parts();
            files.replace(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())], bound);
            evaluated.insert(key.clone(), value);
        }
        Ok((evaluated, files))
    }

    /// Resolve one `with` entry, failing as the `with` family does: located at
    /// the task's `with.<key>` in the file that authored it.
    fn resolve_with_entry_tracked(&self, key: &str, value: &Value) -> Result<darkmatter::markdown::compose::EvaluatedValue, CompositionError> {
        self.resolve_value_tracked(value, &format!("with.{key}")).map_err(|error| match error {
            CompositionError::SequenceTaskValueResolution { message, cause, .. } => {
                CompositionError::LifecycleWithEvaluationFailed {
                    source_path: self.task.diagnostic.source_path.clone(),
                    property: self.task.diagnostic.task_property.clone(),
                    path: format!("with.{key}"),
                    target: match &self.task.action {
                        PreflightAction::Prompt { reference, .. } => reference.clone(),
                        _ => self.label(),
                    },
                    message,
                    cause: Some(cause),
                }
            }
            other => other,
        })
    }

    /// The layers this task's call hands its target: `with`, whose values
    /// copied the files `with_files` (keyed from its root) whole, over the
    /// scope's state and runtime writes.
    fn call_layers_bound(
        &self, with: &Map<String, Value>, with_files: &darkmatter::markdown::compose::FileValueBindings,
        isolated: &std::collections::BTreeSet<String>,
    ) -> Result<crate::composition::CallerInputLayers, CompositionError> {
        let (writes, sources) = self.runtime.map(|runtime| runtime.mutations_with_sources()).unwrap_or_default();
        let files = self.runtime.map(|runtime| runtime.mutation_files()).unwrap_or_default();
        self.call_layers_with_writes(with, with_files, isolated, &writes, &sources, &files)
    }

    /// The layers this task's call hands its target: `with` (whose values
    /// copied the files `with_files`, keyed from its root) over the scope's
    /// state and its `writes`.
    fn call_layers_with_writes(
        &self, with: &Map<String, Value>, with_files: &darkmatter::markdown::compose::FileValueBindings,
        isolated: &std::collections::BTreeSet<String>,
        writes: &darkmatter::markdown::FrontmatterMap,
        sources: &std::collections::BTreeMap<String, std::path::PathBuf>,
        write_files: &darkmatter::markdown::compose::FileValueBindings,
    ) -> Result<crate::composition::CallerInputLayers, CompositionError> {
        self.with_scope_sender(isolated, writes, sources, write_files, |sender, snapshot, origin| {
            sender.call(snapshot, with, with_files, &self.task.data_defaults, origin)
        })
    }

    /// The scope this task runs in as the sender of the `proxy` and `prep`
    /// calls its declaring document's lifecycle makes on the task's behalf
    /// (a group's events and gate): the state and inputs a call this task
    /// makes sends from.
    fn scope_sender(&self) -> Result<crate::composition::CallSender, CompositionError> {
        let (writes, sources) = self.runtime.map(|runtime| runtime.mutations_with_sources()).unwrap_or_default();
        let files = self.runtime.map(|runtime| runtime.mutation_files()).unwrap_or_default();
        self.with_scope_sender(&self.task.caller_isolation, &writes, &sources, &files, |sender, snapshot, _| {
            crate::composition::CallSender::new(snapshot.clone(), sender.invocation())
        })
    }

    /// Hand `finish` the scope this task runs in as a sender, its snapshot
    /// with the scope's `writes`, and the task's authoring context.
    fn with_scope_sender<R>(
        &self, isolated: &std::collections::BTreeSet<String>,
        writes: &darkmatter::markdown::FrontmatterMap,
        sources: &std::collections::BTreeMap<String, std::path::PathBuf>,
        write_files: &darkmatter::markdown::compose::FileValueBindings,
        finish: impl FnOnce(&super::caller_values::Sender<'_>, &crate::composition::DocumentInputSnapshot, &biscuit_file::FileResolutionContext) -> R,
    ) -> Result<R, CompositionError> {
        let origin = self.authoring_context(&self.task.origin_path)?;
        let fallback = crate::composition::CallerInputLayers::from_caller_overrides(
            self.user_setters.cloned(), origin.as_ref().clone(),
        );
        let recorded = self.owning_inputs.or(self.task.caller_layers.as_ref()).or(self.graph.caller_layers());
        let received = recorded.unwrap_or(&fallback);
        let mut state = self.state.data().clone();
        if recorded.is_none() && let Some(Value::Object(setters)) = self.user_setters {
            state.extend(setters.clone());
        }
        let isolation = std::sync::Arc::new(isolated.clone());
        let sender_context = origin.for_source(&self.task.caller_owner);
        let sender = super::caller_values::Sender {
            isolation: &isolation, context: &sender_context, received: Some(received), authored: self.task.sender_authored.as_deref(),
        };
        let mut snapshot = sender.bound_snapshot(&state);
        // A write the scope made while it ran is its live state from then on,
        // resolved from the document that wrote it, with the files it copied.
        for (key, value) in writes {
            let written_in = sources.get(key).map_or_else(|| sender_context.clone(), |path| origin.for_source(path));
            let bound = write_files.select(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())]);
            snapshot = snapshot.with_bound_runtime_write(key, value.clone(), bound, crate::composition::runtime_set_supplier(), written_in);
        }
        Ok(finish(&sender, &snapshot, &origin))
    }

    fn with_lexical_binding(&self, layers: LayeredOverrides) -> LayeredOverrides {
        layers.with_sequence_value(Some(self.sequence_binding()))
    }

    /// The per-command budget: the authored `timeout:`, else 30 seconds.
    fn command_timeout(&self) -> Result<Duration, CompositionError> {
        let Some(raw) = &self.task.timeout else {
            return Ok(DEFAULT_COMMAND_TIMEOUT);
        };
        let resolved = self.resolve_value(raw, "timeout")?;
        let rendered = match &resolved {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        parse_timeout(&rendered, &self.task.origin_path).map_err(|source| {
            let error = CompositionError::SequenceTaskTimeoutInvalid {
                context: Box::new(super::super::error::TaskTimeoutContext {
                    task: self.label(),
                    raw: rendered,
                }),
                source,
                site: Box::new(self.task.error_site()),
            };
            // Only a value the file wrote as it was refused has a site there.
            if resolved != *raw {
                return error;
            }
            let (file, property) = self.task.field_location("timeout");
            match self.graph.captured_text(&file) {
                Some(text) => error.locate_task_timeout(text, &property),
                None => error,
            }
        })
    }

    /// Resolve one authored value's `{{ … }}` spans against the effective state.
    ///
    /// Task values (`with`, `timeout`, group `variables`) evaluate in the
    /// task's pre-primary scope ([`LifecycleScope::TaskSetup`]): no `err`, and
    /// `group` only inside an established group. A group's own `variables`
    /// resolve before its scope is entered, so they never read `group`, and no
    /// group's variables reach a later step.
    ///
    /// File references read from the stack's authoring document: the task's
    /// file for its own values, the group's file for its `variables`.
    fn resolve_value(&self, value: &Value, field: &str) -> Result<Value, CompositionError> {
        self.resolve_value_tracked(value, field).map(darkmatter::markdown::compose::EvaluatedValue::into_value)
    }

    /// [`Self::resolve_value`], keeping the files a whole-value span copies
    /// (`spec: "{{ spec }}"`) at their position in the result.
    fn resolve_value_tracked(&self, value: &Value, field: &str) -> Result<darkmatter::markdown::compose::EvaluatedValue, CompositionError> {
        if !contains_interpolation(value) {
            return Ok(darkmatter::markdown::compose::EvaluatedValue::plain(value.clone()));
        }
        let resolution = super::super::document_expression_resolution_context(
            self.stack.source_path,
            self.stack.prepared_context,
            self.stack.file_resolution_context,
            self.stack.ctx_base_dir,
        )?;
        let seq = self.sequence_binding();
        let (view, globals) = runtime_bindings_in_loop(
            LifecycleScope::TaskSetup,
            LifecycleValues {
                err: None,
                timing: self.stack.timing,
                group: self.stack.group,
                seq: Some(&seq),
            },
            self.stack.loop_values,
        );
        SubtreeCompose::new(value, self.state)
            .with_resolution_context(resolution.with_file_values(self.state.data().bindings()))
            .with_globals(globals)
            .with_binding_view(view)
            .compose_tracked()
            .map_err(|error: MarkdownError| CompositionError::SequenceTaskValueResolution {
                task: self.label(),
                field: field.to_string(),
                message: error.to_string(),
                cause: LifecycleCause::new(LifecycleExprError::Compose(Box::new(error))),
                site: Box::new(self.task.error_site()),
            })
    }

    /// The runtime mutation map as it stands right now.
    fn mutation_snapshot(&self) -> (darkmatter::markdown::FrontmatterMap, BTreeMap<String, PathBuf>) {
        self.runtime
            .map(|runtime| runtime.mutations_with_sources())
            .unwrap_or_default()
    }

    /// Everything this task wrote to the runtime layer, in first-write order.
    fn mutation_delta(&self, (before, before_sources): &(darkmatter::markdown::FrontmatterMap, BTreeMap<String, PathBuf>)) -> Vec<RuntimeMutation> {
        let Some(runtime) = self.runtime else {
            return Vec::new();
        };
        let (after, sources) = runtime.mutations_with_sources();
        after
            .into_iter()
            .filter(|(key, value)| before.get(key) != Some(value) || before_sources.get(key) != sources.get(key))
            .map(|(key, value)| RuntimeMutation {
                prior: before.get(&key).cloned().unwrap_or(Value::Null),
                source: sources.get(&key).cloned(),
                key,
                value,
            })
            .collect()
    }

    /// Put one captured payload into this task's attributed stream.
    ///
    /// Called with the *undecorated* text the task produced — the same bytes
    /// that reach `outputs`. The bar is added on the way to the terminal only,
    /// which is what keeps the capture boundary clean (spec → *Output capture
    /// boundary*).
    fn emit_live(&self, text: &str) {
        if let Some(live) = self.live {
            live.emit(text);
        }
    }

    fn interrupted(&self) -> bool {
        self.interrupt
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
            || crate::composition::lifecycle::cancellation::requested()
    }

    /// The file-resolution context of `document`, the file that authored a
    /// stack (a task file, a referenced sequence or group), to pair with that
    /// document as the stack's `source_path`: the stack's own when it already
    /// describes `document`, else one derived from the invocation.
    ///
    /// Lifecycle targets resolve beside the document that authored them, in
    /// that document's own tree: the caller's tree may not contain a document
    /// from a shared library, or may spell the same directory differently
    /// (a symlinked launch path against a canonical reference). The derived
    /// context keeps the invocation's launch scope, so the mutation boundary
    /// stays the caller's root.
    ///
    /// With no invocation to derive from (a library caller that wired
    /// none), the stack's context is returned unchanged. Paired with
    /// `document` it still resolves beside `document`, because the executor
    /// judges every target in `for_source(source_path)`; a document outside
    /// that context's tree is then refused by resolution, never resolved
    /// beside the caller.
    ///
    /// ## Errors
    ///
    /// The invocation's failure to build `document`'s context.
    fn authoring_context(
        &self,
        document: &std::path::Path,
    ) -> Result<std::borrow::Cow<'_, biscuit_file::FileResolutionContext>, CompositionError> {
        use crate::invocation_context::InvocationContextError;
        let own = self.stack.file_resolution_context;
        if own.source_path() == Some(document) {
            return Ok(std::borrow::Cow::Borrowed(own));
        }
        let Some(invocation) = self.document else { return Ok(std::borrow::Cow::Borrowed(own)) };
        match invocation.derive_source(document) {
            Ok(source) => Ok(std::borrow::Cow::Owned(source.file_resolution_context().clone())),
            Err(InvocationContextError::ResolutionContext(error)) => Err(CompositionError::ResolutionContext(error)),
            Err(error @ InvocationContextError::SourceWithoutParent(_)) => Err(CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::DocumentWithoutFolder), error.to_string(), self.task.error_site())),
        }
    }

    /// Run `body` with this execution's stack rebound to `document`: its
    /// `source_path` and its [`Self::authoring_context`] together, so every
    /// expression, file target, and active-document comparison in the stack
    /// reads the document that authored it. The stack is reused when it
    /// already describes `document`.
    ///
    /// ## Errors
    ///
    /// The [`Self::authoring_context`] failure; `body` does not run.
    fn in_authoring_document<R>(
        &self,
        document: &std::path::Path,
        body: impl FnOnce(&TaskExecution<'_>) -> R,
    ) -> Result<R, CompositionError> {
        let context = self.authoring_context(document)?;
        if self.stack.source_path == document && matches!(context, std::borrow::Cow::Borrowed(_)) {
            return Ok(body(self));
        }
        let stack = StackExecutionContext {
            source_path: document,
            file_resolution_context: &context,
            ..self.stack.with_signal(self.stack.signal)
        };
        Ok(body(&TaskExecution { stack: &stack, ..*self }))
    }

    /// The task's authored `name:`, falling back to its generated label.
    fn label(&self) -> String {
        self.task
            .name
            .clone()
            .unwrap_or_else(|| self.task.label.clone())
    }
}

/// Both parsed action stacks; `None` for an absent or empty one.
struct ParsedStacks {
    setup: Option<Vec<LifecycleNode>>,
    teardown: Option<Vec<LifecycleNode>>,
}

/// Everything the stage machine decided, before output commit and timing.
struct StageOutcome {
    status: TaskStatus,
    stdout: String,
    error: Option<TaskDiagnostic>,
    secondary_errors: Vec<TaskDiagnostic>,
    group_tasks: Vec<GroupTaskResult>,
    group_output: Option<Value>,
    withheld: bool,
}

impl StageOutcome {
    /// An outcome decided before the primary action ran: no output, no group
    /// members, no secondary diagnostics.
    fn terminal(status: TaskStatus, error: Option<TaskDiagnostic>) -> Self {
        Self {
            status,
            stdout: String::new(),
            error,
            secondary_errors: Vec::new(),
            group_tasks: Vec::new(),
            group_output: None,
            withheld: false,
        }
    }
}

/// What the primary action did, plus whatever it produced before finishing.
///
/// Partial output survives a failure or interruption: it is never *committed*
/// to `outputs`, but a scheduler reporting the task — and a parallel group
/// keeping a slot per sibling — needs the text the work managed to produce.
struct PrimaryOutcome {
    group_binding: Option<super::super::lifecycle::bindings::GroupBinding>,
    stdout: String,
    result: PrimaryResult,
    /// Populated only by a group: one entry per member task that ran.
    group_tasks: Vec<GroupTaskResult>,
    /// A completed container's native result, retained until its cleanup succeeds.
    /// `None` for ordinary tasks and skipped containers.
    group_output: Option<Value>,
    /// Diagnostics a member task raised that did not decide the group's
    /// outcome.
    secondary: Vec<TaskDiagnostic>,
    /// A success with no result to publish (see [`PromptRunOutcome::withheld`]).
    withheld: bool,
}

impl PrimaryOutcome {
    fn succeeded(stdout: String) -> Self {
        Self::new(stdout, PrimaryResult::Succeeded)
    }

    fn failed(diagnostic: TaskDiagnostic) -> Self {
        Self::failed_with(String::new(), diagnostic)
    }

    fn failed_with(stdout: String, diagnostic: TaskDiagnostic) -> Self {
        Self::new(stdout, PrimaryResult::Failed(diagnostic))
    }

    fn interrupted(stdout: String) -> Self {
        Self::new(stdout, PrimaryResult::Interrupted)
    }

    fn new(stdout: String, result: PrimaryResult) -> Self {
        Self {
            group_binding: None,
            stdout,
            result,
            group_tasks: Vec::new(),
            secondary: Vec::new(),
            group_output: None,
            withheld: false,
        }
    }

    fn with_group_output(mut self, entry: Value) -> Self {
        self.group_output = Some(entry);
        self
    }

    fn with_group_tasks(mut self, tasks: Vec<GroupTaskResult>) -> Self {
        self.group_tasks = tasks;
        self
    }

    fn with_secondary(mut self, diagnostics: Vec<TaskDiagnostic>) -> Self {
        self.secondary = diagnostics;
        self
    }
}

/// The primary action's terminal state.
enum PrimaryResult {
    Succeeded,
    Failed(TaskDiagnostic),
    Interrupted,
}

/// Whether a parsed action is executable side-effect work.
///
/// A positional side effect can parse as either kind: `set:` reaches
/// [`LifecycleActionKind::SideEffect`], while a verb the expression catalog also
/// knows arrives as an expression function and is resolved by name.
fn is_side_effect_action(action: &LifecycleAction) -> bool {
    match &action.kind {
        LifecycleActionKind::SideEffect(_) | LifecycleActionKind::RuntimeSet(_) => true,
        LifecycleActionKind::ExpressionFunction(func) => is_known_side_effect(&func.function),
        _ => false,
    }
}

/// Name a non-side-effect action for the rejection message.
/// Which kind of action a `side_effect:` task was given in place of a side
/// effect, with its verb, and the native wording of the same.
fn describe_action(action: &LifecycleAction) -> (crate::composition::error::Fault<crate::composition::error::SequenceRule>, String) {
    use crate::composition::error::{Fault, SequenceRule as R};
    let kind = |rule: R, verb: &str| Fault::of(rule).subject(verb);
    match &action.kind {
        LifecycleActionKind::LifecycleControl(control) => {
            (kind(R::SideEffectControl, control.verb()), format!("`{}` is a flow-control action", control.verb()))
        }
        LifecycleActionKind::Communication(comm) => {
            (kind(R::SideEffectCommunication, comm.channel.verb()), format!("`{}` is a communication action", comm.channel.verb()))
        }
        LifecycleActionKind::Shell(_) => {
            (kind(R::SideEffectShell, "shell"), "`shell` is a shell action; use a `shell:` task instead".to_string())
        }
        LifecycleActionKind::ExpressionFunction(func) => {
            (kind(R::SideEffectFunction, &func.function), format!("`{}` is a read-only expression function", func.function))
        }
        LifecycleActionKind::SideEffect(effect) => (kind(R::SideEffectOther, &effect.verb), format!("`{}` is a side effect", effect.verb)),
        LifecycleActionKind::RuntimeSet(_) => (kind(R::SideEffectOther, "set"), "`set` is a side effect".to_string()),
        LifecycleActionKind::Edit(_) => (kind(R::SideEffectEdit, "edit"), "`edit` opens an editor and is not a task side effect".to_string()),
        // Claudine's parse profile rejects unknown verbs, so it never
        // produces an ignored action.
        LifecycleActionKind::Ignored(ignored) => (kind(R::SideEffectOther, &ignored.verb), format!("`{}` is not a lifecycle verb", ignored.verb)),
    }
}

/// Whether any string anywhere in `value` carries an interpolation span.
fn contains_interpolation(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains("{{"),
        Value::Array(items) => items.iter().any(contains_interpolation),
        Value::Object(map) => map.values().any(contains_interpolation),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
