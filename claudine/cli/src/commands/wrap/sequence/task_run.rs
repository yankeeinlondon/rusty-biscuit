//! Wrapper-side execution of a step's explicit task.
//!
//! The library owns the task stage contract ([`TaskExecution`]) but never
//! launches a provider. This module supplies the two seams it needs — a system
//! shell and a [`PromptTaskRunner`] that composes and runs a referenced document
//! through the wrapper pipeline — and translates the resulting [`TaskOutcome`]
//! into the same step outcome a default-body step produces.
//!
//! A prompt task's provider run **withholds** its own `outputs` commit
//! (`suppress_output_commit`). The task executor publishes the entry only after
//! `teardown` completes, because a teardown that fails converts an otherwise
//! successful task to failure and owes no output.
//!
//! ## Where a prompt task's framing comes from
//!
//! Shell and side-effect body text reaches stdout through the task's
//! [`TaskLiveOutput`]. A `prompt:` task's provider text does not pass through
//! here at all — it is written live by the wrapper's own semantic stream — so
//! it is framed at that end instead, by two decorators threaded down from
//! [`PromptTaskRequest::frame_writer`]:
//!
//! - **data** — a [`TaskFrameWriter`][claudine::render::TaskFrameWriter] reaches
//!   the provider stdout reader, framing assistant chunks, idle flushes, and
//!   post-parser-failure raw fallback lines.
//! - **status** — the writer's gutter also decorates the `StreamOutput` handle
//!   `LiveSemanticSink` is built on, so reasoning, tool announcements, timing
//!   headers, and warnings carry the same bar.
//!
//! Re-framing the *final* assistant text here would print it twice, so this
//! module deliberately does not touch it. The `outputs` entry stays undecorated
//! either way: the bar is added on the rendering path only.

use claudine::composition::preflight::checks::{LIFECYCLE_SHELL_AUDIT, claudine_preflight, run_check};
use darkmatter::lifecycle::preflight::CheckStage;
use darkmatter::lifecycle::run::EntryReason;
use claudine::diagnostics::DiagnosticSnapshotExt;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use claudine::composition::lifecycle_executor::{StackExecutionContext, SystemShellRunner};
use claudine::composition::{
    self, CompositionError, CompositionExecutionRequest, CompositionMode, DefaultLifecycleEmitter,
    PreparedComposition, ResolvedExecutionTarget, RunLedger, RuntimeState, SequenceTaskResult,
    SharedRunLedger,
};
use claudine::composition::sequence::preflight::{PreflightAction, PreflightGroup, PreflightTask};
use claudine::composition::sequence::task::{
    PromptRunOutcome, PromptTaskRequest, PromptTaskRunner, SystemTaskShell, TaskExecution,
    TaskOutcome, TaskRun, TaskStatus,
};
use claudine::diagnostics::DiagnosticSnapshot;
use claudine::invocation_context::{InvocationContext, RunEvidence, SourceContext};
use claudine::render::{TaskBar, TaskLiveOutput, TaskStream, TaskStreamSink};
use claudine::system_prompt::SystemPromptArgs;
use darkmatter::effects::EffectEngine;
use darkmatter::markdown::compose::EffectiveStateBuilder;
use serde_json::Value;

use crate::commands::compose::CompositionKind;
use crate::commands::compose::prep::StepScope;
use crate::commands::wrap::composition::execute_composition_request_inner;

use super::iterate::{SequenceRunContext, StepOutcome};
use super::task_frames::SequenceTaskSink;
use super::task_prewarm::TaskStackPrewarm;

/// Run a step's explicit task and report it as a step outcome.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_step_task(
    run: &SequenceRunContext<'_>,
    task: &PreflightTask,
    prepared: &PreparedComposition,
    // The prepared values of the whole document a root `sequence:` reference
    // names, with the files its preparation selected: its rows run in them
    // instead of the invoked document's.
    referenced: Option<claudine::composition::sequence::document::OwnerValues>,
    overlay: &Value,
    env_overrides: &BTreeMap<String, String>,
    target: Option<&ResolvedExecutionTarget>,
    runtime_state: &std::sync::Arc<RuntimeState>,
    compose_perf: Option<darkmatter::markdown::compose::ComposePerfReport>,
    // The step's composition run, which the task and its prompt document join.
    step_run: &RunEvidence,
) -> StepOutcome {
    let (frontmatter, files) = match referenced {
        Some(referenced) => (referenced.values, referenced.file_values),
        None => (effective_frontmatter(prepared), prepared.file_values.clone()),
    };
    let frontmatter_view = darkmatter::markdown::compose::SharedFrontmatter::from(frontmatter.clone()).with_bindings(files);
    let state = match EffectiveStateBuilder::new()
        .with_shared_frontmatter(frontmatter_view.clone())
        .with_allow_ctx_override(true)
        // Task values read the invocation's provider-free `current`, as the
        // task's guard and container events do.
        .with_current_authority(run.prep_context.invocation.current_authority())
        .build()
    {
        Ok(state) => state,
        Err(source) => {
            let error = CompositionError::PreFlightStateBuildFailed { source };
            return StepOutcome::Failed {
                message: error.to_string(),
                snapshot: DiagnosticSnapshot::select(&error).map(Box::new),
                event: claudine::diagnostics::user_events::selected(&error).map(Into::into).unwrap_or_default(),
                agent_perf: None,
                compose_perf,
                tasks: Vec::new(),
                secondary: Vec::new(),
                document_entries: None,
            };
        }
    };

    let (task_source_context, task_context, document_epoch) =
        prepare_task_context(&run.prep_context.invocation, task, env_overrides, step_run);
    document_epoch.record_prepared_context_consumer(
        claudine::invocation_context::PreparedContextConsumer::Lifecycle,
    );
    let prewarm = TaskStackPrewarm::new(run, &frontmatter);
    prewarm.submit(&run.prep_context.invocation, task, &task_context);

    // Relative targets resolve against the document that authored the task,
    // but writes stay inside the caller's launch scope, even when that
    // document lives outside it.
    let mutation_root = match claudine::invocation_context::lifecycle_mutation_root(
        Some(&run.prep_context.invocation),
        task_source_context.file_resolution_context(),
    ) {
        Ok(root) => root,
        Err(error) => {
            return StepOutcome::Failed {
                message: error.to_string(),
                snapshot: DiagnosticSnapshot::select(&error).map(Box::new),
                event: claudine::diagnostics::user_events::selected(&error).map(Into::into).unwrap_or_default(),
                agent_perf: None,
                compose_perf,
                tasks: Vec::new(),
                secondary: Vec::new(),
                document_entries: None,
            };
        }
    };
    let engine = EffectEngine::builder().mutation_root(mutation_root).build();
    let emitter = DefaultLifecycleEmitter;
    let settings = claudine::composition::sequence::task::task_playback_settings();
    let messaging = claudine::messaging::RuntimeMessagingSettings {
        user: None,
        repo: None,
    };
    let term = crate::log::terminal();
    let live = std::sync::Mutex::new(frontmatter_view.clone());

    let stack = StackExecutionContext { sender: None,
        seq: None,
        signal: claudine::composition::LifecycleSignal::Start,
        scope: None,
        frontmatter: &frontmatter_view,
        live_frontmatter: Some(&live),
        runtime_state: Some(runtime_state),
        err: None,
        timing: None,
        current: Some(run.prep_context.invocation.current_authority().memoized()),
        group: None,
        loop_values: run.loop_values.as_ref(),
        base_dir: Some(task_source_context.base_dir()),
        ctx_base_dir: Some(run.prep_context.launch_workspace.launch_cwd.as_path()),
        prepared_context: Some(&task_context),
        file_resolution_context: task_source_context.file_resolution_context(),
        effect_engine: &engine,
        // The step's document: its `shell` actions start from its environment.
        shell_runner: run.prep_context.invocation.shell_runner(),
        emitter: &emitter,
        term: &term,
        source_path: &task.origin_path,
        repo_root: task_source_context.repository_root(),
        messaging: &messaging,
        settings: &settings,
    };

    let prompt_runner = WrapperPromptRunner::new(run, env_overrides, target, runtime_state, prewarm);
    let shell = SystemTaskShell::default();
    // `--silent` drops the sink entirely rather than rendering frames nobody
    // reads; the library then skips the render altogether.
    let sink: Option<Arc<dyn TaskStreamSink>> = (!run.silent)
        .then(|| Arc::new(SequenceTaskSink::new()) as Arc<dyn TaskStreamSink>);
    // A lone step already has the step header and footer for attribution, so
    // this stream contributes body framing only — never `open`/`close`. The bar
    // is invisible so serial and group work share one left edge (spec →
    // *Reporting Concurrency*). A `group:` task's members replace it with their
    // own stream, and a group never emits body text of its own.
    let live = sink.as_ref().map(|sink| {
        Arc::new(TaskLiveOutput::new(
            TaskStream::new(
                task.name.clone().unwrap_or_else(|| task.label.clone()),
                TaskBar::Invisible,
                term.clone(),
            ),
            Arc::clone(sink),
        ))
    });

    let outcome = TaskExecution {
        task,
        graph: run.graph,
        stack: &stack,
        state: &state,
        owning_inputs: None,
        runtime: Some(runtime_state),
        user_setters: run.user_set_overrides.as_ref(),
        overlay: Some(overlay),
        shell: &shell,
        prompt: &prompt_runner,
        interrupt: Some(run.interrupted.as_ref()),
        stream: sink.as_ref(),
        live: live.as_ref(),
        run_evidence: Some(step_run),
        // The step's document: its view already carries the environment the
        // step captured, which the task's approved commands are checked
        // against and its prompt document composes under.
        document: Some(&run.prep_context.invocation),
    }
    .run_admitted();

    let agent_perf = prompt_runner.take_perf();
    let tasks = group_task_results(&outcome);
    match outcome.status {
        TaskStatus::Succeeded => StepOutcome::Succeeded {
            providers: prompt_runner.launches.attempts(),
            agent_perf,
            compose_perf,
            tasks,
        },
        TaskStatus::Interrupted => StepOutcome::Interrupted {
            agent_perf,
            compose_perf,
            tasks,
        },
        TaskStatus::Failed => {
            let document_entries = outcome.error.as_ref().and_then(|d| prompt_runner.failure_block(&d.info.msg));
            StepOutcome::Failed {
            message: outcome
                .error
                .as_ref()
                .map_or_else(|| "task failed".to_string(), |d| d.info.msg.clone()),
            // The task diagnostic already carries the projection `err.*` reads;
            // reuse it rather than re-deriving a second, possibly divergent one.
            snapshot: outcome
                .error
                .as_ref()
                .and_then(|d| d.info.snapshot.clone()),
            event: outcome.error.as_ref().map(|d| d.info.event.clone()).unwrap_or_default(),
            agent_perf,
            compose_perf,
            tasks,
            secondary: outcome.secondary_errors.into_iter().map(|d| d.info).collect(),
            document_entries,
            }
        }
    }
}

/// Evaluate a root step's `when:` guard at its turn.
///
/// The guard reads `authored` under `overrides`, the runtime cell's `seq`,
/// and the enclosing loop's `loop` values. A row of the invoked document's
/// own list passes that document's authored frontmatter under the step's
/// override layers (caller setters, runtime writes, the reserved overlay),
/// before the step composes; a row of a document a root `sequence:`
/// reference names passes that document's prepared values, with the files
/// its preparation selected (`files`), and no overrides. A file an override
/// copied whole keeps its binding over the authored text.
#[allow(clippy::result_large_err)]
pub(super) fn root_step_guard<'a>(
    run: &SequenceRunContext<'_>,
    task: &PreflightTask,
    authored: impl IntoIterator<Item = (&'a String, &'a Value)>,
    files: &darkmatter::markdown::compose::FileValueBindings,
    overrides: &composition::LayeredOverrides,
    runtime_state: &std::sync::Arc<RuntimeState>,
) -> Result<bool, CompositionError> {
    if task.when.is_none() {
        return Ok(true);
    }
    let mut bindings = files.clone();
    for key in overrides.values().keys() {
        bindings.remove_subtree(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())]);
    }
    for (path, file) in overrides.files().iter() {
        bindings.insert(path.to_vec(), file.clone());
    }
    let frontmatter = darkmatter::markdown::compose::SharedFrontmatter::from(
        claudine::composition::sequence::task::step_guard_frontmatter(authored, overrides.values()),
    )
    .with_bindings(bindings);
    let source_context = run
        .prep_context
        .invocation
        .derive_source(&task.origin_path)
        .expect("resolved task document always has a parent directory");
    let engine = EffectEngine::builder()
        .mutation_root(claudine::invocation_context::lifecycle_mutation_root(
            Some(&run.prep_context.invocation),
            source_context.file_resolution_context(),
        )?)
        .build();
    let emitter = DefaultLifecycleEmitter;
    let settings = claudine::composition::sequence::task::task_playback_settings();
    let messaging = claudine::messaging::RuntimeMessagingSettings { user: None, repo: None };
    let term = crate::log::terminal();
    let shell = claudine::composition::lifecycle_executor::DisabledShellRunner;
    let stack = StackExecutionContext { sender: None,
        seq: None,
        signal: claudine::composition::LifecycleSignal::Start,
        scope: None,
        frontmatter: &frontmatter,
        live_frontmatter: None,
        runtime_state: Some(runtime_state),
        err: None,
        timing: None,
        current: Some(run.prep_context.invocation.current_authority().memoized()),
        group: None,
        loop_values: run.loop_values.as_ref(),
        base_dir: Some(source_context.base_dir()),
        ctx_base_dir: Some(run.prep_context.launch_workspace.launch_cwd.as_path()),
        prepared_context: None,
        file_resolution_context: source_context.file_resolution_context(),
        effect_engine: &engine,
        shell_runner: &shell,
        emitter: &emitter,
        term: &term,
        source_path: &task.origin_path,
        repo_root: source_context.repository_root(),
        messaging: &messaging,
        settings: &settings,
    };
    claudine::composition::sequence::task::evaluate_task_guard(task, &stack)
}

fn prepare_task_context(
    invocation: &InvocationContext,
    task: &PreflightTask,
    env_overrides: &BTreeMap<String, String>,
    run: &RunEvidence,
) -> (
    SourceContext,
    darkmatter::markdown::compose::ComposeContext,
    claudine::invocation_context::DocumentEpoch,
) {
    let task_source_context = invocation
        .derive_source(&task.origin_path)
        .expect("resolved task document always has a parent directory");
    let scan = task_context_scan(task);
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(&scan);
    // One launch-anchored snapshot per task epoch: launch repository and
    // package facts come from the invocation owner, while the task document's
    // own `SourceContext` (returned alongside) still drives file resolution.
    // The epoch joins the task's run, which its prompt document joins too.
    // `invocation` is the task's document view, so its environment is the one
    // the task captured, never the launch document's.
    let document_epoch = invocation.begin_document_epoch_in(run);
    let mut task_context = document_epoch.capture_launch_context(&requirements);
    for (key, value) in env_overrides {
        task_context.env_mut().insert(key.clone(), value.clone());
    }

    (task_source_context, task_context, document_epoch)
}

/// Every authored surface of `task` that can carry a `{{ … }}` expression,
/// projected into one text [`ContextRequirements::for_content`] can scan.
///
/// The struct patterns below carry no `..` and the action match no `_` arm, so a
/// new authored field or action variant is a compile error here rather than a
/// silent narrowing of the captured runtime context. Under-capturing is a
/// correctness bug — the group is missing from `prepared_context`, so the
/// expression falls through to Darkmatter's lazy ambient `CtxLookup`, the late
/// discovery `fixes/_completed/2026-08-01-propagated-context` (D6) exists to
/// eliminate. Over-capturing only costs a group the invocation cache absorbs.
fn task_context_scan(task: &PreflightTask) -> String {
    let mut scan = String::new();
    push_task_scan(task, &mut scan);
    scan
}

fn push_task_scan(task: &PreflightTask, scan: &mut String) {
    let PreflightTask {
        name,
        label,
        action,
        with,
        timeout,
        when,
        operation,
        flow,
        setup,
        teardown,
        ..
    } = task;
    push_json_scan(
        &(name, label, with, timeout, when, operation, flow, setup, teardown),
        scan,
    );
    push_action_scan(action, scan);
}

fn push_action_scan(action: &PreflightAction, scan: &mut String) {
    match action {
        PreflightAction::Prompt { path, reference } => {
            push_scan(&path.display().to_string(), scan);
            push_scan(reference, scan);
        }
        PreflightAction::Shell { commands } => {
            for command in commands {
                push_scan(command, scan);
            }
        }
        PreflightAction::SideEffect { action, .. } => push_json_scan(action, scan),
        PreflightAction::Deferred(target) => push_json_scan(target.authored_value(), scan),
        PreflightAction::Sequence(sequence) => {
            for step in &sequence.steps {
                if let Some(task) = &step.task { push_task_scan(task, scan); }
            }
        }
        PreflightAction::Group(group) => {
            let PreflightGroup {
                name,
                execution: _,
                fail_fast: _,
                lifecycle: _,
                max_parallel: _,
                variables,
                tasks,
                origin_path: _,
                loop_config,
                sources: _,
            } = group;
            push_scan(name, scan);
            // The loop condition reads `ctx.*` against the group's run.
            if let Some(looping) = loop_config {
                let (claudine::composition::LoopCondition::While(condition)
                | claudine::composition::LoopCondition::Until(condition)) = &looping.config.condition;
                push_scan(condition, scan);
            }
            push_json_scan(variables, scan);
            for task in tasks {
                push_task_scan(task, scan);
            }
        }
    }
}

/// What every task of `group` mentions, nested groups included: each task's
/// own fields and its prompt document's root page.
///
/// A prompt document is read as it stands now, since an earlier step may have
/// rewritten it; the preflight graph's copy is the fallback.
fn group_requirements(
    group: &PreflightGroup,
    graph: &claudine::composition::sequence::preflight::PreflightGraph,
) -> darkmatter::markdown::compose::ContextRequirements {
    task_requirements(&group.tasks, graph)
}

/// What `tasks` mention, nested groups included: each task's own fields and
/// its prompt document's root page, as [`group_requirements`] reads them.
fn task_requirements(
    tasks: &[PreflightTask],
    graph: &claudine::composition::sequence::preflight::PreflightGraph,
) -> darkmatter::markdown::compose::ContextRequirements {
    let mut scan = String::new();
    // A task's scan already covers nested groups' fields.
    for task in tasks {
        push_task_scan(task, &mut scan);
    }
    let mut documents = darkmatter::markdown::compose::ContextRequirements::default();
    let mut pending: Vec<&PreflightTask> = tasks.iter().collect();
    while let Some(task) = pending.pop() {
        match &task.action {
            PreflightAction::Prompt { path, .. } => {
                let fresh = darkmatter::markdown::Markdown::try_from(path.as_path()).ok();
                let document = fresh
                    .as_ref()
                    .or_else(|| graph.prompt_document(path).map(|document| &document.markdown));
                if let Some(document) = document {
                    documents = documents.union(
                        &darkmatter::markdown::compose::ContextRequirements::for_document(document),
                    );
                }
            }
            PreflightAction::Group(nested) => pending.extend(nested.tasks.iter()),
            PreflightAction::Sequence(nested) => pending.extend(nested.steps.iter().filter_map(|step| step.task.as_ref())),
            PreflightAction::Shell { .. } | PreflightAction::SideEffect { .. } | PreflightAction::Deferred(_) => {}
        }
    }
    darkmatter::markdown::compose::ContextRequirements::for_content(&scan).union(&documents)
}

fn push_json_scan<T: serde::Serialize>(value: &T, scan: &mut String) {
    // An empty scan would silently under-capture; these fields are plain data
    // and always serialize.
    push_scan(
        &serde_json::to_string(value).expect("preflight task fields always serialize"),
        scan,
    );
}

fn push_scan(text: &str, scan: &mut String) {
    if !scan.is_empty() {
        scan.push('\n');
    }
    scan.push_str(text);
}

/// Project a group's member outcomes into the step summary shape.
fn group_task_results(outcome: &TaskOutcome) -> Vec<SequenceTaskResult> {
    outcome
        .group_tasks
        .iter()
        .map(|task| SequenceTaskResult {
            name: task.name.clone(),
            success: task.status == TaskStatus::Succeeded,
            interrupted: task.status == TaskStatus::Interrupted,
            skipped: task.skipped,
            duration: task.duration,
        })
        .collect()
}

/// The effective (composed) frontmatter a task's stacks and `with` read.
fn effective_frontmatter(prepared: &PreparedComposition) -> serde_json::Map<String, Value> {
    prepared
        .effective_frontmatter
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// Composes and launches a `prompt:` task's document through the wrapper.
struct WrapperPromptRunner<'a> {
    run: &'a SequenceRunContext<'a>,
    env_overrides: &'a BTreeMap<String, String>,
    target: Option<&'a ResolvedExecutionTarget>,
    runtime_state: &'a std::sync::Arc<RuntimeState>,
    /// Submits each group member's stacks when its context is opened.
    prewarm: TaskStackPrewarm<'a>,
    /// Every attempt every prompt run of this step spawned, group legs and
    /// handoff targets included, for the step status line.
    launches: claudine::composition::LaunchLog,
    /// The most recent prompt run's perf record.
    ///
    /// Interior mutability because [`PromptTaskRunner::run`] takes `&self` — the
    /// trait is deliberately immutable so the library can hold the runner behind
    /// a shared reference while the task executor runs stages. A `Mutex` rather
    /// than a `RefCell` because a parallel group's members call `run` from
    /// sibling threads; the step summary carries one record, so the last writer
    /// wins exactly as it did when only one task could run at a time.
    last_run: std::sync::Mutex<PromptRunRecord>,
    /// Launch plans whose files first became known at a task's turn.
    deferred_selections: std::sync::Mutex<std::collections::HashMap<
        composition::sequence::preflight::TaskIdentity, super::providers::TaskSelection,
    >>,
    /// The entries of each document failure a prompt run of
    /// this step raised, keyed by the message of the task failure that
    /// carries it, for the step status line (see [`Self::failure_block`]).
    failure_blocks: std::sync::Mutex<Vec<(String, String)>>,
}

/// What a prompt run reports back out of band, for the step's perf report.
#[derive(Debug, Default)]
struct PromptRunRecord {
    perf: Option<crate::perf::AgentExecutionPerf>,
}

impl<'a> WrapperPromptRunner<'a> {
    /// Run a prompt task whose document declares `loop:` through the
    /// document loop, inside the task's scope: its inputs, runtime cell,
    /// output policy, and bar. The task's result is the final pass's output.
    #[allow(clippy::result_large_err)]
    fn run_looping_document(
        &self,
        request: &PromptTaskRequest,
        document: claudine::invocation_context::InvocationContext,
        source: claudine::composition::ResolvedCompositionSource,
        source_context: claudine::invocation_context::SourceContext,
        caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    ) -> Result<PromptRunOutcome, CompositionError> {
        let kind = if request.inline_compose { CompositionKind::Inline } else { CompositionKind::Direct };
        let mut env_overrides = super::jit::step_owned_env(self.run.effective_fail_fast);
        if let Some(operation) = &request.operation {
            env_overrides.insert("OPERATION".to_string(), operation.clone());
        }
        let task_scope = StepScope {
            shell_approvals: Some(request.approved_shell_commands.as_ref().unwrap_or(&self.run.approved).clone()),
            lifecycle_group: request.lifecycle_group.clone(),
            caller_overrides: request.set_overrides.clone(),
            data_defaults: request.data_defaults.clone(),
            inherited: request.inherited.clone(),
            value_tiers: request.value_tiers.clone(),
            runtime_state: request.runtime.clone().unwrap_or_else(|| std::sync::Arc::clone(self.runtime_state)),
            suppress_output_commit: true,
            task_frame_writer: request.frame_writer.clone(),
            env_overrides,
            operation: request.operation.clone(),
            launch_log: Some(self.launches.clone()),
        };
        let task_ledger: SharedRunLedger = Arc::new(Mutex::new(RunLedger::new(
            source.resolved_path.clone(),
            Arc::clone(&self.run.compose.approval_cache),
        )));
        let completed = super::iterate::run_step_document(
            source,
            &request.reference,
            &task_ledger,
            self.run,
            kind,
            &task_scope,
            caller_input_records,
            document,
            source_context,
        )
        .map_err(|error| self.launch_failure(request, &error))?;
        Ok(PromptRunOutcome {
            withheld: completed.final_output.is_none(),
            stdout: completed.final_output.unwrap_or_default(),
            exit_code: completed.exit_code,
            interrupted: super::run_was_interrupted(completed.exit_code, self.run.interrupted),
            failed_exit_cause: completed.failed_exit_cause,
        })
    }

    fn new(
        run: &'a SequenceRunContext<'a>,
        env_overrides: &'a BTreeMap<String, String>,
        target: Option<&'a ResolvedExecutionTarget>,
        runtime_state: &'a std::sync::Arc<RuntimeState>,
        prewarm: TaskStackPrewarm<'a>,
    ) -> Self {
        Self {
            run,
            env_overrides,
            target,
            runtime_state,
            prewarm,
            launches: claudine::composition::LaunchLog::default(),
            last_run: std::sync::Mutex::new(PromptRunRecord::default()),
            deferred_selections: Default::default(),
            failure_blocks: std::sync::Mutex::default(),
        }
    }

    /// The task failure for a prompt run whose wrapper failed with `error`,
    /// retaining the captured occurrence and any collected document entries.
    fn launch_failure(&self, request: &PromptTaskRequest, error: &color_eyre::Report) -> CompositionError {
        let failure = CompositionError::SequenceTaskPromptLaunch {
            event: claudine::diagnostics::user_events::selected(error.as_ref()).map(Into::into).unwrap_or_default(),
            task: request.reference.clone(),
            path: request.path.clone(),
            message: error.to_string(),
            // `Report` boxes its source rather than discarding it, so the typed
            // diagnostic the wrapper raised is still reachable by downcast here
            // — the last point that has it.
            snapshot: DiagnosticSnapshot::select(error.as_ref()).map(Box::new),
            site: Box::new(claudine::composition::SequenceSite::file(&request.path).in_task(request.reference.clone())),
        };
        let block = crate::output::error_walker::document_failure_entries(error.as_ref());
        if let Some(block) = block {
            // Keyed as the task's diagnostic reads it: `err.message`'s one line.
            let message = <claudine::composition::lifecycle::context::LifecycleErrorInfo as claudine::composition::LifecycleErrorInfoExt>::from_composition_error(&failure).msg;
            self.failure_blocks.lock().expect("failure blocks poisoned").push((message, block));
        }
        failure
    }

    /// `error`, recording its entries when it is a document failure.
    fn document_failure(&self, error: CompositionError) -> CompositionError {
        let error = error.capture_user_event();
        if let Some(entries) = crate::output::error_walker::document_failure_entries(&error) {
            let message = <claudine::composition::lifecycle::context::LifecycleErrorInfo as claudine::composition::LifecycleErrorInfoExt>::from_composition_error(&error).msg;
            self.failure_blocks.lock().expect("failure blocks poisoned").push((message, entries));
        }
        error
    }

    /// The block behind the task failure whose message is `message`, the
    /// most recent one when a retry raised it again; `None` when that
    /// failure had no collected document entries.
    fn failure_block(&self, message: &str) -> Option<String> {
        let blocks = self.failure_blocks.lock().expect("failure blocks poisoned");
        blocks.iter().rev().find(|(raised, _)| raised == message).map(|(_, block)| block.clone())
    }

    fn record(&self) -> std::sync::MutexGuard<'_, PromptRunRecord> {
        self.last_run.lock().expect("prompt run record poisoned")
    }

    fn take_perf(&self) -> Option<crate::perf::AgentExecutionPerf> {
        self.record().perf.take()
    }

    /// The target and environment overrides a task prepares `document`
    /// under: the task's own selection (see [`super::providers`]), else the
    /// step's, with its model re-selected under that document's map (see
    /// [`super::resolve::StepSelection::for_document`]), and `AGENT`/`MODEL`
    /// naming it. A task with no planned target composes with neither.
    fn document_target(
        &self,
        document: &InvocationContext,
        identity: &claudine::composition::sequence::preflight::TaskIdentity,
    ) -> (Option<ResolvedExecutionTarget>, BTreeMap<String, String>) {
        let selected = self.task_selection(identity);
        let selected = selected.as_deref();
        let planned = match selected {
            Some(selection) => selection.target.planned().cloned(),
            None => self.target.cloned(),
        };
        let hints = selected.map_or(self.run.selection.raw_hints, |selection| &selection.hints);
        let target = planned.map(|planned| {
            self.run
                .selection
                .for_document(planned, hints, document.document_environment())
        });
        let env_overrides = identity_env(self.env_overrides.clone(), target.as_ref());
        (target, env_overrides)
    }

    fn task_selection(&self, identity: &composition::sequence::preflight::TaskIdentity) -> Option<std::borrow::Cow<'_, super::providers::TaskSelection>> {
        if let Some(selection) = self.run.task_selections.get(identity) {
            return Some(std::borrow::Cow::Borrowed(selection));
        }
        self.deferred_selections.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(identity).cloned().map(std::borrow::Cow::Owned)
    }

    /// The target a task launches under, from its document's effective
    /// selection hints, mirroring the launch rebuild's rule
    /// (`select_rebuilt_provider`, `resolve_launch_model`) so the composed
    /// prompt, the child environment, and the spawned provider agree:
    ///
    /// - the provider stays `planned`'s when `--<provider>` pins it, when the
    ///   hints name no `agent`, or (for a task not decided at launch) when the
    ///   hint still names `planned`'s provider, which keeps a review choice
    ///   from a list; otherwise the hint decides it by the canonical
    ///   non-interactive rule, so a document an earlier task rewrote launches
    ///   on its fresh `agent`;
    /// - an inherited or reviewed model stays while the provider does and
    ///   the hints name no `model`; a document-owned prediction is re-resolved
    ///   so removing that document's model also removes its selected value.
    ///
    /// ## Errors
    ///
    /// [`CompositionError::SequenceTaskProviderSelection`] when the hint
    /// selects no installed provider, before the task spawns.
    #[allow(clippy::result_large_err)]
    fn select_launch_target(
        &self,
        request: &PromptTaskRequest,
        planned: Option<ResolvedExecutionTarget>,
        composed: &claudine::composition::EffectiveSelectionHints,
        document: &InvocationContext,
    ) -> Result<Option<ResolvedExecutionTarget>, CompositionError> {
        let selection = self.task_selection(&request.task_identity);
        let selection = selection.as_deref();
        let at_launch = selection.is_none_or(|selection| matches!(selection.target, super::providers::TaskTarget::AtLaunch(_)));
        let keeps_provider = |planned: &ResolvedExecutionTarget| {
            !composed.names_agent()
                || (!at_launch
                    && composed.agent_invalid.is_empty()
                    && match &composed.agent {
                        Some(claudine::composition::AgentHint::Single(provider)) => *provider == planned.provider,
                        Some(claudine::composition::AgentHint::List(providers)) => providers.contains(&planned.provider),
                        None => false,
                    })
        };
        if let Some(planned) = planned.as_ref().filter(|planned| keeps_provider(planned)) {
            let document_model = match selection.map(|selection| &selection.site.own) {
                Some(super::providers::OwnHints::Task(prediction)) => matches!(
                    &prediction.model,
                    claudine::composition::sequence::preflight::providers::HintState::Static { value, source }
                        if source.layer == claudine::composition::sequence::preflight::providers::HintLayer::Document
                            && claudine::composition::hints::parse_model_hint(value).is_ok_and(|hint| hint.is_some())
                ),
                Some(super::providers::OwnHints::Body(Some((_, hints)))) => hints.model.is_some(),
                _ => false,
            };
            if composed.model.is_none() && !document_model && !matches!(planned.model_reason, composition::ModelResolutionReason::ExplicitCli | composition::ModelResolutionReason::TaskWith) {
                return Ok(Some(planned.clone()));
            }
            return Ok(Some(self.run.selection.for_document(
                planned.clone(),
                composed,
                document.document_environment(),
            )));
        }
        // A predicted task with no planned target stays without one until its document names an `agent`.
        if !at_launch && !composed.names_agent() {
            return Ok(planned);
        }
        let snapshot = &self.run.prep_context.installed_snapshot;
        let state = claudine::composition::classify_agent_resolution(composed, snapshot);
        let Some(provider) = super::providers::auto_selected(&state) else {
            let problem = composition::SequenceTaskProviderProblem::Unresolvable {
                state, installed: snapshot.runnable.clone(),
            };
            return Err(match selection {
                Some(selection) => super::providers::launch_error(selection, problem),
                None => CompositionError::SequenceTaskProviderSelection {
                    task: request.task_name.clone(), task_path: request.with_origin_path.clone(),
                    hint_path: request.path.clone(), property: "agent".into(),
                    containers: vec![request.task_identity.authored_trail()].into_boxed_slice(),
                    problem: Box::new(problem),
                    site: Box::new(composition::SequenceSite::file(&request.with_origin_path)),
                },
            });
        };
        let (model, model_reason) = crate::commands::wrap::composition::resolve_document_model(
            self.run.selection.catalog,
            provider,
            composed,
            self.run.selection.cli_model,
            crate::commands::wrap::composition::ModelResolveMode::REBUILD,
            document.document_environment(),
        );
        Ok(Some(ResolvedExecutionTarget {
            provider,
            provider_reason: if composed.agent_was_list {
                claudine::composition::ProviderResolutionReason::FrontmatterList
            } else {
                claudine::composition::ProviderResolutionReason::FrontmatterSingle
            },
            model,
            model_reason,
        }))
    }
}

impl WrapperPromptRunner<'_> {
    #[allow(clippy::result_large_err)]
    fn launch_target(
        &self,
        request: &PromptTaskRequest,
        planned: Option<ResolvedExecutionTarget>,
        hints: &composition::EffectiveSelectionHints,
        invocation: &InvocationContext,
    ) -> Result<Option<ResolvedExecutionTarget>, CompositionError> {
        let mut target = self.select_launch_target(request, planned, hints, invocation)?;
        if let Some(target) = &mut target {
            let shared = self.run.shared;
            let workspace = &self.run.prep_context.launch_workspace;
            let non_interactive = !shared.resolve_session_interactivity(hints.interactive).value;
            crate::commands::wrap::composition::report_model_config(
                target, invocation, workspace, non_interactive, shared.provider_tail.launch_args(), shared.silent,
            );
        }
        Ok(target)
    }

    /// The caller records a prompt task's document composes under: those of
    /// the layers its calling scope built for it, each anchored where its
    /// value was written.
    fn task_caller_records(request: &PromptTaskRequest) -> darkmatter::markdown::compose::CallerInputRecords {
        request.sequence_caller_inputs.clone().unwrap_or_default()
    }
}

/// `env` with `AGENT`/`MODEL` naming `target`; with no target, neither.
pub(super) fn identity_env(
    mut env: BTreeMap<String, String>,
    target: Option<&ResolvedExecutionTarget>,
) -> BTreeMap<String, String> {
    match target {
        Some(target) => {
            env.insert("AGENT".to_string(), target.provider.as_slug().to_string());
            match &target.model {
                Some(model) if !matches!(target.model_reason, composition::ModelResolutionReason::ConfiguredDefault(_)) =>
                    env.insert("MODEL".to_string(), model.clone()),
                _ => env.remove("MODEL"),
            };
        }
        None => {
            env.remove("AGENT");
            env.remove("MODEL");
        }
    }
    env
}

#[allow(clippy::result_large_err)]
fn validate_prompt_task_source(
    request: &PromptTaskRequest, source: &composition::ResolvedCompositionSource,
) -> Result<(), CompositionError> {
    if request.body_only { return Ok(()) }
    let actual = composition::classify_document(&source.resolved_path, Some(source.markdown.frontmatter()));
    let expected = if request.inline_compose {
        composition::DocumentClass::InlineCompose
    } else {
        composition::DocumentClass::Compose
    };
    if actual == Some(expected)
        || request.executable == composition::ExecutableField::Prompt
            && matches!(actual, Some(composition::DocumentClass::Compose | composition::DocumentClass::InlineCompose))
    {
        return Ok(());
    }
    Err(CompositionError::SequenceOperationMismatch {
        executable: request.executable, reference: request.reference.clone(), target: source.resolved_path.clone(),
        class: actual, site: Box::new(composition::SequenceSite::file(&request.with_origin_path)),
    })
}

impl PromptTaskRunner for WrapperPromptRunner<'_> {
    fn admit_deferred_graph(
        &self, graph: &composition::PreflightGraph, task: &PreflightTask, state: &darkmatter::markdown::compose::EffectiveState,
    ) -> Result<(), CompositionError> {
        let invocation = self.run.compose.invocation;
        let snapshot = &self.run.prep_context.installed_snapshot;
        let selections = super::providers::select(super::providers::collect_deferred_sites(task), &super::providers::SelectionInputs {
            snapshot, catalog: self.run.selection.catalog, cli_model: self.run.selection.cli_model,
            favorite: None,
            environment: invocation.document_environment(), silent: self.run.silent,
        })?;
        if let Some(unresolved) = selections.first_unresolved()
            && let super::providers::TaskTarget::Unresolved { state, .. } = &unresolved.target
        {
            return Err(super::providers::launch_error(unresolved, composition::SequenceTaskProviderProblem::Unresolvable {
                state: state.clone(), installed: snapshot.runnable.clone(),
            }));
        }
        use claudine::invocation_context::InvocationContextError;
        let context = invocation.derive_source(&task.origin_path).map_err(|error| match error {
            InvocationContextError::ResolutionContext(source) => CompositionError::ResolutionContext(source),
            InvocationContextError::SourceWithoutParent(path) => CompositionError::SequenceReferenceInvalid {
                context: task.label.clone(), path, problem: "the source has no authoring directory".into(),
                fault: composition::Fault::of(composition::SequenceRule::DocumentWithoutFolder),
                site: Box::new(task.error_site()),
            },
        })?;
        let caller = super::ApprovalValues {
            overrides: Default::default(),
            records: self.run.compose.caller_input_records.clone(),
        };
        // Bound to the sequence's recorded approvals whatever YOLO says: the
        // target is discovered after work ran, so nothing may be granted now.
        super::approve_preflight_graph(
            graph, &context, self.run.compose.approval_cache.clone(),
            self.run.compose.launch_area, invocation, state.context(),
            Some(&self.run.approved), &caller,
        )?;
        self.deferred_selections.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(selections.iter().map(|selection| (selection.site.identity.clone(), selection.clone())));
        Ok(())
    }

    fn loop_cap_override(&self, source: &std::path::Path) -> Result<Option<usize>, CompositionError> {
        // The flag outranks the variable, which is read only when the flag is
        // absent, so a malformed value fails only a loop that would use it.
        match self.run.shared.max_iterations {
            Some(cap) => Ok(Some(cap)),
            None => claudine::composition::resolve_max_iterations_from_env(
                self.run.prep_context.invocation.document_environment(),
                source,
            ),
        }
    }
    fn expand_sequence_source(
        &self, command: &str, path: &std::path::Path,
        approved: Option<&darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    ) -> Result<String, CompositionError> {
        let source = self.run.prep_context.invocation.derive_source(path)
            .expect("a sequence source always has a parent directory");
        let mut options = super::super::build_harness_shell_options_with_cache(
            claudine::harness::CapturedPermissions::for_source(&self.run.prep_context.invocation, source.file_resolution_context()),
            Some(Arc::clone(&self.run.compose.approval_cache)),
        );
        options.closed_approvals = Some(approved.unwrap_or(&self.run.approved).clone());
        options.approval_handler = None;
        crate::commands::sequence::expand_shell_source(command, path, &options)
    }

    #[allow(clippy::result_large_err)]
    fn validate(&self, request: &PromptTaskRequest) -> Result<(), CompositionError> {
        (|| {
        let document = request.document.as_ref().unwrap_or(&self.run.prep_context.invocation);
        let source = match &request.authored_sequence {
            Some(source) => composition::without_formal_sequence_keys(source),
            None => composition::resolve_composition_source_in_context(
            &request.path.display().to_string(),
            self.run.compose.file_resolution_context,
        )?,
        };
        validate_prompt_task_source(request, &source)?;
        let source_context = document.derive_source(&source.resolved_path)
            .expect("resolved prompt document always has a parent directory");
        // The barrier judges the task's `with` files from their author, as
        // the run that follows does.
        let caller_input_records = Self::task_caller_records(request);
        let mut context = self.run.compose.for_referenced_document(request.inline_compose, &source_context);
        context.caller_input_records = &caller_input_records;
        context.data_defaults = request.data_defaults.clone();
        context.inherited.clone_from(&request.inherited);
        context.value_tiers.clone_from(&request.value_tiers);
        context.lifecycle_group = request.lifecycle_group.clone();
        context.invocation = document;
        context.run_evidence = request.run_evidence.as_ref();
        context.deferred_shell_roots = request.deferred_shell_roots.clone();
        context.shell_call_stamps = request.shell_call_stamps.clone();
        context.document_shell_values = Some(request.document_shell_values.clone());
        // The barrier composes the document as its run will: inside the
        // enclosing container's loop.
        context.loop_values = request.loop_values.clone();
        let (_, env) = self.document_target(document, &request.task_identity);
        let mut overrides = request.set_overrides.clone();
        if request.body_only { super::container::mask_body_events(&mut overrides, &source); }
        let mut options = super::jit::step_prepare_options(
            &source, &context, overrides, &env, false,
        );
        // The task's own `initialize` runs before its launch reads the
        // document, and may write what the schema requires into it: the
        // verdict is the stabilized reread's, after that event.
        options.defer_schema_verdict = runs_own_initialize(request, &source);
        let mode = if request.inline_compose {
            CompositionMode::InlineFrontmatterPrompt
        } else {
            CompositionMode::ChainedDocument
        };
        // The barrier renders the body the launch will, so it binds the same
        // effective `YOLO` the launch's composition does.
        super::jit::bind_effective_yolo(&source, &mut options, self.run.shared.yolo);
        let lifecycle = composition::validate_document_shell_late_values(&source, &options, mode)?;
        let mut approval_options = super::super::build_harness_shell_options_with_cache(
            claudine::harness::CapturedPermissions::for_source(context.invocation, context.file_resolution_context),
            Some(Arc::clone(&context.approval_cache)),
        );
        approval_options.closed_approvals = Some(request.approved_shell_commands.as_ref().unwrap_or(&self.run.approved).clone());
        approval_options.approval_handler = None;
        #[allow(clippy::result_large_err)]
        let audit = || {
            composition::resolve_shell_approvals(None, None, &approval_options, Some(&lifecycle), Some(&source.resolved_path))
        };
        run_check(claudine_preflight(), LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, EntryReason::Initial, audit)?;
        *request.document_epoch.lock().expect("prompt document epoch poisoned") = options.document_epoch.clone();
        *request.prepared_context.lock().expect("prompt document context poisoned") = options.prepared_context.clone();
        Ok(())
        })().map_err(|error| self.document_failure(error))
    }

    fn open_member_run(&self, task: &PreflightTask) -> Option<TaskRun> {
        let run = RunEvidence::default();
        // A serial leg is a document of its own: it captures its environment
        // once, here, before any of its stages run.
        let document = self.run.prep_context.invocation.capture_document();
        let (_, env_overrides) = self.document_target(&document, &task.identity);
        let (_, context, epoch) = prepare_task_context(&document, task, &env_overrides, &run);
        epoch.record_prepared_context_consumer(
            claudine::invocation_context::PreparedContextConsumer::Lifecycle,
        );
        self.prewarm.submit(&document, task, &context);
        Some(TaskRun {
            context,
            run,
            document: Some(document),
        })
    }

    fn refresh_member_run(&self, task: &PreflightTask, previous: &TaskRun) -> TaskRun {
        let document = previous.document.as_ref().expect("serial members own a document");
        let run = RunEvidence::default();
        let (_, env_overrides) = self.document_target(document, &task.identity);
        let (_, context, epoch) = prepare_task_context(document, task, &env_overrides, &run);
        epoch.record_prepared_context_consumer(
            claudine::invocation_context::PreparedContextConsumer::Lifecycle,
        );
        self.prewarm.submit(document, task, &context);
        TaskRun { context, run, document: Some(document.clone()) }
    }

    fn open_leg_run(&self, task: &PreflightTask, group: Option<&TaskRun>) -> Option<TaskRun> {
        // A parallel leg captures its own environment but joins the group's
        // run, so siblings share one observation of the working tree and
        // nothing mutable of one another's.
        let run = group.map_or_else(RunEvidence::default, |group| group.run.clone());
        let document = self.run.prep_context.invocation.capture_document();
        let epoch = document.begin_document_epoch_in(&run);
        let mut context = epoch.capture_launch_context(&task_requirements(
            std::slice::from_ref(task),
            self.run.graph,
        ));
        let (_, env_overrides) = self.document_target(&document, &task.identity);
        for (key, value) in &env_overrides {
            context.env_mut().insert(key.clone(), value.clone());
        }
        epoch.record_prepared_context_consumer(
            claudine::invocation_context::PreparedContextConsumer::Lifecycle,
        );
        self.prewarm.submit(&document, task, &context);
        Some(TaskRun {
            context,
            run,
            document: Some(document),
        })
    }

    fn open_group_run(&self, group: &PreflightGroup) -> Option<TaskRun> {
        let run = RunEvidence::default();
        let invocation = &self.run.prep_context.invocation;
        // Capturing the union here observes every Git group any sibling
        // names, once, before the first sibling starts.
        let epoch = invocation.begin_document_epoch_in(&run);
        let mut context = epoch.capture_launch_context(&group_requirements(group, self.run.graph));
        for (key, value) in self.env_overrides {
            context.env_mut().insert(key.clone(), value.clone());
        }
        epoch.record_prepared_context_consumer(
            claudine::invocation_context::PreparedContextConsumer::Lifecycle,
        );
        // The group is not a document: its shared run is captured under the
        // step's view, and each leg enters its own.
        Some(TaskRun {
            context,
            run,
            document: None,
        })
    }

    #[allow(clippy::result_large_err)]
    fn run(&self, request: &PromptTaskRequest) -> Result<PromptRunOutcome, CompositionError> {
        (|| {
        *self.record() = PromptRunRecord::default();

        // The document the task runs in: a group leg's own view, or the
        // step's. Everything below — composition, the prompt document's
        // lifecycle, and the launch — reads that document's environment.
        // The task's `with` is injected into its prompt document per task, so
        // pre-warm treats its keys as late there.
        let document = request
            .document
            .clone()
            .unwrap_or_else(|| self.run.prep_context.invocation.clone())
            .with_prewarm_injected_keys(request.set_overrides.values().keys().cloned());
        // Just-in-time, like the step itself: the referenced document is read
        // now, so a document an earlier step rewrote is composed as it stands.
        let source = match &request.authored_sequence {
            Some(source) => composition::without_formal_sequence_keys(source),
            None => composition::resolve_composition_source_in_context(
            &request.path.display().to_string(),
            self.run.compose.file_resolution_context,
        )?,
        };
        validate_prompt_task_source(request, &source)?;
        let prompt_source_context = document
            .derive_source(&source.resolved_path)
            .expect("resolved prompt document always has a parent directory");
        let caller_input_records = Self::task_caller_records(request);
        // A document with its own `loop:` repeats here exactly as `compose`
        // repeats it. The body of a container's own document is not that: its
        // loop is the container's.
        if !request.body_only && source.markdown.frontmatter().as_map().contains_key("loop") {
            return self.run_looping_document(request, document, source, prompt_source_context, caller_input_records);
        }
        let mut prompt_compose_context = self
            .run
            .compose
            .for_referenced_document(request.inline_compose, &prompt_source_context);
        prompt_compose_context.lifecycle_group = request.lifecycle_group.clone();
        prompt_compose_context.document_epoch = request.document_epoch.lock().expect("prompt document epoch poisoned").clone();
        prompt_compose_context.prepared_context = request.prepared_context.lock().expect("prompt document context poisoned").clone();
        prompt_compose_context.caller_input_records = &caller_input_records;
        prompt_compose_context.data_defaults = request.data_defaults.clone();
        prompt_compose_context.inherited.clone_from(&request.inherited);
        prompt_compose_context.value_tiers.clone_from(&request.value_tiers);
        prompt_compose_context.run_evidence = request.run_evidence.as_ref();
        prompt_compose_context.invocation = &document;
        prompt_compose_context.deferred_shell_roots = request.deferred_shell_roots.clone();
        prompt_compose_context.shell_call_stamps = request.shell_call_stamps.clone();
        prompt_compose_context.document_shell_values = Some(request.document_shell_values.clone());
        prompt_compose_context.loop_values = request.loop_values.clone();
        let (planned_target, document_env_overrides) = self.document_target(&document, &request.task_identity);
        let mut overrides = request.set_overrides.clone();
        if request.body_only { super::container::mask_body_events(&mut overrides, &source); }
        // The identity is selected from the document's effective frontmatter
        // before its body renders, so `env.AGENT`/`env.MODEL` in the prompt
        // name the provider and model that launch, not the prediction's.
        #[allow(clippy::result_large_err)]
        let select_identity = |hints: &claudine::composition::EffectiveSelectionHints| {
            let target = self.launch_target(request, planned_target.clone(), hints, &document)?;
            Ok(composition::ResolvedIdentity {
                env: identity_env(document_env_overrides.clone(), target.as_ref()),
                model: target.map(|target| target.model.unwrap_or_else(|| "default".into())),
            })
        };
        let composed = super::jit::compose_step_selecting(
            &source,
            &prompt_compose_context,
            &overrides,
            &document_env_overrides,
            request.approved_shell_commands.as_ref().unwrap_or(&self.run.approved).clone(),
            // A referenced prompt document *is* its body; composing it to
            // nothing is the error the empty-body guard exists to name.
            false,
            Some(&select_identity),
            runs_own_initialize(request, &source),
        )?;

        // The composed hints decide the launch; they are the ones the
        // selector saw before the body rendered.
        let document_target = self.launch_target(
            request,
            planned_target,
            &composed.prepared.selection_hints,
            &document,
        )?;
        let shared = self.run.shared;
        let resolved =
            shared.resolve_session_interactivity(composed.prepared.selection_hints.interactive);
        let mut env_overrides = identity_env(document_env_overrides, document_target.as_ref());
        env_overrides.insert(
            "YOLO".to_string(),
            composed.prepared.selection_hints.yolo_enabled(shared.yolo).to_string(),
        );
        let mut task_owned_env = super::jit::step_owned_env(self.run.effective_fail_fast);
        if let Some(operation) = &request.operation {
            env_overrides.insert("OPERATION".to_string(), operation.clone());
            task_owned_env.insert("OPERATION".to_string(), operation.clone());
        }

        // This task's own handoff chain. Each run of a task starts one, so
        // parallel siblings never share a chain and two of them may adopt the
        // same target; a cycle is still a cycle within one task (R8).
        let task_ledger: SharedRunLedger = Arc::new(Mutex::new(RunLedger::new(
            source.resolved_path.clone(),
            Arc::clone(&self.run.compose.approval_cache),
        )));
        let runtime_state = request
            .runtime
            .clone()
            .unwrap_or_else(|| std::sync::Arc::clone(self.runtime_state));
        let task_file_resolution_context =
            prompt_source_context.file_resolution_context().clone();
        let task_caller_input_records = caller_input_records.clone();

        let execution = CompositionExecutionRequest {
            mode: if request.inline_compose {
                CompositionMode::InlineFrontmatterPrompt
            } else {
                CompositionMode::ChainedDocument
            },
            file_ref: request.reference.clone(),
            prepared: composed.prepared,
            resolved_target: document_target,
            excluded: shared.excluded(),
            sequence: true,
            yolo: shared.yolo,
            include: shared.include.clone(),
            system_prompt_args: SystemPromptArgs {
                append_file: shared.append_system_prompt.clone(),
                replace_file: shared.replace_system_prompt.clone(),
            },
            timeout: shared.timeout.clone(),
            step_timeout: shared.step_timeout.clone(),
            stall_timeout: shared.stall_timeout.clone(),
            operation: request.operation.clone().or_else(|| shared.operation.clone()),
            sandbox: shared.sandbox,
            repo: shared.repo,
            mcp: shared.mcp,
            mcp_use: shared.mcp_use.clone(),
            strict: shared.strict,
            session_interactive: resolved.value,
            session_interactive_source: resolved.source,
            quiet: shared.quiet,
            silent: shared.silent,
            env_overrides,
            closed_shell_approvals: Some(request.approved_shell_commands.as_ref().unwrap_or(&self.run.approved).clone()),
            shared_approval_cache: Some(Arc::clone(&self.run.compose.approval_cache)),
            installed_snapshot: Some(self.run.prep_context.installed_snapshot.clone()),
            prep_env_context: Some(document.environment_context()),
            invocation_context: Some(document.clone()),
            source_context: Some(prompt_source_context),
            prep_launch_workspace: Some(self.run.prep_context.launch_workspace.clone()),
            prep_launch_context: Some(self.run.prep_context.launch_context.clone()),
            prep_launch_detection_error: self.run.prep_context.launch_detection_error.clone(),
            header_emitted: false,
            provider_tail: shared.provider_tail.clone(),
            provider_tail_notices: shared.provider_tail_notices.clone(),
            // The task executor's cell, not the sequence's: a parallel group
            // member hands over its private buffer, so the launched document's
            // own lifecycle `set` stays invisible to its siblings.
            runtime_state: Some(std::sync::Arc::clone(&runtime_state)),
            // The task executor publishes the entry after `teardown`, not here.
            suppress_output_commit: true,
            // Carries this task's bar to the thread draining the child's stdout.
            task_frame_writer: request.frame_writer.clone(),
            handoff_ledger: Some(Arc::clone(&task_ledger)),
            adopted_handoff: None,
            launch_log: Some(self.launches.clone()),
        };

        let kind = if request.inline_compose {
            CompositionKind::Inline
        } else {
            CompositionKind::Direct
        };
        // A handoff the document raised stays inside this task: the target
        // keeps the task's inputs, cell, output policy, and bar, and its result
        // is the task's. Setup, teardown, and output publication belong to the
        // task executor around this call, so each still happens once.
        let task_scope = StepScope {
            shell_approvals: Some(request.approved_shell_commands.as_ref().unwrap_or(&self.run.approved).clone()),
            lifecycle_group: request.lifecycle_group.clone(),
            caller_overrides: request.set_overrides.clone(),
            data_defaults: request.data_defaults.clone(),
            inherited: request.inherited.clone(),
            value_tiers: request.value_tiers.clone(),
            runtime_state,
            suppress_output_commit: true,
            task_frame_writer: request.frame_writer.clone(),
            env_overrides: task_owned_env,
            operation: request.operation.clone(),
            launch_log: Some(self.launches.clone()),
        };
        let (outcome, completed) = execute_composition_request_inner(
            execution,
            self.run.verbose,
            None,
            self.run.perf_enabled,
        )
        .and_then(|mut outcome| {
            let completed = match outcome.handoff.take() {
                // The final target's result supersedes the source attempt's.
                Some(surfaced) => super::iterate::run_step_proxy_loop(
                    surfaced,
                    &task_ledger,
                    self.run,
                    kind,
                    &task_scope,
                    task_caller_input_records,
                    &task_file_resolution_context,
                )?,
                None => outcome.completed(),
            };
            Ok((outcome, completed))
        })
        .map_err(|error| self.launch_failure(request, &error))?;

        *self.record() = PromptRunRecord {
            perf: outcome.agent_perf,
        };

        Ok(PromptRunOutcome {
            // Nothing launched and nothing was captured: an `initialize`
            // `skip`, or a `break` before launch.
            withheld: completed.final_output.is_none() && outcome.terminal_signal.is_none(),
            stdout: completed.final_output.unwrap_or_default(),
            exit_code: completed.exit_code,
            interrupted: super::run_was_interrupted(completed.exit_code, self.run.interrupted),
            failed_exit_cause: completed.failed_exit_cause,
        })
        })().map_err(|error| self.document_failure(error))
    }
}

/// Whether the task's launch fires its document's own `initialize`: a
/// document that authors one, unless the task runs only its body (whose
/// events are masked). That event may rewrite the document on disk before
/// the launch reads it, so every schema verdict on an earlier read waits for
/// the stabilized reread after it.
fn runs_own_initialize(request: &PromptTaskRequest, source: &composition::ResolvedCompositionSource) -> bool {
    !request.body_only && crate::commands::wrap::composition::staged_boot::authors_initialize(source)
}

#[cfg(test)]
mod tests;
