//! Top-level cause-chain walker that renders the report for any error
//! produced by the CLI's subcommands.
//!
//! A document failure of `compose`, `inline-compose`, or `sequence` is shown
//! as log entries ([`emit_document_failure`]): the report records Claudine's
//! shared mapping
//! ([`failure_diagnostics`](claudine::composition::report_diagnostics::failure_diagnostics))
//! gives for it, drawn by Darkmatter's
//! [`DiagnosticEntry`](darkmatter::findings::DiagnosticEntry), the same
//! entries a dry run shows. Every other failure keeps its [`BlockError`]
//! report.
//!
//! The walker resolves the **effective diagnostic** through Claudine's shared
//! [`select_effective_diagnostic`], which is also what builds
//! [`LifecycleErrorInfo`] and the machine-facing snapshot — so a route cannot
//! classify one cause while rendering another. Selection composes Claudine's
//! diagnostic registry with Darkmatter's `as_block_error`. Document entries
//! use the shared report mapping independently: a specific Darkmatter cause
//! can speak for a report while the lifecycle keeps its Claudine code.
//!
//! If nothing in the chain is renderable, the caller falls back to
//! `color_eyre`'s default `Debug` output.

use biscuit_terminal::components::renderable::TerminalRenderable as _;
use biscuit_terminal::discovery::detection::ColorDepth;
use biscuit_terminal::errors::BlockError;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use claudine::composition::CompositionError;
use claudine::composition::lifecycle_context::LifecycleErrorInfo;
use claudine::composition::report_diagnostics::{ReportContext, failure_diagnostics, is_document_failure};
use claudine::diagnostics::select_effective_diagnostic;
use color_eyre::eyre::Report;
use darkmatter::findings::{Diagnostic, DiagnosticEntry};
use std::error::Error as StdError;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether this process runs a document command (`compose`,
/// `inline-compose`, `sequence`), whose document failures are log entries.
/// The shared wrapper engine also runs standalone providers, which keep
/// their blocks; one process runs one command, so the command decides it.
static DOCUMENT_RUN: AtomicBool = AtomicBool::new(false);

/// Marks this process as running a document command.
pub(crate) fn set_document_run() {
    DOCUMENT_RUN.store(true, Ordering::Relaxed);
}

fn is_document_run() -> bool {
    DOCUMENT_RUN.load(Ordering::Relaxed)
}

/// The context a document command's error carries once its report is on
/// stderr: the outer renderer writes nothing more for it. The original error
/// stays the cause, so the test diagnostic snapshot, the exit status, and
/// `err.*` still read it.
#[derive(Debug)]
pub(crate) struct DocumentDiagnosticEmitted;

impl std::fmt::Display for DocumentDiagnosticEmitted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the document's diagnostics were reported")
    }
}

/// `records` as log entries for `term`, one blank line apart, with paths
/// under the launch directory shown relative to it.
pub(crate) fn document_entries_text(records: &[Diagnostic], term: &Terminal) -> String {
    let launch_dir = crate::request::snapshot().request_dir().to_path_buf();
    let text = records
        .iter()
        .map(|record| DiagnosticEntry::new(record, Some(&launch_dir)).render(term))
        .collect::<Vec<_>>()
        .join("\n\n");
    if matches!(term.color_depth, ColorDepth::None) { strip_escape_codes(&text) } else { text }
}

/// Writes `records` to stderr as log entries, through the terminal gate so
/// they keep their place among the run's other output. Nothing is written
/// for no records.
pub(crate) fn emit_document_entries(records: &[Diagnostic]) {
    if records.is_empty() {
        return;
    }
    let text = document_entries_text(records, &crate::log::stderr_terminal());
    crate::log::message(&text);
    crate::log::message("");
}

/// Reports a document command's failure on stderr where it is caught, and
/// returns it marked [`DocumentDiagnosticEmitted`].
///
/// A sequence stopped at preflight shows its collected report once, with
/// the footer naming the stopping failure when no finding states it. A
/// document failure ([`is_document_failure`]) is its report records as log
/// entries. Anything else, and an error already reported at its catch
/// point, is returned unchanged for the outer renderer.
pub(crate) fn emit_document_failure(report: Report) -> Report {
    if evaluation_error_already_emitted(&report) || document_diagnostic_emitted(&report) {
        return report;
    }
    let root: &(dyn StdError + 'static) = report.as_ref();
    let term = crate::log::stderr_terminal();
    if let Some(CompositionError::CheckFailed { report: findings, cause }) = find_check_failed(root) {
        let launch_dir = crate::request::snapshot().request_dir().to_path_buf();
        let stopped = cause.to_string();
        let rendered = crate::commands::document_check::render_preflight_report(findings, Some(&stopped), &term, Some(&launch_dir));
        crate::log::message("");
        crate::log::message(rendered.trim_end_matches('\n'));
        crate::log::message("");
        return report.wrap_err(DocumentDiagnosticEmitted);
    }
    let Some(error) = document_failure(root) else { return report };
    let records = terminal_failure_records(error, &ReportContext::default());
    crate::log::message("");
    emit_document_entries(&records);
    report.wrap_err(DocumentDiagnosticEmitted)
}

/// A sequence step's document failure as log entries, for the step runner to
/// show under the step's status line; `None` for any other failure, which
/// keeps the status line's message.
pub(crate) fn document_failure_entries(error: &(dyn StdError + 'static)) -> Option<String> {
    let mut current = Some(error);
    while let Some(cause) = current {
        if cause.downcast_ref::<CompositionError>().is_some_and(CompositionError::is_already_emitted) {
            return Some(String::new());
        }
        current = cause.source();
    }
    let error = document_failure(error)?;
    let records = terminal_failure_records(error, &ReportContext::default());
    (!records.is_empty()).then(|| document_entries_text(&records, &crate::log::stderr_terminal()))
}

/// Keep the legacy nearby-file suggestions as display evidence. The pure
/// record mapping and data output never list directories; terminal delivery
/// lists the missing reference's siblings once, without opening source text.
fn terminal_failure_records(error: &(dyn StdError + 'static), context: &ReportContext<'_>) -> Vec<Diagnostic> {
    use darkmatter::markdown::compose::expression::{ExpressionError, FileRefFailure};
    use darkmatter::markdown::compose::expression::file_suggestions::{DEFAULT_MAX_SUGGESTIONS, suggest_sibling_files};
    let mut records = failure_diagnostics(error, context);
    let mut current = Some(error);
    while let Some(cause) = current {
        let expression = match cause.downcast_ref::<darkmatter::markdown::MarkdownError>() {
            Some(darkmatter::markdown::MarkdownError::Interpolation { cause, .. }) => Some(cause.as_ref()),
            _ => cause.downcast_ref::<ExpressionError>(),
        };
        if let Some(diagnostic) = expression.and_then(ExpressionError::file_reference_diagnostic) {
            if matches!(diagnostic.kind, FileRefFailure::NotFound) {
                // Only the captured authoring directory is needed to rank
                // local siblings; missing home or environment anchors cannot
                // produce a candidate and never trigger new discovery.
                let captured = biscuit_file::FileResolutionContext::from_snapshot(
                    diagnostic.cwd.clone(), None, std::collections::HashMap::new(),
                );
                if let Ok(reference) = biscuit_file::FileReference::new(&diagnostic.reference)
                    && let Ok(plan) = reference.candidate_plan(&captured)
                    && let Some(expected) = plan.first()
                {
                    let suggestions = suggest_sibling_files(expected.path(), DEFAULT_MAX_SUGGESTIONS);
                    if !suggestions.is_empty() {
                        for record in &mut records {
                            if record.reference_details.as_ref().and_then(|details| details.reference.as_deref()) == Some(diagnostic.reference.as_str()) {
                                record.display.notes.push(format!("did you mean: {}", suggestions.join(", ")));
                            }
                        }
                    }
                }
            }
            break;
        }
        current = cause.source();
    }
    records
}

/// The failure a document command's report speaks for: the first typed
/// error in the chain, when it is about a document. A provider or runtime
/// error that wraps a document error is not one.
fn document_failure<'a>(root: &'a (dyn StdError + 'static)) -> Option<&'a (dyn StdError + 'static)> {
    let mut current = Some(root);
    while let Some(err) = current {
        if let Some(composition) = err.downcast_ref::<CompositionError>() {
            return is_document_failure(composition).then_some(err);
        }
        if err.downcast_ref::<darkmatter::markdown::MarkdownError>().is_some() {
            return Some(err);
        }
        if claudine::diagnostics::as_diagnostic(err).is_some() {
            return None;
        }
        current = err.source();
    }
    None
}

/// Whether the report's document diagnostics are already on stderr.
pub(crate) fn document_diagnostic_emitted(report: &Report) -> bool {
    report.downcast_ref::<DocumentDiagnosticEmitted>().is_some()
}

/// Try to render `report` as a [`BlockError`] report.
///
/// Returns the rendered string for the diagnostic
/// [`select_effective_diagnostic`] chose to speak for the failure.
///
/// Returns `None` when nothing in the chain is renderable.
pub(crate) fn try_render_block_report(report: &Report, term: &Terminal) -> Option<String> {
    let root: &(dyn StdError + 'static) = report.as_ref();

    // A sequence stopped at preflight shows the passive check's report, once,
    // in place of its cause's block; the cause still speaks for `err.*`.
    if let Some(CompositionError::CheckFailed { report, cause }) = find_check_failed(root) {
        let launch_dir = crate::request::snapshot().request_dir().to_path_buf();
        let stopped = cause.to_string();
        return Some(crate::commands::document_check::render_preflight_report(
            report,
            Some(&stopped),
            term,
            Some(&launch_dir),
        ));
    }

    let selected = select_effective_diagnostic(root)?;
    let mut out = selected.block_error().report_block_error(term);

    // Ensure plain-mode / NO_COLOR output contains no ANSI escape bytes even
    // when the deepest block error (e.g. MarkdownError) renders with styles.
    if matches!(term.color_depth, ColorDepth::None) {
        out = strip_escape_codes(&out);
    }

    Some(out)
}

/// Render a lifecycle evaluation error to stderr **at its catch point**,
/// before any catch events (`failure`/`finalize`) fire (Decision #2).
///
/// Builds the original [`CompositionError::lifecycle_evaluation`] and renders
/// it as a document run's log entry, or a standalone run's styled
/// `BlockError` block, the same surfaces the outer CLI renderer uses.
/// Returns the same error wrapped in
/// [`CompositionError::already_emitted`] so the caller can thread it on and the
/// outer renderer suppresses the duplicate styled block.
///
/// Emits exactly once per call; callers invoke it once, before running catch
/// events, so the original crash is visible ahead of any `finalize` output.
pub(crate) fn emit_lifecycle_evaluation_error_early(
    source_path: &Path,
    event: &str,
    info: &LifecycleErrorInfo,
    term: &Terminal,
) -> CompositionError {
    let error = CompositionError::lifecycle_evaluation(event, source_path, info);
    emit_evaluation_error(&error, term, Some(source_path));
    error.already_emitted()
}

/// A lifecycle evaluation error on stderr: a document run's log entry, or
/// a standalone provider run's block.
fn emit_evaluation_error(error: &CompositionError, term: &Terminal, document: Option<&Path>) {
    crate::log::message("");
    if is_document_run() {
        let records = terminal_failure_records(error, &ReportContext::for_document(document));
        emit_document_entries(&records);
        return;
    }
    let rendered = error.report_block_error(term);
    crate::log::message(&rendered);
    crate::log::message("");
}

/// Render a lifecycle evaluation error to stderr at its catch point (a
/// document run's log entry, else its styled block) and return it marked
/// already-emitted (Decision #2).
///
/// Use at any catch/surface site that is about to return a
/// [`CompositionError::LifecycleEvaluationError`] to the run's outer renderer,
/// when no further lifecycle events fire afterwards (a raise inside the catch
/// `failure`/`finalize` event, or a loop-engine error consumed by the CLI). It
/// goes through the same surfaces and TTY/`NO_COLOR` gating as the outer
/// renderer. Any error that is **not** an un-emitted
/// `LifecycleEvaluationError` (including one already marked) is returned
/// unchanged, so this is safe to apply uniformly.
pub(crate) fn emit_lifecycle_evaluation_error_block(
    error: CompositionError,
    term: &Terminal,
) -> CompositionError {
    if matches!(error, CompositionError::LifecycleEvaluationError { .. }) {
        emit_evaluation_error(&error, term, None);
        return error.already_emitted();
    }
    error
}

/// Whether the report's cause chain carries an already-emitted lifecycle
/// evaluation error, so the outer renderer must not re-render its styled block.
pub(crate) fn evaluation_error_already_emitted(report: &Report) -> bool {
    let mut current: Option<&(dyn StdError + 'static)> = Some(report.as_ref());
    while let Some(err) = current {
        if let Some(comp) = err.downcast_ref::<CompositionError>()
            && comp.is_already_emitted()
        {
            return true;
        }
        current = err.source();
    }
    false
}

/// The first [`CompositionError::CheckFailed`] in the cause chain.
fn find_check_failed<'a>(root: &'a (dyn StdError + 'static)) -> Option<&'a CompositionError> {
    let mut current = Some(root);
    while let Some(err) = current {
        if let Some(found @ CompositionError::CheckFailed { .. }) = err.downcast_ref::<CompositionError>() {
            return Some(found);
        }
        current = err.source();
    }
    None
}

#[cfg(test)]
mod tests;
