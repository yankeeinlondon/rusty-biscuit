//! Lifecycle execution context: the values of the lifecycle globals `err` and
//! `timing`.
//!
//! The values are Darkmatter's lifecycle envelope
//! ([`darkmatter::lifecycle::context`]), re-exported here. The constructors
//! that read Claudine's error types or its diagnostic catalog are
//! [`LifecycleErrorInfoExt`].
//!
//! These globals supplement the document state at event time. Which scopes
//! declare them, and as what, is the binding catalog's policy
//! ([`super::bindings`]); this module owns their values. Both are eager: they
//! are already captured by the time the event fires. The late-binding *facts* —
//! `current.<key>` — are not globals at all. They are a Darkmatter reserved
//! root served by the request's `CurrentAuthority`, which the executor installs
//! on the event's effective state (spec R30–R33).
//!
//! ## `err`
//!
//! Carries the finished classified occurrence into `blocked`, `failure`, and
//! optional-error `finalize`. Reports and handlers share its UTC time, code,
//! message, detail, and immediate cause. Diagnostic snapshots remain the
//! persistence representation; their retired aliases are not lifecycle fields.
//!
//! ## `timing`
//!
//! Carries observed durations. All fields are optional so the public shape
//! never commits to a value the runtime may not have captured.
//!
use std::error::Error as StdError;

pub use darkmatter::lifecycle::context::{
    LifecycleCause, LifecycleErrorInfo, LifecycleEvaluationReason, LifecycleTiming,
};

use super::executor::LifecycleExprError;

use super::super::error::CompositionError;
use crate::diagnostics::ClaudineDiagnostics;
use crate::error::ClaudineError;
use crate::harness::error::HarnessError;

/// The [`LifecycleErrorInfo`] constructors that read Claudine's error types and
/// its diagnostic catalog ([`ClaudineDiagnostics`]).
///
/// Each delegates the projection to Darkmatter's catalog-taking constructor,
/// so `err.*`, terminal rendering, and machine output keep reading one value.
pub trait LifecycleErrorInfoExt: Sized {
    /// Build the snapshot from a [`ClaudineError`], capturing its
    /// [`Diagnostic`](crate::diagnostics::Diagnostic) facets so `err.code` /
    /// `err.detail.*` project as the classified event. Covers the
    /// top-level Claudine and provider error surface (`provider.unavailable`,
    /// `io.*`, `config.*`, `usage.*`, …).
    fn from_claudine_error(err: &ClaudineError) -> Self;

    /// Build the snapshot from a [`HarnessError`], capturing its
    /// [`Diagnostic`](crate::diagnostics::Diagnostic) facets so `err.code` /
    /// `err.detail.*` project as the classified event.
    fn from_harness_error(err: &HarnessError) -> Self;

    /// Build the snapshot from a [`CompositionError`], capturing its
    /// [`Diagnostic`](crate::diagnostics::Diagnostic) facets so `err.code` /
    /// `err.detail.*` project as the classified event. The error's
    /// lifecycle cause and frontmatter excerpt are kept.
    fn from_composition_error(err: &CompositionError) -> Self;

    /// Build the snapshot from a [`ProxyCommitError`], keeping whichever
    /// concrete error the failed hand-off carried.
    ///
    /// A refused hand-off is routed through the source's `failure`/`finalize`
    /// like any other setup failure, so its `err.*` facets must be as typed as
    /// a resolution or cycle failure reached any other way — a proxy cycle
    /// projects `err.code` off its [`CompositionError`], not off a rendered
    /// string. Resolution failures carry the authoring-context
    /// [`CompositionError::InvalidFileReference`] wrapper; its typed resolver
    /// remains the source.
    ///
    /// [`ProxyCommitError`]: crate::composition::ProxyCommitError
    fn from_proxy_commit_error(err: &crate::composition::ProxyCommitError) -> Self;

    /// Build the snapshot from an arbitrary error, preferring the effective
    /// diagnostic and falling back to a facet-less action failure labeled
    /// `verb` when nothing in the chain is registered; see
    /// [`LifecycleErrorInfo::from_error_or_action_with`].
    ///
    /// The seam for a boundary that holds a typed error behind an opaque
    /// `color_eyre` `Report` or a `Box<dyn Error>`.
    fn from_error_or_action(verb: impl Into<String>, error: &(dyn StdError + 'static)) -> Self;

    /// [`Self::from_error_or_action`] for an event-time evaluation failure,
    /// keeping the typed error as [`LifecycleErrorInfo::cause`].
    fn from_expr_error(verb: impl Into<String>, error: LifecycleExprError) -> Self;

    /// Build a snapshot for a failed lifecycle stack action; see
    /// [`LifecycleErrorInfo::from_action_failure_with`].
    ///
    /// A recognized runtime `error_kind` supplies the classification. The
    /// label-only fallback keeps its recorded severity until the caller has a
    /// captured provider occurrence. An `agent/*` or `session/*` verdict
    /// names the label as its `reason`; `msg` stays the native message and is
    /// not one of that event's facts. `msg` passes through
    /// [`concise_message`](crate::harness::concise_message), the same hygiene
    /// [`failure_message`](crate::harness::failure_message) applies on the
    /// provider-attempt path: normalized to one escape-free line, not
    /// shortened. The pass is idempotent, so the provider cascade's
    /// `(attempt N)` suffix survives it intact.
    fn from_action_failure(verb: impl Into<String>, msg: impl Into<String>) -> Self;

    /// [`Self::from_action_failure`] for a failure whose cause the caller
    /// proved: the event sends `fault` as `action_failure` with its operands,
    /// and `msg` stays the native message.
    fn from_action_fault(verb: impl Into<String>, msg: impl Into<String>, fault: darkmatter::lifecycle::error::ActionFault) -> Self;

    /// Capture an authored `error` directive raised from `event`'s stack
    /// (`None` where no single event owns the stack). `reason` is the
    /// directive's own text, published (folded onto one line, like `msg`) as
    /// `authored_message`; a reasonless `error` publishes none, and `msg`
    /// takes `fallback`'s host wording.
    fn from_explicit_error(event: Option<&str>, reason: Option<&str>, fallback: impl Into<String>) -> Self;
}

impl LifecycleErrorInfoExt for LifecycleErrorInfo {
    fn from_claudine_error(err: &ClaudineError) -> Self {
        let mut info = Self::from_selection_with(&ClaudineDiagnostics, "ClaudineError", variant_name_from_debug(err), err);
        info.event = crate::diagnostics::user_events::from_claudine_error(err).into();
        info
    }

    fn from_harness_error(err: &HarnessError) -> Self {
        let variant = if matches!(err, HarnessError::ShellApprovalUnavailable { .. }) {
            "ShellCommandDenied".to_string()
        } else { variant_name_from_debug(err) };
        let mut info = Self::from_selection_with(&ClaudineDiagnostics, "HarnessError", variant, err);
        info.event = crate::diagnostics::user_events::from_harness_error(err).into();
        info
    }

    fn from_composition_error(err: &CompositionError) -> Self {
        let occurrence = err.user_event_occurrence();
        // The public event uses the selected occurrence. The compatibility
        // snapshot keeps the check's underlying variant and source chain.
        let err = err.checked_cause();
        let mut info = Self::from_selection_with(
            &ClaudineDiagnostics,
            "CompositionError",
            variant_name_from_debug(err),
            err,
        );
        info.cause = err.lifecycle_cause().cloned();
        if let Some(occurrence) = occurrence { info.event = occurrence.into(); }
        if let (Some(snapshot), Some(excerpt)) =
            (info.snapshot.as_mut(), err.frontmatter_excerpt())
        {
            snapshot.frontmatter_excerpt =
                Some(darkmatter::lifecycle::SourceExcerpt::new(excerpt.clone()));
        }
        info
    }

    fn from_proxy_commit_error(err: &crate::composition::ProxyCommitError) -> Self {
        match err {
            crate::composition::ProxyCommitError::Resolution { error, .. }
            | crate::composition::ProxyCommitError::Rejected(error) => {
                Self::from_composition_error(error)
            }
        }
    }

    fn from_error_or_action(verb: impl Into<String>, error: &(dyn StdError + 'static)) -> Self {
        let mut info = Self::from_error_or_action_with(&ClaudineDiagnostics, verb, error);
        if let Some(occurrence) = crate::diagnostics::user_events::selected(error) { info.event = occurrence.into(); }
        if info.event.occurrence().is_none() { info.event = action_occurrence(&info.variant, None).into(); }
        attribute_error(&mut info);
        info
    }

    fn from_expr_error(verb: impl Into<String>, error: LifecycleExprError) -> Self {
        let mut info = Self::from_expr_error_with(&ClaudineDiagnostics, verb, error);
        attribute_error(&mut info);
        info
    }

    fn from_action_failure(verb: impl Into<String>, msg: impl Into<String>) -> Self {
        let verb = verb.into();
        let mut info = Self::from_action_failure_with(&ClaudineDiagnostics, verb.clone(), msg);
        if let Some(occurrence) = crate::diagnostics::user_events::from_runtime_kind(&verb, serde_json::json!({"reason": &info.msg}), chrono::Utc::now()) {
            let occurrence = if info.snapshot.as_deref().is_some_and(|snapshot| {
                snapshot.severity == crate::diagnostics::Severity::Warning.as_str()
            }) {
                occurrence.with_severity(darkmatter::user_events::EventSeverity::Warn)
            } else {
                occurrence
            };
            info.event = occurrence.into();
        } else {
            info.event = action_occurrence(&verb, None).into();
        }
        info
    }

    fn from_action_fault(verb: impl Into<String>, msg: impl Into<String>, fault: darkmatter::lifecycle::error::ActionFault) -> Self {
        let verb = verb.into();
        let mut info = Self::from_action_failure_with(&ClaudineDiagnostics, verb.clone(), msg);
        info.event = action_occurrence(&verb, Some(&fault)).into();
        info
    }

    fn from_explicit_error(event: Option<&str>, reason: Option<&str>, fallback: impl Into<String>) -> Self {
        let fallback = fallback.into();
        let mut info = Self::from_explicit_error_with(&ClaudineDiagnostics, event, reason, || fallback);
        let mut detail = serde_json::json!({"reason": "authored_error", "action": "error"});
        if let Some(event) = event { detail["event"] = event.into(); }
        if reason.is_some() { detail["authored_message"] = info.msg.clone().into(); }
        let occurrence = failure_occurrence(detail);
        info.event = if info.snapshot.as_deref().is_some_and(|snapshot| snapshot.severity == crate::diagnostics::Severity::Warning.as_str()) {
            occurrence.with_severity(darkmatter::user_events::EventSeverity::Warn)
        } else {
            occurrence
        }.into();
        info
    }
}

/// An action failure with no classified cause names the action and, when
/// the caller proved one, the `fault` behind it.
fn action_occurrence(verb: &str, fault: Option<&darkmatter::lifecycle::error::ActionFault>) -> darkmatter::user_events::catalog::EventOccurrence {
    let mut detail = serde_json::json!({"reason": "action_failed", "action": verb});
    if let Some(fault) = fault {
        // The fault's own serializer writes `action_failure` and operands.
        let info = LifecycleErrorInfo::from_action_fault_with(&ClaudineDiagnostics, verb, String::new(), fault.clone());
        if let Some(occurrence) = info.event.occurrence() { detail = occurrence.facts().detail().clone(); }
        if let Some(detail) = detail.as_object_mut() { detail.remove("certain"); }
    }
    failure_occurrence(detail)
}

fn failure_occurrence(detail: serde_json::Value) -> darkmatter::user_events::catalog::EventOccurrence {
    use darkmatter::user_events::{EventDisposition, EventFacts, EventOrigin, EventSeverity};
    let serde_json::Value::Object(detail) = detail else { unreachable!("lifecycle failure facts are an object") };
    let mut facts = EventFacts::new("lifecycle/failed".parse().expect("registered action failure"),
        detail, EventSeverity::Error, chrono::Utc::now()).expect("typed action failure");
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts.app = darkmatter::user_events::EventApp::Claudine;
    darkmatter::user_events::catalog::EventOccurrence::new(facts).expect("action failure has remediation facts")
}

/// Attribute the `err` a Claudine handler reads to Claudine, whichever library
/// classified it; the delivery claim is shared with the original.
pub(crate) fn attribute_error(info: &mut LifecycleErrorInfo) {
    if let Some(occurrence) = info.event.occurrence()
        && occurrence.facts().app != darkmatter::user_events::EventApp::Claudine
    {
        info.event = crate::diagnostics::user_events::attributed(occurrence).into();
    }
}

/// Extract the variant name from a `Debug` rendering of an error.
///
/// `thiserror::Error` derive produces a `Debug` impl whose leading token
/// is the variant name (e.g. `Io(...)`, `ShellCommandDenied { ... }`,
/// `LifecycleInvalid { .. }`). We slice up to the first `(`, `{`, or
/// whitespace to recover that name.
fn variant_name_from_debug<T: std::fmt::Debug>(err: &T) -> String {
    let rendered = format!("{err:?}");
    let end = rendered
        .find(['(', ' ', '{'])
        .unwrap_or(rendered.len());
    rendered[..end].to_string()
}

#[cfg(test)]
mod tests;
