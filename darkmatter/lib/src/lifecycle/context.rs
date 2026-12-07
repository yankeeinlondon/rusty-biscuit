//! The values of the lifecycle globals `err` and `timing`.
//!
//! These globals supplement the document state at event time. Which scopes
//! declare them is the host's binding policy; this module owns their values.
//! Both are eager: they are already captured by the time the event fires.
//!
//! ## `err`
//!
//! Carries the selected finished user event into error-carrying lifecycle
//! events. Its code, text, classification, evidence, and occurrence time are
//! shared with machine reports and human display.
//!
//! ## `timing`
//!
//! Carries observed durations. All fields are optional so the public shape
//! never commits to a value the runtime may not have captured.

use std::error::Error as StdError;
use std::sync::Arc;

use serde_json::Value;

use super::envelope::{DiagnosticCatalog, DiagnosticSnapshot, concise_message};
use super::error::LifecycleExprError;
use crate::markdown::MarkdownError;
use crate::markdown::compose::expression::ExpressionError;

/// Why an event-time lifecycle evaluation failed.
///
/// Typed so a renderer chooses a remediation without matching message text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LifecycleEvaluationReason {
    /// An expression raised: a malformed span, an unknown function, an
    /// unavailable global, or a function error.
    #[default]
    Expression,
    /// A `break` fired outside any loop.
    BreakWithoutLoop,
}

/// The selected lifecycle failure and its retained internal diagnostic snapshot.
/// Public lifecycle expressions read the finished user event through `to_value`.
#[derive(Debug, Clone, PartialEq)]
pub struct LifecycleErrorInfo {
    /// Internal source type retained for host and persistence adapters.
    pub kind: &'static str,

    /// Internal variant or action name retained for host adapters.
    pub variant: String,

    /// Normalized source message, retained independently of prepared event text.
    pub msg: String,

    /// Historical diagnostic snapshot retained for existing persistence and wire users.
    pub snapshot: Option<Box<DiagnosticSnapshot>>,

    /// Dotted lifecycle property that raised (`success.say`,
    /// `start.stack[0].when`), attached with [`Self::at_property`]. It fills
    /// `detail.property` when the selected template admits that field.
    pub property: Option<String>,

    /// Why an event-time evaluation failed, recovered by downcasting the
    /// reported error itself to [`LifecycleExprError`] (the source chain is not
    /// walked), or set by an executor that refuses a directive it cannot run
    /// yet. Not projected into `err.*`.
    pub reason: LifecycleEvaluationReason,

    /// The typed error an event-time or sequence task-value evaluation raised,
    /// kept so a library caller can inspect the original Darkmatter failure.
    /// Not projected into `err.*`; `None` for every other failure.
    pub cause: Option<LifecycleCause>,
    /// Classified stopping occurrence, shared by lifecycle, machine, and display readers.
    pub event: crate::user_events::catalog::EventAttachment,
}

/// The typed error behind a lifecycle evaluation failure, shared by every copy
/// of the [`LifecycleErrorInfo`] and host error that report it.
///
/// Its [`Error::source`](StdError::source) is the Darkmatter error itself
/// ([`ExpressionError`] or [`MarkdownError`]), so a caller can downcast it from
/// any error chain that carries this cause.
#[derive(Debug, Clone)]
pub struct LifecycleCause(Arc<LifecycleExprError>);

impl LifecycleCause {
    /// Share `error` as a cause.
    pub fn new(error: LifecycleExprError) -> Self {
        Self(Arc::new(error))
    }

    /// The shared evaluation error.
    pub fn error(&self) -> &LifecycleExprError {
        &self.0
    }

    /// The Darkmatter expression error, wherever the evaluation raised it: a
    /// direct evaluation, or the cause of an interpolation failure.
    pub fn expression_error(&self) -> Option<&ExpressionError> {
        match self.0.as_ref() {
            LifecycleExprError::Evaluate(error) => Some(error),
            LifecycleExprError::Compose(error) => match error.as_ref() {
                MarkdownError::Interpolation { cause, .. } => Some(cause),
                _ => None,
            },
            LifecycleExprError::Prose(_) | LifecycleExprError::Rule { .. } | LifecycleExprError::Context(_) => None,
        }
    }
}

/// Two causes are equal when they render the same failure: equality of a
/// [`LifecycleErrorInfo`] compares what it reports, not error identity.
impl PartialEq for LifecycleCause {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.to_string() == other.0.to_string()
    }
}

impl std::fmt::Display for LifecycleCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl StdError for LifecycleCause {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self.0.as_ref() {
            LifecycleExprError::Evaluate(error) => Some(error.as_ref()),
            LifecycleExprError::Compose(error) => Some(error.as_ref()),
            LifecycleExprError::Context(error) => Some(error.as_ref()),
            LifecycleExprError::Prose(_) | LifecycleExprError::Rule { .. } => None,
        }
    }
}

impl LifecycleErrorInfo {
    /// Classified view shared with the selected failure.
    pub fn user_event(&self) -> Option<Arc<crate::user_events::UserEvent>> { self.event.finished() }

    /// Build from the diagnostic `catalog` selects for `error`'s chain,
    /// labeled `kind`/`variant`, falling back to `error`'s own normalized prose
    /// when the chain has none.
    pub fn from_selection_with(
        catalog: &dyn DiagnosticCatalog,
        kind: &'static str,
        variant: String,
        error: &(dyn StdError + 'static),
    ) -> Self {
        let mut info = match catalog.select(error) {
            Some(snapshot) => Self::from_snapshot(kind, variant, snapshot),
            None => {
                Self {
                    kind,
                    variant,
                    msg: concise_message(&error.to_string()),
                    snapshot: None,
                    property: None,
                    reason: LifecycleEvaluationReason::Expression,
                    cause: None,
                    event: Default::default(),
                }
            }
        };
        info.event = crate::user_events::execution::error_attachment(error);
        info
    }

    /// Retain the typed occurrence selected from an arbitrary error's chain,
    /// with the catalog's snapshot kept for its existing persistence consumers.
    /// An unclassified chain falls back to a failed lifecycle action labeled
    /// `verb`. Passing only prose would lose the typed verdict and evidence.
    pub fn from_error_or_action_with(
        catalog: &dyn DiagnosticCatalog,
        verb: impl Into<String>,
        error: &(dyn StdError + 'static),
    ) -> Self {
        Self::from_reported_error_with(catalog, verb, error, crate::user_events::execution::error_attachment(error))
    }

    /// Carry the occurrence the host already selected from its report,
    /// keeping the catalog's snapshot from the original error chain.
    pub fn from_reported_error_with(
        catalog: &dyn DiagnosticCatalog,
        verb: impl Into<String>,
        error: &(dyn StdError + 'static),
        event: crate::user_events::catalog::EventAttachment,
    ) -> Self {
        let variant = verb.into();
        let mut info = match catalog.select(error) {
            Some(snapshot) => Self::from_snapshot("LifecycleAction", variant, snapshot),
            None => Self::from_action_failure_with(catalog, variant, error.to_string()),
        };
        if event.occurrence().is_some() {
            info.event = event;
            return info;
        }
        if let Some(fault) = super::error::ActionFaultError::fault_in(error) {
            info.event = Self::action_event(&info.variant, &info.msg, Some(&fault));
            return info;
        }
        let mut current = Some(error);
        while let Some(cause) = current {
            if let Some(markdown) = cause.downcast_ref::<MarkdownError>()
                && let Some(warning) = markdown.blocked_diagnostics().and_then(|warnings| warnings.first())
            {
                info.event = warning.event.clone();
                return info;
            }
            current = cause.source();
        }
        // Nothing classified the failure. An operating-system error in the
        // chain is still a fact the event can carry, in the system's words.
        if let Some(os_error) = std::iter::successors(Some(error), |cause| (*cause).source())
            .find_map(|cause| cause.downcast_ref::<std::io::Error>())
        {
            let fault = super::error::ActionFault::OperatingSystem { os_error: os_error.to_string() };
            info.event = Self::action_event(&info.variant, &info.msg, Some(&fault));
        }
        info
    }

    /// [`Self::from_error_or_action_with`] for an event-time evaluation
    /// failure, keeping the typed error as [`Self::cause`].
    pub fn from_expr_error_with(
        catalog: &dyn DiagnosticCatalog,
        verb: impl Into<String>,
        error: LifecycleExprError,
    ) -> Self {
        let mut info = Self::from_error_or_action_with(catalog, verb, &error);
        info.cause = Some(LifecycleCause::new(error));
        info
    }

    /// Capture a failed lifecycle action when no typed underlying diagnostic
    /// is available. `msg` is the native message; the event names the action
    /// and no cause. Use [`Self::from_action_fault_with`] when the cause is
    /// known.
    pub fn from_action_failure_with(
        catalog: &dyn DiagnosticCatalog,
        verb: impl Into<String>,
        msg: impl Into<String>,
    ) -> Self {
        Self::action_failure(catalog, verb, msg, None)
    }

    /// [`Self::from_action_failure_with`] whose event also sends `fault`.
    pub fn from_action_fault_with(
        catalog: &dyn DiagnosticCatalog,
        verb: impl Into<String>,
        msg: impl Into<String>,
        fault: super::error::ActionFault,
    ) -> Self {
        Self::action_failure(catalog, verb, msg, Some(fault))
    }

    fn action_failure(
        catalog: &dyn DiagnosticCatalog,
        verb: impl Into<String>,
        msg: impl Into<String>,
        fault: Option<super::error::ActionFault>,
    ) -> Self {
        let variant = verb.into();
        let msg = concise_message(&msg.into());
        let snapshot = catalog.snapshot_for_error_kind(&variant, msg.clone()).map(Box::new);
        let event = Self::action_event(&variant, &msg, fault.as_ref());
        Self {
            kind: "LifecycleAction",
            variant,
            msg,
            snapshot,
            property: None,
            reason: LifecycleEvaluationReason::Expression,
            cause: None,
            event,
        }
    }

    /// The `lifecycle/failed` occurrence of the failed action `verb`, with
    /// `fault` when its cause is known. `msg` is the native message the
    /// legacy record keeps and the event never sends.
    fn action_event(verb: &str, msg: &str, fault: Option<&super::error::ActionFault>) -> crate::user_events::catalog::EventAttachment {
        let mut record = crate::markdown::compose::expression::Diagnostic::projected(
            "dm.lifecycle.failure", crate::findings::Severity::Error, msg.to_string(), None,
        );
        let mut detail = serde_json::Map::new();
        detail.insert("reason".to_string(), "action_failed".into());
        detail.insert("action".to_string(), verb.into());
        if let Some(fault) = fault {
            fault.write_facts(&mut detail);
        }
        crate::user_events::document::attach(&mut record, "lifecycle/failed", serde_json::Value::Object(detail), true);
        record.event
    }

    /// Capture an authored `error` directive raised from `event`'s stack, as
    /// the host names it (`None` where no single event owns the stack).
    /// `reason` is the directive's own text, published (folded onto one line,
    /// like [`Self::msg`]) as `authored_message`; a reasonless `error`
    /// publishes none, and [`Self::msg`] takes `fallback`'s host wording.
    pub fn from_explicit_error_with(
        catalog: &dyn DiagnosticCatalog,
        event: Option<&str>,
        reason: Option<&str>,
        fallback: impl FnOnce() -> String,
    ) -> Self {
        let mut info = Self::from_action_failure_with(catalog, "error", reason.map_or_else(fallback, str::to_string));
        let authored = reason.map(|_| info.msg.clone());
        crate::user_events::execution::authored_error(&mut info, event, authored.as_deref());
        info
    }

    /// Retain an already-projected internal snapshot. Hosts attach their typed
    /// user-event occurrence separately before publishing lifecycle state.
    pub fn from_snapshot(kind: &'static str, variant: String, snapshot: DiagnosticSnapshot) -> Self {
        Self {
            kind,
            variant,
            msg: snapshot.message.clone(),
            snapshot: Some(Box::new(snapshot)),
            property: None,
            reason: LifecycleEvaluationReason::Expression,
            cause: None,
            event: Default::default(),
        }
    }

    /// Attach the lifecycle property that raised, unless a more specific one
    /// was already recorded.
    pub fn at_property(mut self, property: impl Into<String>) -> Self {
        if self.property.is_none() {
            self.property = Some(property.into());
        }
        if let (Some(property), Some(occurrence)) = (self.property.as_deref(), self.event.occurrence()) {
            self.event = occurrence.at_property(property).into();
        }
        self
    }

    /// The finished selected occurrence, shared with machine reports and display.
    /// Internal snapshots remain available to persistence readers, but their
    /// historical aliases are not part of the lifecycle object.
    pub fn to_value(&self) -> Value {
        self.user_event().map_or_else(
            || {
                let mut value = self.snapshot.as_ref().map_or_else(
                    || serde_json::json!({"detail": {}}),
                    |snapshot| serde_json::to_value(snapshot).expect("an internal snapshot is JSON"),
                );
                let object = value.as_object_mut().expect("a snapshot is an object");
                object.remove("schema_version");
                object.remove("category");
                if let Some(cause) = object.get_mut("cause").and_then(Value::as_object_mut) { cause.remove("category"); }
                object.insert("message".into(), self.msg.clone().into());
                object.insert("trail".into(), serde_json::json!([]));
                object.insert("related".into(), serde_json::json!([]));
                value
            },
            |event| serde_json::to_value(event).expect("a user event is JSON"),
        )
    }
}

/// Snapshot of the lifecycle-stack-only `timing` global.
///
/// Every field is optional so the runtime never has to synthesize a value
/// it did not actually measure. The field names match the dotted paths
/// lifecycle expressions use (`timing.document_ms`,
/// `timing.total_ms`, `timing.step_ms`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LifecycleTiming {
    /// Wall-clock duration of the current document's composition, in
    /// milliseconds. `None` when composition timing was not collected.
    pub document_ms: Option<u64>,

    /// Wall-clock duration of the whole run so far, in milliseconds. `None`
    /// when the runtime has not captured it.
    pub total_ms: Option<u64>,

    /// Wall-clock duration of the current sequence step, in milliseconds.
    /// `None` outside a sequence or when timing was not collected.
    pub step_ms: Option<u64>,
}

impl LifecycleTiming {
    /// Build a timing snapshot from wall-clock `Instant`s.
    ///
    /// `document_start` is sampled when the current document began executing;
    /// `run_start` is sampled when the enclosing run began and includes
    /// preceding sequence steps or loop iterations when present. Both elapse
    /// against the same monotonic clock at `at`.
    ///
    /// `document_ms` is always populated. `total_ms` is populated only when a
    /// `run_start` is supplied. `step_ms` is left `None`: there is no
    /// sequence-step clock to measure here, so the field is honestly omitted
    /// rather than synthesized.
    pub fn from_instants(
        document_start: std::time::Instant,
        run_start: Option<std::time::Instant>,
        at: std::time::Instant,
    ) -> Self {
        let document_ms = at.saturating_duration_since(document_start).as_millis() as u64;
        let total_ms = run_start.map(|s| at.saturating_duration_since(s).as_millis() as u64);
        Self {
            document_ms: Some(document_ms),
            total_ms,
            step_ms: None,
        }
    }

    /// Render the snapshot as a JSON object for evaluation lookups; an
    /// unmeasured field is absent rather than `null`.
    pub fn to_value(&self) -> Value {
        let mut obj = serde_json::Map::new();
        if let Some(ms) = self.document_ms {
            obj.insert("document_ms".to_string(), Value::from(ms));
        }
        if let Some(ms) = self.total_ms {
            obj.insert("total_ms".to_string(), Value::from(ms));
        }
        if let Some(ms) = self.step_ms {
            obj.insert("step_ms".to_string(), Value::from(ms));
        }
        Value::Object(obj)
    }
}

#[cfg(test)]
mod tests;
