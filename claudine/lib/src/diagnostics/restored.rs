//! The inverse of the snapshot boundary: a [`DiagnosticSnapshot`] rehydrated
//! into a live [`Diagnostic`].
//!
//! [`snapshot`](super::snapshot) exists because concrete Rust error values
//! cannot be cloned, stored, or sent. Some of them are captured *early* and
//! carried through a `Clone` record — `CompositionPrepContext` snapshots the
//! launch-detection failure at prep time so `--repo` can fail hard on it much
//! later. In-process captures also carry the original public event. When
//! the boundary acts on the failure, its readers share that occurrence.
//! When only the native snapshot is available, it has to become an error again,
//! and the tempting shortcut is to lift `snapshot.message` into an `eyre!`
//! string. That is a *second* erasure: the code, category, disposition,
//! origin, detail, and cause the projection preserved are thrown away at the
//! one boundary that still had them.
//!
//! [`RestoredDiagnostic`] is what a boundary returns instead. Its facets come
//! from the snapshot, so the failure re-enters
//! [`select_effective_diagnostic`](super::select_effective_diagnostic).
//! With a retained occurrence it also renders through the shared log entry.
//! Re-projecting one is a fixed point: `DiagnosticSnapshot::from_diagnostic`
//! over a `RestoredDiagnostic` yields the snapshot it was built from.
//!
//! ## Examples
//!
//! ```
//! use claudine::composition::CompositionError;
//! use claudine::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt, RestoredDiagnostic};
//!
//! let snapshot =
//!     DiagnosticSnapshot::from_diagnostic(&CompositionError::FileNotFound("a.md".into()));
//! let restored = RestoredDiagnostic::new(snapshot.clone());
//!
//! assert_eq!(DiagnosticSnapshot::from_diagnostic(&restored), snapshot);
//! ```

use std::error::Error as StdError;
use std::fmt;

use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::errors::{BlockError, ErrorHeader, StatusBlockExt};
use biscuit_terminal::terminal::Terminal;
use darkmatter::user_events::{catalog::EventOccurrence, presentation::LogEntry};
use serde_json::Value;

use super::{
    Category, CodeSpec, DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION, Diagnostic, DiagnosticCause,
    DiagnosticSnapshot, Disposition, Origin, Severity, code_spec,
};

/// The code a snapshot degrades to when its own code is absent from this
/// build's catalog.
///
/// Facets are owned strings precisely so a newer producer's code survives an
/// older consumer, but [`Diagnostic::code`] returns `&'static str` and an
/// arbitrary owned string cannot become one. A snapshot restored *in-process*
/// always names a code this binary compiled, so the fallback is unreachable in
/// practice; it exists so restoration is total rather than fallible at a
/// boundary that has no better error to return. `detail` and `message` still
/// carry through untouched.
const UNKNOWN_CODE_FALLBACK: &str = "internal.bug";

/// A [`DiagnosticSnapshot`] presented as a live [`Diagnostic`] again.
///
/// Carries the snapshot verbatim; the facet accessors read the catalog row for
/// its `code` rather than re-parsing the owned facet strings, which is the
/// same derivation [`DiagnosticSnapshot::from_code`](super::DiagnosticSnapshotExt::from_code) uses.
#[derive(Debug, Clone)]
pub struct RestoredDiagnostic {
    snapshot: DiagnosticSnapshot,
    occurrence: Option<EventOccurrence>,
    /// The snapshot's one-level cause, itself restored, so
    /// [`next_registered_cause`](super::next_registered_cause) can reach it and
    /// a re-projection carries the same `cause`.
    cause: Option<Box<RestoredDiagnostic>>,
    /// Prose the restoring boundary adds in front of the snapshot's message —
    /// *why this failure is fatal here*, which the snapshot cannot know.
    /// Rendering and `Display` show it; the facets are untouched by it.
    context: Option<String>,
    spec: &'static CodeSpec,
}

impl RestoredDiagnostic {
    /// Restore `snapshot`, and its one-level cause, to a live diagnostic.
    pub fn new(snapshot: DiagnosticSnapshot) -> Self {
        let occurrence = super::user_events::from_snapshot(&snapshot);
        Self::from_captured_snapshot(snapshot, occurrence)
    }

    /// Retain the verdict selected from a live error beside its native snapshot.
    pub fn from_captured_snapshot(snapshot: DiagnosticSnapshot, occurrence: Option<EventOccurrence>) -> Self {
        let spec = resolve_spec(&snapshot.code);
        let cause = snapshot
            .cause
            .as_ref()
            .map(|cause| Box::new(Self::from_captured_snapshot(snapshot_from_cause(cause), None)));
        Self {
            snapshot,
            // Claudine delivers a restored failure; attributing once here keeps
            // every later selection on the same prepared view.
            occurrence: occurrence.as_ref().map(super::user_events::attributed),
            cause,
            context: None,
            spec,
        }
    }

    /// Capture a live diagnostic's native view and its selected public event.
    pub fn capture(diagnostic: &(dyn Diagnostic + 'static)) -> Self {
        use super::DiagnosticSnapshotExt;

        Self::from_captured_snapshot(DiagnosticSnapshot::from_diagnostic(diagnostic), super::user_events::selected(diagnostic))
    }

    /// Carry the event selected at the capture boundary beside the native snapshot.
    #[must_use]
    pub fn with_occurrence(mut self, occurrence: EventOccurrence) -> Self {
        self.occurrence = Some(super::user_events::attributed(&occurrence));
        self
    }

    /// The captured occurrence, or the verdict still established by a saved snapshot.
    pub fn occurrence(&self) -> Option<&EventOccurrence> {
        self.occurrence.as_ref()
    }

    /// Supply the boundary's reason for acting on this failure.
    /// The public entry shows this context as evidence.
    #[must_use]
    pub fn with_context(mut self, context: impl Into<String>) -> Self {
        let context = context.into();
        if let Some(occurrence) = self.occurrence.take() {
            let mut evidence = occurrence.evidence().clone();
            evidence.notes.push(context.clone());
            self.occurrence = Some(occurrence.with_evidence(evidence));
        }
        self.context = Some(context);
        self
    }

    /// The snapshot this diagnostic was restored from.
    pub fn snapshot(&self) -> &DiagnosticSnapshot {
        &self.snapshot
    }
}

/// The catalog row for `code`, degrading to [`UNKNOWN_CODE_FALLBACK`].
fn resolve_spec(code: &str) -> &'static CodeSpec {
    code_spec(code).unwrap_or_else(|| {
        code_spec(UNKNOWN_CODE_FALLBACK).expect("the fallback code is in the locked catalog")
    })
}

/// Widen a one-level [`DiagnosticCause`] back into a causeless snapshot.
fn snapshot_from_cause(cause: &DiagnosticCause) -> DiagnosticSnapshot {
    DiagnosticSnapshot {
        schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
        category: cause.category.clone(),
        code: cause.code.clone(),
        disposition: cause.disposition.clone(),
        origin: cause.origin.clone(),
        severity: cause.severity.clone(),
        detail: cause.detail.clone(),
        message: cause.message.clone(),
        cause: None,
        frontmatter_excerpt: None,
    }
}

impl fmt::Display for RestoredDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = &self.snapshot.message;
        match &self.context {
            Some(context) => write!(f, "{context}: {message}"),
            None => f.write_str(message),
        }
    }
}

impl StdError for RestoredDiagnostic {
    /// Deliberately `None`: the restored cause reaches the selection walk
    /// through [`Diagnostic::diagnostic_source`] instead, so `color_eyre`'s
    /// cause-chain fallback does not print a second, near-identical line for a
    /// projection of the same failure.
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        None
    }
}

impl BlockError for RestoredDiagnostic {
    fn status_block(&self, _term: &Terminal) -> StatusBlock {
        StatusBlock::new(StatusState::Error)
            .error_header(ErrorHeader::new("Error", self.spec.code))
            .body(self.to_string())
    }

    fn block_source(&self) -> Option<&(dyn BlockError + 'static)> {
        self.cause.as_deref().map(|cause| cause as &dyn BlockError)
    }

    fn report_block_error(&self, term: &Terminal) -> String {
        if let Some(occurrence) = self.occurrence() {
            return LogEntry::new(occurrence, None).with_timestamps(true).render(term);
        }
        let mut rendered = self.status_block(term).render(term);
        if let Some(excerpt) = &self.snapshot.frontmatter_excerpt {
            rendered.push_str(&excerpt.render_appendix(term));
        }
        rendered
    }
}

impl Diagnostic for RestoredDiagnostic {
    fn category(&self) -> Category {
        self.spec.category
    }

    fn code(&self) -> &'static str {
        self.spec.code
    }

    fn disposition(&self) -> Disposition {
        self.spec.disposition
    }

    fn origin(&self) -> Origin {
        self.spec.origin
    }

    fn detail(&self) -> Value {
        self.snapshot.detail.clone()
    }

    fn severity(&self) -> Severity {
        self.spec.severity()
    }

    fn diagnostic_source(&self) -> Option<&(dyn StdError + 'static)> {
        self.cause
            .as_deref()
            .map(|cause| cause as &(dyn StdError + 'static))
    }
}

#[cfg(test)]
mod tests;
