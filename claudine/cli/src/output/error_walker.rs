//! CLI delivery of classified occurrences, with the original typed error chain
//! retained for snapshots and exit policy. Document reports keep their existing
//! streams and grouping; every classified entry uses the shared LogEntry renderer.

use biscuit_terminal::components::renderable::TerminalRenderable as _;
use biscuit_terminal::discovery::detection::ColorDepth;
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
    let launch_dir = crate::request::captured_snapshot().map(|snapshot| snapshot.request_dir().to_path_buf());
    let text = records
        .iter()
        .map(|record| match record.event.occurrence() {
            Some(occurrence) => darkmatter::user_events::presentation::LogEntry::new(occurrence, launch_dir.as_deref())
                .with_timestamps(true).render(term),
            None => DiagnosticEntry::new(record, launch_dir.as_deref()).render(term),
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    if matches!(term.color_depth, ColorDepth::None) { strip_escape_codes(&text) } else { text }
}

/// Writes `entries`, or a report of them, to stderr under one blank line.
///
/// The one place that spacing is decided: an entry's text has no blank line
/// around it, and a delivery adds none after it, so two in a row are always
/// one line apart. Nothing is written for empty text.
pub(crate) fn deliver_entries(entries: &str) {
    if let Some(message) = delivered_text(entries) {
        crate::log::message(&message);
    }
}

/// `entries` as [`deliver_entries`] writes them, before the line's own newline.
fn delivered_text(entries: &str) -> Option<String> {
    let entries = entries.trim_end_matches('\n');
    (!entries.is_empty()).then(|| format!("\n{entries}"))
}

/// Deliver an occurrence already retained by lifecycle handlers.
pub(crate) fn emit_user_event(occurrence: &darkmatter::user_events::catalog::EventOccurrence, term: &Terminal) {
    if !occurrence.claim_terminal_delivery() { return; }
    let launch_dir = crate::request::captured_snapshot().map(|snapshot| snapshot.request_dir().to_path_buf());
    let entry = darkmatter::user_events::presentation::LogEntry::new(occurrence, launch_dir.as_deref()).with_timestamps(true);
    deliver_entries(&entry.render(term));
}

/// Writes `records` to stderr as log entries, through the terminal gate so
/// they keep their place among the run's other output. Nothing is written
/// for no records.
pub(crate) fn emit_document_entries(records: &[Diagnostic]) {
    let records: Vec<_> = records.iter().filter(|record| record.event.occurrence().is_none_or(|event| event.claim_terminal_delivery())).cloned().collect();
    if records.is_empty() { return; }
    deliver_entries(&document_entries_text(&records, &crate::log::stderr_terminal()));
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
        let launch_dir = crate::request::captured_snapshot().map(|snapshot| snapshot.request_dir().to_path_buf());
        let stopped = cause.to_string();
        for record in findings.diagnostics() { if let Some(event) = record.event.occurrence() { event.claim_terminal_delivery(); } }
        let rendered = crate::commands::document_check::render_preflight_report(findings, Some(&stopped), &term, launch_dir.as_deref());
        deliver_entries(&rendered);
        return report.wrap_err(DocumentDiagnosticEmitted);
    }
    let Some(error) = document_failure(root) else { return report };
    let records = terminal_failure_records(error, &ReportContext::default());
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
    let mut records = failure_diagnostics(error, context);
    darkmatter::markdown::compose::report_diagnostics::add_terminal_file_suggestions(&mut records, error);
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

/// Select a typed CLI refusal before falling through to library-owned failures.
pub(crate) fn selected_occurrence(root: &(dyn StdError + 'static)) -> Option<darkmatter::user_events::catalog::EventOccurrence> {
    use darkmatter::user_events::EventOrigin;
    let mut current = Some(root);
    while let Some(error) = current {
        if error.is::<claudine::diagnostics::user_events::CapturedOccurrence>() {
            // The typed source has already been captured. Use the shared walker
            // to apply diagnostic priority without projecting that source again.
            break;
        }
        let captured = if let Some(error) = error.downcast_ref::<crate::argv::PartitionError>() {
            use crate::argv::PartitionError::*;
            let (code, detail) = match error {
                RemovedSequenceFailFast => ("parameters/removed", serde_json::json!({"reason":"removed_option", "option":"--fail-fast", "via":"caller"})),
                // The switch is shown without an attached value.
                SwitchBeforeFile { subcommand, switch } => ("command/invalid-value", serde_json::json!({"reason":"switch_before_file",
                    "command":subcommand, "option":switch.split('=').next().unwrap_or(switch)})),
                SeparatorBeforeFile { subcommand } => ("command/invalid-value", serde_json::json!({"reason":"separator_before_file", "command":subcommand})),
                NonUtf8Argument { position } => ("command/invalid-value", serde_json::json!({"reason":"non_utf8_argument", "position":position})),
            };
            Some((code, detail))
        } else if let Some(error) = error.downcast_ref::<crate::commands::wrap::flags::RetiredCompositionFlag>() {
            Some(("parameters/removed", serde_json::json!({"reason":"removed_option", "option":error.flag, "via":"caller"})))
        } else if let Some(error) = error.downcast_ref::<crate::commands::mcp::RepoScopeRequired>() {
            Some(("command/invalid-value", serde_json::json!({"reason":"repo_scope_required", "command":error.command, "option":error.option})))
        } else if let Some(error) = error.downcast_ref::<crate::commands::wrap::flags::WrapperArgumentError>() {
            return Some(error.occurrence());
        } else if let Some(error) = error.downcast_ref::<crate::commands::wrap::wrapper_stages::TimeoutModeRefusal>() {
            use crate::commands::wrap::wrapper_stages::TimeoutModeRefusal;
            let (reason, option) = match error {
                TimeoutModeRefusal::Interactive { option } => ("timeout_with_interactive", option),
                TimeoutModeRefusal::NonInteractiveRequired { option } => ("timeout_needs_non_interactive", option),
            };
            Some(("command/invalid-value", serde_json::json!({"reason":reason, "option":option})))
        } else if let Some(error) = error.downcast_ref::<crate::commands::compose::DurationFlagError>() {
            Some(("command/invalid-value", error.event_detail()))
        } else if let Some(error) = error.downcast_ref::<crate::commands::compose::CallerSetterError>() {
            Some(error.event_detail())
        } else if let Some(error) = error.downcast_ref::<claudine::composition::ownership::OwnershipError>() {
            Some(("command/invalid-value", ownership_detail(error)))
        } else { error.downcast_ref::<crate::argv::MissingWrapperOptionValue>().map(|error|
            ("parameters/missing", serde_json::json!({"reason":"missing_option_value", "option":error.option, "via":"caller"}))) };
        if let Some((code, detail)) = captured {
            return Some(capture_cli_error(code, detail, EventOrigin::Caller));
        }
        current = error.source();
    }
    claudine::diagnostics::user_events::selected(root)
}

/// The typed facts of an argument-ownership refusal; the template writes the
/// explanation, and the provider readings are listed in candidate order.
pub(crate) fn ownership_detail(error: &claudine::composition::ownership::OwnershipError) -> serde_json::Value {
    use claudine::composition::ownership::OwnershipError;
    match error {
        OwnershipError::ReservedArgv => serde_json::json!({"reason":"reserved_argv", "property":claudine::composition::ARGV_KEY}),
        OwnershipError::Ambiguous(ambiguous) => serde_json::json!({"reason":"ambiguous_switch", "option":ambiguous.switch,
            "readings":ambiguous.readings.iter().map(|reading| serde_json::json!({
                "provider":reading.provider.as_slug(), "accepts":switch_accepts(reading.value), "takes_word":reading.takes_word,
            })).collect::<Vec<_>>()}),
        OwnershipError::ContestedSetter { switch, key } => serde_json::json!({"reason":"contested_setter", "option":switch, "property":key}),
        OwnershipError::Mismatch(mismatch) => {
            let mut detail = serde_json::json!({"reason":"tail_mismatch", "provider":mismatch.provider.as_slug(),
                "option":mismatch.switch, "failure":mismatch.kind.as_str()});
            if !mismatch.command_path.is_empty() { detail["provider_command"] = mismatch.command_path.join(" ").into(); }
            // Already redacted for display by the ownership pass.
            if let Some(value) = &mismatch.value { detail["value"] = value.clone().into(); }
            if let claudine::composition::ownership::MismatchKind::TooFewValues { min, given } = mismatch.kind {
                detail["minimum"] = min.into();
                detail["count"] = given.into();
            }
            if let Some(key) = &mismatch.declared_setter { detail["property"] = key.clone().into(); }
            detail
        }
    }
}

/// How a provider's researched type for a switch takes values, as the
/// `readings[].accepts` token.
fn switch_accepts(value: claudine::provider::SwitchValue) -> &'static str {
    use claudine::provider::SwitchValue;
    match value {
        SwitchValue::None => "none",
        SwitchValue::String { optional: false } => "one_value",
        SwitchValue::String { optional: true } => "optional_value",
        SwitchValue::Number { .. } => "number",
        SwitchValue::Variadic { .. } => "values",
        SwitchValue::Unknown => "unknown",
    }
}

pub(crate) fn capture_cli_error(
    code: &str,
    detail: serde_json::Value,
    origin: darkmatter::user_events::EventOrigin,
) -> darkmatter::user_events::catalog::EventOccurrence {
    use darkmatter::user_events::{EventDisposition, EventFacts, EventSeverity, catalog::EventOccurrence};

    let mut facts = EventFacts::new(code.parse().expect("registered CLI failure"), detail, EventSeverity::Error, chrono::Utc::now())
        .expect("typed CLI failure facts");
    facts.origin = Some(origin);
    facts.disposition = Some(EventDisposition::Correctable);
    facts.app = darkmatter::user_events::EventApp::Claudine;
    EventOccurrence::new(facts).expect("CLI failure has action metadata")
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
        let launch_dir = crate::request::captured_snapshot().map(|snapshot| snapshot.request_dir().to_path_buf());
        let stopped = cause.to_string();
        return Some(crate::commands::document_check::render_preflight_report(
            report,
            Some(&stopped),
            term,
            launch_dir.as_deref(),
        ));
    }

    if let Some(occurrence) = selected_occurrence(root) {
        let launch_dir = crate::request::captured_snapshot().map(|snapshot| snapshot.request_dir().to_path_buf());
        return Some(darkmatter::user_events::presentation::LogEntry::new(&occurrence, launch_dir.as_deref())
            .with_timestamps(true).render(term));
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

/// A lifecycle evaluation error on stderr, using the shared classified entry.
fn emit_evaluation_error(error: &CompositionError, term: &Terminal, document: Option<&Path>) {
    let records = terminal_failure_records(error, &ReportContext::for_document(document));
    let records: Vec<_> = records.into_iter().filter(|record| record.event.occurrence().is_none_or(|event| event.claim_terminal_delivery())).collect();
    if records.is_empty() { return; }
    deliver_entries(&document_entries_text(&records, term));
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
    if matches!(error.presented(), CompositionError::LifecycleEvaluationError { .. }) {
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
pub(crate) fn find_check_failed<'a>(root: &'a (dyn StdError + 'static)) -> Option<&'a CompositionError> {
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
