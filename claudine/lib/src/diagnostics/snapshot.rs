//! The serialization boundary for a selected [`Diagnostic`].
//!
//! Concrete Rust error values never cross a process, wire, or persistence
//! boundary. At the last in-process boundary they project **once** into a
//! [`DiagnosticSnapshot`], and every downstream consumer reads that shared
//! shape rather than rebuilding facets from the error itself. Lifecycle state
//! retains one for persistence adapters while publishing its classified event;
//! MCP import reports serialize one per failed config (`mcp::import::ImportError`).
//!
//! Two rules make the snapshot survive version skew in both directions
//! (spec §D9):
//!
//! - **Facets are owned strings, not the closed in-process enums.** A newer
//!   producer may know a code an older consumer's enum cannot name; the older
//!   consumer must still read, store, and forward it. Re-narrowing a string to
//!   its enum is the *consumer's* choice, made where an unknown value can be
//!   handled — never a deserialization failure.
//! - **`detail` is an opaque [`Value`](serde_json::Value).** The catalog
//!   evolves additively, so a field added after a consumer shipped round-trips
//!   through it untouched.
//!
//! The snapshot types are Darkmatter's lifecycle envelope
//! ([`darkmatter::lifecycle::envelope`]), re-exported here. What reads
//! Claudine's catalog stays here: the [`DiagnosticSnapshotExt`] and
//! [`DiagnosticCauseExt`] constructors, and [`ClaudineDiagnostics`], the
//! catalog the envelope's own constructors are given.
//!
//! The snapshot is lossless for the *public diagnostic projection*, not for
//! arbitrary private source types: a cause with no Claudine facets is not
//! representable, and a deeper unregistered prose chain is not retained.
//!
//! ## Examples
//!
//! ```
//! use claudine::composition::CompositionError;
//! use claudine::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};
//!
//! let err = CompositionError::FileNotFound("missing.md".to_string());
//! let snapshot = DiagnosticSnapshot::from_diagnostic(&err);
//!
//! assert_eq!(snapshot.code, "composition.invalid_file_reference");
//! assert_eq!(snapshot.origin, "author");
//! assert_eq!(snapshot.detail["reference"], "missing.md");
//! ```

use std::error::Error as StdError;

pub use darkmatter::lifecycle::envelope::{
    DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION, DiagnosticCatalog, DiagnosticCause, DiagnosticSnapshot,
};

use darkmatter::markdown::lists::{ListError, ListErrorCode};

use super::{Diagnostic, code_spec, next_registered_cause, null_detail_for};
use crate::harness::runtime::concise_message;

/// Claudine's code for a `current` read naming no member.
const UNKNOWN_CURRENT_MEMBER: &str = "composition.unknown_current_member";

/// Claudine's diagnostic catalog as the lifecycle envelope's
/// [`DiagnosticCatalog`] service.
///
/// Selection is [`select_effective_diagnostic`](super::select_effective_diagnostic),
/// codes and facets come from the locked catalog, and a failure label maps
/// through [`code_for_error_kind`](super::code_for_error_kind).
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaudineDiagnostics;

impl DiagnosticCatalog for ClaudineDiagnostics {
    fn select(&self, error: &(dyn StdError + 'static)) -> Option<DiagnosticSnapshot> {
        DiagnosticSnapshot::select(error)
    }

    fn snapshot_for_code(&self, code: &str, message: String) -> Option<DiagnosticSnapshot> {
        // A `dm.list.*` code is Darkmatter's shared list catalog's, never a
        // Claudine row.
        if let Some(code) = ListErrorCode::from_code(code) {
            return Some(ListError::snapshot_for_code(code, message));
        }
        <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code(code, message)
    }

    fn snapshot_for_error_kind(&self, label: &str, message: String) -> Option<DiagnosticSnapshot> {
        super::code_for_error_kind(label)
            .and_then(|code| <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code(code, message))
    }
}

/// The constructors of [`DiagnosticSnapshot`] that read Claudine's diagnostic
/// catalog. The snapshot itself is Darkmatter's envelope data.
pub trait DiagnosticSnapshotExt: Sized {
    /// Project `diagnostic` and its one-level registered cause.
    ///
    /// The caller is expected to pass the value
    /// [`select_effective_diagnostic`](super::select_effective_diagnostic)
    /// chose, so the snapshot, the rendered report, and `err.*` cannot disagree
    /// about which error spoke for the failure.
    fn from_diagnostic(diagnostic: &(dyn Diagnostic + 'static)) -> Self;

    /// Project the diagnostic [`select_effective_diagnostic`] chooses for
    /// `error`'s chain.
    ///
    /// The seam for a boundary that holds an *erased* error — a
    /// `color_eyre::eyre::Report` (via `report.as_ref()`) or a `Box<dyn Error>`
    /// — rather than a concrete type. A `Report` boxes its source rather than
    /// discarding it, so the typed value is still reachable by downcast; this
    /// runs the same selection walk the CLI renders through, so a record that
    /// stores the result cannot disagree with what the failure printed.
    ///
    /// ## Returns
    ///
    /// `None` when nothing in the chain is a registered Claudine diagnostic —
    /// the caller's cue that only prose was ever available.
    ///
    /// [`select_effective_diagnostic`]: super::select_effective_diagnostic
    fn select(error: &(dyn StdError + 'static)) -> Option<Self>;

    /// Project a snapshot from a locked catalog `code` and a `message`.
    ///
    /// The seam for a failure that reaches a boundary as a synthesized
    /// `error_kind` label rather than a typed [`Diagnostic`] value (the
    /// provider/cap/timeout/runaway path through
    /// [`code_for_error_kind`](super::code_for_error_kind)). The
    /// `category`/`disposition`/`origin`/`severity` derive from the code's
    /// [`CodeSpec`](super::CodeSpec); the per-instance `detail` values are not
    /// reconstructable from a label, so every declared key is seeded `null` via
    /// [`null_detail_for`] — the object stays catalog-shaped rather than a
    /// top-level `null` (spec §D7). There is no typed cause to project.
    /// `message` is normalized like a typed diagnostic's `Display`:
    /// escape-free, one line, never shortened.
    ///
    /// ## Returns
    ///
    /// `None` for a code absent from the catalog.
    fn from_code(code: &str, message: String) -> Option<Self>;
}

impl DiagnosticSnapshotExt for DiagnosticSnapshot {
    fn from_diagnostic(diagnostic: &(dyn Diagnostic + 'static)) -> Self {
        Self {
            schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
            category: diagnostic.category().as_str().to_string(),
            code: diagnostic.code().to_string(),
            disposition: diagnostic.disposition().as_str().to_string(),
            origin: diagnostic.origin().as_str().to_string(),
            // Disambiguate from the `BlockError::severity` supertrait method.
            severity: Diagnostic::severity(diagnostic).as_str().to_string(),
            detail: diagnostic.detail(),
            message: concise_message(&diagnostic.to_string()),
            cause: next_registered_cause(diagnostic).map(DiagnosticCause::from_diagnostic),
            frontmatter_excerpt: None,
        }
    }

    fn select(error: &(dyn StdError + 'static)) -> Option<Self> {
        // A list's typed failure speaks for itself with the shared
        // `dm.list.*` code and detail, whatever Claudine wrapper carries it.
        if let Some(list) = list_cause(error) {
            return Some(list.snapshot());
        }
        match super::select_effective_diagnostic(error).and_then(|selected| selected.diagnostic()) {
            Some(selected) => Some(Self::from_diagnostic(selected)),
            // An evaluation failure that reached the boundary still as
            // Darkmatter's own error (a lifecycle `when:` or action span
            // reading `current.claudine_pidd`): its unknown member is the
            // one cause such a chain has a registered code for.
            None => {
                let path = crate::composition::unknown_current_member_in(error)?;
                let mut snapshot = Self::from_code(UNKNOWN_CURRENT_MEMBER, error.to_string())?;
                snapshot.detail["path"] = serde_json::json!(path);
                Some(snapshot)
            }
        }
    }

    fn from_code(code: &str, message: String) -> Option<Self> {
        let spec = code_spec(code)?;
        Some(Self {
            schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
            category: spec.category.as_str().to_string(),
            code: spec.code.to_string(),
            disposition: spec.disposition.as_str().to_string(),
            origin: spec.origin.as_str().to_string(),
            severity: spec.severity().as_str().to_string(),
            detail: null_detail_for(spec.code),
            message: concise_message(&message),
            cause: None,
            frontmatter_excerpt: None,
        })
    }
}

/// The first [`ListError`] in `error`'s chain: its `source()` causes and,
/// at a Claudine diagnostic, the cause it names for selection
/// ([`Diagnostic::diagnostic_source`]), which a boxed wrapper keeps off
/// `source()`.
fn list_cause<'e>(error: &'e (dyn StdError + 'static)) -> Option<&'e ListError> {
    let mut current = Some(error);
    let mut depth = 0;
    while let Some(error) = current {
        if let Some(found) = ListError::find_in(error) {
            return Some(found);
        }
        depth += 1;
        if depth >= super::MAX_SELECTION_DEPTH {
            return None;
        }
        current = super::as_diagnostic(error).and_then(Diagnostic::diagnostic_source);
    }
    None
}

/// The constructor of [`DiagnosticCause`] that reads Claudine's diagnostic
/// facets.
pub trait DiagnosticCauseExt {
    /// Project `diagnostic` as a cause, dropping any cause of its own.
    fn from_diagnostic(diagnostic: &(dyn Diagnostic + 'static)) -> Self;
}

impl DiagnosticCauseExt for DiagnosticCause {
    fn from_diagnostic(diagnostic: &(dyn Diagnostic + 'static)) -> Self {
        Self {
            category: diagnostic.category().as_str().to_string(),
            code: diagnostic.code().to_string(),
            disposition: diagnostic.disposition().as_str().to_string(),
            origin: diagnostic.origin().as_str().to_string(),
            severity: Diagnostic::severity(diagnostic).as_str().to_string(),
            detail: diagnostic.detail(),
            message: concise_message(&diagnostic.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
