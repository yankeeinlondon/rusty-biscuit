//! The host seam: what the executor asks the application that embeds it.
//!
//! The executor owns evaluation order, `set` snapshot semantics, deferred
//! spans, control directives, and error routing. Everything that depends on
//! the host's own model — which globals a scope can read, where `set` values
//! accumulate, the loop a `break` ends, how `prep` runs a target, the user's
//! shell policy, and how a failure is classified — is a [`LifecycleHost`]
//! method.

use std::collections::HashMap;
use std::error::Error as StdError;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::Value;

use crate::editor::{EditError, EditorService};
use crate::effects::EffectEngine;
use crate::markdown::compose::expression::{BindingView, ResolutionContext, RuntimeBinding};
use crate::markdown::compose::shell_expansion::{ShellExpansionError, ShellRuleSet};
use crate::markdown::compose::{ComposeContext, ContextBuildError, SharedFrontmatter};

use super::super::context::{LifecycleCause, LifecycleErrorInfo, LifecycleEvaluationReason};
use super::super::envelope::DiagnosticSnapshot;
use super::super::registry::EventRegistry;

/// The host's side of lifecycle execution.
///
/// One value serves one event (or one task stack): its answers may depend on
/// the scope the host evaluates that event in.
pub trait LifecycleHost {
    /// The host's events, which name the lifecycle keys a `with:` overlay
    /// must not fill with template syntax.
    fn registry(&self) -> &EventRegistry;

    /// The binding view and one runtime entry per lifecycle global the
    /// current scope declares.
    ///
    /// Unavailability is the view's decision, so an expression that reads a
    /// global the scope declares unavailable fails rather than reading `null`.
    fn bindings(&self) -> (Arc<BindingView>, HashMap<String, RuntimeBinding<'static>>);

    /// Dotted frontmatter keys an expression may read by their full name as
    /// well as by path (the effective state's name-coercion keys).
    fn name_coercion_keys(&self) -> Vec<String>;

    /// The expression resolution context for expressions authored by
    /// `source_path`, reusing `prepared_context` when there is one.
    ///
    /// `file_ref_fallback_dir` is diagnostic metadata for an implicit
    /// reference, never a resolution candidate.
    ///
    /// ## Errors
    ///
    /// The [`ContextBuildError`] when `file_resolution_context` fails
    /// validation.
    fn resolution_context(
        &self,
        source_path: &Path,
        prepared_context: Option<&ComposeContext>,
        file_resolution_context: &biscuit_file::FileResolutionContext,
        file_ref_fallback_dir: Option<&Path>,
    ) -> Result<ResolutionContext, ContextBuildError>;

    /// Capture the `ctx` snapshot a whole `with:` overlay evaluates against
    /// when the event carries no prepared one: rooted at `base`, scanned
    /// against `content`.
    fn capture_overlay_context(&self, base: &Path, content: &str) -> ComposeContext;

    /// `value` as the host stores evaluated data written into frontmatter,
    /// so a later preparation reads it back as data rather than as a
    /// template.
    fn persisted_data(&self, value: &Value) -> Value;

    /// Commit one `set` action's `updates` to the invocation's runtime state
    /// and return each destination's prior value, selected against
    /// `prior_base` when the runtime state holds none.
    ///
    /// The commit is atomic: a refusal leaves no partial batch.
    ///
    /// ## Errors
    ///
    /// The host's refusal (a reserved or invalid destination), which the
    /// executor reports as a dispatch failure of `set`.
    fn commit_set(
        &self,
        engine: &EffectEngine,
        updates: &IndexMap<String, Value>,
        prior_base: &SharedFrontmatter,
    ) -> Result<IndexMap<String, Value>, Box<dyn StdError + Send + Sync>>;

    /// [`Self::commit_set`] with the files the written values copied whole,
    /// keyed from the root of `updates` (`[spec]` for `set: { spec: … }`). A
    /// host that keeps runtime writes beyond the event records them beside the
    /// values, so a later read keeps reading the selected entry. The default
    /// keeps the values only.
    ///
    /// ## Errors
    ///
    /// As [`Self::commit_set`].
    fn commit_set_tracked(
        &self,
        engine: &EffectEngine,
        updates: &IndexMap<String, Value>,
        files: &crate::markdown::compose::FileValueBindings,
        prior_base: &SharedFrontmatter,
    ) -> Result<IndexMap<String, Value>, Box<dyn StdError + Send + Sync>> {
        let _ = files;
        self.commit_set(engine, updates, prior_base)
    }

    /// Whether the evaluation runs inside a loop iteration, where `break` has
    /// a loop to end.
    fn in_loop(&self) -> bool;

    /// Record a `break` against the innermost loop. Called only after
    /// [`Self::in_loop`] answered `true` and the reason evaluated.
    fn record_break(&self, reason: Option<String>, code: u8);

    /// Run a `prep` target to completion and return.
    ///
    /// ## Errors
    ///
    /// [`PrepError::Unavailable`] when this thread has no runner, or
    /// [`PrepError::Failed`] when the target did not return successfully.
    fn prep(&self, call: &PrepRequest<'_>) -> Result<(), PrepError>;

    /// The exclusions (`!` entries of every layer) of the run's captured
    /// `permissions.shell-commands`. A template-mode command whose shape an
    /// allow rule approved needs an approval of its own once filled values
    /// an exclusion matches
    /// ([`filled_template_needs_approval`](crate::markdown::compose::shell_expansion::filled_template_needs_approval)).
    ///
    /// ## Errors
    ///
    /// The configuration error when the `permissions` block is invalid; the
    /// command then does not run.
    fn shell_exclusions(&self) -> Result<ShellRuleSet, crate::config::load::ConfigError>;

    /// Whether the user interrupted the run; the cancellation probe.
    fn interrupted(&self) -> bool;

    /// Whether an interrupt ends this event's stack before its next item, as
    /// `stop` would. A host whose cancellation cleanup runs in a separate
    /// event answers `true` for its normal events; by default an interrupt
    /// never cuts a stack short.
    fn stops_on_interrupt(&self) -> bool {
        false
    }

    /// Told after each side effect the executor handed to the effect engine,
    /// whether it succeeded or failed, before any later expression of the
    /// stack evaluates: the effect may have written a file that a reused read
    /// depends on. A side effect refused before the engine ran (an argument
    /// that did not bind or evaluate) is not reported. By default nothing is
    /// reused across expressions, so there is nothing to forget.
    fn side_effect_attempted(&self) {}

    /// The service an `edit` action opens its file through. `None`, the
    /// default, means this host cannot run `edit`: reaching one is a failure
    /// of that action ([`EditError::Unsupported`]), never a skip.
    fn editor(&self) -> Option<&dyn EditorService> {
        None
    }

    /// Whether `name` is a sound effect the host can play.
    fn is_known_effect(&self, name: &str) -> bool;

    /// Classify an executor failure in the host's diagnostic catalog.
    fn failure(&self, failure: LifecycleRunFailure) -> LifecycleErrorInfo;
}

/// One evaluated `prep` call: the target and overlay have already resolved.
#[derive(Clone, Copy)]
pub struct PrepRequest<'a> {
    /// The evaluated target reference, as the directive resolved it.
    pub target: &'a str,
    /// The file the target expression copied whole, whose selected entry the
    /// call opens; `None` for a target that is only text.
    pub target_file: Option<&'a crate::markdown::compose::FileValue>,
    /// The evaluated `with:` overlay: data, never templates.
    pub overlay: &'a IndexMap<String, Value>,
    /// The files the overlay's values copied whole, keyed from its root.
    pub overlay_files: &'a crate::markdown::compose::FileValueBindings,
    /// The calling document's working state as the directive fires, with the
    /// writes earlier actions of the same stack made. A host that passes the
    /// caller's state to the target reads it here.
    pub frontmatter: &'a SharedFrontmatter,
    /// The document that authored the directive; the target resolves
    /// relative to it.
    pub caller: &'a Path,
    /// The caller's captured file-resolution context.
    pub file_resolution_context: &'a biscuit_file::FileResolutionContext,
    /// The authored path of the directive, e.g. `initialize[0].prep`.
    pub property: &'a str,
}

impl std::fmt::Debug for PrepRequest<'_> {
    /// Names the overlay's properties, never a value: the overlay and the
    /// caller's state may carry secrets.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrepRequest")
            .field("target", &self.target)
            .field("overlay", &self.overlay.keys().collect::<Vec<_>>())
            .field("caller", &self.caller)
            .field("property", &self.property)
            .finish_non_exhaustive()
    }
}

/// Why a `prep` call did not return successfully.
#[derive(Debug, Clone, PartialEq)]
pub enum PrepError {
    /// No runner is installed, so nothing was called.
    Unavailable,
    /// The target ran and did not return successfully.
    Failed {
        /// What the target reported.
        message: String,
        /// The non-zero status the target ended with, when it raised no error.
        exit_code: Option<i32>,
        /// The failure's own diagnostic identity, when it carried one.
        snapshot: Option<Box<DiagnosticSnapshot>>,
        /// The target's already classified occurrence, when it carried one.
        event: crate::user_events::catalog::EventAttachment,
    },
}

/// A lifecycle failure whose classification belongs to the host's catalog:
/// one the executor raised, or one the run guard's cancellation cleanup
/// raised.
///
/// Each variant carries the facts its diagnostic names; the host turns it into
/// the [`LifecycleErrorInfo`] that `err.*`, rendering, and machine output read.
#[derive(Debug)]
pub enum LifecycleRunFailure {
    /// An `effect` resolved to a name the host cannot play.
    UnknownEffect {
        /// The event's property name.
        event: String,
        /// The resolved effect name.
        name: String,
    },
    /// A template-mode shell command was refused before it ran.
    ShellTemplateRefused {
        /// The document that authored it.
        source_path: PathBuf,
        /// The authored property path.
        property: String,
        /// The command as authored; filled arguments may hold secrets.
        command: String,
        /// The refusal's rendered message.
        message: String,
        /// The refusal.
        error: ShellExpansionError,
    },
    /// An event-time expression in a lifecycle surface raised.
    EvaluationFailed {
        /// The document that authored it.
        source_path: PathBuf,
        /// The event's property name.
        event: String,
        /// The surface that raised (`set`).
        surface: String,
        /// The cause's message.
        message: String,
        /// The authored property path.
        property: Option<String>,
        /// Why the evaluation failed.
        reason: LifecycleEvaluationReason,
        /// The typed cause.
        cause: Option<LifecycleCause>,
    },
    /// A `break` ran outside any loop.
    BreakWithoutLoop {
        /// The document that authored it.
        source_path: PathBuf,
        /// The authored property path.
        property: String,
    },
    /// A `prep` ran on a thread with no runner.
    PrepUnavailable {
        /// The document that authored it.
        source_path: PathBuf,
        /// The authored property path.
        property: String,
    },
    /// A `prep` target did not return successfully.
    PrepFailed {
        /// The document that authored it.
        source_path: PathBuf,
        /// The authored property path.
        property: String,
        /// The evaluated target.
        target: String,
        /// What the target reported.
        message: String,
        /// The non-zero status the target ended with, when it raised no error.
        exit_code: Option<i32>,
        /// The target failure's own diagnostic identity.
        snapshot: Option<Box<DiagnosticSnapshot>>,
        /// The target's already classified occurrence, when it carried one.
        event: crate::user_events::catalog::EventAttachment,
    },
    /// A `proxy.with` or `retry.with` value failed to evaluate.
    WithEvaluationFailed {
        /// The document that authored it.
        source_path: PathBuf,
        /// The authored directive.
        property: String,
        /// The value's path below the directive (`with.key[0]`).
        path: String,
        /// The document the overlay was built for.
        target: String,
        /// The cause's message.
        message: String,
        /// The typed cause.
        cause: Option<LifecycleCause>,
    },
    /// An `edit` action did not complete: its target did not resolve, the
    /// host cannot lend an editor what it needs, the file could not be
    /// prepared, or the editor failed. A cancellation is never this failure.
    EditFailed {
        /// The document that authored it.
        source_path: PathBuf,
        /// The authored property path, e.g. `initialize[0].else[0].edit`.
        property: String,
        /// The resolved target, or the evaluated reference when it did not
        /// resolve.
        target: PathBuf,
        /// The typed cause.
        error: Box<EditError>,
    },
    /// Cancellation cleanup requested a recovery (`retry`, `resume`, `proxy`,
    /// or `defer`), which cancellation refuses: the cancellation keeps the
    /// terminal outcome.
    CancellationRecovery {
        /// The document whose cleanup requested it.
        source_path: PathBuf,
        /// The refused directive's verb.
        action: String,
    },
}
