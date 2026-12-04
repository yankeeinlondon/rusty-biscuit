//! Report records for composition failures and warnings, shared by a dry
//! run's check and a real run's terminal report.
//!
//! A record here is Darkmatter's [`Diagnostic`](darkmatter::findings::Diagnostic): the code, severity,
//! message, location, and hint a report shows and a data output serializes.
//! The mapping is pure. A caller supplies the facts it already proved (the
//! document, the task's trail, the authored location of a Claudine-owned
//! failure, whether a value was supplied) through [`ReportContext`], and
//! still decides which checks run and which records it keeps.
//!
//! A report record is not the typed failure a lifecycle handler reads:
//! [`select_effective_diagnostic`](crate::diagnostics::select_effective_diagnostic)
//! keeps choosing `err.*` from the error itself. The report follows a
//! wrapper to the failure it presents and prefers Darkmatter's more specific
//! records where Darkmatter owns the fact, so a wrapped parse failure is
//! `dm.expression.parse_failure` in a report while a handler still reads
//! Claudine's code. See `claudine/docs/topics/error-architecture.md`.
//! The additive user-event attachment carries the typed verdict through both
//! boundaries while those legacy code projections remain in place.

mod failure;
mod warning;

use std::path::Path;

use darkmatter::findings::{DiagnosticExcerpt, DiagnosticSource, Trail};

pub use failure::{
    BUG_HINT, INTERNAL_BUG, MISSING_INPUT, blacklisted_shell_diagnostic, darkmatter_diagnostics, failure_diagnostics, is_document_failure,
    missing_input_hint, missing_property_diagnostic, prompt_property_diagnostic, task_grammar_message,
    typed_failure_diagnostic,
};
pub use warning::{
    OPTIONAL_DROPPED, TRIGGER_WARNING_HINT, agent_advisory_diagnostic, authored_value_site, authored_value_sites, composition_warning_diagnostics, dropped_optional_diagnostic,
    trigger_warning_diagnostic,
};

/// The facts a caller proved about one failure. The default claims nothing:
/// no document, no trail, and no location beyond what the error itself
/// carries.
#[derive(Debug, Clone, Default)]
pub struct ReportContext<'a> {
    /// The document being composed. A record that names no file of its own
    /// names this one.
    pub document: Option<&'a Path>,
    /// The task and inclusion context of the report the record joins.
    pub trail: Trail,
    /// Where a Claudine-owned failure was authored, as the caller located it
    /// (a parser's position, an authored field's token, or the file alone).
    pub source: Option<DiagnosticSource>,
    /// The authored line at [`Self::source`], when the caller holds it.
    pub excerpt: Option<DiagnosticExcerpt>,
    /// Where the failure's related declaration is, as the caller located it;
    /// without it, the record relates the site the error carries.
    pub related: Option<DiagnosticSource>,
    /// Where a supplied `prompt` value came from (a setter or a task's
    /// `with:`), which a prompt-property record names in place of the
    /// document's own token.
    pub supplied: Option<DiagnosticSource>,
    /// Whether the task is a selected row or a template, whose grammar
    /// failures name the effective construct.
    pub selected_task: bool,
}

impl<'a> ReportContext<'a> {
    /// A context for a failure composing `document`.
    #[must_use]
    pub fn for_document(document: Option<&'a Path>) -> Self {
        Self { document, ..Self::default() }
    }

    /// This context under `trail`.
    #[must_use]
    pub fn with_trail(mut self, trail: Trail) -> Self {
        self.trail = trail;
        self
    }

    /// This context with the caller's location of the failure.
    #[must_use]
    pub fn with_source(mut self, source: Option<DiagnosticSource>, excerpt: Option<DiagnosticExcerpt>) -> Self {
        self.source = source;
        self.excerpt = excerpt;
        self
    }
}

#[cfg(test)]
mod tests;
