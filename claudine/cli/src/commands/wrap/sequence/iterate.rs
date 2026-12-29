//! Just-in-time ordered execution for the sequence orchestrator.
//!
//! Each step is composed **at its turn**, against the live file on disk and the
//! runtime layers as they stand at that moment. That ordering is the contract:
//! step 3 sees step 2's inline-compose write-back, step 2's `set` mutations, and
//! step 2's committed `seq.outputs` entry, none of which exist when the sequence
//! starts. Nothing here re-resolves the *step list* — dynamic sources snapshot
//! once during static preflight.
//!
//! A step either runs the source document's own body (the default) or the one
//! executable its declaration named, which replaces the body entirely. Both
//! paths report the same [`SequenceStepResult`] for container failure handling,
//! summaries, and interruption.

use claudine::diagnostics::DiagnosticSnapshotExt;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use biscuit_terminal::components::horizontal_rule::{
    HorizontalRule, RuleAlignment, RuleStyle, RuleWeight,
};
use biscuit_terminal::components::list::UnorderedList;
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::{Status, StatusState};
use claudine::composition::{
    self, CompositionError, CompositionExecutionRequest, CompositionMode, PreflightGraph,
    ProxyHandoff, ResolvedCompositionSource, RunLedger, RuntimeState, SequencePlan,
    SequenceRunSummary, SequenceStepResult, SequenceTaskResult, SharedRunLedger, SurfacedHandoff,
    commit_proxy,
};
use claudine::diagnostics::DiagnosticSnapshot;
use claudine::system_prompt::SystemPromptArgs;
use color_eyre::eyre::Result;
use serde_json::Value;
use tracing::{debug, info_span};

use crate::commands::compose::{CompositionKind, SharedComposeArgs};
use crate::commands::compose::prep::{
    ActiveDocumentOutcome, HandedInputs, StepScope, prepare_and_run_active_document,
    resolve_composition_source,
};
use crate::commands::wrap::composition::{
    CompletedDocumentRun, CompositionPrepContext, execute_composition_request_inner,
};
use crate::commands::schema_interactive::{collect_missing_values, resolve_interactive_options};
use crate::log;

use super::jit::{self, StepComposeContext};
use super::task_run;

/// Everything the serial loop needs.
///
/// The loop's own context carries the launch document's view. Each step runs
/// under [`Self::for_document`], whose `prep_context` and `compose` are the
/// step's own document view.
pub(super) struct SequenceRunContext<'a> {
    pub(super) plan: &'a SequencePlan,
    pub(super) graph: &'a PreflightGraph,
    /// Each step's target as planned under the launch map; a step re-selects
    /// it under its own map through `selection` when it enters.
    pub(super) resolved_targets: &'a [Option<claudine::composition::ResolvedExecutionTarget>],
    /// Every provider-launching task's selection, by graph identity: what
    /// a task prepares under, and the hints its model is re-selected from.
    pub(super) task_selections: &'a super::providers::TaskSelections,
    pub(super) selection: super::resolve::StepSelection<'a>,
    pub(super) source: &'a ResolvedCompositionSource,
    /// The command line's projection, applied to each reread of `source`.
    pub(super) projection: &'a crate::commands::compose::InvocationProjection,
    pub(super) prep_context: &'a CompositionPrepContext,
    pub(super) shared: &'a SharedComposeArgs,
    pub(super) compose: &'a StepComposeContext<'a>,
    /// Every command approved during the sequence-wide validation pass, so a
    /// step's just-in-time prepare never stops to prompt.
    pub(super) approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
    /// User `--set` overrides after the single interactive collection pass.
    pub(super) user_set_overrides: Option<Value>,
    pub(super) interrupted: &'a Arc<AtomicBool>,
    pub(super) effective_fail_fast: bool,
    pub(super) silent: bool,
    pub(super) verbose: u8,
    pub(super) perf_enabled: bool,
    /// The root sequence's `loop` values for the pass being run; `None` when
    /// the root does not loop.
    pub(super) loop_values: Option<claudine::composition::LoopAmbient>,
}

impl SequenceRunContext<'_> {
    /// This run context for one step's document: `prep_context` and
    /// `compose` are that step's own, derived from the view it entered.
    fn for_document<'b>(
        &'b self,
        prep_context: &'b CompositionPrepContext,
        compose: &'b StepComposeContext<'b>,
    ) -> SequenceRunContext<'b> {
        SequenceRunContext {
            plan: self.plan,
            graph: self.graph,
            resolved_targets: self.resolved_targets,
            task_selections: self.task_selections,
            selection: self.selection,
            source: self.source,
            projection: self.projection,
            prep_context,
            shared: self.shared,
            compose,
            approved: self.approved.clone(),
            user_set_overrides: self.user_set_overrides.clone(),
            interrupted: self.interrupted,
            effective_fail_fast: self.effective_fail_fast,
            silent: self.silent,
            verbose: self.verbose,
            perf_enabled: self.perf_enabled,
            loop_values: self.loop_values.clone(),
        }
    }
}

/// How one step finished, before it becomes a [`SequenceStepResult`].
pub(super) enum StepOutcome {
    Succeeded {
        /// The provider each spawned attempt ran, in launch order: retries,
        /// resumes, handoff targets, and group legs included. Empty when
        /// nothing launched (a preview, a skip, a shell task).
        providers: Vec<claudine::provider::Provider>,
        agent_perf: Option<crate::perf::AgentExecutionPerf>,
        /// This step's own composition cost. It is metered *inside* the step's
        /// wall clock now, which is what lets the report nest it under the step.
        compose_perf: Option<darkmatter::markdown::compose::ComposePerfReport>,
        /// Group member outcomes, when the step ran a group.
        tasks: Vec<SequenceTaskResult>,
    },
    Failed {
        message: String,
        /// The failure's diagnostic identity, when its error chain carried one.
        ///
        /// Beside `message` rather than replacing it: the prose is compared
        /// against the interrupt sentinel and rendered verbatim, while this
        /// carries the facets the string discards (spec §D9).
        /// Boxed to keep `StepOutcome` small — it is returned by value from
        /// every step-running path.
        snapshot: Option<Box<DiagnosticSnapshot>>,
        event: darkmatter::user_events::catalog::EventAttachment,
        agent_perf: Option<crate::perf::AgentExecutionPerf>,
        compose_perf: Option<darkmatter::markdown::compose::ComposePerfReport>,
        tasks: Vec<SequenceTaskResult>,
        /// Failures that did not decide the step, such as a nested
        /// container's `failure` event refusing its own action after a child
        /// failed. Reported after the step's own failure line.
        secondary: Vec<claudine::composition::lifecycle::context::LifecycleErrorInfo>,
        /// The step's document failure as log entries, shown in place of the
        /// status line's message; `None` for any other failure.
        document_entries: Option<String>,
    },
    Interrupted {
        agent_perf: Option<crate::perf::AgentExecutionPerf>,
        compose_perf: Option<darkmatter::markdown::compose::ComposePerfReport>,
        tasks: Vec<SequenceTaskResult>,
    },
    /// The step's task had a false `when:` guard and did not run.
    Skipped,
}

/// Run every step in order, composing each at its turn.
///
/// Returns the populated [`SequenceRunSummary`] and a flag indicating whether an
/// interrupt was observed (so the orchestrator can emit the standard `130`).
pub(super) fn run_sequence_steps(
    run: &SequenceRunContext<'_>,
    perf_accumulator: &mut Option<crate::perf::SequencePerfAccumulator>,
    runtime_state: &Arc<RuntimeState>,
) -> Result<(SequenceRunSummary, bool)> {
    let total_steps = run.plan.steps.len();
    let mut summary = SequenceRunSummary {
        total_steps,
        succeeded: 0,
        failed: 0,
        steps: Vec::with_capacity(total_steps),
    };


    let mut interrupt_observed = false;
    // A root `sequence: child.yaml` calls that document, as a nested task
    // would: the root's writes so far are the state it inherits beneath its
    // own values, and only the writes its rows make stay over them. Dropping
    // the isolation after the last row publishes those writes to the root.
    let entered = referenced_root_document(run, run.source).map(|_| runtime_state.isolate_mutations());
    for step_index in 0..total_steps {
        if run.interrupted.load(Ordering::SeqCst) {
            interrupt_observed = true;
            if let Some(acc) = perf_accumulator.as_mut() {
                acc.set_partial();
            }
            break;
        }
        let step = &run.plan.steps[step_index];
        runtime_state.set_sequence_binding(claudine::composition::lifecycle::bindings::SequenceBinding::step(
            &claudine::composition::sequence::build_step_overlay(run.plan, step_index), Vec::new(),
        ).to_value());


        let _step_span = info_span!(
            "sequence_step",
            step_index = step_index + 1,
            step_name = %step.name
        )
        .entered();

        if !run.silent {
            let status = Status::from_prose(format!(
                "[<yellow>{}/{}</yellow>] <i>starting</i> <b>{}</b>",
                step_index + 1,
                total_steps,
                step.name
            ))
            .state(StatusState::Info);
            log::message(&status.render(&log::terminal()));
        }

        let start = std::time::Instant::now();
        let outcome = run_one_step(run, step_index, runtime_state, entered.as_ref().map(|entered| entered.withheld()));
        let duration = start.elapsed();
        let interrupted_step = matches!(outcome, StepOutcome::Interrupted { .. });
        let skipped = matches!(outcome, StepOutcome::Skipped);

        let mut secondary = Vec::new();
        let mut error_event = Default::default();
        let mut document_entries = None;
        let (success, error, error_snapshot, providers, agent_perf, compose_perf, tasks) =
            match outcome {
            StepOutcome::Succeeded {
                providers,
                agent_perf,
                compose_perf,
                tasks,
            } => (true, None, None, providers, agent_perf, compose_perf, tasks),
            StepOutcome::Failed {
                message,
                snapshot,
                event,
                agent_perf,
                compose_perf,
                tasks,
                secondary: also,
                document_entries: entries,
            } => {
                error_event = event;
                secondary = also;
                document_entries = entries;
                (
                    false,
                    Some(message),
                    snapshot,
                    Vec::new(),
                    agent_perf,
                    compose_perf,
                    tasks,
                )
            }
            StepOutcome::Interrupted {
                agent_perf,
                compose_perf,
                tasks,
            } => (
                false,
                Some("interrupted by SIGINT".to_string()),
                None,
                Vec::new(),
                agent_perf,
                compose_perf,
                tasks,
            ),
            StepOutcome::Skipped => (true, None, None, Vec::new(), None, None, Vec::new()),
        };

        if let Some(acc) = perf_accumulator.as_mut() {
            acc.add_step(crate::perf::SequenceStepPerf {
                step_index,
                step_name: step.name.clone(),
                wall_clock: duration,
                compose_perf,
                agent_perf,
                group_tasks: tasks
                    .iter()
                    .map(|task| crate::perf::SequenceTaskPerf {
                        name: task.name.clone(),
                        duration: task.duration,
                    })
                    .collect(),
            });
        }

        if success {
            summary.succeeded += 1;
        } else {
            summary.failed += 1;
        }
        if let Some(occurrence) = error_event.occurrence() {
            let mut record = darkmatter::findings::Diagnostic::projected(occurrence.facts().classification.as_str(), darkmatter::findings::Severity::Error, "", None);
            record.display = occurrence.evidence().clone();
            record.source = record.display.source.clone();
            record.reference_details = record.display.reference_details.clone();
            record.data_location = record.display.data_location.clone();
            let frame = darkmatter::findings::TrailFrame::Host {
                host: "task", label: step.name.clone(),
                property: claudine::composition::sequence::preflight::TaskIdentity::root(step_index).authored_trail(), source: None,
            };
            let mut frames = vec![frame.clone()];
            frames.extend(record.display.trail.frames().iter().filter(|existing| **existing != frame).cloned());
            record.trail = darkmatter::findings::Trail::new(frames);
            let context = format!("in: {}", record.trail);
            if !record.display.notes.contains(&context) { record.display.notes.push(context); }
            record.event = error_event;
            darkmatter::user_events::document::refresh(&mut record);
            error_event = record.event;
        }
        let error_occurrence = error_event.occurrence().cloned();
        summary.steps.push(SequenceStepResult {
            step: step_index + 1,
            name: step.name.clone(),
            success,
            error: error.clone(),
            error_snapshot,
            error_event,
            duration,
            tasks: tasks.clone(),
            skipped,
        });

        if !run.silent && skipped {
            emit_step_skipped(step_index, total_steps);
        } else if !run.silent {
            // Captured entries state the failure; the status line names the step alone.
            let status_error = if document_entries.is_some() || error_occurrence.is_some() { None } else { error.clone() };
            emit_step_status(step_index, total_steps, success, &status_error, &providers);
            if let Some(entries) = &document_entries {
                crate::output::error_walker::deliver_entries(entries);
            }
            let subject = format!("step {}/{}", step_index + 1, total_steps);
            if document_entries.is_none() && let Some(occurrence) = error_occurrence {
                let mut evidence = occurrence.evidence().clone();
                evidence.notes.push(format!("{subject} failed:"));
                crate::output::error_walker::emit_user_event(&occurrence.with_evidence(evidence), &log::stderr_terminal());
            }
            for info in &secondary {
                claudine::composition::lifecycle::report::report_container_failure(
                    &claudine::composition::DefaultLifecycleEmitter, &log::terminal(), &subject, info,
                );
            }
            emit_group_task_breakdown(&tasks);
        }

        // A pending `break` starts no later step; the root's loop ends after
        // this pass's cleanup.
        if success && run.loop_values.as_ref().is_some_and(|ambient| ambient.breaks.is_pending()) {
            break;
        }
        if interrupted_step {
            debug!(step_index = step_index + 1, step_name = %step.name, "sequence step interrupted");
            if let Some(acc) = perf_accumulator.as_mut() {
                acc.set_partial();
            }
            interrupt_observed = true;
            break;
        }
        if !success {
            debug!(step_index = step_index + 1, step_name = %step.name, error = ?error, "sequence step failed");
            if run.effective_fail_fast {
                if let Some(acc) = perf_accumulator.as_mut() {
                    acc.set_partial();
                }
                debug!(step_index = step_index + 1, fail_fast = true, "sequence fail-fast triggered");
                break;
            }
        }
    }

    Ok((summary, interrupt_observed))
}

/// Compose and run one step against the live file and current runtime layers.
fn run_one_step(
    run: &SequenceRunContext<'_>,
    step_index: usize,
    runtime_state: &std::sync::Arc<RuntimeState>,
    // The root's writes, set aside while the rows of the document a root
    // `sequence:` reference names run; `None` for the root's own rows.
    root_writes: Option<&darkmatter::markdown::FrontmatterMap>,
) -> StepOutcome {
    // The live re-read is the boundary the spec ratifies: everything an earlier
    // step wrote to this file is visible from here on.
    let live = match run.projection.reload_root(run.source) {
        Ok(live) => live,
        Err(error) => return StepOutcome::failed(&error),
    };

    let mut snapshot = runtime_state.snapshot();
    // The root's own composition reads every write, its own and its rows'.
    if let Some(root_writes) = root_writes {
        let mut writes = root_writes.clone();
        writes.extend(std::mem::take(&mut snapshot.mutations));
        snapshot.mutations = writes;
    }
    let mut set_overrides = jit::step_set_overrides(
        run.plan,
        step_index,
        run.user_set_overrides.as_ref(),
        Some(&snapshot),
    );

    // A step declaring an executable never sends the document body, so a
    // bodyless source is legal for it — that is the shape a directly invoked
    // `kind: sequence` YAML file always has.
    let has_executable = run
        .graph
        .steps
        .get(step_index)
        .is_some_and(|step| step.task.is_some());
    if !has_executable {
        super::container::mask_body_events(&mut set_overrides, &live);
    }
    // Each step is a document of its own: it captures its environment here,
    // once, before anything of it is prepared, and every stage of it — its
    // composition, `initialize`, task, prompt document, loop iterations,
    // retry/resume, handlers, and `finalize` — reads that one map. The run
    // context below carries the step's view, so nothing downstream reaches
    // back to the launch document's.
    // Caller layers and lexical sequence bindings differ per step, so pre-warm
    // treats their keys as late in every document the step prepares.
    let step_invocation = run
        .prep_context
        .invocation
        .capture_document()
        .with_prewarm_injected_keys(
            claudine::composition::sequence::reserved::ROOT_OVERLAY_KEYS
                .iter()
                .map(|key| (*key).to_string())
                .chain(set_overrides.values().keys().cloned()),
        );
    // The planned target as this step's own map selects its model.
    let mut target = run
        .resolved_targets
        .get(step_index)
        .cloned()
        .flatten()
        .map(|planned| {
            let identity = claudine::composition::sequence::preflight::TaskIdentity::root(step_index);
            let hints = run.task_selections.get(&identity).map_or(run.selection.raw_hints, |selected| &selected.hints);
            run.selection
                .for_document(planned, hints, step_invocation.document_environment())
        });
    if let Some(target) = &mut target {
        super::super::composition::report_model_config(
            target, &step_invocation, &run.prep_context.launch_workspace, true,
            run.shared.provider_tail.launch_args(), run.silent,
        );
    }
    let env_overrides =
        jit::step_env_overrides(run.effective_fail_fast, run.shared, target.as_ref());
    let step_source_context = match step_invocation.derive_composition_source(run.source) {
        Ok(context) => context,
        // The step's map can name a tree root the launch map did not.
        Err(claudine::invocation_context::InvocationContextError::ResolutionContext(error)) => {
            return StepOutcome::failed(&CompositionError::from(error));
        }
        Err(error @ claudine::invocation_context::InvocationContextError::SourceWithoutParent(_)) => {
            panic!("the sequence source was resolved to a file before any step ran: {error}")
        }
    };
    let step_prep_context = run
        .prep_context
        .for_document(step_invocation, step_source_context);
    // One composition run per step: the step's composition of this document,
    // its task, and the task's prompt document observe one view of Git state.
    let step_run = claudine::invocation_context::RunEvidence::default();
    let deferred = super::jit::sequence_shell_roots(step_index);
    let step_compose = StepComposeContext {
        model_identity: target.as_ref().map(|target| target.model.clone().unwrap_or_else(|| "default".into())),
        lifecycle_group: None,
        prepared_context: None,
        document_epoch: None,
        deferred_shell_roots: deferred,
        shell_call_stamps: None,
        run_evidence: Some(&step_run),
        invocation: &step_prep_context.invocation,
        file_resolution_context: step_prep_context.source_context.file_resolution_context(),
        loop_values: run.loop_values.clone(),
        ..run.compose.clone()
    };
    let step_document = run.for_document(&step_prep_context, &step_compose);
    let run = &step_document;
    // A guarded task of the invoked document's own list is decided at its
    // turn, before anything of it composes. A row of a referenced document
    // is decided against that document's prepared values, below.
    let task = run.graph.steps.get(step_index).and_then(|s| s.task.as_ref());
    if let Some(task) = task.filter(|_| root_writes.is_none()) {
        match task_run::root_step_guard(run, task, live.markdown.frontmatter().as_map().iter(), &Default::default(), &set_overrides, runtime_state) {
            Ok(true) => {}
            Ok(false) => return StepOutcome::Skipped,
            Err(error) => return StepOutcome::failed(&error),
        }
    }
    let composed = match compose_with_late_collection(
        run,
        &step_compose,
        &live,
        &set_overrides,
        &env_overrides,
        has_executable,
    ) {
        Ok(composed) => composed,
        Err(error) => return StepOutcome::failed(&error),
    };
    let referenced_values = match judge_referenced_root_document(run, &live, &composed.prepared, step_index, runtime_state) {
        Ok(values) => values,
        Err(error) => return StepOutcome::failed(&error),
    };
    if let (Some(task), Some(values)) = (task, &referenced_values) {
        match task_run::root_step_guard(run, task, values.values.iter(), &values.file_values, &composition::LayeredOverrides::new(), runtime_state) {
            Ok(true) => {}
            Ok(false) => return StepOutcome::Skipped,
            Err(error) => return StepOutcome::failed(&error),
        }
    }

    // A step that declared an executable runs it *instead of* the document
    // body; the composition above still happened, because the task's `with`,
    // `timeout`, and action stacks bind against this step's effective state.
    if let Some(task) = run.graph.steps.get(step_index).and_then(|s| s.task.as_ref()) {
        return task_run::run_step_task(
            run,
            task,
            &composed.prepared,
            referenced_values,
            &jit::reserved_overlay(run.plan, step_index),
            &env_overrides,
            target.as_ref(),
            runtime_state,
            composed.prepared.compose_perf.clone(),
            &step_run,
        );
    }

    if composed.prepared.prompt.trim().is_empty() {
        return StepOutcome::failed(&CompositionError::SequenceStepNotExecutable {
            step: step_index + 1,
            name: run.plan.steps[step_index].name.clone(),
            path: live.resolved_path.clone(),
            site: Box::new(
                claudine::composition::SequenceSite::file(&live.resolved_path).in_task(run.plan.steps[step_index].name.clone()),
            ),
        });
    }

    let compose_perf = composed.prepared.compose_perf.clone();
    let step_ledger: SharedRunLedger = Arc::new(Mutex::new(RunLedger::new(
        live.resolved_path.clone(),
        Arc::clone(&run.compose.approval_cache),
    )));
    let launch_log = claudine::composition::LaunchLog::default();
    let mut request = build_body_request(
        run,
        &live,
        composed.prepared,
        target,
        env_overrides,
        runtime_state,
        Arc::clone(&step_ledger),
    );
    request.launch_log = Some(launch_log.clone());
    // The step's own scope, kept by any document a handoff adopts within it.
    let step_scope = StepScope {
        shell_approvals: Some(run.approved.clone()),
        lifecycle_group: None,
        caller_overrides: set_overrides,
        data_defaults: run.compose.data_defaults.clone(),
        inherited: run.compose.inherited.clone(),
        value_tiers: run.compose.value_tiers.clone(),
        runtime_state: Arc::clone(runtime_state),
        suppress_output_commit: false,
        task_frame_writer: None,
        env_overrides: jit::step_owned_env(run.effective_fail_fast),
        operation: None,
        launch_log: Some(launch_log.clone()),
    };
    let execution = execute_composition_request_inner(request, run.verbose, None, run.perf_enabled)
        .and_then(|mut outcome| {
            let Some(surfaced) = outcome.handoff.take() else {
                let event = outcome.iteration_signals.as_ref().map(|signals| signals.event.clone()).unwrap_or_default();
                return Ok((outcome.exit_code, event, outcome));
            };
            let kind = if run.compose.inline_mode {
                CompositionKind::Inline
            } else {
                CompositionKind::Direct
            };
            // The final target's result supersedes the source attempt's.
            let completed = run_step_proxy_loop(
                surfaced,
                &step_ledger,
                run,
                kind,
                &step_scope,
                run.compose.caller_input_records.clone(),
                run.compose.file_resolution_context,
            )?;
            Ok((completed.exit_code, completed.failed_exit_cause, outcome))
        });
    match execution {
        Ok((exit_code, _, outcome)) if super::run_was_interrupted(exit_code, run.interrupted) => {
            StepOutcome::Interrupted {
                agent_perf: outcome.agent_perf,
                compose_perf,
                tasks: Vec::new(),
            }
        }
        Ok((0, _, outcome)) => StepOutcome::Succeeded {
            // What spawned, never what was planned: a preview spawns nothing.
            providers: launch_log.attempts(),
            agent_perf: outcome.agent_perf,
            compose_perf,
            tasks: Vec::new(),
        },
        Ok((exit_code, event, outcome)) => StepOutcome::Failed {
            message: format!(
                "provider {} exited with code {}",
                launch_log.last().unwrap_or(outcome.provider), exit_code
            ),
            snapshot: None,
            event,
            agent_perf: outcome.agent_perf,
            compose_perf,
            tasks: Vec::new(),
            secondary: Vec::new(),
            document_entries: None,
        },
        Err(error) => StepOutcome::Failed {
            document_entries: crate::output::error_walker::document_failure_entries(error.as_ref()),
            message: error.to_string(),
            // `Report` boxes its source rather than discarding it, so the typed
            // diagnostic is still reachable by downcast here — the last point
            // that has it.
            snapshot: DiagnosticSnapshot::select(error.as_ref()).map(Box::new),
            event: claudine::diagnostics::user_events::selected(error.as_ref()).map(Into::into).unwrap_or_default(),
            agent_perf: None,
            compose_perf,
            tasks: Vec::new(),
            secondary: Vec::new(),
        },
    }
}

/// The whole document a root `sequence: child.yaml` names, when the step's
/// row is declared there rather than in the invoked document `live`; `None`
/// for the invoked document's own list and for a selection of a data file
/// (no document scope).
fn referenced_root_document<'p>(
    run: &'p SequenceRunContext<'_>,
    live: &ResolvedCompositionSource,
) -> Option<&'p std::path::Path> {
    let scope = run.plan.document_scope.as_deref()?;
    let canonical = |path: &std::path::Path| biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf());
    (canonical(&scope.declaring_path) != canonical(&live.resolved_path)).then_some(scope.declaring_path.as_path())
}

/// Judge the whole document a root `sequence: child.yaml` names by its own
/// schema, as a directly run document is judged at each step, and return its
/// prepared values: the state the step's row runs in, as it would run in
/// that document nested.
///
/// The reference is a call the invoking document makes with no `with:`: the
/// document receives the inputs [`build_child_inputs`] builds from the step's
/// preparation of the invoking document (setters over its own values over
/// the invoker's live state, runtime writes included), and the writes its
/// own rows made (`runtime_state`, which holds only those while its rows
/// run) stay over its values.
///
/// The step's own composition judged only the invoking document, which merely
/// names the list. Nothing is done, and `None` returned, when the invoked
/// document declares its own list, or when the list is a selection of a data
/// file (no document scope).
///
/// [`build_child_inputs`]: claudine::composition::build_child_inputs
///
/// ## Errors
///
/// The referenced document's preparation errors, naming that document:
/// [`CompositionError::SchemaValidation`] or
/// [`CompositionError::MissingProperties`].
#[allow(clippy::result_large_err)]
fn judge_referenced_root_document(
    run: &SequenceRunContext<'_>,
    live: &ResolvedCompositionSource,
    prepared: &claudine::composition::PreparedComposition,
    step_index: usize,
    runtime_state: &RuntimeState,
) -> Result<Option<claudine::composition::sequence::document::OwnerValues>, CompositionError> {
    use darkmatter::markdown::compose::SourceTier;
    let Some(declaring) = referenced_root_document(run, live) else { return Ok(None) };
    let sender = claudine::composition::CallSender::from_prepared(prepared);
    let called = claudine::composition::build_child_inputs(
        sender.snapshot(),
        claudine::composition::CallInputs::task(None, &prepared.input_layers.file_resolution_context),
        sender.invocation(),
    );
    let own_writes = runtime_state.snapshot();
    let mut layers = prepared.input_layers.adopting(&called, prepared.input_layers.file_resolution_context.clone());
    // The step is one iteration of the root's loop, never a fresh run.
    layers.loop_values.clone_from(&prepared.input_layers.loop_values);
    layers.set_layered_overrides(composition::layered_set_overrides(
        called.layered_overrides(),
        Some(&own_writes),
        Some(&jit::reserved_overlay(run.plan, step_index)),
    ));
    // A write is data the run supplied, as in the root's own view.
    for key in own_writes.mutations.keys() {
        if key != "model" {
            layers.caller_input_records.remove(key);
        }
        if !layers.caller_input_records.get(key).is_some_and(|record| record.is_explicit()) {
            layers.value_tiers.insert(key.clone(), SourceTier::Runtime);
        }
    }
    let mut options = layers.apply_to(claudine::composition::PrepareOptions::new(
        layers.file_resolution_context.clone(),
    ));
    options.prepared_context = Some(prepared.compose_context.clone());
    options.defer_schema_verdict = false;
    run.graph
        .prepare_whole_document(declaring, options, Some(&run.prep_context.invocation))
        .map(|prepared| Some(prepared.into()))
}

/// Compose a step, prompting once for required properties an earlier step was
/// expected to `set` but did not.
///
/// This is the mid-sequence human-in-the-loop case the spec warns authors to
/// design away, and it behaves exactly like direct compose: interactive
/// collection on a TTY, a typed failure otherwise. A failure enters the
/// enclosing container's failure lifecycle and stops the sequence if unhandled.
#[allow(clippy::result_large_err)]
fn compose_with_late_collection(
    run: &SequenceRunContext<'_>,
    compose: &StepComposeContext<'_>,
    live: &ResolvedCompositionSource,
    set_overrides: &composition::LayeredOverrides,
    env_overrides: &std::collections::BTreeMap<String, String>,
    allow_empty_body: bool,
) -> Result<jit::StepComposition, CompositionError> {
    let first = jit::compose_step(
        live,
        compose,
        set_overrides,
        env_overrides,
        run.approved.clone(),
        allow_empty_body,
    );
    let Err(CompositionError::MissingProperties { ref missing, .. }) = first else {
        return first;
    };
    if !resolve_interactive_options(run.shared.silent).allowed()
        || missing.iter().any(|p| p.interactive_shape.is_none())
    {
        return first;
    }
    let Ok(collected) = collect_missing_values(missing) else {
        return first;
    };
    if collected.is_empty() {
        return first;
    }

    // Interactively collected values are typed by the user: authored.
    let mut merged = set_overrides.clone();
    merged.push(
        darkmatter::markdown::compose::OverrideOrigin::Authored,
        Some(&Value::Object(collected)),
    );
    jit::compose_step(
        live,
        compose,
        &merged,
        env_overrides,
        run.approved.clone(),
        allow_empty_body,
    )
}


/// Build the execution request for a step that runs the source document body.
fn build_body_request(
    run: &SequenceRunContext<'_>,
    live: &ResolvedCompositionSource,
    prepared: claudine::composition::PreparedComposition,
    resolved_target: Option<claudine::composition::ResolvedExecutionTarget>,
    mut env_overrides: std::collections::BTreeMap<String, String>,
    runtime_state: &std::sync::Arc<RuntimeState>,
    handoff_ledger: SharedRunLedger,
) -> CompositionExecutionRequest {
    let shared = run.shared;
    env_overrides.insert("YOLO".to_string(), prepared.selection_hints.yolo_enabled(shared.yolo).to_string());
    let resolved = shared.resolve_session_interactivity(prepared.selection_hints.interactive);
    CompositionExecutionRequest {
        mode: if run.compose.inline_mode {
            CompositionMode::InlineFrontmatterPrompt
        } else {
            CompositionMode::ChainedDocument
        },
        file_ref: live.original_ref.clone(),
        prepared,
        resolved_target,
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
        operation: shared.operation.clone(),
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
        shared_approval_cache: Some(Arc::clone(&run.compose.approval_cache)),
        closed_shell_approvals: Some(run.approved.clone()),
        installed_snapshot: Some(run.prep_context.installed_snapshot.clone()),
        invocation_context: Some(run.prep_context.invocation.clone()),
        source_context: Some(run.prep_context.source_context.clone()),
        prep_launch_workspace: Some(run.prep_context.launch_workspace.clone()),
        prep_launch_context: Some(run.prep_context.launch_context.clone()),
        prep_env_context: Some(run.prep_context.env_context.clone()),
        prep_launch_detection_error: run.prep_context.launch_detection_error.clone(),
        // Composition now happens at the step's turn, so the executor's own
        // header emit is timely.
        header_emitted: false,
        provider_tail: shared.provider_tail.clone(),
        provider_tail_notices: shared.provider_tail_notices.clone(),
        runtime_state: Some(std::sync::Arc::clone(runtime_state)),
        // The default body *is* the step: the executor owns its output commit.
        suppress_output_commit: false,
        // A bodyless sequence step renders under the step header, not a task bar.
        task_frame_writer: None,
        handoff_ledger: Some(handoff_ledger),
        adopted_handoff: None,
        // The caller installs the step's log.
        launch_log: None,
    }
}

impl StepOutcome {
    /// A step that failed before anything launched.
    fn failed(error: &CompositionError) -> Self {
        StepOutcome::Failed {
            message: error.to_string(),
            snapshot: DiagnosticSnapshot::select(error).map(Box::new),
            event: claudine::diagnostics::user_events::selected(error).map(Into::into).unwrap_or_default(),
            agent_perf: None,
            compose_perf: None,
            tasks: Vec::new(),
            secondary: Vec::new(),
            document_entries: None,
        }
    }
}

/// List a group step's member tasks with their outcome and timing.
///
/// Names and timings only: `outputs` is the sole output accumulator, so nothing
/// a task produced is echoed here.
fn emit_group_task_breakdown(tasks: &[SequenceTaskResult]) {
    if tasks.is_empty() {
        return;
    }
    let mut list = UnorderedList::empty();
    for task in tasks {
        let outcome = match (task.success, task.interrupted) {
            (true, _) if task.skipped => "<dim>skipped</dim>",
            (true, _) => "<green>succeeded</green>",
            (false, true) => "<yellow>interrupted</yellow>",
            (false, false) => "<red>failed</red>",
        };
        list.add(Prose::new(format!(
            "<b>{}</b> — {outcome} <dim><i>({:.1}s)</i></dim>",
            task.name,
            task.duration.as_secs_f64()
        )));
    }
    log::message(&list.render(&log::terminal()));
}

fn emit_step_skipped(step_index: usize, total_steps: usize) {
    let status = Status::from_prose(format!(
        "step <b><yellow>{}/{}</yellow></b> skipped (<dim><i>`when` was false</i></dim>)",
        step_index + 1,
        total_steps,
    ))
    .state(StatusState::Info);
    log::message(&status.render(&log::terminal()));
}

fn emit_step_status(
    step_index: usize,
    total_steps: usize,
    success: bool,
    error: &Option<String>,
    providers: &[claudine::provider::Provider],
) {
    let prose = match (success, providers.last()) {
        (true, Some(provider)) => format!(
            "step <b><yellow>{}/{}</yellow></b> succeeded (<dim><i>via {}{}</i></dim>)",
            step_index + 1,
            total_steps,
            provider,
            attempt_chain(providers),
        ),
        (true, None) => format!(
            "step <b><yellow>{}/{}</yellow></b> succeeded",
            step_index + 1,
            total_steps,
        ),
        (false, _) if error.as_deref() == Some("interrupted by SIGINT") => format!(
            "step <b><yellow>{}/{}</yellow></b> interrupted by Ctrl+C",
            step_index + 1,
            total_steps,
        ),
        (false, _) => match error {
            Some(error) => format!(
                "step <b><yellow>{}/{}</yellow></b> failed: {error}",
                step_index + 1,
                total_steps,
            ),
            None => format!("step <b><yellow>{}/{}</yellow></b> failed", step_index + 1, total_steps),
        },
    };
    let state = if success {
        StatusState::Success
    } else {
        StatusState::Error
    };
    log::message(&Status::from_prose(prose).state(state).render(&log::terminal()));
}

/// `; attempts: Claude → Codex` when the spawned attempts ran more than one
/// provider (a retry or handoff that switched, or legs on different
/// providers), else nothing: the label already names the final attempt's.
fn attempt_chain(providers: &[claudine::provider::Provider]) -> String {
    if providers.iter().all(|provider| Some(provider) == providers.first()) {
        return String::new();
    }
    let chain: Vec<String> = providers.iter().map(ToString::to_string).collect();
    format!("; attempts: {}", chain.join(" → "))
}

/// Run a looping document as a step's or task's executable, through the
/// canonical active-document pipeline, so it loops exactly as it does under
/// `compose`. `scope` keeps everything the step owns, as for a handoff
/// target; a handoff the document raises continues in
/// [`run_step_proxy_loop`]. Returns the final document's completed result.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_step_document(
    source: ResolvedCompositionSource,
    reference: &str,
    ledger: &SharedRunLedger,
    run: &SequenceRunContext<'_>,
    kind: CompositionKind,
    scope: &StepScope,
    mut caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    document: claudine::invocation_context::InvocationContext,
    source_context: claudine::invocation_context::SourceContext,
) -> Result<CompletedDocumentRun> {
    let shared = run.shared;
    let system_prompt_args = SystemPromptArgs {
        append_file: shared.append_system_prompt.clone(),
        replace_file: shared.replace_system_prompt.clone(),
    };
    let launch_area_fallback = Some(run.prep_context.launch_workspace.launch_cwd.clone());
    let mut caller_overrides = Some(scope.caller_overrides.to_value());
    let file_resolution_context = source_context.file_resolution_context().clone();
    let (outcome, _) = prepare_and_run_active_document(
        shared,
        kind,
        source,
        reference,
        &Default::default(),
        None,
        true,
        &mut None,
        &system_prompt_args,
        &mut caller_overrides,
        &mut caller_input_records,
        composition::InteractiveSchemaOptions::default(),
        &launch_area_fallback,
        &run.compose.approval_cache,
        ledger,
        run.verbose,
        None,
        Vec::new(),
        std::time::Instant::now(),
        document,
        source_context,
        Some(scope),
        None,
    )?;
    match outcome {
        ActiveDocumentOutcome::Done(completed) => Ok(completed),
        ActiveDocumentOutcome::Handoff(next) => run_step_proxy_loop(
            next,
            ledger,
            run,
            kind,
            scope,
            caller_input_records,
            &file_resolution_context,
        ),
    }
}

/// Drive the handoff chain contained in one sequence step (or one `prompt:`
/// task) to completion, returning the final target's completed result.
///
/// Each target is prepared through the canonical compose pipeline, so it
/// behaves as the same document invoked directly, while everything the step
/// owns stays with the step: `ledger` is this step's (or task's) chain, and
/// `scope` carries its caller layers, runtime cell, and output policy (R8).
/// `file_resolution_context` is the source document's, against which an
/// uncommitted request resolves. Each target captures its own environment
/// before it is prepared.
pub(super) fn run_step_proxy_loop(
    initial: SurfacedHandoff,
    ledger: &SharedRunLedger,
    run: &SequenceRunContext<'_>,
    kind: CompositionKind,
    scope: &StepScope,
    mut caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<CompletedDocumentRun> {
    let shared = run.shared;
    let invocation = &run.prep_context.invocation;
    let system_prompt_args = SystemPromptArgs {
        append_file: shared.append_system_prompt.clone(),
        replace_file: shared.replace_system_prompt.clone(),
    };
    let launch_area_fallback = Some(run.prep_context.launch_workspace.launch_cwd.clone());
    let mut caller_overrides = Some(scope.caller_overrides.to_value());
    let mut surfaced = initial;
    let mut active_file_resolution_context = file_resolution_context.clone();
    loop {
        let handoff: ProxyHandoff = match surfaced {
            SurfacedHandoff::Request(request) => {
                commit_proxy(
                    &mut ledger.lock().unwrap(),
                    request,
                    &active_file_resolution_context,
                )
                    .map_err(color_eyre::eyre::Report::from)?
            }
            SurfacedHandoff::Committed(handoff) => *handoff,
        };
        let target_ref = handoff.resolved_target().to_string_lossy().into_owned();
        let target_source = resolve_composition_source(
            &target_ref,
            kind,
            shared,
            file_resolution_context,
        )?;
        // The target reads what the source's state was when its directive
        // fired; the step's cell keeps the source's writes for the step, and
        // stops layering them over the target.
        let handed = HandedInputs::of(&handoff);
        if let Some((overrides, records)) = handed.overrides() {
            caller_overrides = overrides;
            caller_input_records = records;
        }
        scope.runtime_state.hand_off();
        let target_file = handoff.authored_target().to_string();
        let mut inline_state = None;
        let adopted_handoff = Some(Box::new(handoff));
        // The source's map selected the target (the commit above resolved it
        // in the source's file context); the target is a document of its own
        // and captures its own map here, before its bootstrap and
        // `initialize`, for every stage of its lifecycle.
        let target_invocation = invocation.capture_document();
        let source_context = target_invocation.derive_source(&target_source.resolved_path)?;
        active_file_resolution_context = source_context.file_resolution_context().clone();

        let (outcome, _) = prepare_and_run_active_document(
            shared,
            kind,
            target_source,
            &target_file,
            &handed,
            adopted_handoff,
            false,
            &mut inline_state,
            &system_prompt_args,
            &mut caller_overrides,
            &mut caller_input_records,
            composition::InteractiveSchemaOptions::default(),
            &launch_area_fallback,
            &run.compose.approval_cache,
            ledger,
            run.verbose,
            None,
            Vec::new(),
            std::time::Instant::now(),
            target_invocation,
            source_context,
            Some(scope),
            None,
        )?;

        match outcome {
            ActiveDocumentOutcome::Done(completed) => return Ok(completed),
            ActiveDocumentOutcome::Handoff(next) => surfaced = next,
        }
    }
}
