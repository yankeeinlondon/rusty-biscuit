//! Just-in-time step composition.
//!
//! One step composes at its turn, not up front. That is the whole point of this
//! module: [`compose_step`] re-reads nothing itself, but it is handed a *live*
//! source by the executor and layers the runtime state as it stands at that
//! moment, so an earlier step's inline-compose write-back, an agent's mid-run
//! frontmatter edit, and every accumulated `set` are all visible.
//!
//! The sequence-wide validation pass ([`super::phase1c`]) calls the same
//! function against the initial source and an empty runtime cell. Sharing one
//! option builder preserves the approval context; validation probes disable
//! shell stages and execution proves membership in their approval set.
//! Only the live preparation delivers composition warnings; a validation
//! probe's speculative reads never deliver them.
//!
//! What is *not* re-derived at a step boundary: the step list itself. Dynamic
//! sources snapshot once during static preflight (spec → *Phase 1 — Static
//! Preflight*), so a `sequence: $(ls)` that would enumerate differently mid-run
//! does not change the plan under execution.

use claudine::composition::preflight::checks::{LIFECYCLE_SHELL_AUDIT, claudine_preflight, run_check};
use darkmatter::lifecycle::preflight::CheckStage;
use darkmatter::lifecycle::run::EntryReason;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use claudine::composition::{
    self, CompositionError, LayeredOverrides, PrepareOptions, PreparedComposition,
    ResolvedCompositionSource, ResolvedExecutionTarget, SequencePlan,
};
use serde_json::Value;

use crate::commands::compose::SharedComposeArgs;
use crate::commands::schema_interactive::emit_dropped_optional_warnings;

/// The per-invocation inputs every step composition shares.
#[derive(Clone)]
pub(super) struct StepComposeContext<'a> {
    pub(super) lifecycle_group: Option<serde_json::Map<String, Value>>,
    /// The barrier's launch context; reusing its epoch must not recapture it.
    pub(super) prepared_context: Option<darkmatter::markdown::compose::ComposeContext>,
    /// A prompt task reuses the epoch its passive entry barrier captured.
    pub(super) document_epoch: Option<claudine::invocation_context::DocumentEpoch>,
    pub(super) model_identity: Option<String>,
    /// Repo root of the document being composed.
    pub(super) source_repo_root: Option<&'a Path>,
    /// Working directory `::shell` expansions run in.
    pub(super) child_cwd: &'a Path,
    /// Launch-area metadata retained for file-reference diagnostics.
    pub(super) launch_area: Option<&'a Path>,
    pub(super) shared: &'a SharedComposeArgs,
    /// Shared across steps so "allow once" holds for the whole run.
    pub(super) approval_cache: composition::SharedApprovalCache,
    /// `true` when the sequence document carries a string `prompt:`, making
    /// every step an inline composition that rewrites the body on disk.
    pub(super) inline_mode: bool,
    /// File-resolution context of the document being composed, under that
    /// document's environment: the launch document's during validation, a
    /// step's own at its turn.
    pub(super) file_resolution_context: &'a biscuit_file::FileResolutionContext,
    /// Immutable CLI caller values, kept separate from task and runtime layers.
    pub(super) data_defaults: darkmatter::markdown::compose::CallerInputRecords,
    /// The calling scope's live state a called document inherits beneath its
    /// own frontmatter, and the tier of each override above it.
    pub(super) inherited: Option<composition::InheritedInputs>,
    pub(super) value_tiers: BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
    pub(super) caller_input_records: &'a darkmatter::markdown::compose::CallerInputRecords,
    /// The view of the document being composed; its environment is the one
    /// every epoch opened from it reads.
    pub(super) invocation: &'a claudine::invocation_context::InvocationContext,
    /// The composition run a step's documents join: the sequence document
    /// composed for the step, its task, and the task's prompt document are
    /// one run. `None` opens a new run per preparation.
    pub(super) run_evidence: Option<&'a claudine::invocation_context::RunEvidence>,
    /// Validation probes discover commands without executing them.
    pub(super) validation_probe: bool,
    pub(super) document_shell_values: Option<darkmatter::markdown::compose::shell_expansion::template::DocumentShellValues>,
    /// Approval-time position and inputs preserved at each execution.
    pub(super) deferred_shell_roots: darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots,
    /// The lifecycle `shell` call bytes approval resolved for this
    /// occurrence, run instead of a re-evaluation; `None` outside one.
    pub(super) shell_call_stamps: Option<Vec<(String, String)>>,
    /// The `loop` values of the innermost looping container around the
    /// document; `None` outside every loop.
    pub(super) loop_values: Option<claudine::composition::LoopAmbient>,
}

impl<'ctx> StepComposeContext<'ctx> {
    /// The same context for a referenced document, whose own frontmatter — not
    /// the sequence's — decides whether composing it rewrites its body.
    pub(super) fn for_referenced_document<'a>(
        &'a self,
        inline_mode: bool,
        source_context: &'a claudine::invocation_context::SourceContext,
    ) -> StepComposeContext<'a>
    where
        'ctx: 'a,
    {
        StepComposeContext {
            inline_mode,
            model_identity: None,
            source_repo_root: source_context.repository_root(),
            file_resolution_context: source_context.file_resolution_context(),
            ..self.clone()
        }
    }
}

/// One step's composed document, plus the approvals its composition contributed.
pub(super) struct StepComposition {
    pub(super) prepared: PreparedComposition,
    /// `approved` plus every command this step's template and lifecycle
    /// discovery added, so the next step inherits them.
    pub(super) approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
}

/// Fold user setters and runtime mutations over the live document's frontmatter.
/// The step's `seq` binding travels separately from those frontmatter layers.
/// Passing `runtime: None` yields the initial view with empty `seq.outputs`
/// and no mutations, used by validation.
pub(super) fn step_set_overrides(
    plan: &SequencePlan,
    step_index: usize,
    user_setters: Option<&Value>,
    runtime: Option<&composition::RuntimeSnapshot>,
) -> LayeredOverrides {
    let overlay = reserved_overlay(plan, step_index);
    composition::layered_set_overrides(
        LayeredOverrides::authored(user_setters),
        runtime,
        Some(&overlay),
    )
}

/// This step's lexical `seq` payload, without any frontmatter layers.
///
/// A task executor folds its own frontmatter inputs and binds this separate
/// lexical value without admitting it as a caller input.
pub(super) fn reserved_overlay(plan: &SequencePlan, step_index: usize) -> Value {
    composition::sequence::build_step_overlay(plan, step_index).as_set_overrides(None)
}

/// The environment a step's composition and child process see.
pub(super) fn step_env_overrides(
    effective_fail_fast: bool,
    shared: &SharedComposeArgs,
    target: Option<&ResolvedExecutionTarget>,
) -> BTreeMap<String, String> {
    let mut env = step_owned_env(effective_fail_fast);
    // A step without a target leaves `AGENT` unset, so `{{env.AGENT}}`
    // resolves empty.
    if let Some(target) = target {
        env.insert("AGENT".to_string(), target.provider.as_slug().to_string());
        if let Some(model) = &target.model
            && !matches!(target.model_reason, composition::ModelResolutionReason::ConfiguredDefault(_))
        {
            env.insert("MODEL".to_string(), model.clone());
        }
    }
    env.insert("YOLO".to_string(), shared.yolo.to_string());
    env
}

/// The part of [`step_env_overrides`] that belongs to the step rather than to
/// the document it runs, so a proxy target inside the step keeps it while
/// installing its own `AGENT`/`MODEL`/`YOLO`.
pub(super) fn step_owned_env(_effective_fail_fast: bool) -> BTreeMap<String, String> {
    BTreeMap::new()
}

/// Validate and compose one step against `source`, approving only during the
/// sequence-wide passive validation probe.
///
/// ## Errors
///
/// Every failure is a typed [`CompositionError`]. The caller decides what it
/// means: the sequence-wide validation pass aggregates
/// [`CompositionError::MissingProperties`] across steps and aborts on anything
/// else. During execution, a step failure enters the enclosing container's
/// failure lifecycle; an unhandled failure stops the sequence.
#[allow(clippy::result_large_err)]
///
/// `allow_empty_body` is set by a step that declares an executable: it runs its
/// task instead of the document body, so a bodyless source — the shape a
/// directly invoked `kind: sequence` YAML file always has — is legal there and
/// only there.
pub(super) fn compose_step(
    source: &ResolvedCompositionSource,
    ctx: &StepComposeContext<'_>,
    set_overrides: &LayeredOverrides,
    env_overrides: &BTreeMap<String, String>,
    approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
    allow_empty_body: bool,
) -> Result<StepComposition, CompositionError> {
    compose_step_selecting(source, ctx, set_overrides, env_overrides, approved, allow_empty_body, None, false)
}

/// Chooses the launch identity's environment (`AGENT`/`MODEL`) from a
/// document's effective selection hints; see [`compose_step_selecting`].
pub(super) type IdentitySelector<'s> = dyn Fn(
        &composition::EffectiveSelectionHints,
    ) -> Result<composition::ResolvedIdentity, CompositionError>
    + 's;

/// [`compose_step`], with the identity the document launches under resolved
/// before its body renders, so the body's `env.AGENT`/`env.MODEL` name what
/// the launch selects. `select` returns the environment the composition uses
/// in place of `env_overrides`, with `YOLO` set to the bypass the read hints
/// request ([`composition::EffectiveSelectionHints::yolo_enabled`]). It runs
/// twice, on the same inputs:
///
/// - on a frontmatter-only, shell-free read
///   ([`composition::read_selection_hints`]), so frontmatter values that read
///   `env.AGENT`/`env.MODEL` see the selection too; that read decides nothing
///   when a hint waits on a frontmatter `$( … )`;
/// - inside the one full preparation, on the frontmatter every command has
///   resolved, before the body renders
///   ([`composition::ResolvedIdentitySelector`]). This is what the body reads.
///
/// A validation probe never selects.
///
/// `runs_initialize` is set for a document whose own `initialize` the launch
/// fires (a prompt task's document, not a body step's masked one). That event
/// may rewrite the document on disk, so this read withholds its schema
/// verdict and the harness owes the stabilized reread after `initialize`,
/// which judges, delivers, and admits what the file then holds, as
/// `compose` of the same document does.
///
/// ## Errors
///
/// As [`compose_step`], plus `select`'s.
#[allow(clippy::result_large_err, clippy::too_many_arguments)]
pub(super) fn compose_step_selecting(
    source: &ResolvedCompositionSource,
    ctx: &StepComposeContext<'_>,
    set_overrides: &LayeredOverrides,
    env_overrides: &BTreeMap<String, String>,
    approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
    allow_empty_body: bool,
    select: Option<&IdentitySelector<'_>>,
    runs_initialize: bool,
) -> Result<StepComposition, CompositionError> {
    // Schema pre-validation before the shell pass. A step whose effective
    // frontmatter is missing required values must report that rather than let
    // Darkmatter's compose surface a raw `SchemaValidationFailed`, which would
    // hide the property names the caller needs to collect or report. A
    // `$schema` template resolves through the session the step's composition
    // then takes.
    let slot_session = super::super::launch_slot_session(ctx.invocation, ctx.file_resolution_context)?;
    // A document whose own `initialize` still runs is judged on the reread
    // after it, which may hold what this read lacks.
    let defer_verdict = runs_initialize && !ctx.validation_probe;
    let (step_source, step_overrides) = if defer_verdict {
        crate::commands::compose::emit_trigger_warnings(ctx.invocation.trigger_findings(), ctx.shared.silent);
        (source.clone(), set_overrides.clone())
    } else {
        let pre = composition::pre_validate_layered_for_mode(
            source,
            set_overrides,
            ctx.inherited.as_ref(),
            ctx.launch_area,
            ctx.file_resolution_context,
            composition::SchemaUse::Prompt,
            ctx.invocation.trigger_findings(),
            Some(&slot_session),
        )?;
        emit_dropped_optional_warnings(&pre.dropped_optionals, &source.resolved_path, Some(source));
        crate::commands::compose::emit_trigger_warnings(ctx.invocation.trigger_findings(), ctx.shared.silent);
        // Pre-validation may drop invalid optional keys; the rest keep their origin.
        let step_overrides =
            LayeredOverrides::from_parts(pre.set_overrides.as_ref(), set_overrides.data_keys())
                .with_suppliers(set_overrides.suppliers())
                .with_sequence_value(set_overrides.sequence_value().cloned());
        (pre.source, step_overrides)
    };

    let mut approval_options = super::super::build_harness_shell_options_with_cache(
        claudine::harness::CapturedPermissions::for_source(ctx.invocation, ctx.file_resolution_context),
        Some(Arc::clone(&ctx.approval_cache)),
    );
    // The pre-run probe still accumulates approvals; at the step's turn the
    // sequence's approval window is closed, so its lifecycle audit may only
    // reuse what was recorded.
    if !ctx.validation_probe {
        approval_options.closed_approvals = Some(approved.clone());
        approval_options.approval_handler = None;
    }

    // Execution receives only the preflight approvals. Re-auditing the live
    // document here would grant new bytes or shapes after the sequence starts.
    let mut prepare_options =
        step_prepare_options(&step_source, ctx, step_overrides, env_overrides, allow_empty_body);
    prepare_options.slot_session = Some(slot_session);
    let mode = if ctx.inline_mode {
        composition::CompositionMode::InlineFrontmatterPrompt
    } else {
        composition::CompositionMode::ChainedDocument
    };
    let hints = bind_effective_yolo(&step_source, &mut prepare_options, ctx.shared.yolo);
    let cli_yolo = ctx.shared.yolo;
    let with_intent = select.filter(|_| !ctx.validation_probe).map(|select| {
        move |hints: &composition::EffectiveSelectionHints| {
            let mut selected = select(hints)?;
            selected.env.insert("YOLO".to_string(), hints.yolo_enabled(cli_yolo).to_string());
            Ok(selected)
        }
    });
    let select: Option<&IdentitySelector<'_>> = with_intent.as_ref().map(|select| select as &IdentitySelector<'_>);
    if let Some(select) = select
        && let Some(hints) = &hints
    {
        let selected = select(hints)?;
        if let Some(context) = prepare_options.prepared_context.as_mut() {
            selected.install(context, &prepare_options.env_overrides, Some(ctx.invocation.document_environment()));
        }
        prepare_options.env_overrides = selected.env;
    }
    let mut approved = approved;
    if ctx.validation_probe {
        let template_preflight =
            composition::approve_document_shell(&step_source, &prepare_options, &approval_options, mode)?;
        approved.extend(template_preflight.approved_commands);
    }
    prepare_options.pre_approved_commands = Some(approved.clone());

    // Inline steps prepare via `prepare_inline_with_schema` so the composed
    // `prompt` frontmatter becomes the agent prompt and the prepared closure is
    // `Inline`, which drives body write-back after the provider run.
    let prepared = if defer_verdict {
        // The schema-free composer, as `compose` boots such a document: the
        // stabilized reread after `initialize` owns the verdict.
        composition::prepare_document_selecting(composition::DocumentPreparation {
            entry: composition::DocumentEntryReason::Direct,
            mode,
            source: &step_source,
            prompt_source: composition::PromptSource::ComposedBody,
            schema: composition::SchemaStage::DeferToStabilizedReread,
            options: prepare_options,
        }, select)?
    } else if ctx.validation_probe {
        composition::prepare_sequence_probe(&step_source, prepare_options, if ctx.inline_mode {
            composition::CompositionMode::InlineFrontmatterPrompt
        } else {
            composition::CompositionMode::ChainedDocument
        })?
    } else if let Some(select) = select {
        if ctx.inline_mode {
            composition::prepare_inline_with_schema_selecting(&step_source, prepare_options, select)?
        } else {
            composition::prepare_direct_with_schema_selecting(&step_source, prepare_options, select)?
        }
    } else if ctx.inline_mode {
        composition::prepare_inline_with_schema(&step_source, prepare_options)?
    } else {
        composition::prepare_direct_with_schema(&step_source, prepare_options)?
    };
    emit_dropped_optional_warnings(&prepared.dropped_optionals, &step_source.resolved_path, Some(&step_source));
    if !ctx.validation_probe {
        crate::commands::compose::emit_compose_warnings(
            &prepared.warnings, ctx.invocation.trigger_findings(), ctx.shared.silent,
        );
    }

    // Lifecycle preparation has its own mode settlement; share the invocation
    // cache while keeping document approvals fixed by the validation probe.
    let lifecycle_preflight = run_check(claudine_preflight(), LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, EntryReason::Initial, || {
        composition::resolve_shell_approvals(
            None,
            None,
            &approval_options,
            Some(&prepared.lifecycle),
            Some(&prepared.resolved_path),
        )
    })?;
    approved.extend(lifecycle_preflight.approved_commands);

    Ok(StepComposition { prepared, approved })
}

/// The options one step both discovers its template shell commands with and
/// prepares with.
///
/// A prompt task reuses the epoch its entry barrier opened; other calls open
/// the step's own epoch. Its launch-anchored snapshot comes through the
/// invocation owner and never from the step
/// document's location, so moving the document cannot change launch-facing
/// `ctx.*`, while its `SourceContext` (`ctx.file_resolution_context`) drives
/// file resolution. The epoch joins `ctx.run_evidence` when the step supplies
/// one, so every document of one step observes one view of Git state. `{{seq}}`/`{{seq.previous}}`/`{{seq.next}}` render their `name`
/// in string context; whole-value and dotted access keep the typed object.
/// Rebinds `YOLO` in `options` to the bypass this document's launch requests:
/// the invocation's, or the document's effective `yolo`, which a caller may
/// have passed down. A hint read that cannot decide keeps the invocation's
/// seed. Returns the hints read, for a caller that also selects identity.
pub(super) fn bind_effective_yolo(
    source: &ResolvedCompositionSource,
    options: &mut PrepareOptions,
    cli_yolo: bool,
) -> Option<composition::EffectiveSelectionHints> {
    let hints = composition::read_selection_hints(source, options)?;
    let yolo = hints.yolo_enabled(cli_yolo).to_string();
    if let Some(context) = options.prepared_context.as_mut() {
        context.env_mut().insert("YOLO".to_string(), yolo.clone());
    }
    options.env_overrides.insert("YOLO".to_string(), yolo);
    Some(hints)
}

pub(super) fn step_prepare_options(
    source: &ResolvedCompositionSource,
    ctx: &StepComposeContext<'_>,
    overrides: LayeredOverrides,
    env_overrides: &BTreeMap<String, String>,
    allow_empty_body: bool,
) -> PrepareOptions {
    let document_epoch = ctx.document_epoch.clone().unwrap_or_else(|| match ctx.run_evidence {
        Some(run) => ctx.invocation.begin_document_epoch_in(run),
        None => ctx.invocation.begin_document_epoch(),
    });
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown);
    let mut prepared_context = ctx.prepared_context.clone()
        .unwrap_or_else(|| document_epoch.capture_launch_context(&requirements));
    for (key, value) in env_overrides {
        prepared_context.env_mut().insert(key.clone(), value.clone());
    }
    if ctx.model_identity.is_some() {
        prepared_context.set_model_identity(ctx.model_identity.clone());
    }
    PrepareOptions {
        lifecycle_group: ctx.lifecycle_group.clone(),
        pre_approved_commands: None,
        deferred_shell_roots: ctx.deferred_shell_roots.clone(),
        document_shell_values: ctx.document_shell_values.clone(),
        shell_call_stamps: ctx.shell_call_stamps.clone(),
        env_overrides: env_overrides.clone(),
        perf_enabled: ctx.shared.perf,
        source_repo_root: ctx.source_repo_root.map(Path::to_path_buf),
        shell_working_directory: Some(ctx.child_cwd.to_path_buf()),
        prepared_context: Some(prepared_context),
        file_ref_fallback_dir: ctx.launch_area.map(Path::to_path_buf),
        caller_input_records: ctx.caller_input_records.clone(),
        data_defaults: ctx.data_defaults.clone(),
        inherited: ctx.inherited.clone(),
        value_tiers: ctx.value_tiers.clone(),
        name_coercion_keys: composition::sequence::reserved::NAME_COERCION_KEYS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        allow_empty_body,
        defer_schema_verdict: false,
        invocation_context: Some(ctx.invocation.clone()),
        document_epoch: Some(document_epoch),
        loop_values: ctx.loop_values.clone(),
        ..PrepareOptions::new(ctx.file_resolution_context.clone())
    }
    .with_layered_overrides(overrides)
}

#[cfg(test)]
mod tests;

/// Static position is preserved even when preceding steps are skipped.
pub(super) fn sequence_shell_roots(step_index: usize) -> darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots {
    let roots = darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots::new(["seq", "loop", "group"]);
    if step_index == 0 { roots } else { roots.with_placeholders_template_required() }
}
