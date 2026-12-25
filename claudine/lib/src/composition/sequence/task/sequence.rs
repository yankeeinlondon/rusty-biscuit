//! Ordered nested containers keep their output accumulator lexical while
//! retaining invocation mutations and the outer invocation identity.

use crate::composition::LifecycleErrorInfoExt;
use std::sync::{Arc, Mutex};

use darkmatter::markdown::compose::{EffectiveStateBuilder, SharedFrontmatter};
use serde_json::{Map, Value};

use super::{PrimaryOutcome, TaskDiagnostic, TaskExecution, TaskStage, TaskStatus};
use crate::composition::error::CompositionError;
use crate::composition::lifecycle::{LifecycleRunGuard, LifecycleRunGuardExt, LifecycleRuntimeContext, LifecycleSignal};
use crate::composition::lifecycle::bindings::SequenceBinding;
use crate::composition::lifecycle::executor::StackExecutionContext;
use crate::composition::lifecycle::policy::{RefusalRoute, SubjectKind};
use crate::composition::lifecycle::runtime::{ContainerEventDecision, ContainerRunner, LifecycleTransitionAbort};
use crate::composition::looping::{ContainerPassEnd, LoopFrame, LoopResultKind, PassCheckpoint, finish_container_pass};
use crate::composition::runtime_state::{IsolatedMutations, RuntimeState};
use crate::composition::sequence::preflight::{PreflightAction, PreflightSequence};

impl TaskExecution<'_> {
    pub(super) fn run_sequence(&self, sequence: &PreflightSequence) -> PrimaryOutcome {
        if self.interrupted() { return PrimaryOutcome::interrupted(String::new()); }
        let (explicit, files) = match self.evaluate_with_tracked() {
            Ok(explicit) => explicit,
            Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
        };
        self.run_sequence_with(sequence, explicit, &files, None)
    }

    /// Run `sequence` as this task's call with `explicit` as its `with:`, or,
    /// with `handed`, under layers a container `proxy` already built, which
    /// every preparation of the target (its `start` rereads included) reads
    /// as they are.
    fn run_sequence_with(
        &self, sequence: &PreflightSequence, explicit: Map<String, Value>,
        explicit_files: &darkmatter::markdown::compose::FileValueBindings,
        handed: Option<crate::composition::CallerInputLayers>,
    ) -> PrimaryOutcome {
        let owned_runtime = Arc::new(RuntimeState::new_sequence());
        let runtime = self.runtime.unwrap_or(&owned_runtime);
        let isolation = runtime.isolate_mutations();
        let is_handed = handed.is_some();
        let called = match handed.map_or_else(
            || self.call_layers_with_writes(&explicit, explicit_files, &sequence.isolated_call_keys, &isolation.withheld, &isolation.sources, &isolation.files),
            Ok,
        ) {
            Ok(layers) => layers,
            Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
        };
        // A whole document's verdict waits for `start` so `initialize`
        // can supply or correct its inputs.
        let base = match self.sequence_values(sequence, runtime, false, &called) {
            Ok(base) => base,
            Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
        };
        // The enclosing scope moves out and back; its outputs are never copied.
        let (outer_seq, outer_outputs) = runtime.replace_sequence_scope(None, Vec::new());
        // The position `sequence_binding` reads: the runtime's, else the overlay's.
        let run_id = outer_seq.as_ref().or_else(|| self.overlay.and_then(|overlay| overlay.get("seq")))
            .and_then(|seq| seq.get("run_id")).and_then(Value::as_str)
            .unwrap_or(&sequence.plan.sequence_id).to_string();
        runtime.set_sequence_binding(SequenceBinding::container(&run_id, Vec::new()).to_value());
        let runtime_context = LifecycleRuntimeContext {
            settings: self.stack.settings, messaging: self.stack.messaging, term: self.stack.term,
            source_path: &sequence.origin_path, repo_root: self.stack.repo_root,
            launch_area: self.stack.ctx_base_dir, context: self.stack.prepared_context,
        };
        let guard = LifecycleRunGuard::new(&sequence.lifecycle, &runtime_context, self.stack.emitter);
        let mut runner = ContainerRunner::new(guard).with_subject(SubjectKind::Sequence);
        // The container's events, gate, loop cap, proxy, and children read its
        // own document: its path and that document's context travel together.
        // Its reread (`prepare_nested_sequence`) resolves the reference from
        // the calling task's, so keeps `self.stack`'s.
        let result = match self.authoring_context(&sequence.origin_path) {
            Ok(own_context) => {
                let own_stack = StackExecutionContext {
                    source_path: &sequence.origin_path,
                    file_resolution_context: &own_context,
                    ..self.stack.with_signal(self.stack.signal)
                };
                match (TaskExecution { stack: &own_stack, ..*self }).open_loop(sequence.loop_config.as_ref(), LoopResultKind::Sequence, &base, runtime) {
                    Ok(mut frame) => self.run_sequence_attempts(sequence, runtime, &run_id, &mut runner, frame.as_mut(), OwnDocument { stack: &own_stack, base, called, handed: is_handed, explicit, explicit_files: explicit_files.clone(), isolation: &isolation }),
                    Err(error) => PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
                }
            }
            Err(error) => PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
        };
        runtime.replace_sequence_scope(outer_seq, outer_outputs);
        drop(isolation);
        if let Some(live) = self.stack.live_frontmatter {
            live.lock().expect("sequence live frontmatter poisoned").extend(runtime.mutations());
        }
        result
    }

    fn run_sequence_attempts(
        &self, sequence: &PreflightSequence, runtime: &Arc<RuntimeState>, run_id: &str,
        runner: &mut ContainerRunner<'_>, mut frame: Option<&mut LoopFrame>,
        own: OwnDocument<'_, '_>,
    ) -> PrimaryOutcome {
        let OwnDocument { stack: own_stack, mut base, called, handed, explicit, explicit_files, isolation } = own;
        let file_resolution_context = own_stack.file_resolution_context;
        let mut signal = LifecycleSignal::Initialize;
        // Taken as each pass enters `start`; a retry of the pass returns here.
        let mut checkpoint = PassCheckpoint::take(runtime);
        let mut shell_enabled = false;
        let mut error = None;
        let mut secondary_errors = Vec::new();
        let mut interrupted_stdout = String::new();
        let mut prepared = None;
        let mut called_inputs = None;
        let mut refreshed_inputs = None;
        let mut prepared_writes = runtime.mutations();
        let own_live = Mutex::new(base.clone());
        let live_frontmatter = Some(&own_live);
        loop {
            // The `loop` values this container's events and children read:
            // its own loop's, else the enclosing loop's.
            let own_ambient = frame.as_deref().map(LoopFrame::ambient);
            let loop_values = own_ambient.as_ref().or(self.stack.loop_values);
            if !matches!(signal, LifecycleSignal::Cancelled | LifecycleSignal::Finalize)
                && self.interrupted()
            {
                runner.cancel(crate::composition::lifecycle::cancellation::cause()
                    .unwrap_or(crate::composition::lifecycle::cancellation::CancellationCause::Interrupt));
                error = runner.primary_error().cloned();
                signal = LifecycleSignal::Cancelled;
            }
            let refresh_live = signal == LifecycleSignal::Start;
            if refresh_live {
                let context = self.stack.prepared_context.cloned().unwrap_or_else(|| self.state.context().clone());
                let mut supplied = match self.user_setters { Some(Value::Object(setters)) => setters.clone(), _ => Map::new() };
                supplied.extend(runtime.mutations());
                let prepared_run = if let Some(source) = &sequence.markdown_source {
                    self.prepare_markdown_call(sequence, source, runtime, &called, file_resolution_context, context, prepared.as_ref())
                        .map(|(fresh, values, inputs)| {
                            called_inputs = Some(inputs);
                            (fresh, values)
                        })
                } else {
                    crate::composition::sequence::preflight::prepare_nested_sequence(
                        self.task, sequence, self.state, supplied, context, self.stack.file_resolution_context,
                        self.stack.group.is_some(), self.graph.nested_sources(), self.document,
                    ).and_then(|(fresh, graph)| {
                        self.verify_nested_graph(&graph)?;
                        // Handed layers carry the sender's isolation, which
                        // the target's reread does not change.
                        refreshed_inputs = if handed || fresh.isolated_call_keys == sequence.isolated_call_keys {
                            None
                        } else {
                            Some(self.call_layers_with_writes(
                                &explicit, &explicit_files, &fresh.isolated_call_keys, &isolation.withheld, &isolation.sources, &isolation.files,
                            )?)
                        };
                        let inputs = refreshed_inputs.as_ref().unwrap_or(&called);
                        let values = self.sequence_values(&fresh, runtime, true, inputs)?;
                        if let Err(error) = self.judge_inline_check(fresh.inline_schema.as_ref(), &values) {
                            base = values;
                            prepared_writes = runtime.mutations();
                            return Err(error);
                        }
                        Ok((fresh, values))
                    })
                };
                match prepared_run {
                    Ok((fresh, values)) => {
                        base = values;
                        prepared_writes = runtime.mutations();
                        runner.guard_mut().set_config((*fresh.lifecycle).clone());
                        prepared = Some(fresh);
                        shell_enabled = true;
                    }
                    Err(cause) => {
                        let diagnostic = TaskDiagnostic::from_composition(TaskStage::Primary, &cause);
                        error = Some(diagnostic.info);
                        runner.set_error(error.as_ref().unwrap().clone());
                        signal = LifecycleSignal::Blocked;
                    }
                }
            }
            if signal == LifecycleSignal::Start && self.interrupted() {
                runner.cancel(crate::composition::lifecycle::cancellation::cause()
                    .unwrap_or(crate::composition::lifecycle::cancellation::CancellationCause::Interrupt));
                error = runner.primary_error().cloned();
                signal = LifecycleSignal::Cancelled;
            }
            let sequence = prepared.as_ref().unwrap_or(sequence);
            let (mutations, outputs) = runtime.mutations_and_outputs();
            let seq = SequenceBinding::container(run_id, outputs).to_value();
            let event_frontmatter = sequence_values_with_writes(&base, &prepared_writes, mutations, &runtime.mutation_files());
            {
                let mut live = own_live.lock().expect("sequence live frontmatter poisoned");
                if refresh_live {
                    *live = event_frontmatter.clone();
                } else {
                    layer_onto(&mut live, &event_frontmatter);
                }
            }
            let disabled = crate::composition::lifecycle::executor::DisabledShellRunner;
            let event_sender = own_sender(sequence, file_resolution_context, own_inputs(&called_inputs, &refreshed_inputs, &called), &event_frontmatter);
            let stack = StackExecutionContext {
                sender: Some(&event_sender),
                shell_runner: if shell_enabled { self.stack.shell_runner } else { &disabled },
                seq: Some(&seq), runtime_state: Some(runtime.as_ref()), frontmatter: &event_frontmatter,
                live_frontmatter, source_path: &sequence.origin_path, err: error.as_ref(), loop_values,
                file_resolution_context,
                ..self.stack.with_signal(signal)
            };
            if matches!(signal, LifecycleSignal::Initialize | LifecycleSignal::Start) {
                self.prewarm_container(runner.guard_mut().config(), &event_frontmatter);
            }
            let event = runner.execute_event(signal, &stack);
            if error.is_none() {
                error = event.outcome.evaluation_error.clone().or_else(|| event.outcome.action_error.clone());
            }
            match event.decision {
                ContainerEventDecision::Continue if signal == LifecycleSignal::Initialize => {
                    checkpoint = PassCheckpoint::take(runtime);
                    signal = LifecycleSignal::Start;
                }
                ContainerEventDecision::Continue => {
                    let mut plan = sequence.plan.clone();
                    plan.sequence_id = run_id.to_string();
                    for step in &mut plan.steps { step.state.sequence_id = run_id.to_string(); }
                    error = None;
                    let child_isolation = &sequence.own_isolation;
                    for (index, step) in sequence.steps.iter().enumerate() {
                        if self.interrupted() {
                            signal = LifecycleSignal::Cancelled;
                            break;
                        }
                        // A pending `break` starts no later child: neither in
                        // this container nor in any between it and its loop.
                        if loop_values.is_some_and(|ambient| ambient.breaks.is_pending()) {
                            break;
                        }
                        let overlay = crate::composition::sequence::build_step_overlay(&plan, index);
                        let (mutations, outputs) = runtime.mutations_and_outputs();
                        let seq = SequenceBinding::step(&overlay, outputs).to_value();
                        runtime.set_sequence_binding(seq.clone());
                        let data = sequence_values_with_writes(&base, &prepared_writes, mutations, &runtime.mutation_files());
                        let state = match self.sequence_state(data)
                        {
                            Ok(state) => state,
                            Err(source) => {
                                let diagnostic = TaskDiagnostic::from_composition(TaskStage::Primary, &source);
                                runner.set_error(diagnostic.info.clone()); error = Some(diagnostic.info);
                                break;
                            },
                        };
                        let scope_overlay = Value::Object(Map::from_iter([("seq".into(), seq.clone())]));
                        let body_task;
                        let task = match &step.task {
                            Some(task) => task,
                            None => {
                                body_task = {
                                    let mut task = self.task.clone();
                                    task.name = Some(step.name.clone());
                                    task.label = format!("{} → {}", self.task.label, step.name);
                                    task.action = PreflightAction::Prompt {
                                        path: sequence.origin_path.clone(), reference: sequence.origin_path.display().to_string(),
                                    };
                                    task.with.clear(); task.setup = None; task.teardown = None;
                                    task.isolated_call_keys.clear();
                                    task.agent_advisory = None;
                                    task.shell_sites.clear(); task.preflight_approvals.clear();
                                    task.identity = self.task.identity.sequence_child(index);
                                    task.provider = None;
                                    task
                                };
                                &body_task
                            }
                        };
                        let scoped_task;
                        let task = if &task.caller_isolation == child_isolation {
                            task
                        } else {
                            scoped_task = scoped_child_task(task, child_isolation);
                            &scoped_task
                        };
                        let run = self.prompt.open_member_run(task);
                        let child_sender = own_sender(sequence, file_resolution_context, own_inputs(&called_inputs, &refreshed_inputs, &called), state.data());
                        let child_stack = StackExecutionContext {
                            sender: Some(&child_sender),
                            seq: Some(&seq), runtime_state: Some(runtime.as_ref()),
                            frontmatter: state.data(), live_frontmatter, source_path: &task.origin_path, loop_values,
                            prepared_context: run.as_ref().map(|opened| &opened.context).or(self.stack.prepared_context),
                            file_resolution_context,
                            ..self.stack.with_signal(LifecycleSignal::Start)
                        };
                        let child = TaskExecution {
                            task, runtime: Some(runtime), state: &state, stack: &child_stack,
                            owning_inputs: Some(refreshed_inputs.as_ref().unwrap_or(&called)),
                            overlay: Some(&scope_overlay),
                            document: run.as_ref().and_then(|opened| opened.document.as_ref()).or(self.document),
                            run_evidence: run.as_ref().map(|opened| &opened.run).or(self.run_evidence),
                            ..*self
                        };
                        let outcome = if step.task.is_none() {
                            let mut request = match child.prompt_request(&sequence.origin_path, &sequence.origin_path.display().to_string()) {
                                Ok(request) => request,
                                Err(failure) => {
                                    let diagnostic = TaskDiagnostic::from_composition(TaskStage::Primary, &failure);
                                    runner.set_error(diagnostic.info.clone()); error = Some(diagnostic.info);
                                    break;
                                },
                            };
                            request.body_only = true;
                            if let Some(mode) = sequence.markdown_action {
                                request.inline_compose = mode == crate::composition::CompositionMode::InlineFrontmatterPrompt;
                                request.authored_sequence = sequence.markdown_source.clone();
                            }
                            // The body is the container's own document: it
                            // composes under the inputs the container was
                            // handed and the writes it has made since.
                            {
                                let inputs = own_inputs(&called_inputs, &refreshed_inputs, &called);
                                let mut records = inputs.caller_input_records.clone();
                                request.data_defaults.clone_from(&inputs.data_defaults);
                                request.inherited.clone_from(&inputs.inherited);
                                request.value_tiers.clone_from(&inputs.value_tiers);
                                let mut overrides = inputs.layered_overrides().with_sequence_value(Some(seq.clone()));
                                overlay_runtime_writes(runtime, &mut overrides, &mut records, &mut request.value_tiers, file_resolution_context);
                                request.sequence_caller_inputs = Some(records);
                                request.set_overrides = overrides;
                            }
                            match self.prompt.validate(&request) {
                                Ok(()) => {
                                    let primary = child.run_prompt_request(&request);
                                    match primary.result {
                                        super::PrimaryResult::Succeeded => {
                                            runtime.append_output_entry(Value::String(primary.stdout));
                                            continue;
                                        }
                                        super::PrimaryResult::Failed(diagnostic) => {
                                            error = Some(diagnostic.info);
                                            runner.set_error(error.as_ref().unwrap().clone());
                                            break;
                                        }
                                        super::PrimaryResult::Interrupted => { interrupted_stdout = primary.stdout; signal = LifecycleSignal::Cancelled; break; },
                                    }
                                }
                                Err(failure) => {
                                    let diagnostic = TaskDiagnostic::from_composition(TaskStage::Primary, &failure);
                                    runner.set_error(diagnostic.info.clone()); error = Some(diagnostic.info);
                                    break;
                                },
                            }
                        } else { child.run() };
                        if outcome.status == TaskStatus::Interrupted {
                            interrupted_stdout = outcome.stdout;
                            secondary_errors.extend(outcome.secondary_errors);
                            signal = LifecycleSignal::Cancelled;
                            break;
                        }
                        secondary_errors.extend(outcome.secondary_errors);
                        if outcome.status == TaskStatus::Failed {
                            error = outcome.error.map(|diagnostic| diagnostic.info);
                            if let Some(error) = &error { runner.set_error(error.clone()); }
                            break;
                        }
                    }
                    runtime.set_sequence_binding(SequenceBinding::container(run_id, Vec::new()).to_value());
                    if signal == LifecycleSignal::Cancelled {
                        runner.cancel(crate::composition::lifecycle::cancellation::cause()
                            .unwrap_or(crate::composition::lifecycle::cancellation::CancellationCause::Interrupt));
                        error = runner.primary_error().cloned();
                    } else {
                        // The pass's own slice of the cumulative outputs is its
                        // result: its terminal event, `finalize`, and gate read it.
                        if let Some(frame) = frame.as_deref_mut() {
                            let pass = runtime.outputs_from(checkpoint.outputs());
                            frame.record_pass(Value::Array(pass), i32::from(error.is_some()));
                        }
                        let breaking = loop_values.filter(|ambient| ambient.breaks.is_pending());
                        signal = match (&error, breaking) {
                            // A failure beats a pending `break`.
                            (Some(_), breaking) => {
                                if let Some(ambient) = breaking { ambient.breaks.discard(); }
                                LifecycleSignal::Failure
                            }
                            // A `break` fires no further event but `finalize`.
                            (None, Some(_)) => {
                                runner.guard_mut().defuse();
                                LifecycleSignal::Finalize
                            }
                            (None, None) => LifecycleSignal::Success,
                        };
                    }
                }
                ContainerEventDecision::Skip => {
                    return PrimaryOutcome::succeeded(String::new());
                }
                ContainerEventDecision::Failure { error: raised } => {
                    error = raised; signal = LifecycleSignal::Failure;
                }
                ContainerEventDecision::Finalize { error: raised, .. } => {
                    error = raised.or(error); signal = LifecycleSignal::Finalize;
                }
                ContainerEventDecision::Finished { .. } if runner.is_cancelled() => {
                    secondary_errors.extend(runner.secondary_errors().iter().cloned().map(|info|
                        TaskDiagnostic { stage: TaskStage::Primary, info }));
                    return PrimaryOutcome::interrupted(interrupted_stdout).with_secondary(secondary_errors);
                }
                ContainerEventDecision::Finished { failed: false } => {
                    if let Some(frame) = frame.as_deref_mut() {
                        let ambient = frame.ambient();
                        let (mutations, outputs) = runtime.mutations_and_outputs();
                        let gate_frontmatter = sequence_values_with_writes(&base, &prepared_writes, mutations, &runtime.mutation_files());
                        layer_onto(&mut own_live.lock().expect("sequence live frontmatter poisoned"), &gate_frontmatter);
                        let gate_seq = SequenceBinding::container(run_id, outputs).to_value();
                        let gate_sender = own_sender(sequence, file_resolution_context, own_inputs(&called_inputs, &refreshed_inputs, &called), &gate_frontmatter);
                        let gate = StackExecutionContext {
                            sender: Some(&gate_sender),
                            seq: Some(&gate_seq), runtime_state: Some(runtime.as_ref()), frontmatter: &gate_frontmatter,
                            live_frontmatter, source_path: &sequence.origin_path, err: None, loop_values: Some(&ambient),
                            file_resolution_context,
                            ..self.stack.with_signal(LifecycleSignal::Loop)
                        };
                        match finish_container_pass(frame, runner.guard_mut(), &gate, runtime) {
                            // The break ends this loop: its pass's completed
                            // results publish, and the parent continues.
                            Ok(ContainerPassEnd::Broken(broken)) => {
                                self.stack.emitter.emit_info(&broken.summary(), self.stack.term);
                            }
                            Ok(ContainerPassEnd::Continue) => {
                                runner.begin_next_pass();
                                checkpoint = PassCheckpoint::take(runtime);
                                error = None; secondary_errors.clear(); signal = LifecycleSignal::Start;
                                continue;
                            }
                            Ok(ContainerPassEnd::Complete) => {}
                            // The loop owner failed after the pass settled:
                            // nothing more runs and nothing is published.
                            Err(failure) => {
                                return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &failure))
                                    .with_secondary(secondary_errors);
                            }
                        }
                    }
                    return PrimaryOutcome::succeeded(String::new())
                        .with_secondary(secondary_errors)
                        .with_group_output(runtime.outputs_value());
                }
                ContainerEventDecision::Finished { failed: true } => {
                    // A failure beats a pending `break`, including one its own
                    // events or cleanup fired.
                    if let Some(ambient) = loop_values { ambient.breaks.discard(); }
                    let info = runner.primary_error().cloned().or(error).unwrap_or_else(|| crate::composition::lifecycle::context::LifecycleErrorInfo::from_action_fault(
                        "sequence", "nested sequence failed", darkmatter::lifecycle::error::ActionFault::ChildFailed,
                    ));
                    secondary_errors.extend(runner.secondary_errors().iter().cloned().map(|info|
                        TaskDiagnostic { stage: TaskStage::Primary, info }));
                    return PrimaryOutcome::failed(TaskDiagnostic { stage: TaskStage::Primary, info })
                        .with_secondary(secondary_errors)
                        .with_group_output(runtime.outputs_value());
                }
                ContainerEventDecision::Retry { delay, overlay, overlay_files } => {
                    if !delay.is_zero() { std::thread::sleep(delay); }
                    let state = &base;
                    // A looping container replaces only the failed attempt
                    // of this pass: its outputs and runtime writes return to
                    // the pass's entry. Without a loop the attempt's results
                    // reset and its writes survive.
                    match frame.as_deref_mut() {
                        Some(frame) => {
                            frame.retry_pass();
                            checkpoint.restore(runtime);
                        }
                        None => runtime.clear_outputs(),
                    }
                    if let Err(failure) = runtime.set_bound_batch_from(self.stack.effect_engine, &overlay, &overlay_files, state, &sequence.origin_path) {
                        let diagnostic = TaskDiagnostic { stage: TaskStage::Primary,
                            info: crate::composition::lifecycle::context::LifecycleErrorInfo::from_error_or_action("retry", &failure) };
                        runner.set_error(diagnostic.info.clone()); error = Some(diagnostic.info);
                        signal = LifecycleSignal::Blocked;
                        continue;
                    }
                    error = None; secondary_errors.clear(); signal = LifecycleSignal::Start;
                }
                // A `defer` is not reported as a refusal here: it falls to the
                // unsupported-recovery arm below.
                decision @ (ContainerEventDecision::Abort(LifecycleTransitionAbort::ResumeWithoutSession)
                | ContainerEventDecision::SetupRecoveryUnsupported { .. }) => {
                    let (Some(refusal), Some(RefusalRoute::FailureThenFinalize)) = (decision.refusal(), runner.refusal_route(&decision)) else {
                        unreachable!("a nested sequence fails a refused recovery through its catch events: {decision:?}");
                    };
                    let Some(failure) = CompositionError::from_lifecycle_refusal(&refusal, &sequence.origin_path) else {
                        unreachable!("a resume without a session and a setup recovery map to errors");
                    };
                    let diagnostic = TaskDiagnostic::from_composition(TaskStage::Primary, &failure);
                    error = Some(diagnostic.info);
                    runner.set_error(error.as_ref().unwrap().clone());
                    signal = if signal == LifecycleSignal::Failure { LifecycleSignal::Finalize } else { LifecycleSignal::Failure };
                }
                ContainerEventDecision::Proxy { target, target_file, overlay, overlay_files } => {
                    // Captured from the event that fired the directive, as a
                    // `prep` there is: this container is the sender.
                    let inputs = crate::composition::lifecycle::executor::CallCapture {
                        sender: Some(&event_sender), frontmatter: &event_frontmatter, live_frontmatter,
                        runtime_state: Some(runtime.as_ref()), file_resolution_context, source_path: &sequence.origin_path,
                    }.child_inputs("proxy", &overlay, &overlay_files, None);
                    let data = own_live.lock().expect("sequence live frontmatter poisoned").clone();
                    let state = match self.sequence_state(data) {
                        Ok(state) => state,
                        Err(error) => return PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)),
                    };
                    let proxy_stack = StackExecutionContext {
                        frontmatter: state.data(), live_frontmatter, seq: Some(&seq), loop_values,
                        runtime_state: Some(runtime.as_ref()), err: error.as_ref(),
                        ..own_stack.with_signal(signal)
                    };
                    return (TaskExecution {
                        stack: &proxy_stack, state: &state, runtime: Some(runtime),
                        owning_inputs: Some(refreshed_inputs.as_ref().unwrap_or(&called)), ..*self
                    })
                        .run_container_proxy(&target, target_file.as_ref(), overlay, &inputs);
                }
                decision => {
                    let diagnostic = TaskDiagnostic::from_composition(TaskStage::Primary,
                        &CompositionError::SequenceTaskUnsupported {
                            task: self.label(), construct: "nested container recovery".into(), detail: format!("{decision:?}"),
                            fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ContainerRecovery),
                            site: Box::new(self.task.error_site()),
                        });
                    error = Some(diagnostic.info);
                    runner.set_error(error.as_ref().unwrap().clone());
                    signal = if signal == LifecycleSignal::Failure { LifecycleSignal::Finalize } else { LifecycleSignal::Failure };
                }
            }
        }
    }
}

impl TaskExecution<'_> {
    fn sequence_state(&self, data: SharedFrontmatter) -> Result<darkmatter::markdown::compose::EffectiveState, CompositionError> {
        EffectiveStateBuilder::new().with_shared_frontmatter(data)
            .with_context(self.state.context().clone()).with_allow_ctx_override(true)
            .with_current_authority(self.current_authority()).build()
            .map_err(|source| CompositionError::PreFlightStateBuildFailed { source })
    }

    /// Judge the current inline declaration before any child event runs.
    pub(super) fn admit_inline_container(
        &self, sequence: &PreflightSequence,
    ) -> Result<Option<crate::composition::sequence::declarations::PreparedSequenceSchema>, CompositionError> {
        let current = crate::composition::sequence::preflight::reread_inline_check(
            self.task, sequence, self.stack.file_resolution_context, self.graph.nested_sources(), self.document,
        )?;
        if let Some(check) = &current {
            let (explicit, files) = self.evaluate_with_tracked()?;
            let called = self.call_layers_bound(&explicit, &files, &self.task.caller_isolation)?;
            let values = inline_sequence_values(&called, Default::default());
            self.judge_inline_check(Some(check), &values)?;
        }
        Ok(current)
    }

    fn judge_inline_check(
        &self, check: Option<&crate::composition::sequence::declarations::PreparedSequenceSchema>,
        values: &SharedFrontmatter,
    ) -> Result<(), CompositionError> {
        let Some(check) = check else { return Ok(()) };
        let container = check.property().rsplit_once('.').map_or(check.property(), |(task, _)| task);
        let snapshot = values.iter().map(|(key, value)| (key.clone(), value.clone())).collect();
        let Some(report) = check.validate(&Value::Object(snapshot)) else { return Ok(()) };
        match report.problems.first() {
            None => Ok(()),
            Some(problem) => Err(CompositionError::SequenceContainerSchemaViolation {
                diagnostic: {
                    let mut record = darkmatter::findings::Diagnostic::projected(
                        problem.code.diagnostic_code(), darkmatter::findings::Severity::Error, problem.message.clone(), problem.hint.clone(),
                    ).with_source(darkmatter::findings::DiagnosticSource::file_only(Some(check.source_path().to_path_buf())));
                    darkmatter::user_events::document_schema::validation_problem(&mut record, problem, true);
                    Box::new(record)
                },
                source_path: check.source_path().to_path_buf(),
                container: container.to_string(),
                property: match &problem.property {
                    Some(name) if problem.path.is_empty() => name.clone(),
                    _ => problem.path.clone(),
                },
                message: problem.message.clone(),
            }),
        }
    }

    /// The container's folded values for events, children, and loop controls.
    /// A whole document prepares its own values under the caller inputs. An
    /// inline list or selection has no independent document values.
    ///
    /// With `verdict`, the document's schema judges those values, which is
    /// what a direct run does at each of its steps; without, they are only
    /// prepared. Runtime writes made after this call layer above the result
    /// at each read, unprepared: no check runs between children of one pass.
    ///
    /// ## Errors
    ///
    /// The document's preparation errors, located in the document:
    /// [`CompositionError::SchemaValidation`] or
    /// [`CompositionError::MissingProperties`] for a value its schema refuses.
    fn sequence_values(
        &self, sequence: &PreflightSequence, runtime: &RuntimeState, verdict: bool,
        called: &crate::composition::CallerInputLayers,
    ) -> Result<SharedFrontmatter, CompositionError> {
        if sequence.frontmatter.is_none() {
            return Ok(inline_sequence_values(called, runtime.mutations()));
        }
        let mut options = called.apply_to(crate::composition::PrepareOptions::new(self.stack.file_resolution_context.clone()));
        let mut overrides = options.layered_overrides();
        overlay_runtime_writes(runtime, &mut overrides, &mut options.caller_input_records, &mut options.value_tiers, self.stack.file_resolution_context);
        options.set_layered_overrides(overrides);
        options.prepared_context = Some(self.stack.prepared_context.cloned().unwrap_or_else(|| self.state.context().clone()));
        options.defer_schema_verdict = !verdict;
        let prepared = if let Some(source) = &sequence.markdown_source {
            let resolution = self.authoring_context(&sequence.origin_path)?;
            options = options.resolving_document_from(resolution.into_owned());
            super::super::document::prepare_sequence_document_values(
                source, options, sequence.markdown_action.unwrap_or(crate::composition::CompositionMode::ChainedDocument),
            )?
        } else {
            self.graph.prepare_whole_document(&sequence.origin_path, options, self.document)?
        };
        Ok(SharedFrontmatter::from(prepared.values).with_bindings(prepared.file_values))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_markdown_call(
        &self,
        sequence: &PreflightSequence,
        source: &crate::composition::ResolvedCompositionSource,
        runtime: &RuntimeState,
        called: &crate::composition::CallerInputLayers,
        resolution: &biscuit_file::FileResolutionContext,
        context: darkmatter::markdown::compose::ComposeContext,
        frozen: Option<&PreflightSequence>,
    ) -> Result<(PreflightSequence, SharedFrontmatter, crate::composition::CallerInputLayers), CompositionError> {
        let mut layers = called.clone();
        let mut overrides = layers.layered_overrides();
        overlay_runtime_writes(runtime, &mut overrides, &mut layers.caller_input_records, &mut layers.value_tiers, resolution);
        layers.set_layered_overrides(overrides);
        let mut options = layers.apply_to(crate::composition::PrepareOptions::new(resolution.clone()))
            .resolving_document_from(resolution.clone());
        options.prepared_context = Some(context.clone());
        let values = super::super::document::prepare_sequence_document_values(
            source, options, sequence.markdown_action.unwrap_or(crate::composition::CompositionMode::ChainedDocument),
        )?;
        let values = SharedFrontmatter::from(values.values).with_bindings(values.file_values);
        if let Some(frozen) = frozen {
            return Ok((frozen.clone(), values, layers));
        }
        let approved = self.graph.approved_shell_commands();
        let run_shell = |command: &str, path: &std::path::Path| self.prompt.expand_sequence_source(command, path, approved.as_ref());
        let options = crate::composition::SequenceSourceOptions::new(resolution)
            .with_compose_context(&context).with_caller_layers(&layers).with_shell_runner(&run_shell);
        let plan = crate::composition::resolve_sequence_plan_with(source, options)?
            .ok_or_else(|| CompositionError::sequence_undefined(&source.resolved_path))?;
        let mut fresh = sequence.clone();
        if sequence.markdown_action.is_some() && plan.steps.iter().all(|step| step.executable.is_none()) {
            fresh.steps = plan.steps.iter().enumerate().map(|(index, step)| super::super::preflight::PreflightStep {
                index, id: step.state.id.clone(), name: step.name.clone(), task: None,
                body_provider: None, body_agent_advisory: None,
            }).collect();
            fresh.plan = plan;
        }
        Ok((fresh, values, layers))
    }

    pub(super) fn verify_nested_graph(&self, fresh: &crate::composition::sequence::preflight::PreflightGraph) -> Result<(), CompositionError> {
        let unapproved = fresh.shell_commands.iter().find(|command| !self.graph.contains_shell_command(&command.command));
        if let Some(command) = unapproved {
            return Err(CompositionError::SequenceShellResolution {
                command: command.command.clone(), task: self.label(),
                approval_closed: true, message: "nested source introduced a command after sequence approval closed".into(), source: None,
                site: Box::new(self.task.error_site()),
            });
        }
        for candidate in &fresh.template_candidates {
            if self.graph.candidates_authored(candidate.authored()).next().is_none()
                || self.graph.shell_authorization().is_some_and(|(approved, _)| !candidate.authorized_by(&approved)) {
                return Err(CompositionError::SequenceShellResolution {
                    command: candidate.authored().unwrap_or("").into(), task: self.label(),
                    approval_closed: true, message: "nested source introduced a template after sequence approval closed".into(), source: None,
                    site: Box::new(self.task.error_site()),
                });
            }
        }
        for document in &fresh.prompt_documents {
            if self.graph.prompt_document(&document.path).is_none() {
                return Err(CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NestedUnapprovedPrompt), "nested source introduced an unapproved prompt document", self.task.error_site()));
            }
        }
        if let Some(authorization) = self.graph.shell_authorization() {
            fresh.settle_container_events(&authorization.0);
        }
        Ok(())
    }

    /// Hand this container's run off to `target`, which receives `inputs`:
    /// the layers [`CallCapture::child_inputs`] built at the event that
    /// fired the directive, from the container's own sender and the writes
    /// made since, with the action's `with:` (`overlay`) resolving beside the
    /// file holding the `proxy`. Both targets consume those layers as they
    /// are; neither rebuilds them from this task's metadata.
    ///
    /// [`CallCapture::child_inputs`]: crate::composition::lifecycle::executor::CallCapture::child_inputs
    pub(super) fn run_container_proxy(
        &self, target: &str, target_file: Option<&darkmatter::markdown::compose::FileValue>,
        overlay: indexmap::IndexMap<String, Value>,
        inputs: &crate::composition::CallerInputLayers,
    ) -> PrimaryOutcome {
        let result = (|| {
            let source = match &self.task.action {
                PreflightAction::Sequence(sequence) => &sequence.origin_path,
                PreflightAction::Group(group) => &group.origin_path,
                _ => &self.task.origin_path,
            };
            // A container proxy's target is a container document.
            let path = crate::composition::sequence::source::resolve_bound_sequence_reference(
                target, target_file, crate::composition::sequence::model::ExecutableField::Sequence, source, self.stack.file_resolution_context,
            )
            .map_err(|error| error.locate_sequence(source, "", Some(&self.label())))?;
            let path = biscuit_file::canonicalize_simplified(&path).unwrap_or(path);
            let owned_runtime = Arc::new(RuntimeState::new_sequence());
            let runtime = self.runtime.unwrap_or(&owned_runtime);
            let _chain = runtime.enter_container_proxy(source, &path, target)?;
            let caller_isolation = match &self.task.action {
                PreflightAction::Sequence(sequence) => Arc::clone(&sequence.own_isolation),
                _ => Arc::clone(&self.task.caller_isolation),
            };
            let explicit = Map::from_iter(overlay);
            let mut task = self.task.clone();
            task.caller_isolation = Arc::clone(&caller_isolation);
            task.with.clear();
            if let Some(approved) = approved_sequence(&self.graph.steps, &path) {
                let mut sequence = approved.clone();
                sequence.isolated_call_keys = caller_isolation.as_ref().clone();
                task.origin_path = sequence.origin_path.clone();
                task.shell_schema_owner = Some(path.clone());
                task.origin_dir = sequence.origin_path.parent().unwrap_or(std::path::Path::new(".")).to_path_buf();
                task.authored = Default::default();
                task.action = PreflightAction::Sequence(Box::new(sequence));
                let PreflightAction::Sequence(sequence) = &task.action else { unreachable!() };
                let execution = TaskExecution { task: &task, runtime: Some(runtime), ..*self };
                return Ok(execution.run_sequence_with(sequence, explicit, &Default::default(), Some(inputs.clone())));
            }
            if self.graph.prompt_document(&path).is_none() {
                return Err(CompositionError::SequenceTaskUnsupported {
                    task: self.label(), construct: "container proxy".into(),
                    detail: format!("target `{target}` was not approved during sequence preflight"),
                    fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ProxyTargetUnapproved).subject(target.to_string()),
                    site: Box::new(self.task.error_site()),
                });
            }
            task.origin_path.clone_from(source);
            task.isolated_call_keys = caller_isolation.as_ref().clone();
            task.action = PreflightAction::Prompt { path: path.clone(), reference: target.into() };
            task.setup = None; task.teardown = None;
            let execution = TaskExecution { task: &task, ..*self };
            let request = execution.prompt_request_from(&path, target, explicit, inputs.clone());
            self.prompt.validate(&request)?;
            Ok(execution.run_prompt_request(&request))
        })();
        result.unwrap_or_else(|error| PrimaryOutcome::failed(TaskDiagnostic::from_composition(TaskStage::Primary, &error)))
    }
}

/// The inputs the container's own document is prepared under: the
/// Markdown call's, else the reread's, else those it was called with.
fn own_inputs<'a>(
    markdown: &'a Option<crate::composition::CallerInputLayers>,
    refreshed: &'a Option<crate::composition::CallerInputLayers>,
    called: &'a crate::composition::CallerInputLayers,
) -> &'a crate::composition::CallerInputLayers {
    markdown.as_ref().or(refreshed.as_ref()).unwrap_or(called)
}

/// The container as the sender of the `proxy` and `prep` calls its own
/// events, gate, and children make, holding `values`: what its document's
/// schemas isolate, what it authored, and what it was handed, so every
/// inherited value keeps its supplier and every taken fallback its rank.
fn own_sender(
    sequence: &PreflightSequence,
    context: &biscuit_file::FileResolutionContext,
    received: &crate::composition::CallerInputLayers,
    values: &SharedFrontmatter,
) -> crate::composition::CallSender {
    super::super::caller_values::Sender {
        isolation: &sequence.own_isolation, context, received: Some(received), authored: sequence.frontmatter.as_ref(),
    }
    .call_sender(values)
}

/// Rows stay frozen when a declaration is reread, but the current owner's
/// isolation must still apply to every task reached through those rows.
fn scoped_child_task(
    task: &super::super::preflight::PreflightTask,
    owner: &Arc<std::collections::BTreeSet<String>>,
) -> super::super::preflight::PreflightTask {
    let mut task = task.clone();
    task.caller_isolation = Arc::clone(owner);
    match &mut task.action {
        PreflightAction::Prompt { .. } => task.isolated_call_keys = owner.as_ref().clone(),
        PreflightAction::Sequence(sequence) => sequence.isolated_call_keys = owner.as_ref().clone(),
        PreflightAction::Group(group) => {
            for member in &mut group.tasks {
                *member = scoped_child_task(member, owner);
            }
        }
        _ => {}
    }
    task
}

/// Layer the container's own runtime writes over its own document's inputs.
/// Each is the container's live state, named at the runtime tier.
fn overlay_runtime_writes(
    runtime: &RuntimeState, overrides: &mut crate::composition::LayeredOverrides,
    records: &mut darkmatter::markdown::compose::CallerInputRecords,
    tiers: &mut std::collections::BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
    resolution: &biscuit_file::FileResolutionContext,
) {
    let (writes, sources) = runtime.mutations_with_sources();
    for (key, value) in writes {
        // An invocation setter outranks every later value for its key.
        if tiers.get(&key) == Some(&darkmatter::markdown::compose::SourceTier::Invocation) {
            continue;
        }
        records.remove(&key);
        if let Some(path) = sources.get(&key) {
            records.insert(key.clone(), darkmatter::markdown::compose::CallerInputRecord::new(value.clone(), resolution.for_source(path)));
        }
        tiers.insert(key.clone(), darkmatter::markdown::compose::SourceTier::Runtime);
        overrides.insert_supplied(darkmatter::markdown::compose::OverrideOrigin::Data, key, value, crate::composition::runtime_set_supplier());
    }
}

fn approved_sequence<'a>(steps: &'a [crate::composition::sequence::preflight::PreflightStep], path: &std::path::Path) -> Option<&'a PreflightSequence> {
    fn find<'a>(task: &'a crate::composition::sequence::preflight::PreflightTask, path: &std::path::Path) -> Option<&'a PreflightSequence> {
        match &task.action {
            PreflightAction::Sequence(sequence) if sequence.origin_path == path => Some(sequence),
            PreflightAction::Sequence(sequence) => approved_sequence(&sequence.steps, path),
            PreflightAction::Group(group) => group.tasks.iter().find_map(|task| find(task, path)),
            _ => None,
        }
    }
    steps.iter().filter_map(|step| step.task.as_ref()).find_map(|task| find(task,path))
}

/// Keep values mirrored by a lifecycle file edit until the next preparation.
fn layer_onto(live: &mut SharedFrontmatter, values: &SharedFrontmatter) {
    for (key, value) in values.iter() {
        if live.get(key).is_none_or(|current| !std::ptr::eq(current, value) && current != value) {
            live.insert(key.clone(), value.clone());
        }
    }
}

fn inline_sequence_values(
    called: &crate::composition::CallerInputLayers,
    writes: darkmatter::markdown::FrontmatterMap,
) -> SharedFrontmatter {
    let mut values = SharedFrontmatter::from(called.folded_values(None)).with_bindings(called.folded_files());
    values.extend(writes);
    values
}

/// `base` with the writes made since it was prepared, each keeping the files
/// `files` (the runtime's, keyed from the mutation root) binds under it.
fn sequence_values_with_writes(
    base: &SharedFrontmatter,
    prepared_writes: &darkmatter::markdown::FrontmatterMap,
    mutations: darkmatter::markdown::FrontmatterMap,
    files: &darkmatter::markdown::compose::FileValueBindings,
) -> SharedFrontmatter {
    let mut values = base.clone();
    for (key, value) in mutations.into_iter().filter(|(key, value)| prepared_writes.get(key) != Some(value)) {
        let bound = files.select(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())]);
        values.insert_evaluated(key, darkmatter::markdown::compose::EvaluatedValue::new(value, bound));
    }
    values
}

/// The sequence's document context and its values before `initialize`.
struct OwnDocument<'s, 'c> {
    stack: &'s StackExecutionContext<'c>,
    base: SharedFrontmatter,
    called: crate::composition::CallerInputLayers,
    /// Whether `called` was handed by a container `proxy`.
    handed: bool,
    explicit: Map<String, Value>,
    /// The files `explicit`'s values copied whole, keyed from its root.
    explicit_files: darkmatter::markdown::compose::FileValueBindings,
    isolation: &'s IsolatedMutations<'c>,
}
