//! Lifecycle stack execution engine.
//!
//! Given a parsed [`LifecycleConfig`] and a [`LifecycleSignal`], this module
//! runs one lifecycle event: it walks the event's ordered nodes serially. A
//! `when` guard is evaluated once, when its item is reached, against the live
//! state, and only the selected body runs. The first flow-control directive
//! reached ends the whole event, however deeply it is nested.
//!
//! ## Scope
//!
//! This is the **engine**. It dispatches communication, side-effect, shell,
//! expression-function, and `edit` actions through their routes and reports
//! which lifecycle control action fired (if any) plus whether an
//! unintentional action error must route the run to `failure`. It does **not** perform the
//! runtime control flow those outcomes imply (`Skip` opt-out, `Proxy`
//! hand-off, `Retry`/`Resume`/`Defer` re-entry) — that belongs to the host's
//! runtime.
//!
//! What depends on the host's model is asked through seams: [`LifecycleHost`]
//! (bindings, runtime-state writes, loops, `prep`, shell policy, the editor
//! service, cancellation, failure classification), [`ShellRunner`], and the
//! [`LifecycleServices`] (communication and the diagnostic catalog).
//!
//! ## Error propagation
//!
//! Two distinct failure channels are reported, because they have different
//! halting policies:
//!
//! - A side-effect **dispatch** failure — a channel/TTS/shell/effect-engine
//!   error after the expression layer resolved cleanly — populates
//!   [`LifecycleEventOutcome::action_error`]. It honors `no_error: true` and
//!   the per-phase routing policy: at a setup-phase event
//!   (`initialize`/`start`/`blocked`) it routes the run to `failure`; at a
//!   terminal-phase event (`success`/`failure`/`finalize`/`loop`) the
//!   composition outcome is unchanged.
//! - A late-binding **evaluation** error — a `when:` guard, an interpolation,
//!   or any event-time expression that *raised* — populates
//!   [`LifecycleEventOutcome::evaluation_error`]. It is **not** suppressible by
//!   `no_error` and halts on every phase.
//!
//! The explicit `Error` lifecycle action is distinct from both — it is a
//! deliberate author choice surfaced as [`StackControl::Error`] for the
//! runtime to act on.

// rustfmt doesn't support let-chains yet, so nested ifs are required
#![allow(clippy::collapsible_if)]

use std::collections::HashMap;
use std::error::Error as StdError;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use biscuit_file::{FileReference, FileReferenceKind, PathIdentity};
use indexmap::IndexMap;
use serde_json::{Map, Value};
use tracing::warn;

use crate::editor::{EditError, EditRequest};
use crate::effects::fs_write::{canonicalize_with_missing_tail, ensure_within};
use crate::effects::{EffectEngine, EffectError, effect_registration};
use crate::markdown::compose::context::merge::json_type_name;
use crate::markdown::compose::expression::{
    BindingView, Expr, ExpressionError, ExpressionFinder, ResolutionContext, RuntimeBinding, evaluate_with_bindings,
    functions, is_truthy, scalar_string, unknown_function_error,
};
use crate::markdown::compose::shell_expansion::template::{
    HoleEvaluator, LookupEvaluator, fill_template,
};
use crate::markdown::compose::subtree::{SubtreeCompose, layered_session};
use crate::markdown::compose::{
    ComposeContext, ContextBuildError, CurrentAuthority, EffectiveState, EffectiveStateBuilder, EvaluatedValue,
    FileValue, FileValueBindings, FileValueMode, ResolvedShellValue, SharedFrontmatter, ShellCommandOrigin,
    ShellExpansionError, ValuePathSegment,
};

use super::action_shape::edit_file_value;
use super::actions::{
    CommunicationChannel, EditAction, LifecycleAction, LifecycleActionKind, LifecycleControlAction, LifecycleNode,
    RetryBackoff, RuntimeSet, ShellAction, WithOverlay, WithValue, is_known_side_effect,
};
use super::cancellation;
use super::context::{LifecycleCause, LifecycleErrorInfo, LifecycleEvaluationReason};
use super::effects::{LifecycleEffects, dispatch_communication};
use super::envelope::DiagnosticCatalog;
use super::error::{ActionFault, LifecycleExprError, LifecycleValueRule};
use super::services::{LifecycleServices, MissingServiceError};
use super::shell_template::{LifecycleShellMode, LifecycleShellTemplate};
use super::registry::EventRegistry;
use super::{LifecycleConfig, LifecycleSignal};

mod host;
mod outcome;
mod shell;
pub(crate) use shell::execute_set_shell_values_sharing;

pub use host::{LifecycleHost, LifecycleRunFailure, PrepError, PrepRequest};
pub use outcome::{ActionLocation, LifecycleEventOutcome, StackControl};
pub use shell::{
    DisabledShellRunner, ShellRunError, ShellRunner, ShellValueRequest, compose_request, local_expression_context,
    execute_set_shell_values,
};

/// A poisoned live-frontmatter cell means a task panicked mid-stack; there is
/// no partial document state worth recovering.
const LIVE_POISONED: &str = "live frontmatter mutex poisoned by a panicking task";

/// The per-event inputs of a [`StackExecutor`]: the event, the document state
/// it reads and writes, and the routes its actions dispatch through.
#[derive(Clone)]
pub struct StackInputs<'a> {
    /// The event being processed.
    pub signal: LifecycleSignal,
    /// Composed frontmatter — the base namespace for expression evaluation.
    pub frontmatter: &'a SharedFrontmatter,
    /// Shared cross-event live document frontmatter for the current attempt.
    ///
    /// When `Some`, lifecycle frontmatter side effects (`set_frontmatter` and
    /// friends) that target the document persist into this cell so a *later*
    /// event in the same attempt reads the mutated value — the "current
    /// effective document state at the moment the event fires" contract
    /// across events. When `None`, `frontmatter` is the only base state and
    /// stack mutations are visible intra-stack only.
    pub live_frontmatter: Option<&'a Mutex<SharedFrontmatter>>,
    /// The invocation's refresh authority for Darkmatter's lazy `current` root.
    ///
    /// `None` fails closed: every `current.<key>` renders `null` and records a
    /// `PartialRuntimeCapture` diagnostic rather than probing the host.
    pub current: Option<CurrentAuthority>,
    /// Base directory for read-side expression functions and file references.
    pub base_dir: Option<&'a Path>,
    /// Base directory for `ctx.*` capture only (the launch area); when `None`,
    /// falls back to `base_dir`.
    pub ctx_base_dir: Option<&'a Path>,
    /// The single early-binding context snapshot captured once at composition
    /// start. When `Some`, it serves `ctx.*`/`env.*` instead of a per-event
    /// capture (so body and lifecycle cannot diverge); when `None`, a
    /// demand-driven capture rooted at `ctx_base_dir`/`base_dir` serves them.
    pub prepared_context: Option<&'a ComposeContext>,
    /// The request's file-resolution context, used by document-authored file
    /// expressions.
    pub file_resolution_context: &'a biscuit_file::FileResolutionContext,
    /// The request's configuration snapshot, handed to every request a
    /// lifecycle action builds over [`Self::file_resolution_context`]. `None`
    /// is valid only when that context names no repository.
    pub config_snapshot: Option<&'a std::sync::Arc<crate::config::load::ConfigSnapshot>>,
    /// Darkmatter side-effect engine.
    pub effect_engine: &'a EffectEngine,
    /// Approved-shell runner.
    pub shell_runner: &'a dyn ShellRunner,
    /// Composition source path.
    pub source_path: &'a Path,
    /// The host's policy for this event.
    pub host: &'a dyn LifecycleHost,
}

/// Runs one lifecycle event's stack, or one task stack, against
/// [`StackInputs`] with the host's services.
pub struct StackExecutor<'a> {
    inputs: StackInputs<'a>,
    effects: &'a dyn LifecycleEffects,
    catalog: &'a dyn DiagnosticCatalog,
    operands: OperandForm,
}

/// How the action being run spells its operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OperandForm {
    /// A mapping: an authored literal holding `{{ … }}` is a template,
    /// interpolated once ([`is_template_operand`]).
    Mapping,
    /// A call scalar: every operand is an ordinary expression, so a string
    /// literal is data whatever it contains.
    Call,
}

/// What a single action did.
enum ActionStep {
    /// Continue to the next action / item.
    Continue,
    /// A lifecycle control action fired; terminate the event's stack.
    Control(StackControl),
    /// A side-effect dispatch failure (not suppressed by `no_error`); stop the
    /// stack and report it as an [`LifecycleEventOutcome::action_error`].
    Errored(LifecycleErrorInfo),
    /// An expression-layer evaluation raise; stop the stack and report it as an
    /// [`LifecycleEventOutcome::evaluation_error`]. Never suppressed by
    /// `no_error`.
    EvaluationErrored(LifecycleErrorInfo),
}

/// The side-effect verbs whose first operand is a Markdown file whose
/// frontmatter they rewrite.
const FRONTMATTER_VERBS: [&str; 7] = [
    "set_frontmatter",
    "merge_frontmatter",
    "delete_frontmatter",
    "increment_frontmatter",
    "decrement_frontmatter",
    "append_frontmatter",
    "prepend_frontmatter",
];

/// Why a mutation target did not resolve to a local path.
pub(super) enum MutationTargetError {
    Reference(biscuit_file::FileReferenceError),
    /// The reference has no document-scoped candidate to create.
    NoLocalTarget,
    /// A recursive reference matched nothing; its search directory is never
    /// a new filename.
    UnmatchedRecursive,
    /// The selected target lies outside the engine's mutation root.
    Outside(EffectError),
}

/// The file a side effect's `reference` names in `document_context` (the
/// authoring document's context), before the mutation-root check: the file
/// it resolves to, else its first candidate, so a later read of the same
/// reference finds the file the effect creates. Shared with the static
/// [`created_files`](super::created_files) collector.
pub(super) fn select_mutation_target(
    reference: &FileReference,
    document_context: &biscuit_file::FileResolutionContext,
) -> Result<PathBuf, MutationTargetError> {
    let resolved = reference.resolve_in_context(document_context).map_err(MutationTargetError::Reference)?;
    match resolved {
        Some(path) => Ok(path),
        // A recursive reference's candidates are search roots (directories).
        None if reference.class().recursive => Err(MutationTargetError::UnmatchedRecursive),
        None => reference
            .candidate_plan(document_context)
            .map_err(MutationTargetError::Reference)?
            .into_iter()
            .next()
            .map(|candidate| candidate.path().to_path_buf())
            .ok_or(MutationTargetError::NoLocalTarget),
    }
}

/// Which layer an action error originated in.
///
/// The stack loop routes the two to different outcome channels: an
/// [`ActionFailure::Evaluation`] (an expression/binding raise) halts on every
/// phase and ignores `no_error`; an [`ActionFailure::Dispatch`] (a side-effect
/// that failed after a clean evaluation) keeps the `no_error` / per-phase
/// policy.
enum ActionFailure {
    /// An expression/binding raise: control-argument evaluation, message/shell
    /// interpolation, or side-effect argument evaluation. An `edit` whose
    /// target is not a non-blank string, or that a cancellation stopped, is
    /// also one.
    Evaluation(LifecycleErrorInfo),
    /// A side-effect dispatch failure: shell non-zero, an effect-engine error,
    /// an invalid resolved effect name, or a failed `edit`.
    Dispatch(LifecycleErrorInfo),
}

impl<'a> StackExecutor<'a> {
    /// An executor over `inputs` whose communication and error classification
    /// come from `services`.
    ///
    /// ## Errors
    ///
    /// [`MissingServiceError`] when `services` lacks the communication or the
    /// diagnostic service; both are required, because any action can fail and
    /// any stack can communicate.
    pub fn new(inputs: StackInputs<'a>, services: LifecycleServices<'a>) -> Result<Self, MissingServiceError> {
        Ok(Self::with_services(inputs, services.effects()?, services.diagnostics()?))
    }

    /// An executor over `inputs` with services the caller already holds.
    pub fn with_services(
        inputs: StackInputs<'a>,
        effects: &'a dyn LifecycleEffects,
        catalog: &'a dyn DiagnosticCatalog,
    ) -> Self {
        Self {
            inputs,
            effects,
            catalog,
            operands: OperandForm::Mapping,
        }
    }

    /// The inputs this executor runs against.
    pub fn inputs(&self) -> &StackInputs<'a> {
        &self.inputs
    }

    /// The event's authored name under the host's registry.
    fn event_name(&self) -> &str {
        super::parse::event_name(self.inputs.host.registry(), self.inputs.signal)
    }

    /// Run the event's stack.
    pub fn execute_event(&self, config: &LifecycleConfig) -> LifecycleEventOutcome {
        self.execute_stack(config.stack(self.inputs.signal))
    }

    /// Run one already-parsed action stack — a task's `setup:` or `teardown:`.
    ///
    /// Mutations reach the live cell exactly as they do for an event stack.
    /// Diagnostics name each action's authored path, which the parser rooted
    /// at the task property (`tasks[0].setup[1].shell`), so a task-stack
    /// failure names the authored task property rather than the synthetic
    /// signal the stack was parsed under.
    pub fn execute_action_stack(&self, nodes: &[LifecycleNode]) -> LifecycleEventOutcome {
        self.execute_stack(nodes)
    }

    /// Evaluate a parsed guard against the inputs' frontmatter and bindings,
    /// with the lifecycle `when` truthiness rule.
    ///
    /// The guard is read-only: it runs no stack and dispatches nothing.
    ///
    /// ## Errors
    ///
    /// The evaluation failure. A guard that raises is never read as false.
    pub fn evaluate_guard(&self, expr: &Expr) -> Result<bool, LifecycleCause> {
        self.eval_expr(expr, &self.inputs.frontmatter.clone())
            .map(|value| is_truthy(&value))
            .map_err(LifecycleCause::new)
    }

    /// Dispatch one action as a task's `side_effect:` primary and return the
    /// value the effect produced.
    ///
    /// Only a side-effect action is executable work: the standard grammar also
    /// admits communication and flow-control verbs, and those are rejected here
    /// rather than silently succeeding with no effect.
    ///
    /// `no_error: true` keeps its dispatch-only meaning — a failed effect is
    /// suppressed and yields `Value::Null`, while an expression-layer raise
    /// still surfaces.
    ///
    /// `property` is the source-rooted semantic path of a runtime `set`
    /// mapping; nested value failures extend it with their key/index suffix.
    ///
    /// ## Errors
    ///
    /// Returns the error snapshot for an unsuppressed dispatch failure, an
    /// expression-layer raise, or a non-side-effect action.
    pub fn dispatch_task_side_effect(&self, action: &LifecycleAction, property: &str) -> Result<Value, LifecycleErrorInfo> {
        let mut working = match self.inputs.live_frontmatter {
            Some(cell) => cell.lock().expect(LIVE_POISONED).clone(),
            None => self.inputs.frontmatter.clone(),
        };
        let result = self.dispatch_task_side_effect_inner(action, property, &mut working);
        if let Some(cell) = self.inputs.live_frontmatter {
            *cell.lock().expect(LIVE_POISONED) = working;
        }
        result
    }

    /// The dispatch half of [`Self::dispatch_task_side_effect`], against a
    /// caller-owned working map.
    fn dispatch_task_side_effect_inner(
        &self,
        action: &LifecycleAction,
        property: &str,
        working: &mut SharedFrontmatter,
    ) -> Result<Value, LifecycleErrorInfo> {
        let dispatched = match &action.kind {
            LifecycleActionKind::RuntimeSet(set) => self
                .dispatch_runtime_set(set, property, working)
                .map(|prior| Value::Object(prior.into_iter().collect())),
            LifecycleActionKind::SideEffect(effect) => self.dispatch_side_effect(&effect.verb, &effect.args, working),
            LifecycleActionKind::ExpressionFunction(func) if is_known_side_effect(&func.function) => {
                self.dispatch_side_effect(&func.function, &func.args, working)
            }
            _ => {
                return Err(self.action_fault("side_effect", "value is not a side-effect action", ActionFault::NotSideEffect));
            }
        };
        match dispatched {
            Ok(value) => Ok(value),
            Err(ActionFailure::Dispatch(info)) if action.no_error => {
                warn!(
                    kind = info.kind,
                    variant = %info.variant,
                    message = %info.msg,
                    "task side effect errored (no_error: suppressed)"
                );
                Ok(Value::Null)
            }
            Err(failure) => Err(match failure {
                ActionFailure::Evaluation(info) | ActionFailure::Dispatch(info) => info,
            }),
        }
    }

    /// Return a copy of this executor that reuses `prepared` as its single
    /// early-binding snapshot.
    ///
    /// Lets a caller that evaluates many leaves against one event (a whole
    /// `proxy.with` overlay) capture the snapshot-less fallback context once
    /// and reuse it, instead of re-capturing per leaf.
    fn with_prepared_context<'b>(&'b self, prepared: &'b ComposeContext) -> StackExecutor<'b> {
        StackExecutor {
            inputs: StackInputs {
                prepared_context: Some(prepared),
                ..self.inputs.clone()
            },
            effects: self.effects,
            catalog: self.catalog,
            operands: self.operands,
        }
    }

    /// This executor for an action written as a call, whose operands are
    /// evaluated as expressions ([`OperandForm::Call`]).
    fn for_call(&self) -> StackExecutor<'_> {
        StackExecutor {
            inputs: self.inputs.clone(),
            effects: self.effects,
            catalog: self.catalog,
            operands: OperandForm::Call,
        }
    }

    /// Whether `expr` is a template operand of the action being run: never
    /// for a call.
    fn is_template(&self, expr: &Expr) -> bool {
        self.operands == OperandForm::Mapping && is_template_operand(expr)
    }

    /// [`LifecycleErrorInfo::from_expr_error_with`] in this executor's catalog.
    fn expr_error(&self, verb: impl Into<String>, error: LifecycleExprError) -> LifecycleErrorInfo {
        LifecycleErrorInfo::from_expr_error_with(self.catalog, verb, error)
    }

    /// [`LifecycleErrorInfo::from_error_or_action_with`] in this executor's
    /// catalog.
    fn error_or_action(&self, verb: impl Into<String>, error: &(dyn StdError + 'static)) -> LifecycleErrorInfo {
        // The locked-shell text names the event where shells unlock, which
        // only the host can spell.
        if matches!(error.downcast_ref::<ShellRunError>(), Some(ShellRunError::BeforePreflight))
            && self.catalog.select(error).is_none()
        {
            let unlock_event = self.catalog.event_name(LifecycleSignal::Start);
            let mut info = self.action_failure(verb, ShellRunError::before_preflight_message(unlock_event));
            // The typed refusal token stays the event's reason; its template
            // names the unlocking event for the reporting app.
            info.event = crate::user_events::execution::error_attachment(error);
            return info;
        }
        LifecycleErrorInfo::from_error_or_action_with(self.catalog, verb, error)
    }

    /// [`LifecycleErrorInfo::from_action_failure_with`] in this executor's
    /// catalog.
    fn action_failure(&self, verb: impl Into<String>, msg: impl Into<String>) -> LifecycleErrorInfo {
        LifecycleErrorInfo::from_action_failure_with(self.catalog, verb, msg)
    }

    /// [`LifecycleErrorInfo::from_action_fault_with`] in this executor's
    /// catalog.
    fn action_fault(&self, verb: impl Into<String>, msg: impl Into<String>, fault: ActionFault) -> LifecycleErrorInfo {
        LifecycleErrorInfo::from_action_fault_with(self.catalog, verb, msg, fault)
    }

    /// Build resolution state for expressions authored by `source_path`.
    ///
    /// Implicit references resolve source-relative, then against the repository. The
    /// launch-area `ctx_base_dir` is retained as `file_ref_fallback_dir`
    /// diagnostic metadata; it is not a third resolution candidate.
    ///
    /// ## Errors
    ///
    /// The [`ContextBuildError`] when the file-resolution context fails
    /// validation.
    pub fn resolution_context(&self) -> Result<ResolutionContext, ContextBuildError> {
        self.inputs.host.resolution_context(
            self.inputs.source_path,
            self.inputs.prepared_context,
            self.inputs.file_resolution_context,
            self.inputs.ctx_base_dir,
        )
    }

    /// The early-binding `ctx.*`/`env.*` snapshot for this event.
    ///
    /// Reuses the single `prepared_context` captured once at composition start
    /// when present — so plain `ctx.*`/`env.*` in a lifecycle string is the
    /// exact snapshot the body composed against and cannot diverge. Falls back
    /// to a demand-driven capture (rooted at the launch area / prompt dir,
    /// scanned against `scan_hint`) only for callers that supply no snapshot.
    fn early_binding_context(&self, scan_hint: &str) -> ComposeContext {
        match self.inputs.prepared_context {
            Some(prepared) => prepared.clone(),
            None => {
                let base = self
                    .inputs
                    .ctx_base_dir
                    .or(self.inputs.base_dir)
                    .unwrap_or_else(|| Path::new("."));
                ComposeContext::capture_for_content(base, scan_hint)
            }
        }
    }

    /// Build the effective state over the current document `fm`.
    ///
    /// `ctx.*`/`env.*` come from [`Self::early_binding_context`]; the event's
    /// globals come separately from the host's bindings; `current.*` is the
    /// reserved root this state's refresh authority serves.
    /// The invocation's `current` authority, admitting the members of the
    /// host catalog it was given (a registered host `md` runs a document
    /// for), else of the catalog the stack's registry types its host's
    /// globals with.
    fn current_authority(&self) -> CurrentAuthority {
        let authority = self.inputs.current.clone().unwrap_or_default();
        if authority.catalog().is_some() {
            return authority;
        }
        match self.inputs.host.registry().global_catalog_handle() {
            Some(catalog) => authority.with_catalog(catalog.clone()),
            None => authority,
        }
    }

    fn build_state(&self, fm: &SharedFrontmatter, scan_hint: &str) -> EffectiveState {
        let context = self.early_binding_context(scan_hint);
        EffectiveStateBuilder::new()
            .with_shared_frontmatter(fm.clone())
            .with_name_coercion_keys(self.inputs.host.name_coercion_keys())
            .with_context(context)
            // Every event builds its own state, so every event starts fresh
            // evaluation scopes: a `current.<key>` read in a later event
            // observes the fact as it stands then, not as `ctx` froze it.
            .with_current_authority(self.current_authority())
            // A deferred lifecycle subtree never defines `ctx`; downgrade any
            // pathological `ctx` shape to a warning rather than aborting.
            .with_allow_ctx_override(true)
            .build()
            .unwrap_or_else(|_| {
                EffectiveState::new(
                    &fm.to_map(),
                    None,
                    self.early_binding_context(""),
                )
            })
    }

    /// Evaluate a parsed expression at event time against the live document
    /// state `fm` plus the host's globals, through Darkmatter's layered lookup.
    ///
    /// ## Errors
    ///
    /// The evaluation failure, or a resolution context that failed to build.
    pub fn eval_expr(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<Value, LifecycleExprError> {
        self.eval_expr_tracked(expr, fm).map(EvaluatedValue::into_value)
    }

    /// [`Self::eval_expr`], keeping the files bound to the result: a property
    /// of `fm` read whole (or a member of one) carries its selected file.
    fn eval_expr_tracked(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<EvaluatedValue, LifecycleExprError> {
        let state = self.build_state(fm, &expr.to_string());
        let (view, globals) = self.inputs.host.bindings();
        evaluate_tracked_in(expr, &state, view, globals, Some(self.resolution_context_over(fm)?))
    }

    /// [`Self::resolution_context`] reading the files bound to `fm`, the
    /// state an expression evaluates against, so a bound property used as a
    /// file operand addresses its selected file rather than a lookup of its
    /// spelling.
    fn resolution_context_over(&self, fm: &SharedFrontmatter) -> Result<ResolutionContext, ContextBuildError> {
        Ok(self.resolution_context()?.with_file_values(fm.bindings()))
    }

    /// Interpolate a string's `{{ … }}` spans at event time through subtree
    /// compose, preserving whole-value typing.
    ///
    /// Subtree compose fails closed: a malformed span, an unknown function, or
    /// a read of a global this scope declares unavailable returns an error
    /// instead of degrading to empty. An absent document property renders as
    /// `null`/empty.
    ///
    /// `s` is authored text and is scanned exactly once. Whatever the spans
    /// insert is data: a frontmatter value or file content that itself holds
    /// `{{ … }}` or `$( … )` is delivered verbatim, never expanded again.
    ///
    /// ## Errors
    ///
    /// The compose failure, or a resolution context that failed to build.
    pub fn resolve_string_value(&self, s: &str, fm: &SharedFrontmatter) -> Result<Value, LifecycleExprError> {
        self.resolve_string_tracked(s, fm).map(EvaluatedValue::into_value)
    }

    /// [`Self::resolve_string_value`], keeping the files a whole-value span
    /// (`"{{ spec }}"`) copies; mixed text is bound to nothing.
    fn resolve_string_tracked(&self, s: &str, fm: &SharedFrontmatter) -> Result<EvaluatedValue, LifecycleExprError> {
        let state = self.build_state(fm, s);
        let (view, globals) = self.inputs.host.bindings();
        interpolate_text_tracked_in(s, &state, view, globals, Some(self.resolution_context_over(fm)?))
    }

    /// Evaluate one action operand at event time.
    ///
    /// A mapping's authored literal body with `{{ … }}` spans is a template:
    /// its spans are interpolated once. A call's operand never is. Every other expression — a whole-value span such
    /// as `{{ frontmatter('log.md', 'note') }}` — yields data, returned as is:
    /// text it produced is never scanned again, so an agent-written `{{ … }}`
    /// or `$( … )` arrives exactly as written.
    fn evaluate_operand(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<Value, LifecycleExprError> {
        self.evaluate_operand_tracked(expr, fm).map(EvaluatedValue::into_value)
    }

    /// [`Self::evaluate_operand`], keeping the files bound to the operand's
    /// string leaves.
    fn evaluate_operand_tracked(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<EvaluatedValue, LifecycleExprError> {
        match expr {
            Expr::StringLiteral(text) if self.is_template(expr) => self.resolve_string_tracked(text, fm),
            _ => self.eval_expr_tracked(expr, fm),
        }
    }

    /// Validate a resolved sound-effect name against the host's catalog
    /// immediately before dispatch.
    ///
    /// An `effect: "{{name}}"` action cannot be validated at prepare time
    /// because the name is interpolation-dependent; this checks the *resolved*
    /// name so an invalid name fails closed rather than playing nothing.
    fn validate_effect_name(&self, name: &str) -> Result<(), LifecycleErrorInfo> {
        if self.inputs.host.is_known_effect(name) {
            return Ok(());
        }
        Err(self.inputs.host.failure(LifecycleRunFailure::UnknownEffect {
            event: self.event_name().to_string(),
            name: name.to_string(),
        }))
    }

    /// Process the typed stack top to bottom.
    ///
    /// Holds an evolving in-memory `working` frontmatter, a view seeded from the
    /// shared cross-event live cell when present (so this event sees frontmatter
    /// mutations made by *earlier* events in the same attempt) and otherwise
    /// from the composed document state. A frontmatter-mutating side effect that
    /// targets the document mirrors its change onto `working`, so a later action
    /// in the same stack resolves `{{ … }}` against the mutated value
    /// (just-in-time resolution — not a single snapshot taken when the event
    /// fired). On every return path the final `working` is written back to the
    /// live cell so a *later* event observes this event's mutations — including
    /// mutations made before an early control/error return (the side effect
    /// already hit disk).
    fn execute_stack(&self, nodes: &[LifecycleNode]) -> LifecycleEventOutcome {
        if nodes.is_empty() {
            return LifecycleEventOutcome::default();
        }
        let mut working = match self.inputs.live_frontmatter {
            Some(cell) => cell.lock().expect(LIVE_POISONED).clone(),
            None => self.inputs.frontmatter.clone(),
        };
        let outcome = self.execute_nodes(nodes, &mut working).unwrap_or_default();
        if let Some(cell) = self.inputs.live_frontmatter {
            *cell.lock().expect(LIVE_POISONED) = working;
        }
        outcome
    }

    /// Run one ordered node list against a caller-owned `working` map.
    ///
    /// Returns `Some` when the event must end — a directive fired, or an
    /// action or guard failed — so every enclosing list stops at once: a
    /// directive inside a nested `else` ends the whole event, not just its
    /// branch. `None` means the list ran to completion. Every return path
    /// leaves `working` holding the mutations made up to that point, which
    /// the caller persists.
    ///
    /// A guard is evaluated once, when its item is reached, against the live
    /// state; only the selected body runs. A guard that raises is an
    /// evaluation error and never selects `else`.
    fn execute_nodes(&self, nodes: &[LifecycleNode], working: &mut SharedFrontmatter) -> Option<LifecycleEventOutcome> {
        for node in nodes {
            if self.inputs.host.stops_on_interrupt() && self.inputs.host.interrupted() {
                return Some(LifecycleEventOutcome::default());
            }
            let ended = match node {
                LifecycleNode::Conditional(conditional) => match self.when_matches(Some(&conditional.when), working) {
                    Ok(true) => self.execute_nodes(&conditional.then, working),
                    Ok(false) => self.execute_nodes(&conditional.otherwise, working),
                    Err(info) => Some(LifecycleEventOutcome {
                        evaluation_error: Some(info.at_property(conditional.path.field("when").to_string())),
                        ..Default::default()
                    }),
                },
                LifecycleNode::Action(action) => {
                    let location = ActionLocation::new(self.inputs.signal, action.path.clone());
                    let property = action.path.to_string();
                    match self.run_action(action, location, &property, working) {
                        ActionStep::Continue => None,
                        ActionStep::Control(control) => Some(LifecycleEventOutcome {
                            control: Some(control),
                            ..Default::default()
                        }),
                        ActionStep::Errored(info) => Some(LifecycleEventOutcome {
                            action_error: Some(info),
                            ..Default::default()
                        }),
                        ActionStep::EvaluationErrored(info) => Some(LifecycleEventOutcome {
                            evaluation_error: Some(info.at_property(property)),
                            ..Default::default()
                        }),
                    }
                }
            };
            if ended.is_some() {
                return ended;
            }
        }
        None
    }

    /// Evaluate an optional `when:` clause, failing closed on an unresolvable
    /// guard. Omitted clauses always match (`Ok(true)`).
    ///
    /// A `when:` guard reads live document state, evaluated just in time
    /// against the live `fm`. An absent property is `null`, so a guard over it
    /// is falsy and skips the item. A malformed expression, an unknown
    /// function, or a read of a global this scope declares unavailable returns
    /// `Err`, so the event fails closed before any side effect dispatches.
    fn when_matches(&self, when: Option<&Expr>, fm: &SharedFrontmatter) -> Result<bool, LifecycleErrorInfo> {
        let Some(expr) = when else {
            return Ok(true);
        };
        self.eval_expr(expr, fm)
            .map(|value| is_truthy(&value))
            .map_err(|error| self.expr_error("when", error))
    }

    /// Run one action, applying the `no_error` escape hatch.
    ///
    /// `no_error` is scoped to side-effect **dispatch** failures only: an
    /// expression-layer **evaluation** raise always halts the stack and
    /// surfaces, because a thrown guard/interpolation is a defect the author
    /// cannot meaningfully "tolerate" the way a flaky channel send can be.
    fn run_action(
        &self,
        action: &LifecycleAction,
        location: ActionLocation,
        property: &str,
        working: &mut SharedFrontmatter,
    ) -> ActionStep {
        match self.execute_action_inner(action, location, property, working) {
            Ok(None) => ActionStep::Continue,
            Ok(Some(control)) => ActionStep::Control(control),
            Err(ActionFailure::Evaluation(mut info)) => {
                crate::user_events::execution::place(&mut info, self.inputs.source_path);
                warn!(
                    kind = info.kind,
                    variant = %info.variant,
                    message = %info.msg,
                    "lifecycle action evaluation error"
                );
                ActionStep::EvaluationErrored(info)
            }
            Err(ActionFailure::Dispatch(mut info)) => {
                crate::user_events::execution::place(&mut info, self.inputs.source_path);
                if action.no_error {
                    warn!(
                        kind = info.kind,
                        variant = %info.variant,
                        message = %info.msg,
                        "lifecycle action errored (no_error: suppressed)"
                    );
                    ActionStep::Continue
                } else {
                    warn!(
                        kind = info.kind,
                        variant = %info.variant,
                        message = %info.msg,
                        "lifecycle action errored"
                    );
                    ActionStep::Errored(info)
                }
            }
        }
    }

    /// Execute one action's body against the evolving `working` frontmatter.
    ///
    /// Returns `Ok(None)` to continue, `Ok(Some(control))` when a lifecycle
    /// control action fired, or `Err(ActionFailure)` on an action error — tagged
    /// [`ActionFailure::Evaluation`] for an expression-layer raise (which always
    /// halts) and [`ActionFailure::Dispatch`] for a side-effect failure (subject
    /// to `no_error` and the per-phase policy).
    ///
    /// `location` is the proxy-provenance identity; `property` is the authored
    /// path the same action reports in diagnostics. The two differ for a task
    /// `setup:`/`teardown:` stack, whose signal is synthetic.
    ///
    /// An action written as a call runs on the same paths as its mapping, with
    /// its operands evaluated as expressions ([`OperandForm::Call`]).
    fn execute_action_inner(
        &self,
        action: &LifecycleAction,
        location: ActionLocation,
        property: &str,
        working: &mut SharedFrontmatter,
    ) -> Result<Option<StackControl>, ActionFailure> {
        if action.call.is_some() && self.operands == OperandForm::Mapping {
            return self.for_call().execute_action_inner(action, location, property, working);
        }
        match &action.kind {
            // `prep` returns: the event continues with the next item.
            LifecycleActionKind::LifecycleControl(LifecycleControlAction::Prep { target, with }) => {
                self.run_prep(target, with, &location, working).map(|()| None)
            }
            LifecycleActionKind::LifecycleControl(control) => self
                .resolve_control(control, location, working)
                .map(Some)
                .map_err(ActionFailure::Evaluation),
            LifecycleActionKind::Communication(comm) => {
                let message = self
                    .render_message(&comm.text, working)
                    .map_err(|error| ActionFailure::Evaluation(self.expr_error(comm.channel.verb(), error)))?;
                // An `effect` positional action's name is only known after
                // interpolation, so validate the resolved name before
                // dispatch. The interpolation already succeeded, so an invalid
                // catalog name is a dispatch failure.
                if comm.channel == CommunicationChannel::Effect {
                    self.validate_effect_name(&message).map_err(ActionFailure::Dispatch)?;
                }
                self.emit_communication(comm.channel, &message);
                Ok(None)
            }
            LifecycleActionKind::Shell(shell) => self.run_shell_action(shell, property, working).map(|()| None),
            LifecycleActionKind::RuntimeSet(set) => {
                // `property` is the `set` verb's own authored path.
                self.dispatch_runtime_set(set, property, working).map(|_| None)
            }
            LifecycleActionKind::SideEffect(effect) => self
                .dispatch_side_effect(&effect.verb, &effect.args, working)
                .map(|_| None),
            LifecycleActionKind::ExpressionFunction(func) => {
                // A positional action whose verb is a known side effect was
                // parsed as an expression-function action; route it to the
                // side-effect engine here.
                if is_known_side_effect(&func.function) {
                    return self
                        .dispatch_side_effect(&func.function, &func.args, working)
                        .map(|_| None);
                }
                self.invoke_expression_function(&func.function, &func.args, working)
                    .map(|_| None)
                    .map_err(|error| ActionFailure::Evaluation(self.expr_error(func.function.clone(), error)))
            }
            LifecycleActionKind::Edit(edit) => self.dispatch_edit(edit, property, working).map(|()| None),
            // Only a profile that ignores verbs produces one. It runs nothing,
            // and each occurrence reached says so once.
            LifecycleActionKind::Ignored(ignored) => {
                self.effects.warn(&format!(
                    "`{}` does not run `{}`; skipped it in `{}`",
                    self.inputs.host.registry().host(),
                    ignored.verb,
                    self.event_name()
                ));
                Ok(None)
            }
        }
    }

    /// Evaluate a message expression to its display string at event time.
    ///
    /// A literal-default action body is an [`Expr::StringLiteral`] whose
    /// `{{ … }}` spans interpolate once against the current document `fm` plus
    /// the host's globals; a whole-value `{{ … }}` span resolves to a typed
    /// expression whose result is data ([`Self::evaluate_operand`]).
    ///
    /// An absent document property renders through ordinary `null` semantics.
    /// A genuine evaluation error fails before dispatch.
    fn render_message(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<String, LifecycleExprError> {
        self.evaluate_operand(expr, fm).map(|value| scalar_string(&value))
    }

    /// Emit a resolved communication message on the given channel.
    fn emit_communication(&self, channel: CommunicationChannel, message: &str) {
        dispatch_communication(self.effects, channel, self.inputs.signal, message);
    }

    /// Run a shell action. A failed command-string interpolation is an
    /// evaluation error; a non-zero exit or spawn failure is a dispatch error
    /// (subject to `no_error` upstream). Initialization and preflight prohibitions
    /// are unsuppressible. `on_error` is emitted as a warning status line before
    /// a dispatch error propagates.
    ///
    /// A site approved by its shape runs its template
    /// ([`Self::run_shell_template`]); one approved in neither mode is refused.
    fn run_shell_action(&self, shell: &ShellAction, property: &str, fm: &SharedFrontmatter) -> Result<(), ActionFailure> {
        if self.inputs.signal == LifecycleSignal::Initialize {
            return Err(ActionFailure::Evaluation(
                self.error_or_action("shell", &ShellRunError::BeforePreflight),
            ));
        }
        // A call runs only the bytes preflight resolved and approval proved;
        // it is never evaluated here.
        if self.operands == OperandForm::Call && !shell.pre_resolved {
            self.ensure_shell_permitted("shell")?;
            return Err(self.not_approved("shell", property, &shell.command.to_string()));
        }
        if let Some(site) = &shell.template {
            match site.mode() {
                Some(LifecycleShellMode::ResolvedBytes) => {}
                Some(LifecycleShellMode::Template) => {
                    return self.run_shell_template(shell, site, property, fm);
                }
                None => {
                    self.ensure_shell_permitted("shell")?;
                    return Err(self.not_approved("shell", property, &site.template().authored));
                }
            }
        }
        let command = self
            .render_shell_text(shell, &shell.command, fm)
            .map_err(|error| ActionFailure::Evaluation(self.expr_error("shell", error)))?;
        match self.inputs.shell_runner.run(&command) {
            Err(ShellRunError::BeforePreflight) => Err(ActionFailure::Evaluation(
                self.error_or_action("shell", &ShellRunError::BeforePreflight),
            )),
            Ok(0) => Ok(()),
            Ok(code) => {
                if let Some(on_error) = &shell.on_error {
                    if let Ok(text) = self.render_shell_text(shell, on_error, fm) {
                        self.effects.warn(&text);
                    }
                }
                let mut info = self.action_failure("shell", format!("command `{command}` exited with code {code}"));
                crate::user_events::execution::shell_exit(&command, code, &mut info);
                Err(ActionFailure::Dispatch(info))
            }
            // `ShellRunError` owns the "command `…` failed to run: …" prose, so
            // the snapshot projects it rather than the executor rebuilding it
            // around an untyped runner error.
            Err(spawn_err) => Err(ActionFailure::Dispatch(self.error_or_action("shell", &spawn_err))),
        }
    }

    /// Run a shell action approved by its shape.
    ///
    /// Every placeholder is read from the state current now, checked against
    /// its declared type, and filled into exactly one argument; the whole
    /// filled command then meets the built-in blacklist and the run's
    /// exclusions, and only then does any segment start. A value that is
    /// missing or rejected, a blacklisted or excluded fill, and a program
    /// that needs an interpreter are
    /// evaluation errors: `no_error` cannot suppress them, and their message
    /// never shows a value. A non-zero exit is a dispatch error, as for bytes.
    fn run_shell_template(
        &self,
        shell: &ShellAction,
        site: &LifecycleShellTemplate,
        property: &str,
        fm: &SharedFrontmatter,
    ) -> Result<(), ActionFailure> {
        self.ensure_shell_permitted("shell")?;
        let template = site.template();
        let authored = template.authored.as_str();
        let chain = self
            .with_hole_evaluator(fm, authored, |holes| fill_template(template, holes, site.late_values()))
            .map_err(|error| ActionFailure::Evaluation(self.expr_error("shell", error)))?
            .map_err(|error| {
                let ctx = self.template_context(authored);
                self.template_refusal(property, authored, error.into_shell_error(&ctx, authored, &template_origin(property)))
            })?;
        if let Some(reason) = crate::markdown::compose::shell_expansion::check_filled_chain(&chain) {
            let error = ShellExpansionError::Blacklisted {
                ctx: Box::new(self.template_context(authored)),
                command: authored.to_string(),
                reason,
                origin: template_origin(property),
            };
            return Err(self.template_refusal(property, authored, error));
        }
        let exclusions = self.inputs.host.shell_exclusions().map_err(|error| {
            self.template_refusal(property, authored, ShellExpansionError::Config(Box::new(error)))
        })?;
        let shape = crate::markdown::compose::shell_expansion::template::TemplateShape::from_template(template);
        if crate::markdown::compose::shell_expansion::filled_template_needs_approval(&chain, &shape, &exclusions) {
            let error = ShellExpansionError::ApprovalRequired {
                ctx: Box::new(self.template_context(authored)),
                command: authored.to_string(),
                save_target: None,
                exclusion: None,
                origin: template_origin(property),
                suggested_rules: Box::default(),
            };
            return Err(self.template_refusal(property, authored, error));
        }
        match self.inputs.shell_runner.run_structured(&chain) {
            Ok(0) => Ok(()),
            Ok(code) => {
                if let Some(on_error) = &shell.on_error {
                    if let Ok(text) = self.render_shell_text(shell, on_error, fm) {
                        self.effects.warn(&text);
                    }
                }
                // The authored text: the filled arguments may hold a secret.
                let mut info = self.action_failure("shell", format!("command `{authored}` exited with code {code}"));
                crate::user_events::execution::shell_exit(authored, code, &mut info);
                Err(ActionFailure::Dispatch(info))
            }
            Err(ShellRunError::BeforePreflight) => Err(ActionFailure::Evaluation(
                self.error_or_action("shell", &ShellRunError::BeforePreflight),
            )),
            Err(ShellRunError::Target { reason, .. }) => {
                let error = ShellExpansionError::TemplateTarget {
                    ctx: Box::new(self.template_context(authored)),
                    command: authored.to_string(),
                    reason,
                    origin: template_origin(property),
                };
                Err(self.template_refusal(property, authored, error))
            }
            Err(spawn_err) => Err(ActionFailure::Dispatch(self.error_or_action("shell", &spawn_err))),
        }
    }

    /// The runner's prohibition, if any, as the unsuppressible error a shell
    /// prohibition always is.
    fn ensure_shell_permitted(&self, verb: &str) -> Result<(), ActionFailure> {
        self.inputs
            .shell_runner
            .ensure_permitted()
            .map_err(|error| ActionFailure::Evaluation(self.error_or_action(verb.to_string(), &error)))
    }

    /// A site with a placeholder that pre-flight approved in neither mode.
    fn not_approved(&self, verb: &str, property: &str, authored: &str) -> ActionFailure {
        ActionFailure::Evaluation(
            self.action_fault(
                verb.to_string(),
                format!(
                    "`{property}` runs `{authored}`, which pre-flight never approved as its bytes or \
                     its shape, so it cannot run"
                ),
                ActionFault::CommandNotApproved { command: authored.to_string() },
            )
            .at_property(property.to_string()),
        )
    }

    /// A template-mode failure that refused the command before it ran:
    /// unsuppressible, with Darkmatter's typed cause kept for `err.*`.
    fn template_refusal(&self, property: &str, authored: &str, error: ShellExpansionError) -> ActionFailure {
        let message = error.to_string();
        let info = self.inputs.host.failure(LifecycleRunFailure::ShellTemplateRefused {
            source_path: self.inputs.source_path.to_path_buf(),
            property: property.to_string(),
            command: authored.to_string(),
            message,
            error,
        });
        ActionFailure::Evaluation(info.at_property(property.to_string()))
    }

    /// The authored command as the excerpt a template diagnostic shows.
    fn template_context(&self, authored: &str) -> biscuit_terminal::errors::SourceContext {
        biscuit_terminal::errors::SourceContext::new(
            self.inputs.source_path.to_path_buf(),
            self.inputs.source_path.to_path_buf(),
            authored.to_string(),
        )
    }

    /// Run `f` with an evaluator that reads a placeholder against `fm` and
    /// this event's globals, exactly as every other action expression reads.
    fn with_hole_evaluator<R>(
        &self,
        fm: &SharedFrontmatter,
        scan_hint: &str,
        f: impl FnOnce(&dyn HoleEvaluator) -> R,
    ) -> Result<R, LifecycleExprError> {
        let state = self.build_state(fm, scan_hint);
        let (view, globals) = self.inputs.host.bindings();
        let session = layered_session(&state, globals, Some(view), Some(self.resolution_context_over(fm)?))
            .map_err(|error| LifecycleExprError::Evaluate(Box::new(ExpressionError::Binding(Box::new(error)))))?;
        Ok(f(&LookupEvaluator::new(&session)))
    }

    /// The text of a shell action's `command` or `on_error`.
    ///
    /// A pre-flight-resolved literal is the approved byte string and runs as it
    /// stands; everything else renders like a message body.
    fn render_shell_text(&self, shell: &ShellAction, expr: &Expr, fm: &SharedFrontmatter) -> Result<String, LifecycleExprError> {
        match expr {
            Expr::StringLiteral(text) if shell.pre_resolved => Ok(text.clone()),
            _ => self.render_message(expr, fm),
        }
    }

    /// Dispatch a Darkmatter side effect by verb with positional, evaluated
    /// arguments.
    ///
    /// Arguments follow the communication-body rule ([`Self::evaluate_operand`]):
    /// an authored literal interpolates once, and a whole-value span keeps its
    /// typed result, which is data and is never interpolated again. A frontmatter-mutating verb
    /// that targets the document mirrors its change onto `working` so a later
    /// action in the same stack reads the mutated value. Lifecycle `set`
    /// mappings use [`Self::dispatch_runtime_set`] instead of this positional
    /// Darkmatter-effect path.
    ///
    /// The evaluated arguments bind to the verb's typed overloads
    /// ([`effect_registration`]) before the engine is called, by the same rule
    /// as an expression-function call. A call that does not bind is an
    /// evaluation failure carrying [`ExpressionError::Call`], exactly as a
    /// failed expression-function binding is, and nothing is written. The
    /// engine receives the bound values (a number given for a `string`
    /// parameter arrives as its text), and the bound overload, not the
    /// argument count, picks the `ensure_file` form.
    ///
    /// A file operand bound to a selected file targets that file
    /// ([`Self::resolve_effect_path`]). A structured payload (`set_`,
    /// `merge_`, `append_`, `prepend_frontmatter`, `append_jsonl`) stores
    /// each bound leaf as the reference that selects its file from the
    /// destination ([`Self::store_file_references`]), checked before the
    /// engine runs, so a leaf that cannot be stored faithfully writes nothing
    /// and leaves `working` as it was. Free text (`ensure_file` content,
    /// `append_line`, `http_post`) is written as it reads.
    fn dispatch_side_effect(&self, verb: &str, args: &[Expr], working: &mut SharedFrontmatter) -> Result<Value, ActionFailure> {
        // Argument evaluation/interpolation and binding are the expression
        // layer: a raise here is an evaluation error.
        let evaluation_err = |error: LifecycleExprError| ActionFailure::Evaluation(self.expr_error(verb, error));
        let evaluated = args
            .iter()
            .map(|expr| self.evaluate_operand_tracked(expr, working))
            .collect::<Result<Vec<_>, LifecycleExprError>>()
            .map_err(evaluation_err)?;
        let plain: Vec<Value> = evaluated.iter().map(|value| value.value().clone()).collect();
        let (values, takes_content) = match effect_registration(verb) {
            Some(registration) => {
                let call = registration.bind_call(&plain).map_err(|error| {
                    evaluation_err(LifecycleExprError::Evaluate(Box::new(ExpressionError::Call(Box::new(error)))))
                })?;
                let takes_content = registration.overloads()[call.overload()].parameter("content").is_some();
                let bound: Vec<Value> = plain
                    .iter()
                    .enumerate()
                    .map(|(index, value)| call.args().get(index).unwrap_or(value).clone())
                    .collect();
                (bound, takes_content)
            }
            None => {
                let takes_content = plain.len() >= 2;
                (plain, takes_content)
            }
        };
        // Each operand with the files bound to it. Binding that converted an
        // operand (a number given for a `string` parameter) made new text,
        // which no file is bound to.
        let tracked: Vec<EvaluatedValue> = evaluated
            .into_iter()
            .zip(&values)
            .map(|(evaluated, bound)| {
                let (value, bindings) = evaluated.into_parts();
                let bindings = if &value == bound { bindings } else { FileValueBindings::default() };
                EvaluatedValue::new(bound.clone(), bindings)
            })
            .collect();
        // From here on, an error is a side-effect dispatch failure (an unknown
        // verb, or an effect-engine error). Binding already checked arity for
        // every typed verb; the missing-argument error stays as a guard should
        // the typed catalog and this dispatch table ever diverge.
        let dispatch_err = |msg: String, fault: ActionFault| ActionFailure::Dispatch(self.action_fault(verb, msg, fault));
        let engine = self.inputs.effect_engine;
        let missing = || dispatch_err(format!("`{verb}` is missing a required argument"), ActionFault::MissingArgument);
        let s = |idx: usize| -> Result<String, ActionFailure> { values.get(idx).map(scalar_string).ok_or_else(missing) };
        let v = |idx: usize| -> Result<Value, ActionFailure> { values.get(idx).cloned().ok_or_else(missing) };

        // The file operand is resolved once, before anything is written: the
        // engine writes that target, a stored file reference is verified
        // from it, and the live-state mirror compares that same target.
        let target = match verb {
            _ if FRONTMATTER_VERBS.contains(&verb) => Some(self.resolve_operand_path(verb, &values, &tracked)?),
            "ensure_file" | "ensure_dir" | "append_line" | "append_jsonl" => {
                Some(self.resolve_operand_path(verb, &values, &tracked)?)
            }
            _ => None,
        };
        let target = || target.as_deref().unwrap_or_else(|| Path::new(""));
        // A structured payload stores each bound file as a reference that
        // selects that file from the destination; a payload that cannot be
        // written faithfully fails here, before the engine runs.
        let projected = |idx: usize| -> Result<Value, ActionFailure> {
            let value = v(idx)?;
            match tracked.get(idx) {
                Some(payload) => self.store_file_references(verb, target(), &value, payload.bindings()),
                None => Ok(value),
            }
        };
        // Every written value is the product of one evaluation, so it is data:
        // the host stores it so the next preparation reads it back instead of
        // scanning it. `working` keeps it raw.
        let stored = |idx: usize| projected(idx).map(|value| self.inputs.host.persisted_data(&value));
        let result = match verb {
            "set_frontmatter" => {
                let (prop, value) = (s(1)?, stored(2)?);
                engine.set_frontmatter_at(target(), &prop, value)
            }
            "merge_frontmatter" => {
                let value = stored(1)?;
                engine.merge_frontmatter_at(target(), value)
            }
            "delete_frontmatter" => engine.delete_frontmatter_at(target(), &s(1)?),
            "increment_frontmatter" => engine.bump(target(), &s(1)?, 1),
            "decrement_frontmatter" => engine.bump(target(), &s(1)?, -1),
            "append_frontmatter" | "prepend_frontmatter" => {
                let (prop, value) = (s(1)?, stored(2)?);
                engine.array_mutate(target(), &prop, value, verb == "append_frontmatter")
            }
            "ensure_file" => {
                let content = if takes_content { Some(s(1)?) } else { None };
                engine.ensure_file_at(target(), content.as_deref()).map(Value::String)
            }
            "ensure_dir" => engine.ensure_dir_at(target()).map(Value::String),
            "append_line" => engine.append_line_at(target(), &s(1)?).map(Value::String),
            "append_jsonl" => {
                let value = projected(1)?;
                engine.append_jsonl_at(target(), value).map(Value::String)
            }
            "http_post" => engine.http_post(&s(0)?, s(1)?.into_bytes()),
            other => return Err(dispatch_err(format!("unknown side effect `{other}`"), ActionFault::UnknownEffect { name: other.to_string() })),
        };
        // The engine ran: a failed effect may still have written a file.
        self.inputs.host.side_effect_attempted();
        // The effect engine's error is the snapshot boundary's input: hand it
        // over typed so the projection reads it, rather than pre-flattening it
        // here and handing the snapshot prose.
        let out = result.map_err(|error| ActionFailure::Dispatch(self.error_or_action(verb, &error)))?;
        if FRONTMATTER_VERBS.contains(&verb) {
            self.mirror_frontmatter_mutation(verb, target(), &tracked, working);
        }
        Ok(out)
    }

    /// The mutation target named by a side effect's first operand: the file
    /// bound to it, when it carries one, else the reference its text spells.
    fn resolve_operand_path(&self, verb: &str, values: &[Value], tracked: &[EvaluatedValue]) -> Result<PathBuf, ActionFailure> {
        let raw = values.first().map(scalar_string).ok_or_else(|| {
            ActionFailure::Dispatch(self.action_fault(
                verb,
                format!("`{verb}` is missing a required argument"),
                ActionFault::MissingArgument,
            ))
        })?;
        let bound = tracked.first().and_then(EvaluatedValue::file_value);
        self.resolve_effect_path(verb, &raw, bound)
    }

    /// `value` as `verb` stores it at `destination`: each string leaf bound to
    /// a file (`bindings`, keyed from `value`) replaced by the reference that
    /// selects the same file when the destination is read
    /// ([`biscuit_file::reference_for_stored_file`]).
    ///
    /// ## Errors
    ///
    /// A dispatch failure carrying
    /// [`EffectError::UnrepresentableFileReference`] when no reference read
    /// from the destination selects a leaf's file, or the file-reference
    /// refusal when the file fails its selection's containment check. Nothing
    /// has been written either way.
    fn store_file_references(
        &self,
        verb: &str,
        destination: &Path,
        value: &Value,
        bindings: &FileValueBindings,
    ) -> Result<Value, ActionFailure> {
        if bindings.is_empty() {
            return Ok(value.clone());
        }
        let context = self.destination_context(destination);
        let mut stored = value.clone();
        for (pointer, file) in bindings.pointers() {
            let planned_missing = file.mode() == FileValueMode::PlannedLazy && std::fs::symlink_metadata(file.path()).is_err();
            let text = match biscuit_file::reference_for_stored_file(file.target(), &context, planned_missing) {
                Ok(text) => text,
                Err(biscuit_file::StoredReferenceError::Resolution(error)) => {
                    return Err(ActionFailure::Dispatch(self.action_fault(
                        verb,
                        error.to_string(),
                        ActionFault::file_reference(file.reference(), &error),
                    )));
                }
                Err(_) => {
                    let error = EffectError::UnrepresentableFileReference {
                        destination: destination.to_path_buf(),
                        property: pointer,
                        reference: file.reference().to_string(),
                    };
                    return Err(ActionFailure::Dispatch(self.error_or_action(verb, &error)));
                }
            };
            if let Some(leaf @ Value::String(_)) = stored.pointer_mut(&pointer) {
                *leaf = Value::String(text);
            }
        }
        Ok(stored)
    }

    /// The context a later read of `destination` resolves its references in:
    /// the one ordinary source admission derives for it, its own repository's
    /// when it lies in a checkout nested in the request's.
    fn destination_context(&self, destination: &Path) -> biscuit_file::FileResolutionContext {
        use crate::markdown::compose::context::options::{source_derivation_for, source_file_context};
        use crate::markdown::compose::context::request::SourceRepositories;
        let snapshot = self.inputs.file_resolution_context;
        let repositories = SourceRepositories::for_request(snapshot);
        let derivation = source_derivation_for(snapshot, destination, None, &repositories);
        source_file_context(snapshot, destination, &derivation, None)
    }

    /// Resolve against the pre-write snapshot; an absent destination is a
    /// declared null, so optional values can be copied before being reset.
    ///
    /// Every value reads the same pre-write snapshot, and no destination is
    /// written unless every value succeeds. Expression values evaluate first;
    /// whole-value `$( … )` values run afterwards, together, through the
    /// shell runner, so a failed expression runs no command. A command's
    /// external effects are not undone when a later value fails.
    fn dispatch_runtime_set(
        &self,
        set: &RuntimeSet,
        property: &str,
        working: &mut SharedFrontmatter,
    ) -> Result<IndexMap<String, Value>, ActionFailure> {
        let mut snapshot = working.clone();
        for (key, _) in set.iter() {
            if !snapshot.contains_key(key) {
                snapshot.insert(key.clone(), Value::Null);
            }
        }
        let mut resolved_values = HashMap::with_capacity(set.len());
        for (key, value) in set.iter() {
            if matches!(value, WithValue::Shell(_)) {
                continue;
            }
            let resolved = self.resolve_with_value(value, &snapshot).map_err(|(suffix, error)| {
                let value_property = format!("{property}.{key}{suffix}");
                let reason = LifecycleEvaluationReason::Expression;
                let cause = LifecycleCause::new(error);
                let mut info = self
                    .inputs
                    .host
                    .failure(LifecycleRunFailure::EvaluationFailed {
                        source_path: self.inputs.source_path.to_path_buf(),
                        event: self.event_name().to_string(),
                        surface: "set".to_string(),
                        message: cause.to_string(),
                        property: Some(value_property.clone()),
                        reason: reason.clone(),
                        cause: Some(cause),
                    })
                    .at_property(value_property);
                info.variant = "set".to_string();
                info.reason = reason;
                ActionFailure::Evaluation(info)
            })?;
            resolved_values.insert(key.clone(), resolved);
        }
        if set.has_shell_values() {
            resolved_values.extend(
                self.run_set_shell_values(set, property, &snapshot)?
                    .into_iter()
                    .map(|(key, value)| (key, EvaluatedValue::plain(value))),
            );
        }
        let tracked: IndexMap<String, EvaluatedValue> = set
            .iter()
            .map(|(key, _)| {
                let value = resolved_values
                    .remove(key)
                    .expect("every set destination resolved to a value");
                (key.clone(), value)
            })
            .collect();
        let updates: IndexMap<String, Value> =
            tracked.iter().map(|(key, value)| (key.clone(), value.value().clone())).collect();
        let mut files = FileValueBindings::default();
        for (key, value) in &tracked {
            files.replace(&[ValuePathSegment::Key(key.clone())], value.bindings().clone());
        }

        let prior = self
            .inputs
            .host
            .commit_set_tracked(self.inputs.effect_engine, &updates, &files, &snapshot)
            .map_err(|error| {
                let error: &(dyn StdError + 'static) = &*error;
                ActionFailure::Dispatch(self.error_or_action("set", error))
            })?;
        // A whole-value copy writes its file with it; any other value, even
        // one equal to a file's spelling, replaces the binding it overwrote.
        for (key, value) in tracked {
            working.insert_evaluated(key, value);
        }
        Ok(prior)
    }

    /// Run a `set` action's whole-value `$( … )` values against the pre-write
    /// `snapshot`.
    ///
    /// A value preflight never resolved does not run, nor does one approved in
    /// neither mode. A value approved by its shape runs its template, its
    /// placeholders read from `snapshot` with the event's globals; a refusal of
    /// its value, blacklisted fill, or program is an evaluation error. A runner that prohibits
    /// shell execution, and a user interruption, are evaluation errors that
    /// `no_error` cannot suppress; a command that fails is a dispatch error.
    fn run_set_shell_values(
        &self,
        set: &RuntimeSet,
        property: &str,
        snapshot: &SharedFrontmatter,
    ) -> Result<Vec<(String, Value)>, ActionFailure> {
        let mut values: Vec<std::borrow::Cow<'_, ResolvedShellValue>> = Vec::new();
        let mut authored = String::new();
        for (key, shell) in set.shell_values() {
            let Some(resolved) = shell.resolved.as_ref() else {
                return Err(ActionFailure::Evaluation(
                    self.action_fault(
                        "set",
                        format!(
                            "`{property}.{key}` runs a command that pre-flight never resolved or \
                             approved, so it cannot run"
                        ),
                        ActionFault::CommandUnresolved,
                    )
                    .at_property(format!("{property}.{key}")),
                ));
            };
            authored.push_str(&shell.authored);
            // A value approved by its shape runs its template; one approved in
            // neither mode never runs.
            match shell.template.as_ref().map(|site| (site, site.mode())) {
                None | Some((_, Some(LifecycleShellMode::ResolvedBytes))) => {
                    values.push(std::borrow::Cow::Borrowed(resolved));
                }
                Some((site, Some(LifecycleShellMode::Template))) => {
                    self.ensure_shell_permitted("set")?;
                    let value = resolved.clone().with_template(site.template().clone());
                    values.push(std::borrow::Cow::Owned(match site.late_values() {
                        Some(late) => value.with_late_values(late.clone()),
                        None => value,
                    }));
                }
                Some((site, None)) => {
                    self.ensure_shell_permitted("set")?;
                    return Err(self.not_approved("set", &format!("{property}.{key}"), &site.template().authored));
                }
            }
        }
        let values: Vec<&ResolvedShellValue> = values.iter().map(std::convert::AsRef::as_ref).collect();
        let run = |holes: Option<&dyn HoleEvaluator>| {
            let request = ShellValueRequest {
                values: &values,
                state: snapshot,
                source_path: self.inputs.source_path,
                context: self.early_binding_context(&authored),
                file_resolution_context: self.inputs.file_resolution_context,
                config_snapshot: self.inputs.config_snapshot,
                holes,
            };
            self.inputs.shell_runner.run_values(&request)
        };
        // Placeholders read the pre-write snapshot, as every other value does.
        let templated = values.iter().any(|value| value.template().is_some());
        let outcome = if templated {
            self.with_hole_evaluator(snapshot, &authored, |holes| run(Some(holes)))
                .map_err(|error| ActionFailure::Evaluation(self.expr_error("set", error)))?
        } else {
            run(None)
        };
        let interrupted = || cancellation::requested_with(|| self.inputs.host.interrupted());
        match outcome {
            Ok(results) if !interrupted() => Ok(results),
            Ok(_) => Err(ActionFailure::Evaluation(
                self.action_fault("set", "the run was interrupted while a `set` command ran", ActionFault::Interrupted)
                    .at_property(property.to_string()),
            )),
            Err(error @ ShellRunError::BeforePreflight) => Err(ActionFailure::Evaluation(
                self.error_or_action("set", &error).at_property(property.to_string()),
            )),
            // A template value refused before it ran (missing or rejected
            // value, blacklisted fill, interpreter target) is an input error,
            // never a command failure `no_error` may absorb.
            Err(ShellRunError::Value { source }) if templated && template_input_refusal(&source) => {
                let command = source.command().unwrap_or_default().to_string();
                Err(self.template_refusal(property, &command, source))
            }
            Err(error) if interrupted() => Err(ActionFailure::Evaluation(
                self.error_or_action("set", &error).at_property(property.to_string()),
            )),
            Err(error) => Err(ActionFailure::Dispatch(
                self.error_or_action("set", &error).at_property(property.to_string()),
            )),
        }
    }

    /// Resolve a side effect's mutation target: the file `bound` to the
    /// operand, else the document-authored reference `raw`; see
    /// [`Self::mutation_target`]. Every failure is a dispatch failure of
    /// `verb`.
    fn resolve_effect_path(&self, verb: &str, raw: &str, bound: Option<&FileValue>) -> Result<PathBuf, ActionFailure> {
        let refused = |error: biscuit_file::FileReferenceError| {
            let reference = bound.map_or(raw, FileValue::reference);
            ActionFailure::Dispatch(self.action_fault(verb, error.to_string(), ActionFault::file_reference(reference, &error)))
        };
        let target = match bound {
            Some(file) => self.bound_mutation_target(file),
            None => self.mutation_target(&FileReference::new(raw).map_err(refused)?),
        };
        match target {
            Ok(path) => Ok(path),
            Err(MutationTargetError::Reference(error)) => Err(refused(error)),
            Err(MutationTargetError::NoLocalTarget) => Err(ActionFailure::Dispatch(
                self.action_fault(
                    verb,
                    format!("file reference `{raw}` has no local mutation target"),
                    ActionFault::NoLocalTarget { reference: raw.to_string() },
                ),
            )),
            Err(MutationTargetError::UnmatchedRecursive) => Err(ActionFailure::Dispatch(self.action_fault(
                verb,
                format!("recursive file reference `{raw}` matched no file, and a search directory is never a new filename"),
                ActionFault::RecursiveUnmatched { reference: raw.to_string() },
            ))),
            Err(MutationTargetError::Outside(error)) => Err(ActionFailure::Dispatch(self.error_or_action(verb, &error))),
        }
    }

    /// Resolve an `edit` target exactly as a side effect's mutation target,
    /// except that a URL is refused before resolution, so nothing is fetched.
    ///
    /// ## Errors
    ///
    /// The [`EditError`] for a URL or a reference that does not resolve.
    ///
    /// A target `bound` to a selected file is that file, under the same
    /// checks ([`Self::bound_mutation_target`]).
    fn resolve_edit_target(&self, raw: &str, bound: Option<&FileValue>) -> Result<PathBuf, EditError> {
        let target = match bound {
            Some(file) => self.bound_mutation_target(file),
            None => {
                let reference = FileReference::new(raw)?;
                if reference.class().kind == FileReferenceKind::Url {
                    return Err(EditError::UrlRefused { reference: raw.to_string() });
                }
                self.mutation_target(&reference)
            }
        };
        match target {
            Ok(path) => Ok(path),
            Err(MutationTargetError::Reference(error)) => Err(error.into()),
            Err(MutationTargetError::NoLocalTarget | MutationTargetError::UnmatchedRecursive) => {
                Err(EditError::NoLocalTarget { reference: raw.to_string() })
            }
            Err(MutationTargetError::Outside(error)) => Err(EditError::Containment(error)),
        }
    }

    /// Select a document-authored mutation target by the file-reference
    /// contract, then check it against the engine's mutation root.
    ///
    /// An existing file is the contract's lookup result; a missing target is
    /// the contract's first candidate (beside the document for an implicit
    /// relative path), so a later read of the same reference finds the file
    /// just created. The mutation root is only the boundary: it never
    /// supplies a base. The returned path is lexically clean and has passed
    /// [`ensure_within`](crate::effects::fs_write::ensure_within) before
    /// anything is opened, created, or written.
    fn mutation_target(&self, reference: &FileReference) -> Result<PathBuf, MutationTargetError> {
        let document_context = self.inputs.file_resolution_context.for_source(self.inputs.source_path);
        let target = select_mutation_target(reference, &document_context)?;
        ensure_within(self.inputs.effect_engine.mutation_root(), &target).map_err(MutationTargetError::Outside)
    }

    /// The mutation target of an operand bound to a selected file: that file,
    /// never a lookup of the operand's spelling from this document. Holding
    /// the selection grants nothing: the file must still pass its selecting
    /// reference's containment check as the filesystem is now, and the
    /// engine's mutation root, before anything is opened.
    fn bound_mutation_target(&self, file: &FileValue) -> Result<PathBuf, MutationTargetError> {
        file.target().check_containment().map_err(MutationTargetError::Reference)?;
        ensure_within(self.inputs.effect_engine.mutation_root(), file.path()).map_err(MutationTargetError::Outside)
    }

    /// Open an `edit` action's file in the host's editor and wait for it.
    ///
    /// The evaluated `file` value is converted as an authored target is
    /// ([`edit_file_value`]): a number or boolean names a file by its text.
    /// A value that is then not a non-blank string, and a cancellation
    /// (before the editor starts or while it is open), are evaluation
    /// failures that `no_error` never suppresses. Every other failure
    /// (resolution, eligibility, preparation, the editor itself, a host with
    /// no editor) is a dispatch failure, reported to the host as
    /// [`LifecycleRunFailure::EditFailed`] for it to classify. A warning the
    /// editor service returns goes to the host's warning channel whatever the
    /// result; it never turns a successful edit into a failure.
    ///
    /// The cancellation probe is [`cancellation::cause_with`], not
    /// `requested_with`: terminal events run inside a cleanup scope, where
    /// `requested_with` is always false, and an `edit` there must still run
    /// on a healthy run but never after a cancellation.
    fn dispatch_edit(&self, edit: &EditAction, property: &str, working: &SharedFrontmatter) -> Result<(), ActionFailure> {
        let value = self
            .evaluate_operand_tracked(&edit.file, working)
            .map_err(|error| ActionFailure::Evaluation(self.expr_error("edit", error)))?;
        // Only a string operand can carry its file; a converted number or
        // boolean names a file by its text.
        let bound = value.file_value().filter(|_| value.value().is_string());
        let raw = match edit_file_value(value.value()).into_owned() {
            Value::String(text) if !text.trim().is_empty() => text,
            Value::String(_) => {
                return Err(ActionFailure::Evaluation(self.action_fault("edit", "`edit` needs a non-blank path", ActionFault::BlankPath)));
            }
            other => {
                return Err(ActionFailure::Evaluation(self.action_fault(
                    "edit",
                    format!("`edit` needs a string path, got {}", json_type_name(&other)),
                    ActionFault::PathType { actual_type: json_type_name(&other).to_string() },
                )));
            }
        };
        let target = self
            .resolve_edit_target(&raw, bound)
            .map_err(|error| self.edit_failed(property, PathBuf::from(&raw), error))?;
        let cancelled = || cancellation::cause_with(|| self.inputs.host.interrupted()).is_some();
        if cancelled() {
            return Err(ActionFailure::Evaluation(
                self.action_fault("edit", "the run was cancelled, so `edit` did not open an editor", ActionFault::CancelledBeforeEdit),
            ));
        }
        let Some(service) = self.inputs.host.editor() else {
            return Err(self.edit_failed(property, target, EditError::Unsupported));
        };
        let outcome = service.edit(&EditRequest {
            target: &target,
            mutation_root: self.inputs.effect_engine.mutation_root(),
            create_new: edit.create_new,
            gui: edit.gui,
            cancelled: &cancelled,
        });
        // A failed edit may still have created or saved the file.
        if outcome.attempted {
            self.inputs.host.side_effect_attempted();
        }
        if let Some(text) = &outcome.warning {
            self.effects.warn(text);
        }
        match outcome.result {
            Err(error) if error.is_cancelled() => Err(self.edit_cancelled()),
            _ if cancelled() => Err(self.edit_cancelled()),
            Ok(()) => Ok(()),
            Err(error) => Err(self.edit_failed(property, target, error)),
        }
    }

    fn edit_cancelled(&self) -> ActionFailure {
        ActionFailure::Evaluation(self.action_fault("edit", "the run was cancelled while an `edit` was open", ActionFault::CancelledDuringEdit))
    }

    fn edit_failed(&self, property: &str, target: PathBuf, error: EditError) -> ActionFailure {
        ActionFailure::Dispatch(
            self.inputs
                .host
                .failure(LifecycleRunFailure::EditFailed {
                    source_path: self.inputs.source_path.to_path_buf(),
                    property: property.to_string(),
                    target,
                    error: Box::new(error),
                })
                .at_property(property.to_string()),
        )
    }

    /// Mirror a successful frontmatter-verb mutation onto the in-memory
    /// `working` document state when it targets the document being processed.
    ///
    /// The side-effect engine writes to disk; this keeps the executor's live
    /// view consistent so a later action in the same stack resolves `{{ … }}`
    /// against the mutated value (just-in-time resolution). Mutations targeting
    /// any other file are not mirrored — they do not change this document.
    fn mirror_frontmatter_mutation(&self, verb: &str, target: &Path, values: &[EvaluatedValue], working: &mut SharedFrontmatter) {
        if !self.targets_document(target) {
            return;
        }
        // The live state keeps what the action evaluated, with its files: a
        // stored reference is only the destination's spelling of the same
        // file. Every write replaces the bindings of what it overwrote.
        let prop = || values.get(1).and_then(|value| value.value().as_str());
        match verb {
            "set_frontmatter" => {
                if let (Some(p), Some(val)) = (prop(), values.get(2)) {
                    working.insert_evaluated(p.to_string(), val.clone());
                }
            }
            "merge_frontmatter" => {
                if let Some(merged) = values.get(1) {
                    if let Value::Object(obj) = merged.value() {
                        for k in obj.keys() {
                            if let Some(member) = merged.select(&[ValuePathSegment::Key(k.clone())]) {
                                working.insert_evaluated(k.clone(), member);
                            }
                        }
                    }
                }
            }
            "delete_frontmatter" => {
                if let Some(p) = prop() {
                    working.remove(p);
                }
            }
            "increment_frontmatter" | "decrement_frontmatter" => {
                if let Some(p) = prop() {
                    let delta = if verb == "increment_frontmatter" { 1 } else { -1 };
                    let next = working.get(p).and_then(Value::as_i64).unwrap_or(0) + delta;
                    working.insert(p.to_string(), Value::from(next));
                }
            }
            "append_frontmatter" | "prepend_frontmatter" => {
                if let (Some(p), Some(val)) = (prop(), values.get(2)) {
                    let mut list = working
                        .evaluated(p)
                        .unwrap_or_else(|| EvaluatedValue::plain(Value::Array(Vec::new())));
                    let item = EvaluatedValue::array(vec![val.clone()]);
                    let spliced = if verb == "append_frontmatter" {
                        list.append_items(&[], item)
                    } else {
                        list.prepend_items(&[], item)
                    };
                    if spliced {
                        working.insert_evaluated(p.to_string(), list);
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether a resolved side-effect target is the document being processed,
    /// by filesystem identity: symlinked or `..` spellings of one file match.
    fn targets_document(&self, target: &Path) -> bool {
        let identity = |path: &Path| {
            let canonical = canonicalize_with_missing_tail(path).unwrap_or_else(|| path.to_path_buf());
            PathIdentity::new(&canonical)
        };
        identity(target) == identity(self.inputs.source_path)
    }

    /// Invoke a read-only expression function for its result, logging it in
    /// the lifecycle/status style.
    ///
    /// Operands follow the action-operand rule ([`Self::evaluate_operand`]):
    /// a mapping's template operand (`"n={{ fm.count }}"`) is interpolated once and the
    /// function receives the text it renders, never the template itself. A
    /// call with no template operand evaluates as the expression call it
    /// spells, so a context function keeps its caller-file provenance. A lazy
    /// function (`and`, `or`) still evaluates its operands one at a time and
    /// stops at the short-circuit, templates included.
    fn invoke_expression_function(&self, function: &str, args: &[Expr], fm: &SharedFrontmatter) -> Result<Value, LifecycleExprError> {
        let value = if args.iter().any(|arg| self.is_template(arg)) {
            self.call_with_operand_values(function, args, fm)?
        } else {
            let call = Expr::FunctionCall {
                name: function.to_string(),
                args: args.to_vec(),
            };
            self.eval_expr(&call, fm)?
        };
        warn!(
            function,
            result = %scalar_string(&value),
            "lifecycle expression-function action evaluated"
        );
        Ok(value)
    }

    /// Call `function` with each operand evaluated by
    /// [`Self::evaluate_operand`], through the runtime registry and binder.
    /// A file-operand function reads the file bound to its first operand.
    fn call_with_operand_values(&self, function: &str, args: &[Expr], fm: &SharedFrontmatter) -> Result<Value, LifecycleExprError> {
        let call_error = |error| LifecycleExprError::Evaluate(Box::new(ExpressionError::Call(Box::new(error))));
        if let Some((registration, kind)) = functions::lazy_function(function) {
            registration.check_arity(args.len()).map_err(call_error)?;
            if kind == functions::LazyKind::Recover {
                return self.call_recovery(registration, args, fm);
            }
            let mut call = registration.lazy_call().expect("a lazy registration starts a lazy call");
            let stop_on_truthy = kind == functions::LazyKind::Any;
            for arg in args {
                let value = self.evaluate_operand(arg, fm)?;
                if is_truthy(call.bind_next(value).map_err(call_error)?) == stop_on_truthy {
                    return Ok(Value::Bool(stop_on_truthy));
                }
            }
            call.finish().map_err(call_error)?;
            return Ok(Value::Bool(!stop_on_truthy));
        }
        let tracked = args
            .iter()
            .map(|arg| self.evaluate_operand_tracked(arg, fm))
            .collect::<Result<Vec<_>, _>>()?;
        // A file-operand function reads the file bound to its first operand,
        // as the same call inside an expression would.
        let operand = tracked.first().and_then(EvaluatedValue::file_value).cloned();
        let values: Vec<Value> = tracked.into_iter().map(EvaluatedValue::into_value).collect();
        let context = self.resolution_context_over(fm)?;
        functions::call_function_with_operand(function, &values, operand, Some(&context))
            .unwrap_or_else(|| Err(unknown_function_error(function)))
            .map_err(|error| LifecycleExprError::Evaluate(Box::new(error)))
    }

    /// `try(expr, fallback)` over [`Self::evaluate_operand`]: the fallback is
    /// evaluated only when `expr` fails with a recoverable read failure, and
    /// the result is the selected operand's value. A template operand whose
    /// subtree composition fails (`Compose`), a context failure, and every
    /// nonrecoverable expression failure propagate. The caller has checked
    /// the arity.
    fn call_recovery(
        &self,
        registration: &crate::markdown::compose::expression::call_binding::FunctionRegistration,
        args: &[Expr],
        fm: &SharedFrontmatter,
    ) -> Result<Value, LifecycleExprError> {
        let call_error = |error| LifecycleExprError::Evaluate(Box::new(ExpressionError::Call(Box::new(error))));
        let (index, value) = match self.evaluate_operand(&args[0], fm) {
            Ok(value) => (0, value),
            Err(LifecycleExprError::Evaluate(error)) if error.is_recoverable_read_failure() => {
                (1, self.evaluate_operand(&args[1], fm)?)
            }
            Err(error) => return Err(error),
        };
        let value = registration.bind_callback_value(index, value).map_err(call_error)?;
        registration.check_lazy_return(&value).map_err(call_error)?;
        Ok(value)
    }

    /// Resolve a parse-time [`LifecycleControlAction`] into a runtime
    /// [`StackControl`] by evaluating its expression arguments against `fm`.
    ///
    /// `fm` is the live intra-stack frontmatter, so a preceding
    /// `set_frontmatter` in the same stack is visible to every argument —
    /// including a `proxy.with` value.
    fn resolve_control(
        &self,
        control: &LifecycleControlAction,
        location: ActionLocation,
        fm: &SharedFrontmatter,
    ) -> Result<StackControl, LifecycleErrorInfo> {
        use LifecycleControlAction as C;
        let verb = control.verb();
        let classify = |error: LifecycleExprError| self.expr_error(verb, error);
        Ok(match control {
            C::Stop => StackControl::Stop,
            C::Skip => StackControl::Skip,
            C::Error { reason } => StackControl::Error {
                reason: self.eval_opt_string(reason.as_ref(), fm).map_err(classify)?,
            },
            C::Proxy { target, with } => {
                // Atomicity: the target and the *complete* overlay resolve
                // before this returns, and this returns before anything acts on
                // the handoff. A failure in either leaves the source active with
                // no partial overlay installed and the target untouched.
                let (target, target_file) = self.render_target(target, fm).map_err(classify)?;
                let (overlay, overlay_files) = self.resolve_with_overlay(with, &target, &location, fm)?;
                StackControl::Proxy {
                    target,
                    target_file,
                    overlay,
                    overlay_files,
                    location,
                }
            }
            // The overlay resolves here, before the directive is returned, so an
            // evaluation failure leaves no retry for the runtime to dispatch:
            // no transition is taken and no attempt budget is spent.
            C::Retry {
                max_attempts,
                backoff,
                delay,
                with,
            } => {
                // A retry's target is the fresh re-read of this same document.
                let (overlay, overlay_files) = self.resolve_with_overlay(
                    with,
                    &biscuit_file::to_forward_slash_string(self.inputs.source_path),
                    &location,
                    fm,
                )?;
                StackControl::Retry {
                max_attempts: self
                    .eval_opt_u32(max_attempts.as_ref(), fm)
                    .map_err(classify)?
                    .unwrap_or(1),
                backoff: backoff.unwrap_or(RetryBackoff::Fixed),
                delay: self.resolve_delay(verb, delay.as_ref(), &location, fm)?,
                overlay,
                overlay_files,
            }
            }
            C::Resume { message, max_attempts, delay, backoff } => StackControl::Resume {
                message: self.render_message(message, fm).map_err(classify)?,
                max_attempts: self
                    .eval_opt_u32(max_attempts.as_ref(), fm)
                    .map_err(classify)?
                    .unwrap_or(1),
                delay: self.resolve_delay(verb, delay.as_ref(), &location, fm)?,
                backoff: backoff.unwrap_or(RetryBackoff::Fixed),
            },
            C::Defer { delay, reason } => StackControl::Defer {
                delay: self.render_message(delay, fm).map_err(classify)?,
                reason: self.eval_opt_string(reason.as_ref(), fm).map_err(classify)?,
            },
            // A `break` belongs to the innermost loop around this page. With
            // none, it is a run-time error of the event, which `no_error`
            // cannot suppress, so it is never read as `stop`.
            C::Break { reason, code } => {
                if !self.inputs.host.in_loop() {
                    let mut info = self.inputs.host.failure(LifecycleRunFailure::BreakWithoutLoop {
                        source_path: self.inputs.source_path.to_path_buf(),
                        property: location.path().to_string(),
                    });
                    info.reason = LifecycleEvaluationReason::BreakWithoutLoop;
                    return Err(info);
                }
                let reason = self.eval_opt_string(reason.as_ref(), fm).map_err(classify)?;
                self.inputs.host.record_break(reason.clone(), *code);
                StackControl::Break { reason, code: *code }
            }
            C::Prep { .. } => unreachable!("`prep` is a returning action, run by `run_prep`"),
        })
    }

    /// Evaluate a `retry` or `resume` delay with its real value type and
    /// check it with the grammar's positive-duration rule. An omitted delay is
    /// no wait.
    ///
    /// A refusal is an evaluation failure of the event, so the control is
    /// never returned and no retry or resume budget is spent.
    fn resolve_delay(
        &self,
        verb: &str,
        delay: Option<&Expr>,
        location: &ActionLocation,
        fm: &SharedFrontmatter,
    ) -> Result<std::time::Duration, LifecycleErrorInfo> {
        let Some(expr) = delay else {
            return Ok(std::time::Duration::ZERO);
        };
        let value = self.evaluate_operand(expr, fm).map_err(|error| self.expr_error(verb, error))?;
        let Value::String(text) = &value else {
            return Err(self.expr_error(
                verb,
                LifecycleExprError::rule(
                    format!("`{verb}.delay` must evaluate to a duration string such as \"30s\", got {value}"),
                    LifecycleValueRule::NotAString { value: value.to_string() },
                ),
            ));
        };
        super::duration::parse_positive_duration(text).map_err(|source| {
            let property = location.path().field("delay").to_string();
            let error = super::error::LifecycleError::LifecycleInvalidDuration {
                source_path: self.inputs.source_path.to_path_buf(),
                property: property.clone(),
                event: self.inputs.signal.property_name().to_string(),
                source,
            };
            let mut info = self.error_or_action(verb, &error);
            info.property = Some(property);
            info
        })
    }

    /// Run a `prep` call to completion through the host.
    ///
    /// The target and the whole overlay evaluate first, as `proxy`'s do, so
    /// an evaluation failure calls nothing. A target that did not return
    /// successfully is a dispatch failure of this event, with the target's
    /// failure as its cause: the event takes its ordinary error route, and
    /// `no_error` suppresses it as it does a failed shell action.
    fn run_prep(
        &self,
        target: &Expr,
        with: &WithOverlay,
        location: &ActionLocation,
        fm: &SharedFrontmatter,
    ) -> Result<(), ActionFailure> {
        let (target, target_file) = self
            .render_target(target, fm)
            .map_err(|error| ActionFailure::Evaluation(self.expr_error("prep", error)))?;
        let (overlay, overlay_files) = self
            .resolve_with_overlay(with, &target, location, fm)
            .map_err(ActionFailure::Evaluation)?;
        let property = location.path().to_string();
        let call = PrepRequest {
            target: &target,
            target_file: target_file.as_ref(),
            overlay: &overlay,
            overlay_files: &overlay_files,
            frontmatter: fm,
            caller: self.inputs.source_path,
            file_resolution_context: self.inputs.file_resolution_context,
            property: &property,
        };
        match self.inputs.host.prep(&call) {
            Ok(()) => Ok(()),
            Err(PrepError::Unavailable) => Err(ActionFailure::Evaluation(self.inputs.host.failure(
                LifecycleRunFailure::PrepUnavailable {
                    source_path: self.inputs.source_path.to_path_buf(),
                    property,
                },
            ))),
            Err(PrepError::Failed { message, exit_code, snapshot, event }) => Err(ActionFailure::Dispatch(self.inputs.host.failure(
                LifecycleRunFailure::PrepFailed {
                    source_path: self.inputs.source_path.to_path_buf(),
                    property: property.clone(),
                    target: target.clone(),
                    message,
                    exit_code,
                    snapshot,
                    event,
                },
            ))),
        }
    }

    /// Evaluate a whole `proxy.with` or `retry.with` mapping into the typed
    /// overlay the target will receive.
    ///
    /// `target` names the document the overlay is built for in a diagnostic:
    /// the proxy target, or the current document for `retry`. `location` is the
    /// authored directive, whose last path segment names the verb.
    ///
    /// Every value goes through the same subtree composition the rest of the
    /// lifecycle surface uses, so `with:` adds no second interpolation
    /// grammar. The first failing value aborts the whole mapping.
    fn resolve_with_overlay(
        &self,
        with: &WithOverlay,
        target: &str,
        location: &ActionLocation,
        fm: &SharedFrontmatter,
    ) -> Result<(IndexMap<String, Value>, FileValueBindings), LifecycleErrorInfo> {
        // Capture the snapshot-less fallback context ONCE for the whole overlay,
        // then walk every leaf against it. Recursive `resolve_with_value`
        // evaluates each scalar leaf independently; without this a
        // `prepared_context: None` caller re-runs a demand-driven capture per
        // leaf. A prepared caller already reuses its single snapshot.
        match self.inputs.prepared_context {
            Some(_) => self.walk_with_overlay(self, with, target, location, fm),
            None => {
                let base = self
                    .inputs
                    .ctx_base_dir
                    .or(self.inputs.base_dir)
                    .unwrap_or_else(|| Path::new("."));
                let content = proxy_with_scan_content(with);
                let fallback = self.inputs.host.capture_overlay_context(base, &content);
                let walker = self.with_prepared_context(&fallback);
                self.walk_with_overlay(&walker, with, target, location, fm)
            }
        }
    }

    /// Walk `with`'s leaves through `walker`, rooting a diagnostic at the exact
    /// nested property on failure.
    fn walk_with_overlay(
        &self,
        walker: &StackExecutor<'_>,
        with: &WithOverlay,
        target: &str,
        location: &ActionLocation,
        fm: &SharedFrontmatter,
    ) -> Result<(IndexMap<String, Value>, FileValueBindings), LifecycleErrorInfo> {
        let mut overlay = IndexMap::with_capacity(with.len());
        let mut files = FileValueBindings::default();
        for (key, value) in with.iter() {
            let resolved = walker
                .resolve_with_value(value, fm)
                .and_then(|resolved| {
                    let (resolved, bound) = resolved.into_parts();
                    let resolved = reject_control_plane_template(self.inputs.host.registry(), key, resolved)?;
                    files.replace(&[ValuePathSegment::Key(key.clone())], bound);
                    Ok(resolved)
                })
                .map_err(|(suffix, error)| {
                    let cause = LifecycleCause::new(error);
                    self.inputs.host.failure(LifecycleRunFailure::WithEvaluationFailed {
                        source_path: self.inputs.source_path.to_path_buf(),
                        property: location.to_string(),
                        path: format!("with.{key}{suffix}"),
                        target: target.to_string(),
                        message: cause.to_string(),
                        cause: Some(cause),
                    })
                })?;
            overlay.insert(key.clone(), resolved);
        }
        Ok((overlay, files))
    }

    /// A `proxy` or `prep` target as text, with the file it is bound to when
    /// it copies a selected file whole: the handoff opens that entry rather
    /// than looking its spelling up again beside the calling document.
    fn render_target(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<(String, Option<FileValue>), LifecycleExprError> {
        let evaluated = self.evaluate_operand_tracked(expr, fm)?;
        let file = evaluated.file_value().cloned();
        Ok((scalar_string(evaluated.value()), file))
    }

    /// Resolve one `with:` value tree.
    ///
    /// On failure returns the path suffix *below* the overlay key (e.g.
    /// `.metadata.area`, `[2]`) alongside the reason, so the caller can root a
    /// diagnostic at the exact nested property without the value ever being
    /// echoed.
    ///
    /// A whole-value leaf keeps the files bound to what it read, at its
    /// position in the tree.
    fn resolve_with_value(
        &self,
        value: &WithValue,
        fm: &SharedFrontmatter,
    ) -> Result<EvaluatedValue, (String, LifecycleExprError)> {
        match value {
            WithValue::Null => Ok(EvaluatedValue::plain(Value::Null)),
            // Only a `set` mapping holds one, and `set` runs it separately.
            WithValue::Shell(shell) => Err((
                String::new(),
                LifecycleExprError::rule(
                    format!("`{}` is a shell value, which only a `set` action runs", shell.authored),
                    LifecycleValueRule::ShellValueOutsideSet { value: shell.authored.to_string() },
                ),
            )),
            WithValue::Scalar(expr) => self.resolve_typed_value(expr, fm).map_err(|msg| (String::new(), msg)),
            WithValue::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    self.resolve_with_value(item, fm)
                        .map_err(|(suffix, msg)| (format!("[{i}]{suffix}"), msg))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(EvaluatedValue::array),
            WithValue::Object(map) => {
                let mut object = EvaluatedValue::plain(Value::Object(Map::new()));
                for (k, v) in map {
                    let resolved = self
                        .resolve_with_value(v, fm)
                        .map_err(|(suffix, msg)| (format!(".{k}{suffix}"), msg))?;
                    object.set_at(&[ValuePathSegment::Key(k.clone())], resolved);
                }
                Ok(object)
            }
        }
    }

    /// Evaluate one expression at event time, **preserving its type**.
    ///
    /// The type-preserving counterpart of [`Self::render_message`], which folds
    /// everything to a display string via `scalar_string` — the path that
    /// reduces `proxy.target` to text. A whole-value span keeps its resolved
    /// `bool`/number/array/object/null; a mixed string interpolates and stays
    /// a string.
    ///
    /// An absent document property resolves to `null`. The resolved value is
    /// data: a `{{ … }}` inside it — at any depth of a container — reaches a
    /// `set:` or a `proxy.with:` target as text, never as a template.
    fn resolve_typed_value(&self, expr: &Expr, fm: &SharedFrontmatter) -> Result<EvaluatedValue, LifecycleExprError> {
        self.evaluate_operand_tracked(expr, fm)
    }

    /// Evaluate an optional expression to a display string.
    fn eval_opt_string(&self, expr: Option<&Expr>, fm: &SharedFrontmatter) -> Result<Option<String>, LifecycleExprError> {
        match expr {
            Some(expr) => Ok(Some(self.render_message(expr, fm)?)),
            None => Ok(None),
        }
    }

    /// Evaluate an optional expression to a non-negative integer count.
    fn eval_opt_u32(&self, expr: Option<&Expr>, fm: &SharedFrontmatter) -> Result<Option<u32>, LifecycleExprError> {
        let Some(expr) = expr else {
            return Ok(None);
        };
        let value = self.eval_expr(expr, fm)?;
        let n = value
            .as_f64()
            .ok_or_else(|| {
                LifecycleExprError::rule(
                    format!("expected a number, got {value}"),
                    LifecycleValueRule::NotANumber { value: value.to_string() },
                )
            })?;
        if n < 0.0 || n.fract() != 0.0 {
            return Err(LifecycleExprError::rule(
                format!("expected a non-negative whole number, got {n}"),
                LifecycleValueRule::NotAWholeNumber { value: n.to_string() },
            ));
        }
        Ok(Some(n as u32))
    }
}

/// Combined `ctx.*` scan content across a whole `with:` overlay, so a single
/// fallback [`ComposeContext`] capture covers every leaf.
///
/// A mixed-interpolation leaf is an [`Expr::StringLiteral`] whose raw text still
/// holds its `{{ … }}` spans, so that text is scanned directly; a whole-value
/// span is a parsed [`Expr`], scanned as its rendering. The union feeds
/// [`ComposeContext::capture_for_content`], which stays datetime-only when no
/// leaf references `ctx.*`.
fn proxy_with_scan_content(with: &WithOverlay) -> String {
    let mut content = String::new();
    for (_, value) in with.iter() {
        push_proxy_with_scan_content(value, &mut content);
    }
    content
}

/// Recursively append one `with:` value's scan content to `content`.
fn push_proxy_with_scan_content(value: &WithValue, content: &mut String) {
    match value {
        WithValue::Null => {}
        WithValue::Shell(shell) => {
            content.push(' ');
            content.push_str(&shell.authored);
        }
        WithValue::Scalar(Expr::StringLiteral(s)) => {
            content.push(' ');
            content.push_str(s);
        }
        WithValue::Scalar(expr) => {
            content.push(' ');
            content.push_str(&expr.to_string());
        }
        WithValue::Array(items) => {
            for item in items {
                push_proxy_with_scan_content(item, content);
            }
        }
        WithValue::Object(map) => {
            for (_, value) in map {
                push_proxy_with_scan_content(value, content);
            }
        }
    }
}

/// Whether an action operand is a template, interpolated once, rather than an
/// expression evaluated to data ([`evaluate_operand_in`]): an authored literal
/// body that [`is_deferred_template`] recognizes (the one template rule passive
/// operand validation also uses), or one holding an interpolation literal
/// (`{{{ … }}}`) or a literal token (`{{!…}}`), which only the compose pass
/// unwraps or refuses. Text whose `{{` the scanner recognizes as none of
/// these (an unclosed or escaped opener) stays the literal it is written as.
///
/// [`is_deferred_template`]: crate::markdown::compose::expression::is_deferred_template
pub fn is_template_operand(expr: &Expr) -> bool {
    let Expr::StringLiteral(text) = expr else {
        return false;
    };
    if crate::markdown::compose::expression::is_deferred_template(text) {
        return true;
    }
    let scan = ExpressionFinder::scan_plain(text);
    !scan.literals.is_empty() || !scan.tokens.is_empty()
}

/// Evaluate one action operand against an established state, as lifecycle
/// playback does: a template is interpolated, every other expression yields
/// data that is never scanned again.
///
/// Shared by event-time playback and a host's speculative resolution (speech
/// pre-warm), so both produce the same text from the same inputs.
///
/// ## Errors
///
/// The evaluation or compose failure.
pub fn evaluate_operand_in(
    expr: &Expr,
    state: &EffectiveState,
    view: Arc<BindingView>,
    globals: HashMap<String, RuntimeBinding<'static>>,
    resolution_context: Option<ResolutionContext>,
) -> Result<Value, LifecycleExprError> {
    match expr {
        Expr::StringLiteral(text) if is_template_operand(expr) => {
            interpolate_text_in(text, state, view, globals, resolution_context)
        }
        _ => evaluate_expr_in(expr, state, view, globals, resolution_context),
    }
}

/// The origin a lifecycle template diagnostic names: the authored property.
fn template_origin(property: &str) -> ShellCommandOrigin {
    ShellCommandOrigin::Frontmatter {
        key: property.to_string(),
        line: None,
    }
}

/// Whether a `set` value's failure refused a template command before it ran.
fn template_input_refusal(error: &ShellExpansionError) -> bool {
    matches!(
        error,
        ShellExpansionError::MissingValue { .. }
            | ShellExpansionError::TemplateValueRejected { .. }
            | ShellExpansionError::TemplateGrammar { .. }
            | ShellExpansionError::TemplateTarget { .. }
            | ShellExpansionError::Blacklisted { .. }
    )
}

fn evaluate_expr_in(
    expr: &Expr,
    state: &EffectiveState,
    view: Arc<BindingView>,
    globals: HashMap<String, RuntimeBinding<'static>>,
    resolution_context: Option<ResolutionContext>,
) -> Result<Value, LifecycleExprError> {
    evaluate_tracked_in(expr, state, view, globals, resolution_context).map(EvaluatedValue::into_value)
}

/// [`evaluate_expr_in`], keeping the files bound to the result.
fn evaluate_tracked_in(
    expr: &Expr,
    state: &EffectiveState,
    view: Arc<BindingView>,
    globals: HashMap<String, RuntimeBinding<'static>>,
    resolution_context: Option<ResolutionContext>,
) -> Result<EvaluatedValue, LifecycleExprError> {
    let lookup = layered_session(state, globals, Some(view), resolution_context)
        .map_err(|error| LifecycleExprError::Evaluate(Box::new(ExpressionError::Binding(Box::new(error)))))?;
    evaluate_with_bindings(expr, &lookup).map_err(|error| LifecycleExprError::Evaluate(Box::new(error)))
}

/// [`interpolate_text_in`], keeping the files a whole-value span copies.
///
/// The same interpolation [`SubtreeCompose`] runs for one string, read
/// through its trace so a whole-value `{{ … }}` keeps the files bound to its
/// result; mixed text is new text and is bound to nothing.
fn interpolate_text_tracked_in(
    text: &str,
    state: &EffectiveState,
    view: Arc<BindingView>,
    globals: HashMap<String, RuntimeBinding<'static>>,
    resolution_context: Option<ResolutionContext>,
) -> Result<EvaluatedValue, LifecycleExprError> {
    use crate::markdown::compose::interpolation::rewrite::interpolate_value_traced;
    use crate::markdown::compose::interpolation::{Evaluator, ExpressionFailurePolicy};
    let session = layered_session(state, globals, Some(view), resolution_context)
        .map_err(|error| LifecycleExprError::Compose(Box::new(association_error(error))))?;
    let evaluator = Evaluator::new(&session);
    let (value, _, _, trace) =
        interpolate_value_traced(text, &evaluator, ExpressionFailurePolicy::Strict, "subtree-compose", None, None)
            .map_err(|failure| LifecycleExprError::Compose(failure.error))?;
    Ok(EvaluatedValue::new(value, trace.map(|trace| trace.files).unwrap_or_default()))
}

/// A failed association, on the typed interpolation channel subtree compose
/// reports it on, so [`interpolate_text_tracked_in`] fails exactly as
/// [`interpolate_text_in`] does.
fn association_error(error: crate::markdown::compose::expression::BindingError) -> crate::markdown::MarkdownError {
    let root = error.root().to_string();
    crate::markdown::MarkdownError::Interpolation {
        key: None,
        expression: root.clone(),
        source: Box::new(crate::markdown::SourceRef::Effective { rendered: root, origin_key: None }),
        cause: Box::new(ExpressionError::Binding(Box::new(error))),
    }
}

fn interpolate_text_in(
    text: &str,
    state: &EffectiveState,
    view: Arc<BindingView>,
    globals: HashMap<String, RuntimeBinding<'static>>,
    resolution_context: Option<ResolutionContext>,
) -> Result<Value, LifecycleExprError> {
    let value = Value::String(text.to_string());
    let compose = SubtreeCompose::new(&value, state)
        .with_globals(globals)
        .with_binding_view(view);
    let compose = match resolution_context {
        Some(context) => compose.with_resolution_context(context),
        None => compose,
    };
    compose
        .compose()
        .map_err(|error| LifecycleExprError::Compose(Box::new(error)))
}

/// Refuse template syntax in a `with:` value that becomes lifecycle
/// configuration in the target.
///
/// Every other overlay key reaches the target as a data layer, so a `{{ … }}`
/// in it is text. A key the host's registry names as a lifecycle stack
/// (`success:`, `loop:`, … under Claudine) is different: the
/// target reparses it as its own stack or loop, and those strings are
/// evaluated at event time, outside compose. Run-time data carrying template
/// syntax there would become an instruction, so it fails closed. On failure
/// returns the path suffix below the key, as
/// [`StackExecutor::resolve_with_value`] does.
fn reject_control_plane_template(
    registry: &EventRegistry,
    key: &str,
    resolved: Value,
) -> Result<Value, (String, LifecycleExprError)> {
    if !registry.authored_event_keys().contains(&key) {
        return Ok(resolved);
    }
    match first_template_span(&resolved, &mut String::new()) {
        None => Ok(resolved),
        Some((suffix, span)) => Err((
            suffix,
            LifecycleExprError::rule(
                format!(
                    "the value holds `{span}`, but `{key}` becomes the target's lifecycle \
                     configuration, where template syntax would run as an instruction"
                ),
                LifecycleValueRule::TemplateInConfiguration { key: key.to_string(), found: span.to_string() },
            ),
        )),
    }
}

/// The path suffix and text of the first `{{ … }}` span anywhere in `value`.
fn first_template_span(value: &Value, suffix: &mut String) -> Option<(String, String)> {
    match value {
        Value::String(text) => ExpressionFinder::find_all_plain(text)
            .first()
            .map(|span| (suffix.clone(), text[span.start..span.end].to_string())),
        Value::Array(items) => items.iter().enumerate().find_map(|(index, item)| {
            let mark = suffix.len();
            suffix.push_str(&format!("[{index}]"));
            let found = first_template_span(item, suffix);
            suffix.truncate(mark);
            found
        }),
        Value::Object(map) => map.iter().find_map(|(key, item)| {
            let mark = suffix.len();
            suffix.push_str(&format!(".{key}"));
            let found = first_template_span(item, suffix);
            suffix.truncate(mark);
            found
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
