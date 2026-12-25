//! The staged boot a live document takes when it authors `initialize`.
//!
//! `initialize` may create the very files the document's body includes, so no
//! body dependency may be dereferenced before it runs. The command coordinator
//! (`compose/prep.rs`) therefore boots such a document in order:
//!
//! 1. the **bootstrap read** — frontmatter and lifecycle surface only
//!    ([`bootstrap_document`]);
//! 2. reject initialization shell actions and bootstrap shell expansion;
//! 3. `initialize`, through the pipeline's ordinary initialize route
//!    ([`route_staged_initialize`]);
//! 4. the **stabilized reread** — a fresh read of the document `initialize`
//!    left on disk, with the caller's layers, overlay, and epoch reapplied
//!    ([`reread_and_audit`]);
//! 5. the full body audit and canonical preparation.
//!
//! Only then is a `PreparedComposition` built and handed to the pipeline. A
//! document without `initialize` keeps its eager preparation.

// `CompositionError` is intentionally large (it carries frontmatter excerpts);
// the composition execution path returns it and opts out of the
// `result_large_err` lint the same way (see `harness_orch/prompt.rs`).
#![allow(clippy::result_large_err)]

use claudine::composition::LifecycleErrorInfoExt;
use std::collections::{BTreeMap, HashSet};
use std::io::IsTerminal;
use std::path::Path;
use std::time::Instant;

use biscuit_terminal::terminal::Terminal;
use claudine::composition::lifecycle::{
    DefaultLifecycleEmitter, LifecycleConfig, LifecycleRunGuard, LifecycleSignal,
};
use claudine::composition::lifecycle_executor::{StackExecutionContext, SystemShellRunner};
use claudine::composition::{
    BootstrapPreparation, BootstrapRequest, CompositionError, CompositionMode,
    DocumentEntryReason, DocumentTransition, LifecycleErrorInfo, PrepareOptions,
    ResolvedCompositionSource, SharedRunLedger, SurfacedHandoff,
};
use claudine::invocation_context::{DocumentEpoch, InvocationContext};
use claudine::provider::Provider;
use color_eyre::eyre::Result;
use darkmatter::effects::EffectEngine;
use darkmatter::markdown::compose::{ComposeContext, ContextRequirements};

use super::pipeline::{
    CompositionPhaseResult, InitializeCatchSurface, commit_initialize_proxy, route_initialize,
};
use super::preflight::PreflightBlockedOutcome;

/// Whether a document authors `initialize` — the one predicate that selects the
/// staged boot, and the deferral of its schema verdict to the stabilized reread.
///
/// R4 puts `initialize` before body discovery and schema validation precisely
/// so a document can create an included file or add or repair a schema
/// property from its own bootstrap. A document that declares no `initialize`
/// has nothing to wait for and is read and judged eagerly.
///
/// Keyed on the *authored* key, not on the parsed lifecycle: a malformed or
/// empty `initialize:` must still stage, because the lifecycle parse that
/// rejects it belongs to the bootstrap read, and something downstream owes the
/// verdict.
pub(crate) fn authors_initialize(source: &ResolvedCompositionSource) -> bool {
    source
        .markdown
        .frontmatter()
        .as_map()
        .contains_key("initialize")
}

/// Take a shell-free bootstrap read. The empty approval set is extended only
/// by the stabilized reread after initialization.
///
/// ## Errors
///
/// A forbidden frontmatter expansion or `initialize` shell action, or a frontmatter-side
/// preparation failure. None of these is routed through the document's own
/// catch stacks: they happen before its lifecycle is installed.
pub(crate) fn bootstrap_document(
    source: &ResolvedCompositionSource,
    mode: CompositionMode,
    entry: DocumentEntryReason,
    mut options: PrepareOptions,
    approval_options: &claudine::harness::ShellApprovalOptions,
) -> Result<(BootstrapPreparation, darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals), CompositionError> {
    let approved =
        claudine::composition::preflight_bootstrap_shell(source, &options, approval_options)?;
    options.pre_approved_commands = Some(approved.clone());
    let bootstrap = claudine::composition::prepare_bootstrap(BootstrapRequest {
        entry,
        mode,
        source,
        options,
    })?;
    Ok((bootstrap, approved))
}

/// The lifecycle bindings a staged document's `initialize` runs against.
pub(crate) struct StagedLifecycleRuntime {
    pub settings: claudine::events::GlobalSettings,
    pub messaging: claudine::messaging::RuntimeMessagingSettings,
    pub effect_engine: EffectEngine,
    /// The document epoch's snapshot, extended for the groups the effective
    /// frontmatter names, with the target identity overrides applied.
    pub context: ComposeContext,
}

impl StagedLifecycleRuntime {
    pub(crate) fn new(
        bootstrap: &BootstrapPreparation,
        env_overrides: &BTreeMap<String, String>,
        repo_root: Option<&Path>,
        mutation_root: &Path,
    ) -> Self {
        let (settings, messaging) = lifecycle_settings(&bootstrap.lifecycle, repo_root);
        // `mutation_root` is the caller's launch-scope root, not `repo_root`
        // (the prompt's repository): lifecycle writes belong to the project
        // being worked on.
        let effect_engine = EffectEngine::builder()
            .mutation_root(mutation_root)
            .auto_rehash(false)
            .build();
        let mut context = bootstrap.compose_context.clone();
        if let Some(epoch) = bootstrap.document_epoch.as_ref() {
            epoch.record_prepared_context_consumer(
                claudine::invocation_context::PreparedContextConsumer::Lifecycle,
            );
            epoch.extend_launch_context(
                &mut context,
                &ContextRequirements::for_frontmatter([&bootstrap.effective_frontmatter]),
            );
        }
        for (key, value) in env_overrides {
            context.env_mut().insert(key.clone(), value.clone());
        }
        // The bootstrap walk, before `initialize` fires: initialization may
        // change these phrases, and the stabilized reread submits again.
        if let Some(epoch) = bootstrap.document_epoch.as_ref() {
            claudine::composition::lifecycle::prewarm::collect_and_submit(
                epoch.prewarm(),
                &settings,
                &bootstrap.lifecycle,
                || {
                    claudine::composition::lifecycle::prewarm::PrewarmInputs::captured(
                        &bootstrap.effective_frontmatter,
                        context.clone(),
                    )
                },
            );
        }
        Self {
            settings,
            messaging,
            effect_engine,
            context,
        }
    }
}

/// Install a completed preparation's lifecycle actions and the context they
/// were prepared against on `guard`, together.
///
/// The guard's event ledger is untouched, so an event that already fired
/// (`initialize`) does not fire again. Lifecycle use is recorded on `epoch`,
/// else on `invocation`. Every route that replaces a document's actions —
/// the command's staged reread, a later loop pass, the harness's stabilized
/// reread, and a retry or resume — installs through here, so an event never
/// renders the new actions against the context of an earlier read.
pub(crate) fn install_prepared_lifecycle(
    guard: &mut LifecycleRunGuard<'_>,
    config: LifecycleConfig,
    context: ComposeContext,
    epoch: Option<&DocumentEpoch>,
    invocation: Option<&InvocationContext>,
) {
    guard.set_config(config);
    guard.set_run_prepared_context(context);
    match (epoch, invocation) {
        (Some(epoch), _) => epoch.record_prepared_context_consumer(
            claudine::invocation_context::PreparedContextConsumer::Lifecycle,
        ),
        (None, Some(invocation)) => invocation.record_prepared_context_consumer(
            claudine::invocation_context::PreparedContextConsumer::Lifecycle,
        ),
        (None, None) => {}
    }
}

/// The user/repo lifecycle settings, loaded only when the document configures
/// lifecycle notifications at all.
pub(crate) fn lifecycle_settings(
    lifecycle: &LifecycleConfig,
    repo_root: Option<&Path>,
) -> (
    claudine::events::GlobalSettings,
    claudine::messaging::RuntimeMessagingSettings,
) {
    let unconfigured = || {
        (
            claudine::events::GlobalSettings::default(),
            claudine::messaging::RuntimeMessagingSettings {
                user: None,
                repo: None,
            },
        )
    };
    if lifecycle.is_empty() {
        return unconfigured();
    }
    match claudine::dispatch::loader::load_claudine_config(None, repo_root) {
        Ok(config) => (
            claudine::dispatch::loader::bridge_tts_settings(&config),
            claudine::dispatch::loader::bridge_messaging_settings(&config),
        ),
        Err(_) => unconfigured(),
    }
}

/// Where a staged document runs its `initialize` and catches its failures.
pub(crate) struct StagedDocument<'a> {
    pub bootstrap: &'a BootstrapPreparation,
    pub settings: &'a claudine::events::GlobalSettings,
    pub messaging: &'a claudine::messaging::RuntimeMessagingSettings,
    pub effect_engine: &'a EffectEngine,
    pub context: &'a ComposeContext,
    pub emitter: &'a DefaultLifecycleEmitter,
    pub term: &'a Terminal,
    pub repo_root: Option<&'a Path>,
    pub launch_area: &'a Path,
    /// The invocation's refresh authority for the lazy `current` root, resolved
    /// once by the caller; `None` when there is no invocation, so every
    /// `current.*` read in the staged boot fails closed.
    pub current: Option<darkmatter::markdown::compose::CurrentAuthority>,
    pub document_start: Instant,
}

impl StagedDocument<'_> {
    fn catch_surface<'s>(
        &'s self,
        frontmatter: &'s darkmatter::markdown::compose::SharedFrontmatter,
    ) -> InitializeCatchSurface<'s> {
        InitializeCatchSurface {
            effect_engine: self.effect_engine,
            emitter: self.emitter,
            settings: self.settings,
            messaging: self.messaging,
            term: self.term,
            source_path: &self.bootstrap.resolved_path,
            repo_root: self.repo_root,
            launch_area: self.launch_area,
            context: self.context,
            file_resolution_context: &self.bootstrap.input_layers.file_resolution_context,
            current: self.current.clone(),
            frontmatter,
            document_start: self.document_start,
            sender: Some(claudine::composition::CallSender::from_bootstrap(self.bootstrap)),
        }
    }
}

/// What a staged document's `initialize` decided.
pub(crate) enum StagedInitialize {
    /// Continue to the stabilized reread.
    Proceed,
    /// A clean `skip`: the run ends successfully with no further events.
    Skipped,
    /// Initialization entered, then cancellation completed its terminal cleanup.
    Cancelled,
    /// A proxy, already committed against the invocation ledger.
    Handoff(SurfacedHandoff),
}

/// Emit a staged document's `initialize` through the pipeline's initialize
/// route and commit a proxy it selects.
///
/// `initialize` runs with the process CWD at `child_cwd`, where the pipeline
/// route runs it, and the launch area is restored afterwards so the stabilized
/// reread is anchored exactly like the bootstrap read.
///
/// ## Errors
///
/// An `initialize` `error`, evaluation error, setup-phase recovery refusal, or a
/// refused proxy hop, each surfaced with the pipeline route's semantics.
pub(crate) fn route_staged_initialize(
    guard: &mut LifecycleRunGuard<'_>,
    document: &StagedDocument<'_>,
    child_cwd: &Path,
    provider: Provider,
    ledger: &SharedRunLedger,
) -> Result<StagedInitialize> {
    let empty = serde_json::Map::new();
    let frontmatter = document
        .bootstrap
        .effective_frontmatter
        .as_object()
        .unwrap_or(&empty);
    let frontmatter_view = darkmatter::markdown::compose::SharedFrontmatter::from(frontmatter.clone())
        .with_bindings(document.bootstrap.file_values.clone());
    let surface = document.catch_surface(&frontmatter_view);
    let timing = claudine::composition::lifecycle_context::LifecycleTiming::from_instants(
        document.document_start,
        None,
        Instant::now(),
    );
    let sender = claudine::composition::CallSender::from_bootstrap(document.bootstrap);
    // Holds the event's own writes, so a `proxy` it ends with hands them on.
    let live = std::sync::Mutex::new(frontmatter_view.clone());
    // Records which document made each `set`, so a value rewritten unchanged
    // is handed on as this document's. It ends with the event.
    let writes = claudine::composition::RuntimeState::new();
    let init_ctx = StackExecutionContext {
        sender: Some(&sender),
        seq: None,
        signal: LifecycleSignal::Initialize,
        scope: None,
        frontmatter: &frontmatter_view,
        live_frontmatter: Some(&live),
        runtime_state: Some(&writes),
        err: None,
        timing: Some(&timing),
        current: document
            .current
            .as_ref()
            .map(darkmatter::markdown::compose::CurrentAuthority::memoized),
        group: None,
        loop_values: None,
        base_dir: surface.source_path.parent().or(document.repo_root),
        ctx_base_dir: Some(document.launch_area),
        prepared_context: Some(surface.context),
        file_resolution_context: surface.file_resolution_context,
        effect_engine: surface.effect_engine,
        shell_runner: &SystemShellRunner,
        emitter: document.emitter,
        term: document.term,
        source_path: surface.source_path,
        repo_root: document.repo_root,
        messaging: surface.messaging,
        settings: surface.settings,
    };

    super::switch_process_cwd(child_cwd)?;
    let routed = route_initialize(
        guard,
        &init_ctx,
        surface.source_path,
        provider,
        document.term,
    );
    let _ = std::env::set_current_dir(document.launch_area);
    match routed {
        CompositionPhaseResult::Proceed(DocumentTransition::Proxy(request)) => Ok(
            StagedInitialize::Handoff(commit_initialize_proxy(
                guard, ledger, request, &surface,
            )?),
        ),
        CompositionPhaseResult::Proceed(_) => Ok(StagedInitialize::Proceed),
        CompositionPhaseResult::Completed(outcome) if outcome.exit_code == 130 => {
            Ok(StagedInitialize::Cancelled)
        }
        CompositionPhaseResult::Completed(_) => Ok(StagedInitialize::Skipped),
        CompositionPhaseResult::Blocked(error) | CompositionPhaseResult::Failed(error) => {
            Err(error)
        }
    }
}

/// Catch cancellation before a stabilized-read error can dispatch recovery.
pub(crate) fn cancel_staged_before_start(
    guard: &mut LifecycleRunGuard<'_>,
    document: &StagedDocument<'_>,
) -> bool {
    let empty = serde_json::Map::new();
    let frontmatter = document
        .bootstrap
        .effective_frontmatter
        .as_object()
        .unwrap_or(&empty);
    let frontmatter_view = darkmatter::markdown::compose::SharedFrontmatter::from(frontmatter.clone())
        .with_bindings(document.bootstrap.file_values.clone());
    let timing = claudine::composition::lifecycle_context::LifecycleTiming::from_instants(
        document.document_start,
        None,
        Instant::now(),
    );
    let sender = claudine::composition::CallSender::from_bootstrap(document.bootstrap);
    let context = StackExecutionContext { sender: Some(&sender),
        seq: None,
        signal: LifecycleSignal::Initialize,
        scope: None,
        frontmatter: &frontmatter_view,
        live_frontmatter: None,
        runtime_state: None,
        err: None,
        timing: Some(&timing),
        current: document
            .current
            .as_ref()
            .map(darkmatter::markdown::compose::CurrentAuthority::memoized),
        group: None,
        loop_values: None,
        base_dir: document.bootstrap.resolved_path.parent().or(document.repo_root),
        ctx_base_dir: Some(document.launch_area),
        prepared_context: Some(document.context),
        file_resolution_context: &document.bootstrap.input_layers.file_resolution_context,
        effect_engine: document.effect_engine,
        shell_runner: &SystemShellRunner,
        emitter: document.emitter,
        term: document.term,
        source_path: &document.bootstrap.resolved_path,
        repo_root: document.repo_root,
        messaging: document.messaging,
        settings: document.settings,
    };

    super::pipeline::cancel_before_start(guard, &context)
}

/// The stabilized reread: read the document `initialize` left on disk and run
/// the full body audit against it.
///
/// `options` are the options the bootstrap read was assembled from — caller
/// layers, file-resolution context, epoch, and snapshot — so nothing is
/// recaptured: the document environment the epoch's invocation view entered
/// before the bootstrap is the one the reread reads. The retained snapshot is only extended for context groups the
/// rewritten document newly names. Approvals accumulate: `approved` (from the
/// bootstrap) plus every command the body audit approves.
///
/// ## Errors
///
/// A load failure or a body shell denial. A body dependency that is still
/// missing is not an error here; canonical preparation reports it with its
/// typed compose diagnostic.
pub(crate) fn reread_and_audit(
    path: &Path,
    original_ref: &str,
    mut options: PrepareOptions,
    approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
    approval_options: &claudine::harness::ShellApprovalOptions,
    mode: claudine::composition::CompositionMode,
) -> Result<(ResolvedCompositionSource, PrepareOptions), CompositionError> {
    let source = crate::commands::wrap::load_document(path, original_ref)?;
    extend_epoch_context(&mut options, &source);
    // This read owns the verdict the bootstrap withheld.
    options.defer_schema_verdict = false;
    options.pre_approved_commands = Some(approved);
    let body_approved =
        claudine::composition::preflight_document_shell(&source, &options, approval_options, mode)?;
    if let Some(set) = options.pre_approved_commands.as_mut() {
        set.extend(body_approved);
    }
    Ok((source, options))
}

fn extend_epoch_context(options: &mut PrepareOptions, source: &ResolvedCompositionSource) {
    let requirements = ContextRequirements::for_document(&source.markdown);
    let epoch: Option<&DocumentEpoch> = options.document_epoch.as_ref();
    if let (Some(context), Some(epoch)) = (options.prepared_context.as_mut(), epoch) {
        epoch.extend_launch_context(context, &requirements);
        for (key, value) in &options.env_overrides {
            context.env_mut().insert(key.clone(), value.clone());
        }
    }
}

/// Route a stabilized-reread failure through the staged document's own
/// `blocked`/`finalize`, exactly once, and return the diagnostic to surface.
///
/// From `initialize` on the document owns the run, so a body dependency that
/// is still missing, a body shell denial, or a schema verdict is an ordinary
/// blocked attempt. Cancellation completes cleanup before catch routing; otherwise
/// a catch stack's evaluation error outranks the cause.
pub(crate) fn route_stabilized_failure(
    guard: &mut LifecycleRunGuard<'_>,
    document: &StagedDocument<'_>,
    error: CompositionError,
    // Keys layered over the document beyond its caller layers (a
    // `proxy.with` overlay), whose lines no excerpt shows.
    overlaid: &std::collections::BTreeSet<String>,
) -> CompositionError {
    if cancel_staged_before_start(guard, document) {
        return error;
    }
    let empty = serde_json::Map::new();
    let frontmatter = document
        .bootstrap
        .effective_frontmatter
        .as_object()
        .unwrap_or(&empty);
    let error = error.capture_user_event();
    let mut info = LifecycleErrorInfo::from_composition_error(&error);
    let stderr_is_tty = std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();
    let text = std::fs::read_to_string(&document.bootstrap.resolved_path).unwrap_or_default();
    let mut supplied = document.bootstrap.input_layers.supplied_keys();
    supplied.extend(overlaid.iter().cloned());
    // The record's classification reads the unwrapped variant, so the text
    // is attached after it; the handlers still read the located event.
    let error = error.enrich_supplied_frontmatter(&text, &supplied, stderr_is_tty);
    if let Some(located) = error.located_user_event_occurrence() {
        info.event = located.into();
    }
    let frontmatter_view = darkmatter::markdown::compose::SharedFrontmatter::from(frontmatter.clone())
        .with_bindings(document.bootstrap.file_values.clone());
    match document.catch_surface(&frontmatter_view).route_blocked(guard, info) {
        PreflightBlockedOutcome::EvaluationError(evaluation) => evaluation,
        PreflightBlockedOutcome::Control(_) => error,
    }
}
