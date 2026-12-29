//! Serial sequence orchestrator.

use claudine::composition::LifecycleErrorInfoExt;
use std::collections::{HashMap, HashSet};
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::{Status, StatusState};
use claudine::composition::{
    self, CompositionError, MissingProperty, ResolvedCompositionSource, SequenceExecutionOptions,
    SequenceMissingPropertiesEntry, SequencePlan, SequenceStepDraft,
};
use claudine::composition::preflight::checks::{AGENT_RESOLUTION, LIFECYCLE_SHELL_AUDIT, sequence_preflight};
use color_eyre::eyre::Result;
use darkmatter::lifecycle::preflight::CheckStage;
use darkmatter::lifecycle::run::EntryReason;
use tracing::info_span;

use crate::commands::compose::SharedComposeArgs;
use crate::log;

mod container;
mod iterate;
mod jit;
mod phase1c;
pub(crate) mod providers;
mod report;
mod resolve;
mod review;
mod task_frames;
mod task_prewarm;
mod task_run;

use jit::StepComposeContext;
#[cfg(test)]
use phase1c::find_first_unsupported;
use phase1c::{RootPlanRequest, prepare_root_plan, run_phase_1c_with_schema};
pub(crate) use phase1c::RootSequence;

/// Exit code emitted when Ctrl+C is observed during a sequence run.
/// Matches the standard `128 + SIGINT(2)` convention used by shells.
pub(super) const SEQUENCE_INTERRUPT_EXIT_CODE: i32 = 130;

/// Whether a finished provider run should be recorded as user-interrupted.
///
/// Exit code `130` is one witness, not the contract. It holds for a
/// single-press, SIGINT-terminated child on Unix and nowhere else: the second
/// press sends `SIGKILL` (`137`), a provider that traps `SIGINT` may exit `0`
/// or `1`, and neither Windows rung yields `130` — `CTRL_BREAK_EVENT` gives
/// `0xC000013A` and `TerminateJobObject` gives `1`. The sequence-scoped flag is
/// the host-independent signal, with a SIGINT handler producing it on Unix and
/// the console coordinator on Windows, so both the step path and the group-task
/// path must consult it before calling a run merely failed.
pub(super) fn run_was_interrupted(exit_code: i32, interrupted: &AtomicBool) -> bool {
    exit_code == SEQUENCE_INTERRUPT_EXIT_CODE || interrupted.load(Ordering::SeqCst)
}

/// Approve every shell command the preflight graph can reach.
///
/// The graph's resolved-byte commands arrive already resolved, so what the
/// gate approves is byte-identical to what runs; every other task command is
/// approved by its typed shape. Referenced prompt documents contribute their
/// `::shell` directives through the same pass, once per reference: each
/// declares the sequence's late roots (and the task's late `with` keys) to
/// Darkmatter's discovery, carries the task's approval-time `with` as data,
/// and, for a later task, requires every command with a placeholder to be a
/// template. That is what makes "no approval prompts once the sequence starts"
/// honest for work several hops from the sequence document. Schema verdicts are
/// deferred during this discovery-only compose because prompt-task `with`
/// binds just in time; the task's canonical prepare validates the resulting
/// effective values.
#[allow(clippy::too_many_arguments, clippy::result_large_err)]
fn approve_preflight_graph(
    graph: &composition::PreflightGraph,
    source_context: &claudine::invocation_context::SourceContext,
    approval_cache: composition::SharedApprovalCache,
    launch_area: Option<&std::path::Path>,
    invocation: &claudine::invocation_context::InvocationContext,
    graph_context: &darkmatter::markdown::compose::ComposeContext,
    closed: Option<&darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    caller: &ApprovalValues,
) -> std::result::Result<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals, CompositionError> {
    if graph.shell_commands.is_empty()
        && graph.template_candidates.is_empty()
        && graph.prompt_documents.is_empty()
    {
        return Ok(closed.cloned().unwrap_or_default());
    }

    let mut approval_options = super::build_harness_shell_options_with_cache(
        claudine::harness::CapturedPermissions::for_source(invocation, source_context.file_resolution_context()),
        Some(approval_cache),
    );
    if let Some(approved) = closed {
        approval_options.closed_approvals = Some(approved.clone());
        approval_options.approval_handler = None;
    }

    // The document the graph walk is composing, so a failure can name it.
    let composing = std::cell::RefCell::new(None::<std::path::PathBuf>);
    // This approval pass is one discovery run: every referenced document (and
    // every file it includes) that names a Git fact reads one observation of
    // it. Extending through the invocation instead makes each extension a run
    // of its own, which re-observed the working tree once per prompt document.
    let approval_epoch = invocation.begin_document_epoch();
    let compose_options = |reference: &composition::PromptReference| {
        composing.replace(Some(reference.path.clone()));
        let document = darkmatter::markdown::Markdown::try_from(reference.path.as_path())
            .expect("preflight graph already loaded the prompt document");
        approval_compose_request(invocation, graph_context, &approval_epoch, launch_area, reference, &document, caller)
    };

    let result =
        composition::resolve_graph_shell_approvals(graph, &approval_options, &compose_options, Some(composition::PerSourcePolicy {
            invocation,
            owner: source_context.source_path(),
        }))
            .inspect_err(|error| {
                if is_missing_include(error)
                    && let Some(document) = composing.borrow().as_deref()
                {
                    emit_missing_include_note(document);
                }
            })
            .map_err(|error| graph.locate_refused_prompt_command(error, &caller.overrides.values().keys().cloned().collect()))?;
    Ok(result.approved_commands)
}

/// The environment overrides a root step composes the invocation document
/// under, at Phase 1c's probe and at its turn: `target` (the step's planned
/// target, if it has one) as `AGENT`/`MODEL`, and the `--yolo` flag as the
/// `YOLO` seed, which the step's preparation replaces with the document's
/// effective intent (`jit::compose_step_selecting`). A dry run composes the
/// same stages with them.
pub(crate) fn root_step_env(
    shared: &SharedComposeArgs,
    target: Option<&claudine::composition::ResolvedExecutionTarget>,
) -> std::collections::BTreeMap<String, String> {
    jit::step_env_overrides(false, shared, target)
}

/// The environment overrides a task composes its document under at its
/// turn: its root step's, with `AGENT`/`MODEL` naming `target` (neither
/// when it has none). A dry run composes the task's turn with them.
pub(crate) fn task_env(
    shared: &SharedComposeArgs,
    target: Option<&claudine::composition::ResolvedExecutionTarget>,
) -> std::collections::BTreeMap<String, String> {
    task_run::identity_env(jit::step_env_overrides(false, shared, None), target)
}

/// Caller values and authoring origins for approval discovery when there is
/// no graph-backed call projection.
#[derive(Clone, Default)]
pub(crate) struct ApprovalValues {
    pub(crate) overrides: composition::LayeredOverrides,
    pub(crate) records: darkmatter::markdown::compose::CallerInputRecords,
}

/// The request a sequence's approval discovery composes `reference`'s
/// document with ([`composition::resolve_graph_shell_approvals`]): the
/// graph's launch snapshot extended for the document, the lifecycle subtree
/// excluded, the schema verdict deferred, the sequence's late roots and the
/// task's late `with` keys declared. The graph's projection gives explicit
/// inputs priority over caller values. No `seq`, `loop`, or `group` value is
/// bound. A dry run uses its own passive observations over the same inputs.
#[allow(clippy::result_large_err)]
pub(crate) fn approval_compose_request(
    invocation: &claudine::invocation_context::InvocationContext,
    graph_context: &darkmatter::markdown::compose::ComposeContext,
    approval_epoch: &claudine::invocation_context::DocumentEpoch,
    launch_area: Option<&std::path::Path>,
    reference: &composition::PromptReference,
    document: &darkmatter::markdown::Markdown,
    caller: &ApprovalValues,
) -> Result<darkmatter::markdown::compose::ComposeRequest, claudine::composition::CompositionError> {
    let path = reference.path.as_path();
    let source_context = invocation
        .derive_source(path)
        .expect("resolved prompt document always has a parent directory");
    // The graph's launch snapshot, extended with any group this referenced
    // document needs: plain `ctx.*` stays launch-anchored no matter where
    // the prompt document is stored, while the document's own
    // `SourceContext` below still drives its file resolution.
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_document(document);
    let mut context = graph_context.clone();
    approval_epoch.extend_launch_context(&mut context, &requirements);
    // The document reads `current` as its turn will before the spawn: the
    // running wrapper, and no child.
    let mut opts = claudine::composition::with_claudine_current(
        claudine::composition::compose_options_with_context(context),
        Some(invocation),
        None,
    )
        .with_context_authority(approval_epoch.compose_context_authority())
        .with_source_file(path)
        .with_deferred_schema_verdict(true)
        // Defer the lifecycle subtree exactly as the per-step template
        // preflight does: this pass exists to discover `::shell`
        // directives, and resolving a deferred `success:`/`failure:` read
        // -side file reference here would trip on a file that event has
        // not created yet.
        .with_exclude_keys(claudine::composition::claudine_registry().authored_event_keys())
        .with_deferred_shell_roots(reference.deferred_shell_roots());
    if !reference.deferred_with.is_empty() {
        let session = darkmatter::markdown::compose::passive::PassiveSession::new();
        reference.defer_approval_inputs(&session);
        opts = opts.with_passive_session(session);
    }
    if let Some(call) = &reference.call {
        opts = call.overrides.apply_to(opts)
            .with_caller_input_records(call.records.clone())
            .with_data_defaults(call.defaults.clone())
            .with_value_tiers(call.tiers.clone());
        if let Some(inherited) = &call.inherited {
            opts = opts.with_inherited_frontmatter(Arc::clone(&inherited.values), Arc::clone(&inherited.sources));
        }
        if let Some(area) = launch_area {
            opts = opts.with_file_ref_fallback_dir(area.to_path_buf());
        }
        return Ok(claudine::composition::compose_request(opts, source_context.file_resolution_context().clone())?);
    }
    // The task's approval-time `with` reaches its document as data, as
    // it does at the task's turn, and a relative file value in it
    // resolves from the file that authored it, never the launch folder.
    let with_source_context = invocation
        .derive_source(&reference.with_origin)
        .expect("a preflight task always has an authoring source");
    let with_records = composition::CallerInputLayers::from_caller_overrides(
        Some(serde_json::Value::Object(reference.with.clone())),
        with_source_context.file_resolution_context().clone(),
    )
    .caller_input_records;
    let mut records = caller.records.clone();
    records.extend(with_records);
    let mut layers = caller.overrides.clone();
    layers.extend(&composition::LayeredOverrides::task_with(&reference.with));
    if !layers.values().is_empty() {
        opts = layers.apply_to(opts).with_caller_input_records(records);
    }
    if let Some(area) = launch_area {
        opts = opts.with_file_ref_fallback_dir(area.to_path_buf());
    }
    Ok(claudine::composition::compose_request(opts, source_context.file_resolution_context().clone())?)
}

/// Submit every early lifecycle phrase the preflight graph reaches for TTS
/// pre-warm, before step one launches.
///
/// Settings load only when pre-warm is live; submission never waits for
/// synthesis.
fn submit_preflight_prewarm(
    graph: &composition::PreflightGraph,
    source: &ResolvedCompositionSource,
    user_set_overrides: Option<&serde_json::Value>,
    repo_root: Option<&std::path::Path>,
    invocation: &claudine::invocation_context::InvocationContext,
    graph_context: &darkmatter::markdown::compose::ComposeContext,
) {
    let handle = invocation.prewarm();
    if !handle.is_enabled() {
        return;
    }
    // As lifecycle playback does, an unreadable configuration plays with the
    // defaults.
    let settings = claudine::dispatch::loader::load_claudine_config(None, repo_root)
        .map(|config| claudine::dispatch::loader::bridge_tts_settings(&config))
        .unwrap_or_default();
    let caller_keys = user_set_overrides
        .and_then(serde_json::Value::as_object)
        .map(|setters| setters.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    claudine::composition::lifecycle::prewarm::submit_sequence_preflight(
        handle,
        &settings,
        graph,
        source,
        caller_keys,
        graph_context,
    );
}

/// Whether static preflight failed because a prompt document's `::file`
/// target does not exist.
///
/// Sequences deliberately do not support an include that the document's own
/// `initialize` (or any earlier step) would create: every prompt document is
/// discovered before the first step runs (fix
/// `2026-09-15-initialize-after-proxy`, OQ1 Option A).
fn is_missing_include(error: &CompositionError) -> bool {
    use darkmatter::markdown::MarkdownError;
    use darkmatter::markdown::compose::TransclusionError;

    matches!(
        error,
        CompositionError::PreFlightDiscoveryFailed(MarkdownError::Transclusion(inner))
            if matches!(inner.without_site(), TransclusionError::Io(io) if io.kind() == std::io::ErrorKind::NotFound)
    )
}

/// Tell the author how to satisfy a missing include at sequence preflight.
///
/// Emitted ahead of the unchanged typed error, which the top-level renderer
/// prints after this returns.
fn emit_missing_include_note(document: &std::path::Path) {
    let name = document
        .file_name()
        .map_or_else(|| document.display().to_string(), |n| n.to_string_lossy().into_owned());
    let rendered = Prose::new(format!(
        "<orange><bold>note:</bold></orange> a sequence checks every prompt document before its \
         first step runs, so a file that <b>{name}</b> includes must already exist. Neither \
         an earlier step nor the document's own <b>initialize</b> can create it. Create the \
         file before starting the sequence."
    ))
    .render(&log::terminal());
    log::message(&rendered);
}

/// Execute a full sequence: iterate steps, compose each, and report results.
#[allow(deprecated)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_sequence(
    source: &ResolvedCompositionSource,
    root_sequence: &RootSequence<'_>,
    shared: &SharedComposeArgs,
    user_set_overrides: Option<serde_json::Value>,
    caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    execution_options: SequenceExecutionOptions,
    verbose: u8,
    perf_enabled: bool,
    startup_timings: Option<crate::perf::StartupTimings>,
    invocation: claudine::invocation_context::InvocationContext,
    source_context: claudine::invocation_context::SourceContext,
    file_resolution_context: biscuit_file::FileResolutionContext,
) -> Result<i32> {
    use claudine::composition::lifecycle::{DefaultLifecycleEmitter, LifecycleRuntimeContext, LifecycleSignal, parse_lifecycle_config};
    use claudine::composition::lifecycle::bindings::SequenceBinding;
    use claudine::composition::lifecycle::executor::StackExecutionContext;
    use claudine::composition::lifecycle::runtime::ContainerEventDecision;
    use claudine::composition::lifecycle::context::LifecycleErrorInfo;
    let runtime = Arc::new(composition::RuntimeState::new_sequence());
    let seq = SequenceBinding::container(&root_sequence.sequence_id, Vec::new()).to_value();
    runtime.set_sequence_binding(seq.clone());
    let mut frontmatter: serde_json::Map<String, serde_json::Value> = source.markdown.frontmatter().as_map().iter().map(|(k,v)| (k.clone(),v.clone())).collect();
    if let Some(values) = user_set_overrides.as_ref().and_then(serde_json::Value::as_object) {
        frontmatter.extend(values.clone());
    }
    let lifecycle = parse_lifecycle_config(&serde_json::Value::Object(frontmatter.clone()), &source.resolved_path)?;
    let config = claudine::dispatch::loader::load_claudine_config(None, source_context.repository_root()).ok();
    let settings = config.as_ref().map(claudine::dispatch::loader::bridge_tts_settings).unwrap_or_default();
    let messaging = config.as_ref().map(claudine::dispatch::loader::bridge_messaging_settings).unwrap_or_else(|| claudine::messaging::RuntimeMessagingSettings { user: None, repo: None });
    let term = log::terminal();
    let emitter = DefaultLifecycleEmitter;
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown);
    let context = invocation.capture_launch_context(&requirements);
    // Writes stay inside the caller's launch scope; relative targets still
    // resolve against the sequence source (`base_dir` below).
    let engine = darkmatter::effects::EffectEngine::builder()
        .mutation_root(claudine::invocation_context::lifecycle_mutation_root(Some(&invocation), &file_resolution_context)?)
        .build();
    // The root's events read its prepared values, as a referenced document's
    // events read its own. Before `initialize` the caller's values are all
    // there is; `start` prepares them again with what has been written and
    // collected since.
    let event_values = root_event_values(&RootEventInputs {
        handed: shared.handed.as_deref(),
        source, overrides: user_set_overrides.as_ref(), runtime_writes: serde_json::Map::new(),
        caller_input_records: &caller_input_records, launch: invocation.launch_file_resolution_context(),
        launch_area: Some(file_resolution_context.request_cwd()), compose_context: &context,
        file_resolution_context: &file_resolution_context,
    });
    let (event_values, event_files) = event_values.unwrap_or_else(|| (frontmatter.clone(), Default::default()));
    let frontmatter_view = darkmatter::markdown::compose::SharedFrontmatter::from(event_values).with_bindings(event_files);
    let live = Mutex::new(frontmatter_view.clone());
    let lifecycle_context = LifecycleRuntimeContext { settings: &settings, messaging: &messaging, term: &term,
        source_path: &source.resolved_path, repo_root: source_context.repository_root(), launch_area: Some(file_resolution_context.request_cwd()), context: Some(&context) };
    let root_sender = {
        let mut received = composition::CallerInputLayers::from_caller_overrides(
            user_set_overrides.clone(), invocation.launch_file_resolution_context().clone(),
        ).called_with(shared.handed.as_deref());
        received.caller_input_records.clone_from(&caller_input_records);
        composition::sequence::document::root_call_sender(source, &frontmatter_view, &received, &file_resolution_context)
    };
    let stack = StackExecutionContext { sender: Some(&root_sender), seq: Some(&seq), signal: LifecycleSignal::Initialize, scope: None,
        frontmatter: &frontmatter_view, live_frontmatter: Some(&live), runtime_state: Some(&runtime), err: None,
        timing: None, current: Some(invocation.current_authority().memoized()), group: None, loop_values: None, base_dir: Some(source_context.base_dir()),
        ctx_base_dir: Some(file_resolution_context.request_cwd()), prepared_context: Some(&context), file_resolution_context: &file_resolution_context,
        effect_engine: &engine, shell_runner: invocation.shell_runner(), emitter: &emitter, term: &term,
        source_path: &source.resolved_path, repo_root: source_context.repository_root(), messaging: &messaging, settings: &settings };
    // A looping root allocates its loop before `initialize`, which already
    // reads the first pass's values.
    let frame = root_loop_frame(source, &frontmatter, shared, &invocation, &file_resolution_context, &context)
        .map_err(|error| {
            let supplied = crate::commands::compose::prep::layered_keys(user_set_overrides.as_ref());
            error.locate_loop_refusal(&root_sequence.authored, &supplied, term.is_tty)
        })?;
    if !lifecycle.stacks.initialize.is_empty() {
        let mut layers = composition::CallerInputLayers::from_caller_overrides(
            user_set_overrides.clone(), invocation.launch_file_resolution_context().clone(),
        ).called_with(shared.handed.as_deref());
        layers.caller_input_records.clone_from(&caller_input_records);
        let mut checked = composition::check_sequence_tree(composition::SequenceCheckRequest {
            source: &root_sequence.authored, compose_context: context.clone(),
            invocation: &invocation, source_context: &source_context, caller_layers: Some(&layers),
            launch_dir: Some(invocation.launch_cwd()), session: None, completion: composition::CompletionCheck::Off, root_initialize_ran: true,
        });
        for task in &mut checked.tasks {
            if let Some(index) = task.admission_failure
                && task.failures.get(index).is_some_and(|failure| failure.pending.is_none() && matches!(
                    failure.error.presented(),
                    CompositionError::SequenceExclusiveExecutable { .. } | CompositionError::SequenceOperationMismatch { .. }
                    | CompositionError::MarkdownRowAction { .. } | CompositionError::SequenceReferenceCycle { .. }
                    | CompositionError::SequenceTaskTargetInvalid { .. } | CompositionError::SequenceTaskOptionInvalid { .. }
                    | CompositionError::SequenceExternalWrongType { .. } | CompositionError::SequenceSourceShape { .. }
                    | CompositionError::SequenceSourceParse { .. }
                ))
            {
                return Err(task.failures.swap_remove(index).error.into());
            }
        }
        if shared.silent || !std::io::stderr().is_terminal() {
            let prep = super::composition::CompositionPrepContext::from_invocation(
                invocation.clone(), source_context.clone(), &shared.excluded(),
            )?;
            let wrapper_fallback = composition::parse_selection_hints_from_frontmatter(source.markdown.frontmatter())?
                .names_agent() && checked.inventory.as_ref().is_ok_and(|inventory| inventory.owners.iter()
                    .any(|owner| owner.role == composition::InputOwnerRole::RootReference));
            for task in &checked.tasks {
                if wrapper_fallback && task.provider.as_ref().is_some_and(|prediction| {
                    prediction.class() == composition::sequence::preflight::providers::TaskProviderClass::Missing
                }) {
                    continue;
                }
                providers::check_early_agent(task, &prep.installed_snapshot)?;
            }
        }
    }
    let prewarm = invocation.prewarm().with_injected_keys(
        composition::sequence::reserved::ROOT_OVERLAY_KEYS.iter().map(|key| (*key).to_string())
            .chain(user_set_overrides.as_ref().and_then(serde_json::Value::as_object).into_iter().flat_map(|map| map.keys().cloned())),
    );
    let mut root = container::RootRun::new(&lifecycle, &lifecycle_context, stack, Arc::clone(&runtime), frame, prewarm);
    match root.event(LifecycleSignal::Initialize, None)? {
        ContainerEventDecision::Continue => {},
        ContainerEventDecision::Skip => return Ok(0),
        ContainerEventDecision::Proxy { .. } => return container::run_proxy(source, shared, &invocation, &source_context, &file_resolution_context, &runtime, root.proxy_request.take().expect("a proxy decision carries its request"), verbose, root.approved.as_ref()),
        ContainerEventDecision::Finished { failed } => return Ok(if root.runner.is_cancelled() { 130 }
            else if let Some(code) = (!failed).then(|| root.broken_exit_code()).flatten() { code }
            else { i32::from(failed) }),
        other => return Err(color_eyre::eyre::eyre!("invalid initialize transition: {other:?}")),
    }
    let mut startup_timings = startup_timings;
    loop {
        let outcome = execute_sequence_inner(source, root_sequence, shared, user_set_overrides.clone(), caller_input_records.clone(), execution_options.clone(), verbose, perf_enabled, startup_timings.take(), invocation.clone(), source_context.clone(), file_resolution_context.clone(), &mut root);
        // A failure before `start` is a preflight stop: its typed error is
        // settled, so the passive report is taken here, in the state the run
        // stopped in, and changes nothing the lifecycle below reads.
        let outcome = match outcome {
            Err(error) if !root.started => {
                let caller = root.collected_overrides.clone().flatten().or_else(|| user_set_overrides.clone());
                let values = preflight_values(caller.clone(), &runtime);
                Err(with_preflight_report(error, &crate::commands::document_check::RunState {
                    authored_root: &root_sequence.authored, root_yaml: root_sequence.yaml.as_ref(),
                    invocation: &invocation, shared, caller: caller_values(caller),
                    values, assigned: runtime.mutation_keys(),
                }))
            }
            other => other,
        };
        let (signal, error) = match &outcome {
            Ok(130) => {
                root.runner.cancel(claudine::composition::lifecycle::cancellation::CancellationCause::Interrupt);
                (LifecycleSignal::Cancelled, root.runner.primary_error().cloned())
            },
            Ok(0) => (LifecycleSignal::Success, None),
            Ok(_) => (LifecycleSignal::Failure, root.child_error.take().or_else(|| Some(LifecycleErrorInfo::from_action_fault("sequence", "a sequence child failed", darkmatter::lifecycle::error::ActionFault::ChildFailed)))),
            // A failure before the root reached `start` blocks it.
            Err(error) => (claudine::composition::lifecycle::policy::failure_event(darkmatter::lifecycle::run::FailureStage::Setup, root.started),
                Some(LifecycleErrorInfo::from_error_or_action("sequence", error.as_ref()))),
        };
        runtime.set_sequence_binding(seq.clone());
        if root.pending.is_none() && matches!(signal, LifecycleSignal::Success | LifecycleSignal::Failure) {
            root.record_pass(i32::from(signal == LifecycleSignal::Failure));
        }
        let decision = root.pending.take().map(Ok).unwrap_or_else(|| root.event(signal, error));
        match decision? {
            ContainerEventDecision::Retry { delay, overlay, overlay_files } => root.retry(delay, &overlay, &overlay_files)?,
            ContainerEventDecision::Proxy { .. } => return container::run_proxy(source, shared, &invocation, &source_context, &file_resolution_context, &runtime, root.proxy_request.take().expect("a proxy decision carries its request"), verbose, root.approved.as_ref()),
            ContainerEventDecision::Finished { failed } => return if root.runner.is_cancelled() { Ok(130) } else if failed { outcome.and(Ok(1)) }
                else { Ok(root.broken_exit_code().unwrap_or(0)) },
            ContainerEventDecision::Skip => return Ok(0),
            other => return Err(color_eyre::eyre::eyre!("invalid terminal transition: {other:?}")),
        }
    }
}

/// The values a real run's passive report reads: the caller's (and those
/// collected for it), then every runtime write so far.
fn preflight_values(overrides: Option<serde_json::Value>, runtime: &composition::RuntimeState) -> serde_json::Map<String, serde_json::Value> {
    let mut values = caller_values(overrides);
    values.extend(runtime.mutations());
    values
}

/// The caller's values (and those collected for it) alone.
fn caller_values(overrides: Option<serde_json::Value>) -> serde_json::Map<String, serde_json::Value> {
    match overrides {
        Some(serde_json::Value::Object(values)) => values,
        _ => serde_json::Map::new(),
    }
}

/// `error` with the passive check's report of every problem observable
/// where the run stopped, when the error is a typed composition failure and
/// the check found an error or warning; `error` unchanged otherwise.
fn with_preflight_report(error: color_eyre::eyre::Report, state: &crate::commands::document_check::RunState<'_>) -> color_eyre::eyre::Report {
    let cause = match error.downcast::<CompositionError>() {
        Ok(cause) => cause,
        Err(error) => return error,
    };
    match crate::commands::document_check::preflight_failure_report(state) {
        Some(report) => CompositionError::check_failed(cause, report).into(),
        None => cause.into(),
    }
}

/// What [`root_event_values`] prepares the root document under.
struct RootEventInputs<'a> {
    source: &'a ResolvedCompositionSource,
    /// The caller's setters, with every value collected for the root.
    overrides: Option<&'a serde_json::Value>,
    /// The inputs a `prep` that called this sequence captured for it.
    handed: Option<&'a composition::CallerInputLayers>,
    /// Every runtime write so far, above the caller's values.
    runtime_writes: serde_json::Map<String, serde_json::Value>,
    caller_input_records: &'a darkmatter::markdown::compose::CallerInputRecords,
    /// The context a caller's value without a record resolves from.
    launch: &'a biscuit_file::FileResolutionContext,
    launch_area: Option<&'a std::path::Path>,
    compose_context: &'a darkmatter::markdown::compose::ComposeContext,
    file_resolution_context: &'a biscuit_file::FileResolutionContext,
}

/// The values the root sequence's own events read: its prepared values (its
/// own properties, coerced, defaulted and derived by its `$schema`, under the
/// caller's values and then every runtime write so far), as a whole
/// referenced document's events read its own.
///
/// The schema verdict is withheld: the root's inputs are judged, and a
/// missing one collected, by its steps' compositions, and an `initialize`
/// may still supply one. Nothing runs (frontmatter `$( … )` is not
/// expanded). `None` when the values do not prepare; the step that composes
/// the root reports why, and the events read the authored values meanwhile.
fn root_event_values(
    inputs: &RootEventInputs<'_>,
) -> Option<(serde_json::Map<String, serde_json::Value>, darkmatter::markdown::compose::FileValueBindings)> {
    let mut layers = composition::CallerInputLayers::from_caller_overrides(inputs.overrides.cloned(), inputs.launch.clone()).called_with(inputs.handed);
    layers.caller_input_records.extend(inputs.caller_input_records.iter().map(|(key, record)| (key.clone(), record.clone())));
    layers.file_ref_fallback_dir = inputs.launch_area.map(std::path::Path::to_path_buf);
    // The root's own values resolve from its source, as the run prepares
    // them; only the caller layers keep their launch origin.
    let mut options = layers
        .apply_to(composition::PrepareOptions::new(inputs.file_resolution_context.clone()))
        .resolving_document_from(inputs.file_resolution_context.clone());
    let mut overrides = options.layered_overrides();
    for (key, value) in &inputs.runtime_writes {
        overrides.insert_supplied(darkmatter::markdown::compose::OverrideOrigin::Data, key.clone(), value.clone(), composition::runtime_set_supplier());
    }
    options.set_layered_overrides(overrides);
    options.prepared_context = Some(inputs.compose_context.clone());
    options.defer_schema_verdict = true;
    composition::sequence::document::prepare_sequence_document_values(
        inputs.source, options, composition::CompositionMode::ChainedDocument,
    ).ok().map(|prepared| (prepared.values, prepared.file_values))
}

/// The root sequence's loop frame, when its frontmatter declares `loop:`.
///
/// A templated `max` resolves once, here, against the root's values under
/// the caller's setters; `--max-iterations`, then `CLAUDINE_MAX_ITERATIONS`,
/// replaces the authored cap.
#[allow(clippy::result_large_err)]
fn root_loop_frame(
    source: &ResolvedCompositionSource,
    frontmatter: &serde_json::Map<String, serde_json::Value>,
    shared: &SharedComposeArgs,
    invocation: &claudine::invocation_context::InvocationContext,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    context: &darkmatter::markdown::compose::ComposeContext,
) -> std::result::Result<Option<claudine::composition::looping::LoopFrame>, CompositionError> {
    let Some(value) = frontmatter.get("loop") else { return Ok(None) };
    let location = claudine::composition::LoopLocation::document_root(&source.resolved_path);
    let mut config = claudine::composition::parse_loop_block(value, claudine::composition::LoopOwner::Sequence, &location)?.config;
    let ambient = claudine::composition::LoopAmbient::new(1, true, false, serde_json::json!([]), 0);
    // The root sequence owns no provider child.
    let current_state = claudine::composition::loop_current_state(invocation.current_authority(), Some(context));
    let lookup = claudine::composition::LoopExpressionLookup::new(frontmatter, &ambient, file_resolution_context, &source.resolved_path)
        .with_prepared_context(Some(context))
        .with_current(Some(&current_state));
    claudine::composition::resolve_templated_loop_max(&mut config, &lookup, &location)?;
    let cap = match shared.max_iterations {
        Some(cap) => Some(cap),
        None => claudine::composition::resolve_max_iterations_from_env(invocation.document_environment(), &source.resolved_path)?,
    };
    claudine::composition::looping::LoopFrame::new(
        &config, cap, claudine::composition::looping::LoopResultKind::Sequence, &source.resolved_path, &location.property,
    )
    .map(Some)
}

#[allow(clippy::too_many_arguments)]
fn execute_sequence_inner(
    source: &ResolvedCompositionSource,
    root_sequence: &RootSequence<'_>,
    shared: &SharedComposeArgs,
    user_set_overrides: Option<serde_json::Value>,
    caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    execution_options: SequenceExecutionOptions,
    verbose: u8,
    perf_enabled: bool,
    startup_timings: Option<crate::perf::StartupTimings>,
    invocation: claudine::invocation_context::InvocationContext,
    source_context: claudine::invocation_context::SourceContext,
    file_resolution_context: biscuit_file::FileResolutionContext,
    root: &mut container::RootRun<'_>,
) -> Result<i32> {
    let silent = shared.silent;

    // The invocation chooses the mode for body steps once. A malformed
    // declaration survives optional schema cleanup in `root_sequence.authored`.
    let inline_mode = crate::commands::compose::authored_prompt(&root_sequence.authored)?.is_some();

    let mut perf_accumulator = if perf_enabled {
        startup_timings.map(|timings| {
            crate::perf::SequencePerfAccumulator::new(timings)
        })
    } else {
        None
    };

    // Persistent interrupt tracker for the duration of the sequence run. Every
    // step boundary and every running shell task polls this flag, so it needs a
    // producer on both hosts: a SIGINT handler on Unix, and a registration with
    // the process-scoped console coordinator on Windows.
    let interrupted = Arc::new(AtomicBool::new(false));
    let interrupted_handler = interrupted.clone();
    let _sigint_guard = {
        #[cfg(unix)]
        {
            unsafe {
                signal_hook::low_level::register(signal_hook::consts::SIGINT, move || {
                    interrupted_handler.store(true, Ordering::SeqCst);
                })
            }
            .ok()
        }
        #[cfg(not(unix))]
        {
            Some(super::exec::termination::register_sequence_interrupt_flag(
                &interrupted_handler,
            ))
        }
    };

    let shared_approval_cache: composition::SharedApprovalCache =
        Arc::new(Mutex::new(HashMap::new()));
    // Values are collected once, on the attempt whose preflight first
    // passes; that attempt alone shows the advisory warnings.
    let first_preflight = root.collected_overrides.is_none();

    // The sequence document's own hints, with `--set` `agent`/`model` above
    // them: what its body steps run on, and the outermost fallback for a
    // task with no `agent` of its own (Phase 1a/1b below).
    let mut hint_values: serde_json::Map<String, serde_json::Value> = source.markdown.frontmatter().as_map()
        .iter().map(|(key, value)| (key.clone(), value.clone())).collect();
    if let Some(setters) = user_set_overrides.as_ref().and_then(serde_json::Value::as_object) {
        hint_values.extend(setters.clone());
    }
    let mut raw_hints = providers::hints_from_map(&hint_values)?;
    if caller_input_records.get("model").is_some_and(|record| record.is_explicit()) {
        raw_hints.model_input = composition::ModelInput::Caller;
    }

    // Phase 2 (2026-05-09-slow-prep): build the per-invocation prep context
    // once. Later phases (per-step compose, harness preflight, execution
    // request) reuse the same source-repo-root, selection config, and
    // installed-provider snapshot instead of rediscovering them.
    let prep_context = super::composition::CompositionPrepContext::from_invocation(
        invocation,
        source_context,
        &shared.excluded(),
    )?;
    let snapshot = &prep_context.installed_snapshot;
    let source_repo_root = prep_context.source_repo_root.clone();

    // ── Static preflight: the recursive task graph ──────────────────────
    //
    // Everything statically knowable is settled here, before a target is
    // resolved or a provider is launched: every referenced task, group,
    // catalog entry, and prompt document is loaded transitively; blocked
    // constructs are rejected; and every reachable shell command — including
    // ones behind `when:` guards that read false today — is approved: the
    // first task's as resolved bytes when every value exists now, every other
    // command with a placeholder by its typed shape. A failure blocks the root
    // container before any child starts.
    // One base launch context for the whole graph, captured before per-task
    // target selection: every launch-facing graph expression (`when:` guards,
    // command interpolation, task/group variable defaults) projects the
    // caller's launch repository and package area from this snapshot, no
    // matter which repository a referenced task, group, or prompt document is
    // stored in. Per-task epochs below clone or extend this base and apply
    // their own resolved target overrides (D4).
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown);
    let graph_context = prep_context
        .invocation
        .capture_launch_context(&requirements);
    prep_context.invocation.record_prepared_context_consumer(
        claudine::invocation_context::PreparedContextConsumer::Preflight,
    );
    // The plan is filled once, on the first attempt, after the root's
    // `initialize` (whose writes its templates may read) and after every
    // owning document's inputs are collected; a retry runs the same plan and
    // the values collected for it.
    let mut asked = std::collections::HashSet::new();
    // A list declaration's schema slot is asked about once per run, as a
    // document `$schema` slot is; a retry keeps the first attempt's session.
    let slot_session = match root.graph.as_ref().and_then(composition::PreflightGraph::slot_session) {
        Some(session) => Arc::clone(session),
        None => super::launch_slot_session(&prep_context.invocation, &file_resolution_context)?,
    };
    let root_plan_request = RootPlanRequest {
        handed: shared.handed.as_deref(),
        root: root_sequence,
        runtime_writes: root.runtime.mutations().into_iter().collect(),
        caller_input_records: &caller_input_records,
        launch: prep_context.invocation.launch_file_resolution_context(),
        compose_context: &graph_context,
        invocation: &prep_context.invocation,
        source_context: &prep_context.source_context,
        file_resolution_context: &file_resolution_context,
        launch_area: Some(prep_context.launch_workspace.launch_cwd.as_path()),
        silent,
        slot_session: &slot_session,
    };
    let (plan, graph, user_set_overrides, recheck_owners) = match (&root.plan, &root.collected_overrides) {
        (Some(plan), Some(overrides)) => {
            let graph = composition::reread_preflight_graph_with_invocation(
                plan,
                source,
                graph_context.clone(),
                &prep_context.invocation,
                &prep_context.source_context,
                overrides.as_ref(),
                Some(&slot_session),
            )?;
            // A retried attempt starts over from its first task with the
            // writes the earlier attempt made: the barrier judges it again.
            let layers = root_plan_request.layers(overrides.as_ref());
            completion_barrier(source, root_sequence, &graph, &layers, &graph_context, &prep_context)?;
            (plan.clone(), graph, overrides.clone(), None)
        }
        _ => {
            let prepared = prepare_root_plan(&root_plan_request, user_set_overrides, &mut asked)?;
            let graph = composition::build_preflight_graph_after_discovery(
                &prepared.plan,
                source,
                graph_context.clone(),
                &prep_context.invocation,
                &prep_context.source_context,
                Some(&prepared.layers),
                &prepared.inventory,
            )?;
            completion_barrier(source, root_sequence, &graph, &prepared.layers, &graph_context, &prep_context)?;
            // Empty containers still enter their lifecycle and produce an
            // empty result.
            if prepared.plan.steps.is_empty() {
                crate::commands::sequence::emit_empty_sequence_notice(&source.resolved_path);
            }
            root.plan = Some(prepared.plan.clone());
            let recheck = prepared.recheck_owners.then(|| prepared.layers.clone());
            (prepared.plan, graph, prepared.overrides, recheck)
        }
    };
    let effective_fail_fast = execution_options
        .fail_fast_override
        .unwrap_or(plan.document_fail_fast);

    // `--step-timeout` / `--stall-timeout` apply to every step in the
    // sequence. Early validation happens in the CLI entry point; the raw
    // string is resolved per-step by the composition executor.
    let _ = shared.step_timeout_secs()?;
    let _ = shared.stall_timeout_secs()?;

    let total_steps = plan.steps.len();

    if !silent {
        let term = log::terminal();
        let status = Status::from_prose(format!(
            "<b>Sequence:</b> <yellow>{}</yellow> step(s)",
            total_steps
        ))
        .state(StatusState::Info);
        log::message(&status.render(&term));
    }


    // A referenced prompt document composes only at its own turn, so its
    // single-pass lifecycle literals are checked here, before any approval
    // prompt or step can run.
    graph.validate_prompt_lifecycle_literals()?;
    submit_preflight_prewarm(
        &graph,
        source,
        user_set_overrides.as_ref(),
        source_repo_root.as_deref(),
        &prep_context.invocation,
        &graph_context,
    );
    // Root `initialize` has run, so a failed check blocks the root container.
    // A retry reuses the first attempt's closed approval.
    let entry = if root.approved.is_some() { EntryReason::Retry } else { EntryReason::Initial };
    // A retry approves against the values the first attempt approved under,
    // so its closed set still describes the same commands.
    let approval_values = root.approval_values.get_or_insert_with(|| {
        let setters = composition::LayeredOverrides::authored(user_set_overrides.as_ref());
        let runtime = root.runtime.snapshot();
        let records = caller_input_records
            .iter()
            .filter(|(key, _)| key.as_str() == "model" || !runtime.mutations.contains_key(*key))
            .map(|(key, record)| (key.clone(), record.clone()))
            .collect();
        ApprovalValues { overrides: composition::layered_set_overrides(setters, Some(&runtime), None), records }
    }).clone();
    let mut preflight = sequence_preflight().begin(entry);
    let preflight_approved = preflight
        .check(LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, || {
            approve_preflight_graph(
                &graph,
                &prep_context.source_context,
                Arc::clone(&shared_approval_cache),
                Some(prep_context.launch_workspace.launch_cwd.as_path()),
                &prep_context.invocation,
                &graph_context,
                root.approved.as_ref(),
                &approval_values,
            )
            .map_err(color_eyre::eyre::Report::from)
        })
        .map_err(|failure| failure.error)?;
    root.approved = Some(preflight_approved.clone());
    // A retry's walk rereads referenced sources only to refuse commands the
    // closed approval never saw; the task graph stays the first attempt's.
    let graph = match &root.graph {
        Some(first) => first.clone(),
        None => {
            root.graph = Some(graph.clone());
            graph
        }
    };
    if let Some(lifecycle) = &graph.root_lifecycle { root.runner.guard_mut().set_config(lifecycle.clone()); }
    let catalog = match prep_context.selection_config.as_ref() {
        Some(cfg) => claudine::model_catalog::ModelCatalogService::with_overrides(
            cfg.model_overrides.clone(),
        ),
        None => claudine::model_catalog::ModelCatalogService::new(),
    };
    // Selection refreshes no model catalog: prediction is read-only, and the
    // shared resolver ranks against the cached and compiled listings.
    let favorite = prep_context
        .selection_config
        .as_ref()
        .and_then(|c| c.favorite);

    let cli_model = None;
    // Agent-resolution TTY gate keys off `stderr` only — the prompting and
    // status channel — exactly like direct compose's
    // `decide_target`. A redirected stdout (`sequence doc.md >
    // out.md`) must still prompt as long as stderr is a terminal; gating on
    // stdout would wrongly abort that normal CLI pattern.
    let is_tty = !silent && std::io::stderr().is_terminal();

    // ── Phase 1a/1b: decide every task's provider ─────────────────────────
    //
    // Each provider-launching task is classified from its own `agent`:
    // predicted (resolved now; one that cannot resolve fails the run before
    // any task starts, even behind a false `when:`), decided at launch, or
    // missing a provider: the prediction already folded what the task
    // inherits and its declared fallbacks, so no enclosing document's own
    // `agent` is read again. Only a task still missing one gates the run: a
    // terminal reviews it, and anything else fails with
    // `AgentResolutionFailed`. A graph of only shell and side-effect tasks
    // has no site and needs no provider.
    let caller_sets_agent = user_set_overrides
        .as_ref()
        .and_then(serde_json::Value::as_object)
        .is_some_and(|setters| setters.contains_key("agent"));
    if first_preflight && !silent {
        fn warn(task: &composition::PreflightTask) {
            if let Some(advisory) = task.agent_advisory {
                let finding = composition::report_diagnostics::agent_advisory_diagnostic(
                    advisory, &task.diagnostic.source_path, &task.diagnostic.task_property,
                ).with_trail(darkmatter::findings::Trail::host("task", &task.label, &task.diagnostic.task_property));
                crate::output::error_walker::emit_document_entries(&[finding]);
            }
            match &task.action {
                composition::PreflightAction::Group(group) => group.tasks.iter().for_each(warn),
                composition::PreflightAction::Sequence(sequence) => {
                    for step in &sequence.steps {
                        if let Some(child) = &step.task {
                            warn(child);
                        } else if let Some(advisory) = step.body_agent_advisory {
                            let property = format!("sequence[{}]", step.index);
                            let finding = composition::report_diagnostics::agent_advisory_diagnostic(
                                advisory, &sequence.origin_path, &property,
                            ).with_trail(darkmatter::findings::Trail::host("task", format!("{} → {}", task.label, step.name), property));
                            crate::output::error_walker::emit_document_entries(&[finding]);
                        }
                    }
                }
                _ => {}
            }
        }
        graph.steps.iter().filter_map(|step| step.task.as_ref()).for_each(warn);
    }
    let sites = providers::collect_sites(&graph, &plan, &source.resolved_path, &raw_hints, caller_sets_agent);
    let mut selections = preflight
        .check(AGENT_RESOLUTION, CheckStage::InRun, || -> Result<_> {
            let mut selections = providers::select(
                sites,
                &providers::SelectionInputs {
                    snapshot,
                    catalog: &catalog,
                    cli_model,
                    favorite,
                    environment: prep_context.invocation.document_environment(),
                    silent,
                },
            )?;
            selections.complete_models(&prep_context, shared);
            if !is_tty && let Some(unresolved) = selections.first_unresolved() {
                let providers::TaskTarget::Unresolved { state, own_hint, .. } = &unresolved.target else {
                    unreachable!("first_unresolved returns an unresolved target");
                };
                return Err(if *own_hint || unresolved.site.prompt.is_some() || !unresolved.site.containers.is_empty() {
                    providers::launch_error(
                        unresolved,
                        claudine::composition::SequenceTaskProviderProblem::Unresolvable {
                            state: state.clone(),
                            installed: snapshot.runnable.clone(),
                        },
                    )
                } else {
                    CompositionError::AgentResolutionFailed {
                        source_path: source.resolved_path.clone(),
                        state: state.clone(),
                        installed: snapshot.runnable.clone(),
                    }
                }.into());
            }
            Ok(selections)
        })
        .map_err(|failure| failure.error)?;
    if review::needs_review(is_tty, &selections) {
        // The state-specific pre-prompt message (a styled `Invalid Agent:`
        // line, the zero-installed-list breakdown) shares its source of truth
        // with the no-TTY abort body.
        if let Some(markup) = review::review_message(&selections) {
            log::message(&claudine::composition::agent_message_prose(markup).render(&log::terminal()));
        }
        if !review::review_selections(&mut selections, |drafts| {
            super::selection_ui::review_sequence(drafts, &catalog)
        })? {
            return Ok(SEQUENCE_INTERRUPT_EXIT_CODE);
        }
    }
    // An owning document's own preparation failure is reported after the
    // graph's structure and provider selection, which report first.
    if let Some(layers) = &recheck_owners {
        root_plan_request.recheck_owners(layers)?;
    }
    if !silent && verbose > 0 {
        emit_provider_plan(&selections);
    }
    let resolved_targets: Vec<Option<claudine::composition::ResolvedExecutionTarget>> =
        (0..total_steps).map(|index| selections.root_target(index)).collect();

    // The resolved-provider check for every task whose provider is already
    // known, so a forwarded switch a task's provider types differently fails
    // before the first task runs. Tasks decided at launch are checked before
    // their spawn. Sequence tasks are never interactive.
    for selection in selections.iter() {
        if let Some(target) = selection.target.planned()
            && let Some(profile) = super::profile::profile_for_provider(target.provider)
        {
            super::provider_tail_report::SwitchContext::for_launch(profile, true)
                .check(&shared.provider_tail)?;
        }
    }

    // Announced *before* Phase 1c, not after it. Schema validation and shell
    // approval can be slow or interactive, so this is the progress feedback the
    // user waits behind — emitting it afterwards would describe finished work.
    if !silent {
        let term = log::terminal();
        let status = Status::from_prose("Starting pre-flight checks".to_string())
            .state(StatusState::Info)
            .theme(biscuit_terminal::components::status::StatusTheme::Circular);
        log::message(&status.render(&term));
    }

    // ── Phase 1c: sequence-wide validation and shell approval ──────────
    //
    // Every step is validated against its `$schema` and every reachable shell
    // command is approved, before any provider session launches.
    // Missing-property failures are aggregated across all steps so the user
    // fixes the full sequence in one edit; invalid-required failures abort.
    // No composition is *retained* here — execution re-composes each step at
    // its turn, and this context is what makes the two passes identical.
    let compose_ctx = StepComposeContext {
        model_identity: None,
        lifecycle_group: None,
        prepared_context: None,
        document_epoch: None,
        source_repo_root: source_repo_root.as_deref(),
        child_cwd: &prep_context.launch_workspace.child_cwd,
        launch_area: Some(prep_context.launch_workspace.launch_cwd.as_path()),
        shared,
        approval_cache: Arc::clone(&shared_approval_cache),
        inline_mode,
        file_resolution_context: &file_resolution_context,
        // A sequence a `prep` called composes its own document over the
        // state that call handed it.
        data_defaults: shared.handed.as_ref().map(|handed| handed.data_defaults.clone()).unwrap_or_default(),
        inherited: shared.handed.as_ref().and_then(|handed| handed.inherited.clone()),
        value_tiers: shared.handed.as_ref().map(|handed| handed.value_tiers.clone()).unwrap_or_default(),
        caller_input_records: &caller_input_records,
        invocation: &prep_context.invocation,
        // Each step opens its own run at its turn.
        run_evidence: None,
        deferred_shell_roots: Default::default(),
        shell_call_stamps: None,
        loop_values: None,
        validation_probe: false,
        document_shell_values: None,
    };

    // The first step composes against the root's `initialize` writes, so the
    // probe does too.
    let initialized = Some(root.runtime.snapshot());
    let Some(validated) = run_phase_1c_with_schema(
        source,
        &plan,
        &resolved_targets,
        &user_set_overrides,
        initialized.as_ref(),
        &compose_ctx,
        effective_fail_fast,
        preflight_approved,
        &interrupted,
        silent,
        &mut asked,
    )?
    else {
        if let Some(mut acc) = perf_accumulator {
            acc.mark_env_setup_complete();
            acc.set_partial();
            acc.set_invocation_work(&prep_context.invocation.work_snapshot());
            crate::perf::emit_report(&acc.into_report());
        }
        return Ok(SEQUENCE_INTERRUPT_EXIT_CODE);
    };

    let _preflight_span = info_span!("sequence_preflight", total_steps).entered();

    if let Some(ref mut acc) = perf_accumulator {
        acc.mark_env_setup_complete();
    }

    if !silent {
        let status = Status::from_prose(format!(
            "<b>Preflight:</b> shell commands approved for all \
             <yellow>{}</yellow> step(s) in the sequence",
            total_steps
        ))
        .state(StatusState::Info);
        log::message(&status.render(&log::terminal()));
    }

    // ── Phase 2: compose and execute each step, at its turn ────────────
    drop(_preflight_span);

    // Warnings no earlier stage showed (key advice, step data that looks like
    // a selection), once, before the first task. Inputs and providers are
    // settled by now, so nothing reported here waits on an answer.
    if first_preflight && !silent {
        let state = crate::commands::document_check::RunState {
            authored_root: &root_sequence.authored,
            root_yaml: root_sequence.yaml.as_ref(),
            invocation: &prep_context.invocation,
            shared,
            caller: caller_values(validated.resolved_overrides.clone()),
            values: preflight_values(validated.resolved_overrides.clone(), &root.runtime),
            assigned: root.runtime.mutation_keys(),
        };
        if let Some(report) = crate::commands::document_check::preflight_advisories(&state) {
            let launch_dir = prep_context.invocation.launch_cwd().to_path_buf();
            crate::output::error_walker::deliver_entries(&crate::commands::document_check::render_preflight_report(&report, None, &log::stderr_terminal(), Some(&launch_dir)));
        }
    }

    let mut run_context = iterate::SequenceRunContext {
        plan: &plan,
        graph: &graph,
        resolved_targets: &resolved_targets,
        task_selections: &selections,
        selection: resolve::StepSelection {
            raw_hints: &raw_hints,
            catalog: &catalog,
            cli_model,
        },
        source,
        projection: &root_sequence.projection,
        prep_context: &prep_context,
        shared,
        compose: &compose_ctx,
        approved: validated.approved_commands,
        user_set_overrides: {
            root.collected_overrides = Some(validated.resolved_overrides.clone());
            validated.resolved_overrides
        },
        interrupted: &interrupted,
        effective_fail_fast,
        silent,
        verbose,
        perf_enabled,
        loop_values: None,
    };
    // One pass of the root runs its steps. A looping root settles each
    // successful pass's terminal event, `finalize`, and gate here and enters
    // the next; the last pass, and any pass that did not succeed, settles in
    // the caller as a root without a loop does.
    loop {
        run_context.loop_values = root.loop_values();
        root.enter_pass();
        root.started = true;
        // Each entry reads the root's values as prepared now, from the
        // file as it reads now: what the caller supplied and was
        // collected, then every write so far.
        let live = root_sequence.projection.reload_root(source).ok();
        if let Some(values) = root_event_values(&RootEventInputs {
        handed: shared.handed.as_deref(),
            source: live.as_ref().unwrap_or(source), overrides: run_context.user_set_overrides.as_ref(), runtime_writes: root.runtime.mutations().into_iter().collect(),
            caller_input_records: &caller_input_records, launch: prep_context.invocation.launch_file_resolution_context(),
            launch_area: Some(prep_context.launch_workspace.launch_cwd.as_path()), compose_context: &graph_context,
            file_resolution_context: &file_resolution_context,
        }) {
            root.refresh_event_values(values.0, &values.1);
        }
        let decision = root.event(claudine::composition::LifecycleSignal::Start, None)?;
        if !matches!(decision, claudine::composition::lifecycle::runtime::ContainerEventDecision::Continue) {
            root.pending = Some(decision);
            return Ok(1);
        }
        let (summary, interrupt_observed) =
            iterate::run_sequence_steps(&run_context, &mut perf_accumulator, &root.runtime)?;

        if let Some(step) = summary.steps.iter().find(|step| !step.success) {
            let mut error = claudine::composition::lifecycle::context::LifecycleErrorInfo::from_action_fault(
                "sequence", step.error.clone().unwrap_or_else(|| "a sequence child failed".into()),
                darkmatter::lifecycle::error::ActionFault::ChildFailed);
            error.snapshot = step.error_snapshot.clone();
            if step.error_event.occurrence().is_some() { error.event = step.error_event.clone(); }
            root.child_error = Some(error);
        }
        if let Some(acc) = perf_accumulator.as_mut() {
            acc.set_invocation_work(&prep_context.invocation.work_snapshot());
        }

        let looping = root.frame.is_some();
        let code = report::emit_sequence_summary(
            &summary,
            if looping { None } else { perf_accumulator.take() },
            &interrupted,
            interrupt_observed,
            silent,
        )?;
        if !looping || code != 0 {
            emit_perf(perf_accumulator.take());
            return Ok(code);
        }
        root.runtime.set_sequence_binding(
            claudine::composition::lifecycle::bindings::SequenceBinding::container(&plan.sequence_id, Vec::new()).to_value(),
        );
        root.record_pass(0);
        let settled = root.settle_pass()?;
        if !matches!(settled, claudine::composition::lifecycle::runtime::ContainerEventDecision::Finished { failed: false })
            || root.runner.is_cancelled()
        {
            root.pending = Some(settled);
            emit_perf(perf_accumulator.take());
            return Ok(code);
        }
        match root.finish_pass() {
            Ok(claudine::composition::looping::ContainerPassEnd::Continue) => {}
            Ok(claudine::composition::looping::ContainerPassEnd::Complete | claudine::composition::looping::ContainerPassEnd::Broken(_)) => {
                root.pending = Some(claudine::composition::lifecycle::runtime::ContainerEventDecision::Finished { failed: false });
                emit_perf(perf_accumulator.take());
                return Ok(0);
            }
            // The loop owner failed after the pass settled: nothing re-enters
            // the pass's events, and the root fails with it.
            Err(error) => {
                root.pending = Some(claudine::composition::lifecycle::runtime::ContainerEventDecision::Finished { failed: true });
                emit_perf(perf_accumulator.take());
                return Err(error.into());
            }
        }
    }
}

/// The sequence-wide required-property barrier, after the root's
/// `initialize` settled and its caller inputs were collected (`layers` holds
/// both, and on a retried attempt every write the run made so far): refuse
/// before any task when a prompt the run is certain to reach certainly fails
/// its completion check
/// ([`SequenceCheck::completion_refusal`](composition::SequenceCheck::completion_refusal)).
/// The refusal is a setup failure, so the root's `blocked` owns it. A graph
/// with no schema-bearing prompt, no nested body step, and no entry-stack
/// `prep` or `proxy` has nothing to check and is not walked.
fn completion_barrier(
    source: &ResolvedCompositionSource,
    root_sequence: &RootSequence<'_>,
    graph: &composition::PreflightGraph,
    layers: &composition::CallerInputLayers,
    graph_context: &darkmatter::markdown::compose::ComposeContext,
    prep_context: &super::composition::CompositionPrepContext,
) -> Result<()> {
    let root_body = graph.steps.iter().any(|step| step.task.is_none())
        && source.markdown.frontmatter().as_map().contains_key("$schema");
    let nested_body = graph.steps.iter().filter_map(|step| step.task.as_ref()).any(composes_a_nested_body);
    if !root_body && !nested_body && !graph.prompt_documents.iter().any(|document| document.has_schema) && !graph.has_entry_handoff() {
        return Ok(());
    }
    let checked = composition::check_sequence_tree(composition::SequenceCheckRequest {
        source: &root_sequence.authored,
        compose_context: graph_context.clone(),
        invocation: &prep_context.invocation,
        source_context: &prep_context.source_context,
        caller_layers: Some(layers),
        launch_dir: Some(prep_context.invocation.launch_cwd()),
        session: None, completion: composition::CompletionCheck::Findings,
        // The barrier runs once the root's `initialize` fell through.
        root_initialize_ran: true,
    });
    let Some(refusal) = checked.completion_refusal() else { return Ok(()) };
    // Placed at the declaration in the text the walk held for the prompt
    // (a body step's prompt is the root itself; a handoff target's, the read
    // the walk judged).
    let held = match &refusal {
        composition::CompositionError::RequiredProperty { source_path, .. } => checked
            .prompts
            .get(source_path)
            .or_else(|| (source.resolved_path == *source_path).then_some(source)),
        _ => None,
    };
    let refusal = match held {
        Some(held) => {
            let stderr_is_tty = std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();
            refusal.enrich_supplied_frontmatter_from_source(held, &layers.supplied_keys(), stderr_is_tty)
        }
        None => refusal,
    };
    Err(refusal.into())
}

/// Whether `task` is, or holds, a nested sequence with a body step: a
/// prompt occurrence of that sequence's own document.
fn composes_a_nested_body(task: &composition::PreflightTask) -> bool {
    match &task.action {
        composition::PreflightAction::Sequence(sequence) => sequence.steps.iter()
            .any(|step| step.task.as_ref().is_none_or(composes_a_nested_body)),
        composition::PreflightAction::Group(group) => group.tasks.iter().any(composes_a_nested_body),
        _ => false,
    }
}

/// List each provider-launching task with the provider it is predicted to
/// run, or how its provider is decided, under `--verbose`.
fn emit_provider_plan(selections: &providers::TaskSelections) {
    let rows = providers::plan_rows(selections);
    if rows.is_empty() {
        return;
    }
    let term = log::terminal();
    log::message(&Status::from_prose("<b>Providers:</b>".to_string()).state(StatusState::Info).render(&term));
    for row in rows {
        log::message(&Status::from_prose(row).state(StatusState::Info).render(&term));
    }
}

/// Emit a looping root's `--perf` report once, after its last pass.
fn emit_perf(accumulator: Option<crate::perf::SequencePerfAccumulator>) {
    if let Some(accumulator) = accumulator {
        crate::perf::emit_report(&accumulator.into_report());
    }
}

#[cfg(test)]
mod tests;
