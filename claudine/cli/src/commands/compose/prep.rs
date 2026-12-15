//! Shared preparation and loop/single-execution scaffolding for the
//! `compose` and `inline-compose` commands.
//!
//! Both entrypoints flow through [`run_composition_inner`]. The small set
//! of command-specific differences (composition mode, prepare function,
//! inline-specific pre-validation and deferred reporting) are dispatched
//! through [`CompositionKind`].

// `CompositionError` carries variants with several `PathBuf` and other
// owned fields (e.g. `LoopIterationFailed`, `LoopRateLimited`) so the
// enum-on-the-stack is sizable. Boxing the inner data would ripple
// through every existing call site for marginal benefit; the closures
// in this file legitimately propagate the typed error and that's the
// shape they need to keep.
#![allow(clippy::result_large_err)]

use claudine::composition::LifecycleRunGuardExt;
use claudine::diagnostics::DiagnosticSnapshotExt;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::IsTerminal;
use std::sync::{Arc, Mutex};

use claudine::composition::{
    CompositionError, CompositionExecutionRequest, CompositionMode, DefaultLifecycleEmitter,
    LifecycleRuntimeContext, LoopExecutionOptions, LoopExecutionResult,
    PrepareOptions, PreparedComposition, ProxyHandoff, ResolvedCompositionSource,
    ResolvedExecutionTarget, RunLedger, SharedApprovalCache, SharedRunLedger, SurfacedHandoff,
    build_loop_seed_with_lifecycle, commit_proxy,
    resolve_loop_config,
};
use claudine::composition::preflight::checks::{
    AGENT_RESOLUTION, LAUNCH_SCHEMA, LIFECYCLE_SHELL_AUDIT, claudine_preflight, run_check,
};
use claudine::diagnostics::DiagnosticSnapshot;
use darkmatter::lifecycle::preflight::CheckStage;
use darkmatter::lifecycle::run::EntryReason;
use claudine::invocation_context::{InvocationContext, SourceContext};
use claudine::system_prompt::SystemPromptArgs;
use color_eyre::eyre::{Result, eyre};
use tracing::info_span;

use super::interrupt::{USER_INTERRUPT_EXIT_CODE, install_user_interrupt_guard};
use super::loop_run::{
    build_loop_iteration_output, downgraded_loop_iteration_output, emit_compose_warnings,
    emit_rate_limit_halt, record_prep_substage, run_loop_with_overrides,
};
use super::setters::{parse_composition_positionals, project_caller_flags};
use super::{CompositionKind, SharedComposeArgs};
use crate::commands::schema_interactive::{
    collect_missing_values, emit_dropped_optional_warnings,
    pre_validate_with_interactive_collection, resolve_interactive_options,
    resolve_supplied_file_inputs,
};
use crate::commands::wrap::composition::{
    CompletedDocumentRun, CompositionPrepContext, eagerly_resolve_target, execute_composition_attempt,
    execute_composition_request_inner, execute_staged_composition,
    install_agent_env_for_composition, staged_boot,
};
use crate::commands::wrap::harness_orch::{RetainedLoopSource, UnrecoveredLifecycleDowngrade};
use crate::commands::wrap::wrap_terminal;
use crate::output::emit_execution_header;

/// Enrich a `color_eyre::Report` with a frontmatter excerpt when its root
/// cause is a frontmatter-rooted [`CompositionError`].
///
/// Used at boundaries that have already mapped the typed error into a `Report`
/// (e.g. eager target resolution); typed-`CompositionError` boundaries call
/// [`CompositionError::enrich_frontmatter`] directly instead.
fn enrich_report(
    err: color_eyre::Report,
    source: &ResolvedCompositionSource,
    supplied: &BTreeSet<String>,
    stderr_is_tty: bool,
) -> color_eyre::Report {
    match err.downcast::<CompositionError>() {
        Ok(typed) => typed.enrich_supplied_frontmatter_from_source(source, supplied, stderr_is_tty).into(),
        Err(other) => other,
    }
}

/// The top-level keys the caller's `set_overrides` layer over a document
/// (its setters, and the `with:` of a `proxy` that reached it): no excerpt
/// shows the document's line for one, which holds the value it displaced.
pub(crate) fn layered_keys(set_overrides: Option<&serde_json::Value>) -> BTreeSet<String> {
    set_overrides
        .and_then(serde_json::Value::as_object)
        .into_iter()
        .flat_map(|overrides| overrides.keys().cloned())
        .collect()
}

/// What running one active document produced.
///
/// The composition command owns an active-document coordinator above both the
/// document-loop engine and the provider harness (R1). Running one document
/// either finishes the whole command or hands the run off to a target at
/// `initialize`; loop recognition then reruns for the *target*, so a proxied
/// target acquires the same document loop it would receive when invoked
/// directly (R7).
pub(crate) enum ActiveDocumentOutcome {
    /// The active document (and any loop it owned) ran to completion.
    Done(CompletedDocumentRun),
    /// A proxy handed the run off to a target. The coordinator re-prepares the
    /// target through the canonical launch pipeline and reruns loop-vs-single on
    /// it.
    ///
    /// A [`SurfacedHandoff::Request`] arrived from an `initialize` route awaiting
    /// commit by this command's ledger; a [`SurfacedHandoff::Committed`] arrived
    /// from a terminal-recovery / target-initialize-chain route the provider
    /// harness already committed against the shared invocation ledger.
    Handoff(SurfacedHandoff),
}

impl ActiveDocumentOutcome {
    fn done(exit_code: i32) -> Self {
        Self::Done(CompletedDocumentRun::status(exit_code))
    }
}

/// What a `sequence` step owns that a handoff inside it must keep.
///
/// A handoff changes the step's document, never the step (R8). The target reads
/// the step's caller layers (the user's setters, a task's evaluated `with`,
/// the lexical `seq` binding, earlier steps' runtime
/// values) at the precedence the source read them, sees the step's environment
/// and `operation`, writes `set` and `outputs` into the step's runtime cell, and
/// a `prompt:` task's target still withholds its output for the task executor
/// to publish after `teardown`, under the task's bar. `compose`/`inline-compose`
/// pass no scope: each active document there gets a fresh cell and the
/// command's own setters.
#[derive(Clone)]
pub(crate) struct StepScope {
    pub(crate) shell_approvals: Option<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    /// The step's caller layers, origin kept: only the user's setters are
    /// authored, every run-produced value is data.
    pub(crate) caller_overrides: claudine::composition::LayeredOverrides,
    /// Default data retained across a task document’s lifecycle handoffs.
    pub(crate) data_defaults: darkmatter::markdown::compose::CallerInputRecords,
    /// The calling scope's live state the task's document inherits beneath
    /// its own frontmatter, and the tier of each caller override above it.
    pub(crate) inherited: Option<claudine::composition::InheritedInputs>,
    pub(crate) value_tiers: BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
    pub(crate) lifecycle_group: Option<serde_json::Map<String, serde_json::Value>>,
    pub(crate) runtime_state: Arc<claudine::composition::RuntimeState>,
    pub(crate) suppress_output_commit: bool,
    pub(crate) task_frame_writer: Option<claudine::render::TaskFrameWriter>,
    /// Environment the step sets for whatever document it runs
    /// (a task's `OPERATION`). Never the source's
    /// `AGENT`/`MODEL`/`YOLO`: the target installs its own over this.
    pub(crate) env_overrides: BTreeMap<String, String>,
    /// A task's own `operation`, which outranks the command's `--operation`.
    pub(crate) operation: Option<String>,
    /// Where every document the step runs, a handoff target included,
    /// records the provider each attempt spawned.
    pub(crate) launch_log: Option<claudine::composition::LaunchLog>,
}

/// The operation a document's run reports: the step's, inside a sequence task
/// that sets one, else the command's.
fn effective_operation(shared: &SharedComposeArgs, step_scope: Option<&StepScope>) -> Option<String> {
    step_scope
        .and_then(|scope| scope.operation.clone())
        .or_else(|| shared.operation.clone())
}

/// The runtime cell a document's run writes to: the step's, inside a sequence,
/// else a fresh one per active document.
fn runtime_cell(step_scope: Option<&StepScope>) -> Arc<claudine::composition::RuntimeState> {
    step_scope.map_or_else(
        || Arc::new(claudine::composition::RuntimeState::new()),
        |scope| Arc::clone(&scope.runtime_state),
    )
}

/// The inputs a `proxy` captured for the active document, as the handoff
/// committed them; none for the document the command named.
///
/// Their override values travel as the document's `set_overrides` and caller
/// records. The rest (which of those are data and who supplied them, the
/// source's inherited state, the fallbacks) is read here, falling back to the
/// sequence step the document runs in.
#[derive(Clone, Default)]
pub(crate) struct HandedInputs(Option<Arc<claudine::composition::CallerInputLayers>>);

impl HandedInputs {
    /// The inputs `handoff` captured for its target.
    pub(crate) fn of(handoff: &ProxyHandoff) -> Self {
        Self(Some(Arc::clone(handoff.inputs())))
    }

    #[allow(clippy::ref_option)]
    fn layers(&self) -> Option<&claudine::composition::CallerInputLayers> {
        self.0.as_deref()
    }

    /// The override values the handoff supplies, with their caller records;
    /// `None` for a document no handoff reached.
    pub(crate) fn overrides(&self) -> Option<(Option<serde_json::Value>, darkmatter::markdown::compose::CallerInputRecords)> {
        self.layers().map(|layers| (layers.set_overrides.clone(), layers.caller_input_records.clone()))
    }

    /// The top-level keys the handoff's own inputs supply.
    fn supplied_keys(&self) -> BTreeSet<String> {
        self.layers().map(claudine::composition::CallerInputLayers::supplied_keys).unwrap_or_default()
    }

    /// The data-origin keys among the caller layers, which a handoff or a
    /// step scope carries and a command's own setters never have.
    fn data_keys(&self, step_scope: Option<&StepScope>) -> BTreeSet<String> {
        match self.layers() {
            Some(layers) => layers.data_override_keys.clone(),
            None => step_scope.map(|scope| scope.caller_overrides.data_keys().clone()).unwrap_or_default(),
        }
    }

    fn suppliers(&self, step_scope: Option<&StepScope>) -> BTreeMap<String, darkmatter::markdown::compose::Supplier> {
        match self.layers() {
            Some(layers) => layers.value_suppliers.clone(),
            None => step_scope.map(|scope| scope.caller_overrides.suppliers().clone()).unwrap_or_default(),
        }
    }

    fn data_defaults(&self, step_scope: Option<&StepScope>) -> darkmatter::markdown::compose::CallerInputRecords {
        match self.layers() {
            Some(layers) => layers.data_defaults.clone(),
            None => step_scope.map(|scope| scope.data_defaults.clone()).unwrap_or_default(),
        }
    }

    fn inherited(&self, step_scope: Option<&StepScope>) -> Option<claudine::composition::InheritedInputs> {
        match self.layers() {
            Some(layers) => layers.inherited.clone(),
            None => step_scope.and_then(|scope| scope.inherited.clone()),
        }
    }

    fn value_tiers(&self, step_scope: Option<&StepScope>) -> BTreeMap<String, darkmatter::markdown::compose::SourceTier> {
        match self.layers() {
            Some(layers) => layers.value_tiers.clone(),
            None => step_scope.map(|scope| scope.value_tiers.clone()).unwrap_or_default(),
        }
    }
}

/// Shared implementation for `compose` and `inline-compose`.
///
/// `kind` selects the command-specific prepare function, execution mode,
/// and inline-specific validation/reporting hooks. All other behavior
/// (positional parsing, timeout validation, source resolution, schema
/// pre-validation, prep context, eager target resolution, header emission,
/// shell preflight, loop detection, and single execution) is shared.
#[allow(clippy::too_many_lines)]
pub(crate) fn run_composition_inner(
    mut shared: SharedComposeArgs,
    args: Vec<String>,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
    kind: CompositionKind,
) -> Result<i32> {
    let compose_entry = std::time::Instant::now();
    let perf_enabled = shared.perf;
    let mut prep_substages: Vec<crate::perf::SubstageTiming> = Vec::new();
    // The clap positionals hold the file and any setters before it; the
    // arguments after the file are owned once the file is read, below.
    let file = parse_composition_positionals(&args)?.file_ref.ok_or(super::CallerSetterError::MissingFile)?;

    // Install the process-scoped SIGINT handler now so Ctrl+C during the
    // (potentially slow) compose prep phase produces the same INFO notice
    // and exit-130 outcome the loop emits during its iterations. Shutdown
    // keeps it installed through the exit-time delivery drain, so a repeat
    // press there still force-exits.
    crate::shutdown::hold_interrupt_guard(install_user_interrupt_guard(&file));

    validate_timeout_flags(&shared)?;
    shared.step_timeout_secs()?;
    shared.stall_timeout_secs()?;
    let system_prompt_args = shared.system_prompt_args();

    let frontmatter_load_t = std::time::Instant::now();
    // The caller's document reads the launch map; each `proxy` target below
    // replaces this with the view it captures for itself.
    // One TTS pre-warm worker for the whole command, shared by every document
    // a handoff adopts; dropping it on return cancels unfinished preparation.
    let prewarm = claudine::composition::lifecycle::prewarm::PrewarmWorker::deferred(false);
    let mut invocation = crate::request::with_darkmatter_config(InvocationContext::capture(crate::request::snapshot())?)
        .with_environment_source(crate::request::document_environment_source())
        .with_prewarm(prewarm.handle());
    // Dropped on every return, so a skipped schema trigger recorded before a
    // failure is shown ahead of the error `main` renders.
    let _trigger_warnings =
        super::loop_run::TriggerWarningDrain::new(invocation.trigger_findings(), shared.silent);
    let provisional_context = invocation.launch_file_resolution_context().clone();
    let source = resolve_composition_source(&file, kind, &shared, &provisional_context)?;
    // Derive the definitive source bundle from the same owner so a
    // top-level document selected from a different repository keeps that
    // repository's nested references (D2/D10, AC12). The launch projection is
    // used only for resolving the top-level argument; downstream surfaces
    // receive this source bundle. A `~`/`{{VAR}}` argument can supply its tree
    // root.
    let mut source_context = invocation.derive_composition_source(&source)?;
    let mut file_resolution_context = source_context.file_resolution_context().clone();
    // Ownership reads the document as authored, before any caller override,
    // and is fixed for the whole invocation: retries, proxy targets, and
    // steps recheck the tail but never reassign a setter or positional.
    let owned_tokens = super::ownership::own_caller_arguments(
        &mut shared,
        &source,
        &file_resolution_context,
        Some(invocation.launch_cwd()),
    )?;
    let parsed = parse_composition_positionals(&[args, owned_tokens].concat())?;
    let mut set_overrides = project_caller_flags(&shared, parsed, &source, false)?.setters;
    // A `prep` target's override values are the ones its call captured.
    if let Some(handed) = &shared.handed {
        set_overrides.clone_from(&handed.set_overrides);
    }
    let mut caller_input_records =
        super::caller_input_records(&shared, set_overrides.clone(), provisional_context.clone());
    record_prep_substage(
        &mut prep_substages,
        perf_enabled,
        "frontmatter load",
        frontmatter_load_t,
    );

    // For inline-compose, create the tracing span immediately after source
    // resolution to match the original command timing. For compose, the span
    // is created after schema pre-validation below.
    let mut _span_guard: Option<tracing::span::EnteredSpan> = None;
    if kind.is_inline() {
        _span_guard = Some(
            info_span!(
                "inline_compose",
                file = %source.resolved_path.display(),
                provider = ?shared.provider,
                interactive = shared.interactive,
            )
            .entered(),
        );
    }

    let (source, inline_state) = kind.on_source_resolved(source, &shared)?;

    // Captured once for frontmatter-excerpt enrichment of any error rendered
    // below; gates whether the YAML block is shown (TTY or FORCE_COLOR) or
    // withheld (pipe/CI/NO_COLOR).
    let stderr_is_tty =
        std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();

    // The keys of an authored `loop:` block are checked before the schema
    // verdict, so a removed key or a misspelling gets the loop parser's typed
    // diagnostic and its suggestion rather than the schema's generic one.
    claudine::composition::check_loop_config_keys(&source)
        .map_err(|e| e.enrich_frontmatter(&source, stderr_is_tty))?;

    // Supplied eager files must be usable before initialize can dereference
    // them. Missing-value collection and the full verdict still wait for a
    // document's initialize to create, repair, or route its inputs.
    let schema_t = std::time::Instant::now();
    // Use the owner's frozen launch CWD as the `file`-typed property fallback
    // anchor so caller-supplied area-relative
    // paths resolve here exactly as they will at prepare time and event time,
    // rather than depending on the soon-to-be-mutated process CWD.
    let launch_area_fallback = Some(invocation.launch_cwd().to_path_buf());
    let interactive_opts = resolve_interactive_options(shared.silent);
    resolve_supplied_file_inputs(
        &source,
        &mut set_overrides,
        &mut caller_input_records,
        &file_resolution_context,
        interactive_opts,
    )
    .map_err(|e| e.enrich_supplied_frontmatter_from_source(&source, &layered_keys(set_overrides.as_ref()), stderr_is_tty))?;
    // The pre-launch check resolves a `$schema` template through the session
    // the document's first composition then takes, so both read the same
    // snapshot under the same `permissions`.
    let mut launch_slot_session = None;
    let (source, mut set_overrides) = if staged_boot::authors_initialize(&source) {
        (source, set_overrides)
    } else {
        let term = crate::log::terminal();
        let session = crate::commands::wrap::launch_slot_session(&invocation, &file_resolution_context)
            .map_err(|e| e.enrich_supplied_frontmatter_from_source(&source, &layered_keys(set_overrides.as_ref()), stderr_is_tty))?;
        let pre = pre_validate_with_interactive_collection(
            &source,
            set_overrides.as_ref(),
            interactive_opts,
            &term,
            launch_area_fallback.as_deref(),
            &file_resolution_context,
            super::setters::has_setters_beyond_selection_flags(&shared, caller_input_records.keys()),
            claudine::composition::SchemaUse::Prompt,
            invocation.trigger_findings(),
            Some(&session),
        )
        .map_err(|e| e.enrich_supplied_frontmatter_from_source(&source, &layered_keys(set_overrides.as_ref()), stderr_is_tty))?;
        launch_slot_session = Some(session);
        emit_dropped_optional_warnings(&pre.dropped_optionals, &source.resolved_path, Some(&source));
        // Pre-validation may have supplied a missing value or dropped an
        // invalid optional; the caller records must carry the same values,
        // each still anchored where it was authored (a `prep` overlay value
        // at its `prep`'s document, every other value at the launch origin).
        caller_input_records = super::records_after_collection(
            caller_input_records, set_overrides.as_ref(), pre.set_overrides.as_ref(), &provisional_context,
        );
        (pre.source, pre.set_overrides)
    };
    // The inline `prompt` verdict comes after eager collection so a collected
    // or caller-supplied prompt can satisfy the gate that asked for it.
    let inline_state = kind.finalize_inline_prompt_state(
        inline_state,
        &source,
        set_overrides.as_ref(),
        &shared,
        stderr_is_tty,
    )?;
    // Includes any interactive collection wait when stdin is a TTY; in the
    // common non-interactive / dry-run `--perf` case this is pure validation.
    // Supplied-file resolution is measured here too, so the span holds two
    // effective-schema loads whenever the caller set a value.
    record_prep_substage(
        &mut prep_substages,
        perf_enabled,
        "schema validation",
        schema_t,
    );

    if !kind.is_inline() {
        _span_guard = Some(
            info_span!(
                "compose",
                file = %source.resolved_path.display(),
                provider = ?shared.provider,
                interactive = shared.interactive,
            )
            .entered(),
        );
    }

    // The invocation-wide approval cache and the run ledger outlive any single
    // document (R2). An already-approved command must not re-prompt after a
    // handoff, and hop/cycle accounting bounds the whole chain of documents, so
    // both are created once, before the active-document loop. The ledger is
    // seeded with the caller's document so a self-proxy is a cycle from the
    // first hop.
    let shared_approval_cache: SharedApprovalCache = Arc::new(Mutex::new(HashMap::new()));
    // One invocation-wide ledger, shared with the provider harness (R1/R2). The
    // command loop owns it; the harness receives a clone of the `Arc` so a
    // terminal-event proxy commits against this same chain rather than a
    // harness-local copy. Both the command-level `initialize`-route commit below
    // and the harness's terminal-route commit reach the one hop/cycle accounting.
    let ledger: SharedRunLedger = Arc::new(Mutex::new(RunLedger::new(
        source.resolved_path.clone(),
        Arc::clone(&shared_approval_cache),
    )));

    // The active document. `compose`/`inline-compose` begin at the caller's
    // document; an `initialize` proxy replaces it with the target and loop
    // recognition reruns for that target, so a proxied target acquires the same
    // document loop it would receive when invoked directly (R7). Caller
    // overrides, including selected file identities, survive every handoff as
    // the highest-precedence input layer.
    let mut source = source;
    let mut current_file = file;
    let mut inline_state = inline_state;
    let mut startup_timings = startup_timings;
    let mut first = true;
    // The inputs the handoff that reached the active document captured. For
    // the caller's document, none unless a `prep` called it; set to the committed handoff's after a
    // proxy, so the adopted target prepares with them at every
    // re-materialization (retry/resume). Each handoff captures its own from
    // its source's state, so a later hop replaces them.
    let mut handed = HandedInputs(shared.handed.clone());
    // The already-committed handoff the *next* active document adopts for its
    // staged bootstrap. `None` for the caller's document; set to each committed
    // handoff below so the target re-runs its own `initialize`/reread/audit (R4)
    // rather than having the setup pipeline route `initialize` a second time.
    let mut adopted_handoff: Option<Box<ProxyHandoff>> = None;

    loop {
        let active_file_resolution_context = source_context.file_resolution_context().clone();
        let (outcome, _commit_repo_root) = prepare_and_run_active_document(
            &shared,
            kind,
            source,
            &current_file,
            &handed,
            adopted_handoff.take(),
            first,
            &mut inline_state,
            &system_prompt_args,
            &mut set_overrides,
            &mut caller_input_records,
            interactive_opts,
            &launch_area_fallback,
            &shared_approval_cache,
            &ledger,
            verbose,
            startup_timings.take(),
            std::mem::take(&mut prep_substages),
            compose_entry,
            invocation.clone(),
            source_context,
            None,
            launch_slot_session.take(),
        )?;

        match outcome {
            ActiveDocumentOutcome::Done(completed) => return Ok(completed.exit_code),
            ActiveDocumentOutcome::Handoff(surfaced) => {
                // Resolve the surfaced handoff to a committed one against the one
                // invocation ledger. An `initialize`-route request is committed
                // here (the source's stacks already fired); a terminal-route
                // handoff was already committed by the harness against this same
                // shared ledger while the source's stacks were still live to
                // catch a refusal, so it is used directly — the target is never
                // resolved or hop-checked twice.
                let handoff: ProxyHandoff = match surfaced {
                    SurfacedHandoff::Request(request) => commit_proxy(
                        &mut ledger.lock().unwrap(),
                        request,
                        &active_file_resolution_context,
                    )
                    .map_err(color_eyre::eyre::Report::from)?,
                    SurfacedHandoff::Committed(handoff) => *handoff,
                };
                let target_ref = handoff.resolved_target().to_string_lossy().into_owned();
                let target_source = resolve_composition_source(
                    &target_ref,
                    kind,
                    &shared,
                    &file_resolution_context,
                )?;
                source = target_source;
                // The source's map selected the target: the commit above
                // resolved it in the source's file context. The target is a
                // document of its own, so it captures its own map here, before
                // its bootstrap and `initialize`, and every stage of its
                // lifecycle reads that map.
                invocation = invocation.capture_document();
                source_context = invocation.derive_source(&source.resolved_path)?;
                file_resolution_context = source_context.file_resolution_context().clone();
                current_file = handoff.authored_target().to_string();
                // The target prepares with what the handoff captured from the
                // source when its directive fired: the invocation's setters
                // and the directive's `with:` as its overrides, the source's
                // live state beneath its own frontmatter, and the fallbacks.
                // The target's own frontmatter is left as authored.
                handed = HandedInputs::of(&handoff);
                if let Some((overrides, records)) = handed.overrides() {
                    set_overrides = overrides;
                    caller_input_records = records;
                }
                // The target adopts this committed handoff for its staged
                // bootstrap on the next iteration.
                adopted_handoff = Some(Box::new(handoff));
                first = false;
            }
        }
    }
}

/// Prepare one active document through the canonical launch pipeline and run
/// loop-vs-single on it, returning the outcome plus this document's repository
/// root (used to resolve any surfaced `@repo/…` proxy target).
///
/// This is the single canonical active-document preparation step (R6/R7): it
/// rebuilds the full launch bundle (prep context, eager target/provider/model,
/// env, header, shell preflight) for whatever `source` it is handed and then
/// runs `execute_loop_or_single`, so a proxied target acquires exactly the same
/// launch state and document loop it would receive when invoked directly.
///
/// Both the `compose`/`inline-compose` active-document coordinator
/// ([`run_composition_inner`]) and the sequence step's contained coordinator
/// ([`crate::commands::wrap::sequence`]) drive their own thin loop around this
/// helper, committing each surfaced handoff against their own ledger — there is
/// one canonical preparation, not a per-command reimplementation.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_lines)]
pub(crate) fn prepare_and_run_active_document(
    shared: &SharedComposeArgs,
    kind: CompositionKind,
    source: ResolvedCompositionSource,
    current_file: &str,
    handed: &HandedInputs,
    adopted_handoff: Option<Box<ProxyHandoff>>,
    first: bool,
    inline_state: &mut Option<crate::commands::compose::InlinePromptState>,
    system_prompt_args: &SystemPromptArgs,
    set_overrides: &mut Option<serde_json::Value>,
    caller_input_records: &mut darkmatter::markdown::compose::CallerInputRecords,
    interactive: claudine::composition::InteractiveSchemaOptions,
    launch_area_fallback: &Option<std::path::PathBuf>,
    shared_approval_cache: &SharedApprovalCache,
    ledger: &SharedRunLedger,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
    mut prep_substages: Vec<crate::perf::SubstageTiming>,
    compose_entry: std::time::Instant,
    invocation: InvocationContext,
    source_context: SourceContext,
    step_scope: Option<&StepScope>,
    launch_slot_session: Option<Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<(ActiveDocumentOutcome, Option<std::path::PathBuf>)> {
    let perf_enabled = shared.perf;
    // Captured for frontmatter-excerpt enrichment of any error rendered below;
    // gates whether the YAML block is shown (TTY or FORCE_COLOR) or withheld.
    let stderr_is_tty =
        std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();

    let file_resolution_context = source_context.file_resolution_context().clone();

    // A target can be the first document to declare a caller input's file
    // schema. Persist its selection in the coordinator's caller layer so a
    // later handoff or fresh preparation cannot revive the original partial.
    // The caller's own document was already inspected before its lifecycle
    // could reach the value, so repeating that pass here would only reload and
    // re-validate the schema to find nothing.
    if !first {
        resolve_supplied_file_inputs(
            &source,
            set_overrides,
            caller_input_records,
            &file_resolution_context,
            interactive,
        )
        .map_err(|e| e.enrich_supplied_frontmatter_from_source(&source, &layered_keys(set_overrides.as_ref()), stderr_is_tty))?;
    }
    let set_overrides = set_overrides.clone();
    let caller_input_records = caller_input_records.clone();

    // Running a document switches the process CWD to that document's child
    // CWD (the repo root). Restore the launch area before preparing the next
    // active document so a proxied target's context is anchored exactly as a
    // direct invocation from the launch area would anchor it — `ctx.area`,
    // file-reference fallbacks, and the launch workspace must not inherit the
    // previous document's mutated CWD (R5). A no-op on the first iteration.
    if let Some(anchor) = launch_area_fallback {
        let _ = std::env::set_current_dir(anchor);
    }

    // Announce the flow-control redirect for a proxied target (never the caller's
    // own first document, which was not reached through a `proxy`). A handoff
    // surfaced to this command coordinator no longer passes through the harness's
    // in-harness `report_proxy_handoff`, so the announcement is emitted here
    // instead — the operator still sees *why* the running prompt changed before
    // the target's own header and prompt render, identically to the legacy
    // harness-local adoption path. Covers both `compose`/`inline-compose` handoffs
    // and each sequence step's contained proxy (R1).
    if !first && !shared.silent {
        claudine::harness::report::report_proxy_handoff(&source.resolved_path, &wrap_terminal());
    }

    // Who owns this document's schema verdict on the eager route. A proxied
    // target defers: the harness's staged bootstrap reads it once before its
    // `initialize` and once after, and only the second read judges it. A
    // document that authors `initialize` defers too; live, the staged boot below
    // judges its stabilized reread instead, and every read taken before its
    // `initialize` (a dry run's included) withholds the verdict.
    let schema_stage = if first && !staged_boot::authors_initialize(&source) {
        claudine::composition::SchemaStage::Validate
    } else {
        claudine::composition::SchemaStage::DeferToStabilizedReread
    };

    // A live document that authors `initialize` — the caller's own or an
    // adopted target — is booted in stages: nothing may dereference a body
    // dependency before its `initialize` has had the chance to create it. The
    // command-level body audit below is therefore skipped for it; the staged
    // boot audits the stabilized reread instead.
    let staged = staged_boot::authors_initialize(&source);

    // Build per-document provider-selection state from the invocation owner
    // and definitive source bundle without another repository observation.
    let prep_ctx_t = std::time::Instant::now();
    let prep_context = CompositionPrepContext::from_invocation(
        invocation.clone(),
        source_context,
        &shared.excluded(),
    )?;
    record_prep_substage(
        &mut prep_substages,
        perf_enabled,
        "prep context",
        prep_ctx_t,
    );
    // This document's own repository root resolves its `@repo/…` proxy
    // targets; captured before `execute_loop_or_single` consumes the context.
    let commit_repo_root = prep_context.source_repo_root.clone();

    // -- Eager target resolution -------------------------------------------
    // Resolve the execution target *before* composing templates so that
    // `{{env.AGENT}}` in the body resolves to the chosen provider's slug.
    // A handoff reads the target's selection under the inherited overlays
    // and defaults. The frontmatter-only read never runs a shell or body.
    let authored_frontmatter = source.markdown.frontmatter();
    let mut raw_hints = claudine::composition::parse_selection_hints_from_frontmatter(authored_frontmatter)?;
    let selection_keys = ["agent", "model", "interactive", "yolo"];
    let mut selection_frontmatter = None;
    for key in selection_keys {
        if let Some(value) = set_overrides.as_ref().and_then(|values| values.get(key)) {
            let _ = selection_frontmatter.get_or_insert_with(|| authored_frontmatter.clone())
                .insert(key, value.clone());
        }
    }
    if let Some(frontmatter) = selection_frontmatter {
        raw_hints = claudine::composition::parse_selection_hints_from_frontmatter(&frontmatter)?;
    }
    if set_overrides.as_ref().is_some_and(|values| values.get("model").is_some()) {
        raw_hints.model_input = claudine::composition::ModelInput::Caller;
    }
    let local_defaults = (raw_hints.agent.is_none() || raw_hints.model.is_none() || raw_hints.yolo.is_none())
        && ["$schema", "default-values"].iter().any(|key| source.markdown.frontmatter().as_map().contains_key(*key));
    let call_defaults = handed.data_defaults(step_scope);
    let call_inherited = handed.inherited(step_scope);
    let inherited_selection = selection_keys.iter().any(|key| call_defaults.contains_key(*key)
        || call_inherited.as_ref().is_some_and(|inherited| inherited.values.contains_key(*key)));
    // A called document's launch intent is its effective state, which its
    // caller's layers can supply; only a root that nothing layers over reads
    // its authored hints as they stand.
    let called = !first || step_scope.is_some() || handed.layers().is_some();
    if called || local_defaults || inherited_selection {
        let mut options = PrepareOptions::new(file_resolution_context.clone());
        options.invocation_context = Some(invocation.clone());
        options.caller_input_records.clone_from(&caller_input_records);
        options.set_overrides.clone_from(&set_overrides);
        options.data_override_keys = handed.data_keys(step_scope);
        options.data_defaults = call_defaults;
        options.inherited = call_inherited;
        options.value_tiers = handed.value_tiers(step_scope);
        if let Some(prepared) = claudine::composition::read_selection_hints(&source, &options) {
            raw_hints = prepared;
        }
    }
    let resolved_target = {
        let _span = info_span!("compose_prep.eager_target").entered();
        // Before the document's run: a failure fires no lifecycle event.
        run_check(claudine_preflight(), AGENT_RESOLUTION, CheckStage::BeforeRun, EntryReason::Initial, || {
            eagerly_resolve_target(
                &prep_context,
                &raw_hints,
                shared,
                &source.resolved_path,
                schema_stage == claudine::composition::SchemaStage::Validate,
            )
        })
        .map_err(|e| enrich_report(e, &source, &layered_keys(set_overrides.as_ref()), stderr_is_tty))?
    };

    let mut env_overrides: BTreeMap<String, String> = step_scope
        .map(|scope| scope.env_overrides.clone())
        .unwrap_or_default();
    if let Some(ref target) = resolved_target {
        install_agent_env_for_composition(target, raw_hints.yolo_enabled(shared.yolo), &mut env_overrides);
    }
    // What an open shell audit's refusal may say of the provider bypass,
    // which needs a provider to launch.
    let launch_bypass = LaunchBypass {
        resolved: resolved_target.is_some() && raw_hints.yolo_enabled(shared.yolo),
        invocation: resolved_target.is_some() && shared.yolo,
    };

    // Render the execution line the moment the agent is known. Eager
    // resolution above prompts the interactive picker when the agent is
    // ambiguous, so by this point the target is settled for every real
    // run — and this lands *before* the expensive prepare/compose work, so
    // the user sees immediate feedback. The lone case without a target is
    // a `--dry-run` with an unresolved agent; the executor emits the
    // header itself there after rendering the unresolved state.
    //
    // The header must describe the *resolved* session mode, not the raw
    // `-i` flag: a document with `interactive: true` and no flag still runs
    // interactively. `raw_hints.interactive` carries the authored
    // frontmatter value, so resolving it here keeps the eager header in
    // agreement with the executor's `session_interactive`.
    let header_interactive = shared
        .resolve_session_interactivity(raw_hints.interactive)
        .value;
    let header_emitted = match (shared.silent, resolved_target.as_ref()) {
        (false, Some(target)) => emit_execution_header(
            target.provider,
            raw_hints.yolo_enabled(shared.yolo),
            header_interactive,
            verbose > 0,
            shared.repo,
            kind.is_inline(),
            step_scope.is_some(),
            effective_operation(shared, step_scope).as_deref(),
            current_file,
            prep_context.launch_workspace.package_context.clone(),
            &crate::log::terminal(),
        ),
        _ => false,
    };

    // Inline-compose's deferred body reporting is a property of the caller's
    // document. A proxied target owns the eventual inline closure but does
    // not re-run the router's deferred report, so this fires only for the
    // first (caller) document.
    if first {
        kind.on_header_emitted(&source, shared, current_file, inline_state.take())?;
    }

    // ── The document-epoch snapshot ──────────────────────────────────────
    //
    // One target-adjusted early-binding `ctx.*`/`env.*` snapshot per document
    // preparation epoch: captured once, after provider/model resolution and
    // before shell preflight, anchored on the invocation's immutable launch
    // context (the area the caller launched from) and populated from that
    // invocation's retained launch repository/topology evidence. Every stage
    // of this epoch — narrow/full shell preflight, body and effective
    // frontmatter composition, schema evaluation, loop seed/condition work,
    // and lifecycle execution — receives this exact snapshot, so moving the
    // prompt file cannot change launch-facing `ctx.*` values and no stage can
    // observe a second, separately constructed capture. The resolved target's
    // identity overrides are applied exactly once, here.
    //
    // `current.*` is a different contract: it observes a mutable fact when a
    // reference is reached, through this invocation's refresh capability. The
    // active `SourceContext` (not this snapshot) remains authoritative for file
    // resolution, transclusion, and `$schema`.
    let document_epoch = invocation.begin_document_epoch();
    let prepared_context = {
        let requirements =
            darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown);
        let mut ctx = document_epoch.capture_launch_context(&requirements);
        for (key, value) in &env_overrides {
            ctx.env_mut().insert(key.clone(), value.clone());
        }
        if let Some(target) = &resolved_target {
            ctx.set_model_identity(Some(target.model.clone().unwrap_or_else(|| "default".into())));
        }
        ctx
    };

    // ── Pre-flight shell approval ────────────────────────────────────────
    //
    // Every audit — eager or staged — composes against the epoch snapshot
    // above, so the commands it discovers are the commands the main prepare
    // expands: same snapshot, same `AGENT`, same target identity. The snapshot
    // is launch-anchored, never process-CWD-anchored — the wrapper mutates the
    // parent CWD to the repo root, so an ambient capture would answer
    // `ctx.area` differently depending on when it ran.
    let mut approval_options = crate::commands::wrap::build_harness_shell_options_with_cache(
        claudine::harness::CapturedPermissions::for_source(
            &prep_context.invocation,
            prep_context.source_context.file_resolution_context(),
        ),
        Some(Arc::clone(shared_approval_cache)),
    );
    if let Some(approved) = step_scope.and_then(|scope| scope.shell_approvals.clone()) {
        approval_options.closed_approvals = Some(approved);
        approval_options.approval_handler = None;
    }

    let boot = if staged {
        DocumentBoot::Staged(approval_options)
    } else {
        eager_shell_preflight(
            shared,
            &source,
            &prep_context,
            &prepared_context,
            &document_epoch,
            &file_resolution_context,
            handed,
            &claudine::composition::LayeredOverrides::from_parts(
                set_overrides.as_ref(),
                &handed.data_keys(step_scope),
            ).with_suppliers(&handed.suppliers(step_scope))
            .with_sequence_value(step_scope.and_then(|scope| scope.caller_overrides.sequence_value().cloned())),
            &caller_input_records,
            step_scope,
            &approval_options,
            kind.mode(),
            &mut prep_substages,
            launch_slot_session.as_ref(),
            launch_bypass.resolved,
        )?
    };

    // Post-prep interrupt checkpoint. If the user pressed Ctrl+C during
    // any of the prep phases (compose source parse, target resolution,
    // env install, shell preflight) the SIGINT handler has already
    // emitted the INFO notice — short-circuit before launching the agent
    // or entering the loop.
    if crate::output::user_interrupt_observed() {
        return Ok((
            ActiveDocumentOutcome::done(USER_INTERRUPT_EXIT_CODE),
            commit_repo_root,
        ));
    }

    let outcome = execute_loop_or_single(
        shared,
        current_file.to_string(),
        source,
        schema_stage,
        prep_context,
        resolved_target,
        env_overrides,
        header_emitted,
        boot,
        Arc::clone(shared_approval_cache),
        Arc::clone(ledger),
        system_prompt_args,
        set_overrides,
        caller_input_records,
        kind,
        verbose,
        startup_timings,
        prep_substages,
        compose_entry,
        handed.clone(),
        adopted_handoff,
        file_resolution_context,
        prepared_context,
        document_epoch,
        step_scope,
        launch_slot_session,
        launch_bypass,
    )?;

    Ok((outcome, commit_repo_root))
}

/// The provider bypass a document's launch requests, as an open shell audit
/// that refuses one of its commands knows it
/// ([`crate::commands::wrap::mark_provider_bypass`]). Both are `false` when no
/// provider target was resolved.
#[derive(Clone, Copy)]
struct LaunchBypass {
    /// The intent the eager environment and header used: the invocation's,
    /// or the document's effective `yolo`.
    resolved: bool,
    /// The invocation's alone (`--yolo`, `CLAUDINE_YOLO`), all that a read
    /// taken before the document's final frontmatter knows.
    invocation: bool,
}

/// How a document's shell commands are approved before it runs.
enum DocumentBoot {
    /// Everything was discovered and approved up front, body included, with
    /// these policy options.
    Eager(
        claudine::composition::PreFlightResult,
        claudine::harness::ShellApprovalOptions,
    ),
    /// The document authors `initialize`: approval is staged around it, with
    /// these policy options.
    Staged(claudine::harness::ShellApprovalOptions),
}

/// The command-level template audit for a document without `initialize`:
/// discover every body `::shell` (condition-blind, through every
/// transclusion) and approve it before anything runs.
#[allow(clippy::too_many_arguments)]
fn eager_shell_preflight(
    shared: &SharedComposeArgs,
    source: &ResolvedCompositionSource,
    prep_context: &CompositionPrepContext,
    prepared_context: &darkmatter::markdown::compose::ComposeContext,
    document_epoch: &claudine::invocation_context::DocumentEpoch,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    handed: &HandedInputs,
    caller_overrides: &claudine::composition::LayeredOverrides,
    caller_input_records: &darkmatter::markdown::compose::CallerInputRecords,
    step_scope: Option<&StepScope>,
    approval_options: &claudine::harness::ShellApprovalOptions,
    mode: claudine::composition::CompositionMode,
    prep_substages: &mut Vec<crate::perf::SubstageTiming>,
    slot_session: Option<&Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
    provider_bypass_requested: bool,
) -> Result<DocumentBoot> {
    // The audit composes through the same canonical options, with the same
    // overlay and caller layers, as the preparation that executes the
    // document, so the discovered bytes are the executed bytes.
    let discovery_options = PrepareOptions {
        invocation_context: Some(prep_context.invocation.clone()),
        document_epoch: Some(document_epoch.clone()),
        caller_input_records: caller_input_records.clone(),
        data_defaults: handed.data_defaults(step_scope),
        inherited: handed.inherited(step_scope),
        value_tiers: handed.value_tiers(step_scope),
        source_repo_root: prep_context.source_repo_root.clone(),
        shell_working_directory: Some(prep_context.launch_workspace.child_cwd.clone()),
        prepared_context: Some(prepared_context.clone()),
        // Retain the captured launch directory as diagnostic metadata;
        // document-authored references use the request-scoped resolver.
        file_ref_fallback_dir: Some(prep_context.launch_workspace.launch_cwd.clone()),
        // Discovery, not judgment: this pass exists to find `::shell`
        // directives. The verdict belongs to canonical preparation — and for
        // an `initialize`-declaring document, withholding it keeps the schema
        // from outranking `initialize` (R4) — and reporting one here would render Darkmatter's raw error instead
        // of the typed one the direct route renders (AC28).
        defer_schema_verdict: true,
        slot_session: slot_session.cloned(),
        ..PrepareOptions::new(file_resolution_context.clone())
    }
    .with_layered_overrides(caller_overrides.clone());

    let shell_approval_t = std::time::Instant::now();
    let preflight = {
        let _span = info_span!("compose_prep.shell_preflight").entered();
        claudine::composition::approve_document_shell(source, &discovery_options, approval_options, mode)
            .map_err(|error| crate::commands::wrap::mark_provider_bypass(provider_bypass_requested, approval_options, error))?
    };
    record_prep_substage(
        prep_substages,
        shared.perf,
        "shell approval",
        shell_approval_t,
    );
    Ok(DocumentBoot::Eager(preflight, approval_options.clone()))
}

/// Parse the `--timeout` value before any expensive prep work begins.
///
/// `-i` beside a timeout flag is clap's usage error; the executor refuses a
/// timeout for a session the document makes interactive.
fn validate_timeout_flags(shared: &SharedComposeArgs) -> Result<()> {
    if let Some(ref raw) = shared.timeout {
        crate::commands::compose::parse_duration_flag(raw, "--timeout", false)?;
    }
    Ok(())
}

/// Resolve the composition source, with inline-specific error reporting and
/// bare-name autocomplete recovery for a clean file-reference no-match.
pub(crate) fn resolve_composition_source(
    file: &str,
    kind: CompositionKind,
    shared: &SharedComposeArgs,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<ResolvedCompositionSource> {
    let stderr_is_tty =
        std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();
    match claudine::composition::resolve_composition_source_in_context(
        file,
        file_resolution_context,
    ) {
        Ok(source) => Ok(source),
        Err(no_match @ CompositionError::FileReferenceNoMatch { .. }) => {
            match crate::completion::operation_file::recover_operation_file(file, no_match) {
                crate::completion::operation_file::OperationFileRecovery::AttemptAutocomplete => {
                    let mode = match kind {
                        CompositionKind::Direct => crate::completion::scopes::ComposeMode::Compose,
                        CompositionKind::Inline => {
                            crate::completion::scopes::ComposeMode::InlineCompose
                        }
                    };
                    let selected =
                        crate::completion::operation_file::autocomplete_operation_file(file, mode)?;
                    claudine::composition::resolve_composition_source_in_context(
                        &selected,
                        file_resolution_context,
                    )
                    .map_err(|e| {
                        claudine::composition::enrich_composition_source_load_error_in_context(
                            &selected,
                            e,
                            stderr_is_tty,
                            file_resolution_context,
                        )
                        .into()
                    })
                }
                crate::completion::operation_file::OperationFileRecovery::ExplicitNoMatch(err) => {
                    Err(err.into())
                }
            }
        }
        Err(e) => {
            let e = claudine::composition::enrich_composition_source_load_error_in_context(
                file,
                e,
                stderr_is_tty,
                file_resolution_context,
            );
            if kind.is_inline() {
                // Only a genuine reference-resolution failure means the file
                // was not found. A file that resolved but failed to load/parse
                // (e.g. malformed frontmatter) must not be reported as
                // "no match" — its own typed error already names the file and
                // the cause.
                if !shared.silent && matches!(e, CompositionError::InvalidReference { .. }) {
                    let term = crate::log::terminal();
                    claudine::harness::report::report_source_file(
                        file,
                        std::path::Path::new(""),
                        &term,
                    );
                }
            }
            Err(e.into())
        }
    }
}

/// Build the loop execution options from CLI flags and the document's
/// captured environment.
///
/// The cap here is the `--max-iterations` flag alone; a looping document
/// adds the `CLAUDINE_MAX_ITERATIONS` fallback once its loop is known
/// ([`build_and_run_loop`]), so only a loop can be refused for an invalid
/// value.
fn build_loop_options(
    shared: &SharedComposeArgs,
    environment: &claudine::invocation_context::DocumentEnvironment,
) -> LoopExecutionOptions {
    LoopExecutionOptions {
        max_iterations: shared.max_iterations,
        on_rate_limit: shared.on_rate_limit.map(Into::into),
        // Engine polls this during rate-limit pause sleeps so Ctrl+C
        // surfaces as `LoopInterrupted` instead of waiting out the timer.
        interrupt_check: Some(crate::output::user_interrupt_observed),
        pause_reset_margin: claudine::composition::resolve_pause_reset_margin_from_env(environment),
    }
}

/// Build the loop seed, lifecycle runtime context, and run the loop engine.
///
/// Pass 1 prepares at `schema_stage` (or, staged, from its post-`initialize`
/// reread) and fixes the loop's retained source: the read that owned the launch
/// verdict. Every later ordinary pass composes that source with its own loop
/// values and runtime state and reaches no verdict; a retry or resume inside a
/// pass reads the document fresh from disk in the harness. Every pass audits
/// the shell commands its own state produces before it runs (see
/// [`audit_loop_iteration_template`]); the loop engine emits `initialize` once
/// and delegates `start`/terminal/`finalize` to the shared
/// [`claudine::composition::LifecycleRunGuard`].
#[allow(clippy::too_many_arguments)]
fn build_and_run_loop(
    source: &ResolvedCompositionSource,
    loop_prepare_options: &PrepareOptions,
    loop_options: LoopExecutionOptions,
    // Whether iteration 1 owns this document's schema verdict, or owes it to the
    // post-`initialize` stabilized reread. Threaded from the coordinator so a
    // looping document is judged at the same lifecycle point as a single one.
    schema_stage: claudine::composition::SchemaStage,
    // The bootstrap read of a document that authors `initialize`. Its seed and
    // lifecycle come from that read, and iteration 1 composes the stabilized
    // reread rather than the pre-`initialize` snapshot.
    staged: Option<&StagedBoot>,
    // The document's shell policy; each iteration audits its own commands
    // against it.
    approval_options: &claudine::harness::ShellApprovalOptions,
    // Direct, or a committed proxy target: the entry reason iteration 1 records
    // on its prepared composition.
    entry: claudine::composition::DocumentEntryReason,
    kind: CompositionKind,
    file_for_loop: &str,
    resolved_target: Option<ResolvedExecutionTarget>,
    system_prompt_args: &SystemPromptArgs,
    env_overrides: &BTreeMap<String, String>,
    shared_approval_cache: &SharedApprovalCache,
    header_emitted: bool,
    prep_context: &CompositionPrepContext,
    prepared_context: &darkmatter::markdown::compose::ComposeContext,
    document_epoch: &claudine::invocation_context::DocumentEpoch,
    verbose: u8,
    shared: &SharedComposeArgs,
    handed: &HandedInputs,
    handoff_ledger: &SharedRunLedger,
    step_scope: Option<&StepScope>,
    // What pass 1's open audit may say of the provider bypass; later passes
    // audit against frozen approvals and say nothing.
    launch_bypass: LaunchBypass,
) -> std::result::Result<Option<LoopExecutionResult>, CompositionError> {
    let config = resolve_loop_config(source)?;
    let Some(mut config) = config else {
        return Ok(None);
    };
    // Cap precedence: `--max-iterations`, then `CLAUDINE_MAX_ITERATIONS`, then
    // the authored `max`, then the engine default. The variable is read only
    // when the flag is absent, so a mistyped value fails exactly the runs that
    // would use it.
    let mut loop_options = loop_options;
    if loop_options.max_iterations.is_none() {
        loop_options.max_iterations = claudine::composition::resolve_max_iterations_from_env(
            document_epoch.environment(),
            &source.resolved_path,
        )?;
    }
    document_epoch.record_prepared_context_consumer(
        claudine::invocation_context::PreparedContextConsumer::LoopCondition,
    );

    // Build the seed AND parse lifecycle from the document's effective
    // frontmatter. The seed lifts only iteration-control variables, so parsing
    // lifecycle from it would drop every event block and leave the loop with no
    // `initialize`/`start`/terminal/`finalize` or `loop:` gate concerns. The
    // non-loop path parses lifecycle from `prepared.lifecycle`; this matches it.
    // A staged document seeds from its bootstrap read: loop control reads
    // frontmatter only, and its body may include what `initialize` creates.
    let loop_seed = match staged {
        Some(staged) => claudine::composition::build_loop_seed_from_bootstrap(
            &staged.bootstrap,
            &config,
        ),
        None => build_loop_seed_with_lifecycle(
            source,
            &config,
            loop_prepare_options.clone(),
            kind.mode(),
        )?,
    };
    // A templated `max` resolves once, here, against the values the
    // document's frontmatter resolved with: its defaults under the caller's
    // setters.
    {
        let ambient = claudine::composition::LoopAmbient::new(1, true, false, "", 0);
        // Read before any pass launches: `current.agent_pid` is `null`.
        let current_state = claudine::composition::loop_current_state(
            claudine::invocation_context::claudine_current_authority(Some(&prep_context.invocation), None),
            Some(prepared_context),
        );
        let lookup = claudine::composition::LoopExpressionLookup::new(
            &loop_seed.initialize_frontmatter,
            &ambient,
            &loop_prepare_options.file_resolution_context,
            &source.resolved_path,
        )
        .with_prepared_context(Some(prepared_context))
        .with_current(Some(&current_state));
        claudine::composition::resolve_templated_loop_max(
            &mut config,
            &lookup,
            &claudine::composition::LoopLocation::document_root(&source.resolved_path),
        )?;
    }
    let initial_frontmatter = loop_seed.seed;
    let lifecycle_config = loop_seed.lifecycle;

    let effective_repo_root = prep_context.source_repo_root.as_deref();
    let (lifecycle_settings, lifecycle_messaging) =
        staged_boot::lifecycle_settings(&lifecycle_config, effective_repo_root);
    // The loop's bootstrap walk, before the engine fires `initialize`; every
    // iteration's own preparation submits again with its live values.
    claudine::composition::lifecycle::prewarm::collect_and_submit(
        document_epoch.prewarm(),
        &lifecycle_settings,
        &lifecycle_config,
        || {
            claudine::composition::lifecycle::prewarm::PrewarmInputs::captured(
                &serde_json::Value::Object(loop_seed.initialize_frontmatter.clone()),
                prepared_context.clone(),
            )
        },
    );

    let term = wrap_terminal();
    // A staged document's `initialize` renders with its bootstrap read's
    // context, the snapshot its stabilized reread then extends.
    let initialize_context = staged.map_or(prepared_context, |staged| &staged.bootstrap.compose_context);
    let lifecycle_ctx = LifecycleRuntimeContext {
        settings: &lifecycle_settings,
        messaging: &lifecycle_messaging,
        term: &term,
        source_path: &source.resolved_path,
        repo_root: effective_repo_root,
        launch_area: Some(prep_context.launch_workspace.launch_cwd.as_path()),
        context: Some(initialize_context),
    };

    // Lifecycle writes may land only inside the caller's launch scope (the
    // working tree containing the launch directory, else that directory), not
    // the repository that happens to hold the prompt: a shared prompt library
    // (e.g. a git-tracked `~/.claudine`) still writes into the launch repo.
    let lifecycle_mutation_root = claudine::invocation_context::lifecycle_mutation_root(
        Some(&prep_context.invocation),
        &loop_prepare_options.file_resolution_context,
    )?;
    let effect_engine = darkmatter::effects::EffectEngine::builder()
        .mutation_root(lifecycle_mutation_root)
        .auto_rehash(false)
        .build();
    // This document's `shell` actions start from its own environment.
    let shell_runner = prep_context.invocation.shell_runner().clone();
    let emitter = DefaultLifecycleEmitter;
    // One cell for the whole `--loop` run: a `set` written in iteration 1 and
    // every committed `outputs` entry stay visible to later iterations. Inside a
    // sequence step that cell is the step's.
    let runtime_state = runtime_cell(step_scope);
    // The root source and approval basis every later ordinary pass composes
    // from: the read that owned the first pass's launch verdict. An eager first
    // pass that judged the document retains the caller-resolved source; a
    // staged one retains its post-`initialize` reread; one that delegated the
    // verdict to the harness retains the read the harness validated.
    let mut retained: Option<RetainedLoopSource> = None;
    let staged_start = std::time::Instant::now();

    run_loop_with_overrides(
        source,
        &config,
        initial_frontmatter,
        &loop_seed.initialize_frontmatter,
        &runtime_state,
        &loop_seed.sender,
        loop_options,
        &lifecycle_config,
        &lifecycle_ctx,
        &effect_engine,
        &shell_runner,
        &emitter,
        &loop_prepare_options.file_resolution_context,
        loop_prepare_options.document_epoch.as_ref(),
        |ctx, guard| {
            let pass_attempt;
            let prepared = {
                let _span = match kind {
                    CompositionKind::Direct => info_span!("compose_prep.prepare_direct").entered(),
                    CompositionKind::Inline => info_span!("compose_prep.prepare_inline").entered(),
                };
                // Pass 1 prepares at the stage the coordinator selected; every
                // later ordinary pass composes the retained source with its own
                // loop values and runtime state, reaching no launch verdict
                // (`SkipLaunchVerdict`) and owing none. Shell approval is never
                // carried over wholesale: every pass audits the commands its own
                // state produces against the startup approval basis.
                //
                // At the deferred stage pass 1 is still a pre-`initialize` read
                // of the document *body* — the engine emitted `initialize` just
                // above, but this compose runs against the source snapshot taken
                // before it. Recording the deferral on the prepared composition
                // hands the verdict to the harness's stabilized reread
                // (`stabilize_after_initialize` in `wrap::composition::runner`),
                // which rereads from disk, reruns the full audit, judges the
                // document `initialize` left behind, and returns that read as
                // the loop's retained source. Reaching the verdict here instead
                // would put the schema ahead of `initialize` for every looping
                // document (R4).
                //
                // A staged document never takes that deferred read: pass 1 is
                // its stabilized reread, taken here after the engine's
                // `initialize`, and it owns the verdict.
                let mut iteration_options = loop_prepare_options.clone();
                iteration_options.set_layered_overrides(
                    claudine::composition::layered_set_overrides(
                        ctx.as_layered_overrides(&loop_prepare_options.layered_overrides()),
                        Some(&runtime_state.own_snapshot()),
                        None,
                    ),
                );
                // The `loop` global for this pass's body, compose-time
                // frontmatter, shell audit, and — carried on the prepared
                // input layers — every lifecycle event it fires.
                iteration_options.loop_values = Some(ctx.ambient.clone());
                // A later pass reads what the agent left behind: its `$schema`
                // template resolves afresh, not from pass 1's snapshot. It is
                // also a new provider attempt, with its own empty child cell.
                if ctx.iteration > 1 {
                    iteration_options.slot_session = None;
                    iteration_options.attempt_pid = Some(claudine::invocation_context::AttemptPid::default());
                }
                pass_attempt = iteration_options.attempt_pid.clone();
                match (staged, ctx.iteration) {
                    (Some(staged), 1) => {
                        // The reread extends the snapshot `initialize` ran with.
                        iteration_options.prepared_context = Some(staged.bootstrap.compose_context.clone());
                        let read = run_check(claudine_preflight(), LAUNCH_SCHEMA, CheckStage::InRun, EntryReason::Initial, || {
                            staged_boot::reread_and_audit(
                                &source.resolved_path,
                                &source.original_ref,
                                iteration_options,
                                staged.approved.clone(),
                                &staged.approval_options,
                                kind.mode(),
                            )
                            .and_then(|(fresh, options)| {
                                kind.prepare_staged(
                                    &fresh,
                                    options,
                                    entry,
                                    claudine::composition::SchemaStage::Validate,
                                )
                                .map(|prepared| (fresh, prepared))
                            })
                        });
                        match read {
                            Ok((fresh, prepared)) => {
                                retained = Some(RetainedLoopSource {
                                    source: fresh,
                                    approvals: prepared.input_layers.pre_approved_commands.clone().unwrap_or_default(),
                                });
                                prepared
                            }
                            // The engine only records an iteration error, so the
                            // document's `blocked`/`finalize` fire here, once,
                            // with the bootstrap's actions and context.
                            Err(error) => {
                                // The body audit ran before the final
                                // frontmatter read: only the invocation's
                                // request is known.
                                let error = crate::commands::wrap::mark_provider_bypass(
                                    launch_bypass.invocation, &staged.approval_options, error,
                                );
                                let document = staged_boot::StagedDocument {
                                    bootstrap: &staged.bootstrap,
                                    settings: &lifecycle_settings,
                                    messaging: &lifecycle_messaging,
                                    effect_engine: &effect_engine,
                                    context: &staged.bootstrap.compose_context,
                                    emitter: &emitter,
                                    term: &term,
                                    repo_root: effective_repo_root,
                                    launch_area: prep_context.launch_workspace.launch_cwd.as_path(),
                                    current: Some(document_epoch.current_authority()),
                                    document_start: staged_start,
                                };
                                return Err(staged_boot::route_stabilized_failure(
                                    guard, &document, error, &handed.supplied_keys(),
                                ));
                            }
                        }
                    }
                    (None, 1) => {
                        audit_loop_iteration_template(
                            source,
                            &mut iteration_options,
                            approval_options,
                            ctx.iteration,
                            kind.mode(),
                        )
                        .map_err(|error| crate::commands::wrap::mark_provider_bypass(launch_bypass.resolved, approval_options, error))?;
                        let prepared = kind.prepare_staged(source, iteration_options, entry, schema_stage)?;
                        // A deferred first pass is retained from the harness's
                        // stabilized read once the attempt returns.
                        if schema_stage == claudine::composition::SchemaStage::Validate {
                            retained = Some(RetainedLoopSource {
                                source: source.clone(),
                                approvals: prepared.input_layers.pre_approved_commands.clone().unwrap_or_default(),
                            });
                        }
                        prepared
                    }
                    (_, iteration) => {
                        let Some(startup) = retained.as_ref() else {
                            return Err(CompositionError::LoopIterationFailed {
                                event: Default::default(),
                                iteration,
                                prompt_path: source.resolved_path.clone(),
                                exit_code: 1,
                                reason: "startup preparation did not return a retained source".to_string(),
                                exit_reason: None,
                                snapshot: None,
                            });
                        };
                        // A later pass owes no verdict, whatever its first pass
                        // deferred.
                        iteration_options.defer_schema_verdict = false;
                        // Every later pass is a composition run of its own: its
                        // epoch observes Git working state as the previous passes
                        // left it, while stable launch evidence is reused. Without
                        // an invocation, canonical preparation derives its own
                        // fallback rather than reusing pass 1's snapshot.
                        match loop_prepare_options.invocation_context.as_ref() {
                            Some(invocation) => {
                                let epoch = invocation.begin_document_epoch();
                                let mut context = epoch.capture_launch_context(
                                    &darkmatter::markdown::compose::ContextRequirements::for_document(
                                        &startup.source.markdown,
                                    ),
                                );
                                for (key, value) in env_overrides {
                                    context.env_mut().insert(key.clone(), value.clone());
                                }
                                iteration_options.prepared_context = Some(context);
                                iteration_options.document_epoch = Some(epoch);
                            }
                            None => {
                                iteration_options.prepared_context = None;
                                iteration_options.document_epoch = None;
                            }
                        }
                        iteration_options.pre_approved_commands = Some(startup.approvals.clone());
                        audit_loop_iteration_template(
                            &startup.source,
                            &mut iteration_options,
                            approval_options,
                            iteration,
                            kind.mode(),
                        )?;
                        kind.prepare_staged(
                            &startup.source,
                            iteration_options,
                            claudine::composition::DocumentEntryReason::LoopIteration,
                            claudine::composition::SchemaStage::SkipLaunchVerdict,
                        )?
                    }
                }
            };
            // Pass 1's lifecycle is audited by the harness pre-flight. A later
            // pass re-stamps its lifecycle `shell` commands from its own state
            // and skips that pre-flight, so its bytes are audited here; an
            // approval earned for pass 1's bytes never covers them.
            if ctx.iteration > 1 {
                run_check(claudine_preflight(), LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, EntryReason::Initial, || {
                    claudine::composition::resolve_shell_approvals(
                        None,
                        None,
                        &frozen_loop_approvals(approval_options),
                        Some(&prepared.lifecycle),
                        Some(&prepared.resolved_path),
                    )
                })?;
            }

            emit_compose_warnings(&prepared.warnings, prep_context.invocation.trigger_findings(), shared.silent);

            // Repoint the guard at THIS pass's freshly composed lifecycle and
            // the context it was prepared against, together. The guard was
            // built from the seed lifecycle, whose `{{ }}` interpolations are
            // frozen at the seed frontmatter; each pass's `prepared.lifecycle`
            // carries its own values (a `loop:` gate `'gate:{{phase}}'` resolves
            // to the live `phase`). The loop gate fires through this same guard
            // after the executor returns, so both the per-pass terminal events
            // and the post-finalize gate read this pass's state.
            staged_boot::install_prepared_lifecycle(
                guard,
                prepared.lifecycle.clone(),
                prepared_lifecycle_context(&prepared, env_overrides),
                prepared.document_epoch.as_ref(),
                Some(&prep_context.invocation),
            );
            // A pass that ends before the harness installs its own preparation
            // reports this one to the gate.
            let local_preparation = (
                Some(prepared.compose_context.clone()),
                prepared.effective_frontmatter.as_object().cloned(),
                Some(claudine::composition::CallSender::from_prepared(&prepared)),
            );
            let pass_epoch = prepared.document_epoch.clone();

            let request = build_execution_request(
                shared,
                file_for_loop.to_string(),
                prepared,
                resolved_target.clone(),
                system_prompt_args,
                env_overrides,
                Some(Arc::clone(shared_approval_cache)),
                header_emitted,
                kind.mode(),
                prep_context,
                std::sync::Arc::clone(&runtime_state),
                Arc::clone(handoff_ledger),
                // A looping proxy target runs its `initialize` through the loop
                // engine, not the staged bootstrap, so it is never adopted here.
                None,
                step_scope,
            );

            let attempt = execute_composition_attempt(
                request,
                verbose,
                shared.perf,
                guard,
                ctx.iteration > 1,
            );
            if let Err(error) = &attempt
                && let Some(downgrade) = error
                    .chain()
                    .find_map(|cause| cause.downcast_ref::<UnrecoveredLifecycleDowngrade>())
            {
                let mut output =
                    downgraded_loop_iteration_output(ctx.iteration, &source.resolved_path, downgrade);
                (output.context, output.frontmatter, output.sender) = local_preparation;
                output.attempt_pid = pass_attempt;
                return Ok(output);
            }
            let mut outcome = attempt.map_err(|e| {
                // A concrete `CompositionError` keeps its own identity. Since
                // pass 1 may defer its verdict, the attempt itself now carries
                // preparation failures the closure used to raise directly — a
                // schema verdict from the staged boot's stabilized reread above
                // all. Flattening those into `LoopIterationFailed` would make a
                // looping document render a different diagnostic than the
                // identical document without `loop:`.
                //
                // Everything else is pre-spawn execution wiring (binary lookup,
                // env build). Those are runtime problems, not malformed loop
                // frontmatter, and stay an iteration failure.
                match e.downcast::<CompositionError>() {
                    Ok(typed) => typed,
                    Err(other) => CompositionError::LoopIterationFailed {
                        event: claudine::diagnostics::user_events::selected(other.as_ref()).map(Into::into).unwrap_or_default(),
                        iteration: ctx.iteration,
                        prompt_path: source.resolved_path.clone(),
                        exit_code: 1,
                        reason: other.to_string(),
                        exit_reason: None,
                        // `Report` boxes its source rather than discarding it,
                        // so preserve a typed wiring diagnostic when one is
                        // still reachable at this boundary.
                        snapshot: DiagnosticSnapshot::select(other.as_ref()).map(Box::new),
                    },
                }
            })?;
            // The delegated first pass's retained source is the read the
            // harness validated, consumed once; it is never reloaded after the
            // provider returns, which could adopt an edit made during the launch.
            if ctx.iteration == 1 && retained.is_none() {
                retained = outcome.stabilized_source.take();
            }
            // The gate reads the preparation the pass actually ran with: the
            // harness's last installed one (a recovery attempt's, when one
            // replaced it), else the one prepared above.
            let (pass_context, pass_frontmatter, pass_sender, pass_attempt) = match outcome.pass_preparation.take() {
                Some(preparation) => {
                    if let Some(epoch) = preparation.document_epoch.as_ref() {
                        epoch.record_prepared_context_consumer(
                            claudine::invocation_context::PreparedContextConsumer::LoopCondition,
                        );
                    }
                    (Some(preparation.context), Some(preparation.frontmatter), preparation.sender, Some(preparation.attempt_pid))
                }
                None => {
                    if let Some(epoch) = pass_epoch.as_ref() {
                        epoch.record_prepared_context_consumer(
                            claudine::invocation_context::PreparedContextConsumer::LoopCondition,
                        );
                    }
                    (local_preparation.0, local_preparation.1, local_preparation.2, pass_attempt)
                }
            };

            let mut output =
                build_loop_iteration_output(ctx.iteration, &source.resolved_path, outcome);
            output.context = pass_context;
            output.frontmatter = pass_frontmatter;
            output.sender = pass_sender;
            // The gate and condition read the child of the pass's last
            // attempt (a recovery attempt's, when one replaced the first).
            output.attempt_pid = pass_attempt;
            Ok(output)
        },
    )
}

/// The lifecycle context a prepared composition's events render with: its
/// prepared snapshot with the target's environment on top, as the pipeline
/// builds it for a guard it owns.
fn prepared_lifecycle_context(
    prepared: &PreparedComposition,
    env_overrides: &BTreeMap<String, String>,
) -> darkmatter::markdown::compose::ComposeContext {
    let mut context = prepared.compose_context.clone();
    for (key, value) in env_overrides {
        context.env_mut().insert(key.clone(), value.clone());
    }
    context
}

/// Build a [`CompositionExecutionRequest`] from the prepared state.
///
/// Used for both loop iterations (where expensive fields are cloned) and
/// the single-run path (where fields are moved). Taking references keeps
/// the helper usable from both ownership contexts.
#[allow(clippy::too_many_arguments)]
fn build_execution_request(
    shared: &SharedComposeArgs,
    file_ref: String,
    prepared: PreparedComposition,
    resolved_target: Option<ResolvedExecutionTarget>,
    system_prompt_args: &SystemPromptArgs,
    env_overrides: &BTreeMap<String, String>,
    shared_approval_cache: Option<SharedApprovalCache>,
    header_emitted: bool,
    mode: CompositionMode,
    prep_context: &CompositionPrepContext,
    runtime_state: std::sync::Arc<claudine::composition::RuntimeState>,
    handoff_ledger: SharedRunLedger,
    adopted_handoff: Option<Box<ProxyHandoff>>,
    step_scope: Option<&StepScope>,
) -> CompositionExecutionRequest {
    let resolved = shared.resolve_session_interactivity(prepared.selection_hints.interactive);
    CompositionExecutionRequest {
        mode,
        file_ref,
        prepared,
        resolved_target,
        excluded: shared.excluded(),
        yolo: shared.yolo,
        include: shared.include.clone(),
        system_prompt_args: system_prompt_args.clone(),
        timeout: shared.timeout.clone(),
        step_timeout: shared.step_timeout.clone(),
        stall_timeout: shared.stall_timeout.clone(),
        operation: effective_operation(shared, step_scope),
        sandbox: shared.sandbox,
        repo: shared.repo,
        mcp: shared.mcp,
        mcp_use: shared.mcp_use.clone(),
        strict: shared.strict,
        session_interactive: resolved.value,
        session_interactive_source: resolved.source,
        quiet: shared.quiet,
        silent: shared.silent,
        env_overrides: env_overrides.clone(),
        shared_approval_cache,
        closed_shell_approvals: step_scope.and_then(|scope| scope.shell_approvals.clone()),
        // Inside a step the sequence owns preflight messaging and the header.
        sequence: step_scope.is_some(),
        installed_snapshot: Some(prep_context.installed_snapshot.clone()),
        invocation_context: Some(prep_context.invocation.clone()),
        source_context: Some(prep_context.source_context.clone()),
        prep_launch_workspace: Some(prep_context.launch_workspace.clone()),
        prep_launch_context: Some(prep_context.launch_context.clone()),
        prep_env_context: Some(prep_context.env_context.clone()),
        prep_launch_detection_error: prep_context.launch_detection_error.clone(),
        header_emitted,
        provider_tail: shared.provider_tail.clone(),
        provider_tail_notices: shared.provider_tail_notices.clone(),
        runtime_state: Some(runtime_state),
        suppress_output_commit: step_scope.is_some_and(|scope| scope.suppress_output_commit),
        task_frame_writer: step_scope.and_then(|scope| scope.task_frame_writer.clone()),
        // The one invocation-wide ledger, threaded from the command coordinator so
        // a terminal-event proxy commits against the same hop/cycle chain and
        // surfaces back up rather than being adopted in-harness (R6/R7).
        handoff_ledger: Some(handoff_ledger),
        // The already-committed handoff a proxied target adopts for its staged
        // bootstrap (R4), or `None` for the caller's own document.
        adopted_handoff,
        // A step or task reports what its documents' attempts spawned.
        launch_log: step_scope.and_then(|scope| scope.launch_log.clone()),
    }
}

/// Run the loop engine when the document declares `loop:` frontmatter,
/// otherwise fall through to the single execution path.
///
/// Returns [`ActiveDocumentOutcome::Handoff`] when any of the document's
/// lifecycle events proxies (whether the document owned a `loop:` or not), so
/// the caller's active-document coordinator can adopt the target and rerun
/// loop-vs-single on it. Both the loop route (the engine's surfaced handoff)
/// and the single route (the outcome's `handoff`) converge on that one
/// outcome.
///
/// `--dry-run` bypasses the iteration engine entirely: a single
/// composition + single render (Decision 4). Loop detection is skipped so
/// a doc with `loop:` frontmatter renders once rather than iterating.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::result_large_err)]
fn execute_loop_or_single(
    shared: &SharedComposeArgs,
    file: String,
    source: ResolvedCompositionSource,
    // Whether this preparation owns the document's schema verdict, or defers it
    // to the post-`initialize` stabilized reread.
    schema_stage: claudine::composition::SchemaStage,
    prep_context: CompositionPrepContext,
    resolved_target: Option<ResolvedExecutionTarget>,
    env_overrides: BTreeMap<String, String>,
    header_emitted: bool,
    boot: DocumentBoot,
    shared_approval_cache: SharedApprovalCache,
    handoff_ledger: SharedRunLedger,
    system_prompt_args: &SystemPromptArgs,
    set_overrides: Option<serde_json::Value>,
    caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    kind: CompositionKind,
    verbose: u8,
    mut startup_timings: Option<crate::perf::StartupTimings>,
    prep_substages: Vec<crate::perf::SubstageTiming>,
    compose_entry: std::time::Instant,
    // The inputs the handoff that reached this active document captured (none
    // for the caller's document), applied at every re-materialization so a
    // retry or resume keeps them.
    handed: HandedInputs,
    // The already-committed handoff a proxied target adopts for the harness's
    // staged bootstrap on the eager single (non-loop) path, or `None` for the
    // caller's document. A looping target routes its `initialize` through the
    // loop engine, and a staged target through the coordinator's own staged
    // boot, so only the eager single-execution branch below hands it on.
    adopted_handoff: Option<Box<ProxyHandoff>>,
    file_resolution_context: biscuit_file::FileResolutionContext,
    // The document-epoch snapshot: the one target-adjusted launch capture the
    // coordinator built after provider/model resolution, already carrying this
    // target's identity overrides. Every preparation below composes against
    // this exact snapshot.
    prepared_context: darkmatter::markdown::compose::ComposeContext,
    document_epoch: claudine::invocation_context::DocumentEpoch,
    step_scope: Option<&StepScope>,
    // The session the document's pre-launch check resolved its `$schema`
    // template with, for its first run.
    launch_slot_session: Option<Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
    launch_bypass: LaunchBypass,
) -> Result<ActiveDocumentOutcome> {
    let loop_options = build_loop_options(shared, document_epoch.environment());

    // Captured once for frontmatter-excerpt enrichment of any error rendered
    // below; gates whether the YAML block is shown (TTY or FORCE_COLOR) or
    // withheld (pipe/CI/NO_COLOR).
    let stderr_is_tty =
        std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();

    let file_for_loop = file.clone();

    // The early-binding snapshot is the coordinator's epoch capture, received
    // as a parameter: preflight, body compose, effective frontmatter, loop
    // iterations, and lifecycle events all reuse this one exact instance, so
    // `ctx.*`/`env.*` cannot diverge between stages and there is no per-event
    // re-scan. The harness's post-`initialize` stabilized reread extends this
    // same snapshot (never re-anchoring) when the rewritten document demands
    // context groups it was not captured with. `current.*` stays event-time and
    // is captured separately.

    let eager_approved = match &boot {
        DocumentBoot::Eager(preflight, _) => Some(preflight.approved_commands.clone()),
        DocumentBoot::Staged(_) => None,
    };
    let boot_approval_options = match &boot {
        DocumentBoot::Eager(_, options) | DocumentBoot::Staged(options) => options.clone(),
    };
    let loop_prepare_options = PrepareOptions {
        sequence_binding: step_scope.and_then(|scope| scope.caller_overrides.sequence_value().cloned()),
        lifecycle_group: step_scope.and_then(|scope| scope.lifecycle_group.clone()),
        invocation_context: Some(prep_context.invocation.clone()),
        document_epoch: Some(document_epoch.clone()),
        set_overrides: set_overrides.clone(),
        override_files: Default::default(),
        data_defaults: handed.data_defaults(step_scope),
        caller_input_records: caller_input_records.clone(),
        inherited: handed.inherited(step_scope),
        value_tiers: handed.value_tiers(step_scope),
        pre_approved_commands: eager_approved.clone(),
        deferred_shell_roots: Default::default(),
        validate_deferred_shell_values: false,
        document_shell_values: None,
        shell_call_stamps: None,
        retry_overlay: Default::default(),
        env_overrides: env_overrides.clone(),
        perf_enabled: shared.perf,
        source_repo_root: prep_context.source_repo_root.clone(),
        shell_working_directory: Some(prep_context.launch_workspace.child_cwd.clone()),
        prepared_context: Some(prepared_context.clone()),
        file_ref_fallback_dir: Some(prep_context.launch_workspace.launch_cwd.clone()),
        file_resolution_context: file_resolution_context.clone(),
        // The invocation's capture on the prepared context supplies it.
        config_snapshot: None,
        name_coercion_keys: Vec::new(),
        allow_empty_body: false,
        // R4 applies to a looping document exactly as it does to a single one.
        // Every read the loop route takes *before* the engine emits `initialize`
        // must withhold the verdict when the coordinator selected the deferred
        // stage, or a document whose own `initialize` supplies a required
        // property is rejected before the event that would have supplied it.
        // Hard-coding `false` here is what made a looping target fail where the
        // identical document invoked without `loop:` succeeded.
        defer_schema_verdict: schema_stage
            == claudine::composition::SchemaStage::DeferToStabilizedReread,
        data_override_keys: handed.data_keys(step_scope),
        value_suppliers: handed.suppliers(step_scope),
        // Each iteration supplies its own (`run_loop_with_overrides` below).
        loop_values: None,
        passive: None,
        allow_missing_transclusions: false,
        // The pre-launch check's session serves this document's first run;
        // a later pass resolves through its own.
        slot_session: launch_slot_session,
        // The first attempt's cell, allocated before anything of this document
        // composes or fires: its `initialize`, `start`, and spawn share it. A
        // later loop pass, retry, resume, or adopted target takes its own.
        attempt_pid: Some(claudine::invocation_context::AttemptPid::default()),
    };

    let supplied_keys = loop_prepare_options.supplied_keys();
    let is_proxy_target = adopted_handoff.is_some();
    let entry = if is_proxy_target {
        claudine::composition::DocumentEntryReason::ProxyTarget
    } else {
        claudine::composition::DocumentEntryReason::Direct
    };

    // Stages 1-2 of a staged boot run before loop recognition picks a route, so
    // the loop and single routes gate the same bootstrap read. A failure here
    // precedes the document's own lifecycle, so it has no catch stack to reach.
    let staged = match boot {
        DocumentBoot::Eager(..) => None,
        DocumentBoot::Staged(approval_options) => {
            let (bootstrap, approved) = staged_boot::bootstrap_document(
                &source,
                kind.mode(),
                entry,
                loop_prepare_options.clone(),
                &approval_options,
            )
            .map_err(|e| e.enrich_supplied_frontmatter_from_source(&source, &supplied_keys, stderr_is_tty))?;
            Some(StagedBoot {
                bootstrap,
                approved,
                approval_options,
            })
        }
    };

    let loop_result = build_and_run_loop(
        &source,
        &loop_prepare_options,
        loop_options,
        schema_stage,
        staged.as_ref(),
        &boot_approval_options,
        entry,
        kind,
        &file_for_loop,
        resolved_target.clone(),
        system_prompt_args,
        &env_overrides,
        &shared_approval_cache,
        header_emitted,
        &prep_context,
        &prepared_context,
        &document_epoch,
        verbose,
        shared,
        &handed,
        &handoff_ledger,
        step_scope,
        launch_bypass,
    )?;
    if let Some(loop_result) = loop_result {
        if let Some(error) = loop_result.error {
            // The interrupt path already announced itself via the INFO
            // status line; suppress the red `Error:` echo and exit with
            // the conventional 130 code so the shell sees a clean Ctrl+C.
            if matches!(error, CompositionError::LoopInterrupted { .. }) {
                return Ok(ActiveDocumentOutcome::done(loop_result.final_exit_code));
            }
            // Rate-limit halt has its own conventional exit code
            // (`EX_TEMPFAIL` = 75) so shell wrappers can recognize a
            // transient halt and retry-after-cool-off. Render the styled
            // error block inline, then return `Ok(75)` so the outer
            // process exits with the right code.
            if matches!(error, CompositionError::LoopRateLimited { .. }) {
                return Ok(ActiveDocumentOutcome::Done(CompletedDocumentRun {
                    failed_exit_cause: emit_rate_limit_halt(&error),
                    ..CompletedDocumentRun::status(claudine::composition::LOOP_RATE_LIMITED_EXIT_CODE)
                }));
            }
            // A late-binding evaluation error surfaced by the loop engine
            // (`initialize` / `loop` gate) has no stderr renderer in the
            // lib; emit its styled block here, at the consumption boundary,
            // before returning (no further lifecycle events fire). Marks it
            // already-emitted so the outer renderer does not double-emit.
            let error = crate::output::error_walker::emit_lifecycle_evaluation_error_block(
                error,
                &wrap_terminal(),
            );
            return Err(error.enrich_supplied_frontmatter_from_source(&source, &supplied_keys, stderr_is_tty).into());
        }
        // The engine's surfaced handoff is consumed here, never dropped
        // (R1). A loop document whose `initialize`, an iteration's terminal
        // stack, or the loop gate proxies ends the source and hands the run
        // to the active-document coordinator, which reruns loop-vs-single for
        // the target (R7). It is not an extra iteration of the source loop.
        if let Some(handoff) = loop_result.handoff {
            return Ok(ActiveDocumentOutcome::Handoff(handoff));
        }
        // A `break`'s code is the process exit code only for the root
        // invocation's loop; a document looping inside a sequence step
        // records it in the summary and the run continues.
        let mut exit_code = loop_result.final_exit_code;
        if let Some(broken) = &loop_result.broken {
            use claudine::composition::lifecycle::LifecycleEmitter as _;
            claudine::composition::DefaultLifecycleEmitter.emit_info(&broken.summary(), &wrap_terminal());
            if step_scope.is_none() {
                exit_code = i32::from(broken.code);
            }
        }
        // A loop that ended without an error succeeded or was broken; either
        // way no failed pass decided its status.
        return Ok(ActiveDocumentOutcome::Done(CompletedDocumentRun {
            // A loop a `break` ended before any pass ran published nothing.
            final_output: (loop_result.iteration_count > 0).then_some(loop_result.last_output),
            ..CompletedDocumentRun::status(exit_code)
        }));
    }

    if let Some(staged) = staged {
        return run_staged_single(
            shared,
            file,
            kind,
            staged,
            entry,
            loop_prepare_options,
            &handed,
            &prep_context,
            resolved_target,
            &env_overrides,
            header_emitted,
            shared_approval_cache,
            handoff_ledger,
            system_prompt_args,
            verbose,
            startup_timings,
            prep_substages,
            compose_entry,
            step_scope,
            launch_bypass.invocation,
        );
    }

    // Canonical preparation owns the schema verdict; an adopted target defers
    // it to the harness's stabilized reread.
    let prepared = {
        let _span = match kind {
            CompositionKind::Direct => info_span!("compose_prep.prepare_direct").entered(),
            CompositionKind::Inline => info_span!("compose_prep.prepare_inline").entered(),
        };
        let options = PrepareOptions {
            pre_approved_commands: eager_approved,
            defer_schema_verdict: false,
            ..loop_prepare_options
        };
        // The eager verdict precedes the document's run: a failure fires no
        // lifecycle event.
        run_check(claudine_preflight(), LAUNCH_SCHEMA, CheckStage::BeforeRun, EntryReason::Initial, || {
            prepare_collecting_missing(kind, &source, options, entry, schema_stage, shared, &prep_context)
        })
            .map_err(|e| e.enrich_supplied_frontmatter_from_source(&source, &supplied_keys, stderr_is_tty))?
    };
    emit_dropped_optional_warnings(&prepared.dropped_optionals, &source.resolved_path, Some(&source));
    emit_compose_warnings(&prepared.warnings, prep_context.invocation.trigger_findings(), shared.silent);

    let request = build_execution_request(
        shared,
        file,
        prepared,
        resolved_target,
        system_prompt_args,
        &env_overrides,
        Some(shared_approval_cache),
        header_emitted,
        kind.mode(),
        &prep_context,
        runtime_cell(step_scope),
        handoff_ledger,
        adopted_handoff,
        step_scope,
    );

    if let Some(ref mut timings) = startup_timings {
        timings.prep_phase = compose_entry.elapsed();
        timings.prep_substages = prep_substages;
    }

    let outcome =
        execute_composition_request_inner(request, verbose, startup_timings, shared.perf)?;
    // The single route surfaces a proxy the same way the loop route surfaces its
    // handoff: the pipeline (for an `initialize` route) or the provider harness
    // (for a terminal-recovery / target-initialize-chain route) hoists it here
    // rather than adopting it in place, so the coordinator re-prepares the target
    // through the canonical launch pipeline and reruns loop-vs-single (R6/R7).
    let completed = outcome.completed();
    match outcome.handoff {
        Some(handoff) => Ok(ActiveDocumentOutcome::Handoff(handoff)),
        None => Ok(ActiveDocumentOutcome::Done(completed)),
    }
}

/// Discover and approve the template shell commands one loop iteration will
/// execute, and add them to the set it prepares with.
///
/// The iteration composes against loop state (carried values,
/// lifecycle `set`) that the document-level audit never saw, so its commands
/// are discovered through the same canonical options and state its
/// preparation uses. Iteration 1 may still prompt, as nothing has launched;
/// later iterations run mid-loop and audit deny-only, like a retry: cached and
/// whitelisted commands pass and changed bytes are refused, never assumed.
fn audit_loop_iteration_template(
    source: &ResolvedCompositionSource,
    options: &mut PrepareOptions,
    approval_options: &claudine::harness::ShellApprovalOptions,
    iteration: usize,
    mode: claudine::composition::CompositionMode,
) -> std::result::Result<(), CompositionError> {
    let frozen;
    let policy = if iteration > 1 {
        frozen = frozen_loop_approvals(approval_options);
        &frozen
    } else {
        approval_options
    };
    let approved = claudine::composition::preflight_document_shell(source, options, policy, mode)?;
    options
        .pre_approved_commands
        .get_or_insert_with(Default::default)
        .extend(approved);
    Ok(())
}

/// `approval_options` with the interactive handler removed.
fn frozen_loop_approvals(
    approval_options: &claudine::harness::ShellApprovalOptions,
) -> claudine::harness::ShellApprovalOptions {
    let mut frozen = approval_options.clone();
    frozen.approval_handler = None;
    frozen
}

/// A staged document's bootstrap read, taken and gated before its `initialize`.
struct StagedBoot {
    bootstrap: claudine::composition::BootstrapPreparation,
    /// The approvals granted so far: the bootstrap's frontmatter commands.
    approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
    approval_options: claudine::harness::ShellApprovalOptions,
}

/// Prepare a document at `stage`, collecting a missing required value once.
///
/// A `required; eager` property the document's own expression left `null` (or
/// an eager value that only the composed frontmatter can judge) is a launch gap the
/// caller may still fill interactively — exactly as the pre-prepare collector
/// does for a property absent from the raw source. One collection, one retry; a
/// denied or cancelled collection keeps the typed `MissingProperties` so the
/// non-TTY remediation renders.
fn prepare_collecting_missing(
    kind: CompositionKind,
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    entry: claudine::composition::DocumentEntryReason,
    stage: claudine::composition::SchemaStage,
    shared: &SharedComposeArgs,
    prep_context: &CompositionPrepContext,
) -> std::result::Result<PreparedComposition, CompositionError> {
    let first = kind.prepare_staged(source, options.clone(), entry, stage);
    match first {
        Err(CompositionError::MissingProperties { ref missing, .. })
            if resolve_interactive_options(shared.silent).allowed()
                && missing.iter().all(|p| p.interactive_shape.is_some()) =>
        {
            match collect_missing_values(missing) {
                Ok(collected) if !collected.is_empty() => {
                    let mut merged = options
                        .set_overrides
                        .as_ref()
                        .and_then(serde_json::Value::as_object)
                        .cloned()
                        .unwrap_or_default();
                    // Collected values were typed in the launch area; the values
                    // already supplied keep the origin they were captured with.
                    let mut records = options.caller_input_records.clone();
                    records.extend(
                        claudine::composition::CallerInputLayers::from_caller_overrides(
                            Some(serde_json::Value::Object(collected.clone())),
                            prep_context.invocation.launch_file_resolution_context().clone(),
                        )
                        .caller_input_records,
                    );
                    merged.extend(collected);
                    let merged = serde_json::Value::Object(merged);
                    kind.prepare_staged(
                        source,
                        PrepareOptions {
                            set_overrides: Some(merged),
                            caller_input_records: records,
                            ..options
                        },
                        entry,
                        stage,
                    )
                }
                _ => first,
            }
        }
        other => other,
    }
}

/// Run a staged, non-looping document: its `initialize`, the stabilized
/// reread, and then the pipeline under the guard that emitted `initialize`.
///
/// Mirrors the loop route, whose engine emits `initialize` before iteration 1
/// composes: the `PreparedComposition` the pipeline receives is always the
/// post-`initialize` read, and the pipeline never routes `initialize` again.
#[allow(clippy::too_many_arguments)]
fn run_staged_single(
    shared: &SharedComposeArgs,
    file: String,
    kind: CompositionKind,
    staged: StagedBoot,
    entry: claudine::composition::DocumentEntryReason,
    options: PrepareOptions,
    handed: &HandedInputs,
    prep_context: &CompositionPrepContext,
    resolved_target: Option<ResolvedExecutionTarget>,
    env_overrides: &BTreeMap<String, String>,
    header_emitted: bool,
    shared_approval_cache: SharedApprovalCache,
    handoff_ledger: SharedRunLedger,
    system_prompt_args: &SystemPromptArgs,
    verbose: u8,
    mut startup_timings: Option<crate::perf::StartupTimings>,
    prep_substages: Vec<crate::perf::SubstageTiming>,
    compose_entry: std::time::Instant,
    step_scope: Option<&StepScope>,
    // The invocation's bypass request: the body audit below runs before the
    // document's final frontmatter read decides its own.
    provider_bypass_requested: bool,
) -> Result<ActiveDocumentOutcome> {
    let StagedBoot {
        bootstrap,
        approved,
        approval_options,
    } = staged;
    let repo_root = prep_context.source_repo_root.as_deref();
    let launch_area = prep_context.launch_workspace.launch_cwd.as_path();
    let runtime = staged_boot::StagedLifecycleRuntime::new(
        &bootstrap,
        env_overrides,
        repo_root,
        claudine::invocation_context::lifecycle_mutation_root(
            Some(&prep_context.invocation),
            &options.file_resolution_context,
        )?,
    );
    let term = wrap_terminal();
    let emitter = DefaultLifecycleEmitter;
    let lifecycle_ctx = LifecycleRuntimeContext {
        settings: &runtime.settings,
        messaging: &runtime.messaging,
        term: &term,
        source_path: &bootstrap.resolved_path,
        repo_root,
        launch_area: Some(launch_area),
        context: Some(&runtime.context),
    };
    let mut guard =
        claudine::composition::LifecycleRunGuard::new(&bootstrap.lifecycle, &lifecycle_ctx, &emitter);
    let document = staged_boot::StagedDocument {
        bootstrap: &bootstrap,
        settings: &runtime.settings,
        messaging: &runtime.messaging,
        effect_engine: &runtime.effect_engine,
        context: &runtime.context,
        emitter: &emitter,
        term: &term,
        repo_root,
        launch_area,
        // Same precedence as `prepare_document`: the epoch's authority when
        // the document has one, else the invocation's, else fail closed.
        current: options
            .document_epoch
            .as_ref()
            .map(claudine::invocation_context::DocumentEpoch::current_authority)
            .or_else(|| {
                options
                    .invocation_context
                    .as_ref()
                    .map(claudine::invocation_context::InvocationContext::current_authority)
            }),
        document_start: std::time::Instant::now(),
    };

    // Eager resolution returns no target only for a dry run, which never stages.
    let Some(provider) = resolved_target.as_ref().map(|target| target.provider) else {
        return Err(eyre!(
            "a staged boot requires the execution target resolved for its live run"
        ));
    };
    match staged_boot::route_staged_initialize(
        &mut guard,
        &document,
        prep_context.launch_workspace.child_cwd.as_path(),
        provider,
        &handoff_ledger,
    )? {
        staged_boot::StagedInitialize::Skipped => return Ok(ActiveDocumentOutcome::done(0)),
        staged_boot::StagedInitialize::Cancelled => {
            return Ok(ActiveDocumentOutcome::done(USER_INTERRUPT_EXIT_CODE));
        }
        staged_boot::StagedInitialize::Handoff(handoff) => {
            return Ok(ActiveDocumentOutcome::Handoff(handoff));
        }
        staged_boot::StagedInitialize::Proceed => {}
    }

    let prepared = {
        let _span = match kind {
            CompositionKind::Direct => info_span!("compose_prep.prepare_direct").entered(),
            CompositionKind::Inline => info_span!("compose_prep.prepare_inline").entered(),
        };
        // The reread extends the context `initialize` ran with, including the
        // groups the bootstrap runtime added for its effective frontmatter.
        let options = PrepareOptions {
            prepared_context: Some(runtime.context.clone()),
            ..options
        };
        run_check(claudine_preflight(), LAUNCH_SCHEMA, CheckStage::InRun, EntryReason::Initial, || {
            staged_boot::reread_and_audit(
                &bootstrap.resolved_path,
                &file,
                options,
                approved,
                &approval_options,
                kind.mode(),
            )
            .and_then(|(fresh, options)| {
                prepare_collecting_missing(
                    kind,
                    &fresh,
                    options,
                    entry,
                    claudine::composition::SchemaStage::Validate,
                    shared,
                    prep_context,
                )
            })
        })
    };
    if staged_boot::cancel_staged_before_start(&mut guard, &document) {
        return Ok(ActiveDocumentOutcome::done(USER_INTERRUPT_EXIT_CODE));
    }
    let prepared = prepared
        .map_err(|error| {
            let supplied = handed.supplied_keys();
            let error = crate::commands::wrap::mark_provider_bypass(provider_bypass_requested, &approval_options, error);
            staged_boot::route_stabilized_failure(&mut guard, &document, error, &supplied)
        })?;
    // The document an `initialize` may have rewritten names the file alone.
    emit_dropped_optional_warnings(&prepared.dropped_optionals, &bootstrap.resolved_path, None);
    emit_compose_warnings(&prepared.warnings, prep_context.invocation.trigger_findings(), shared.silent);
    staged_boot::install_prepared_lifecycle(
        &mut guard,
        prepared.lifecycle.clone(),
        prepared_lifecycle_context(&prepared, env_overrides),
        prepared.document_epoch.as_ref(),
        Some(&prep_context.invocation),
    );

    let request = build_execution_request(
        shared,
        file,
        prepared,
        resolved_target,
        system_prompt_args,
        env_overrides,
        Some(shared_approval_cache),
        header_emitted,
        kind.mode(),
        prep_context,
        runtime_cell(step_scope),
        handoff_ledger,
        None,
        step_scope,
    );
    // The prep window closes here, after `initialize`, the stabilized reread,
    // and the composition it measures, exactly as on the ordinary route: the
    // report nests this composition beneath `prep phase` (RC-2), so a window
    // closed before `initialize` would hold a child that outlasts it.
    if let Some(ref mut timings) = startup_timings {
        timings.prep_phase = compose_entry.elapsed();
        timings.prep_substages = prep_substages;
    }
    let outcome = execute_staged_composition(
        request,
        verbose,
        startup_timings,
        shared.perf,
        &mut guard,
    )?;
    let completed = outcome.completed();
    match outcome.handoff {
        Some(handoff) => Ok(ActiveDocumentOutcome::Handoff(handoff)),
        None => Ok(ActiveDocumentOutcome::Done(completed)),
    }
}

#[cfg(test)]
mod tests;
