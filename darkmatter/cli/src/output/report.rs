//! The data-output collector: one value on stdout for a run, success or
//! failure, and nothing on stderr.
//!
//! [`ReportSink`] gathers each diagnostic when the run reports it (in discovery
//! order), the document, the reference totals, the timings, what lifecycle
//! steps printed, and the read set. [`ReportSink::finish`] adds the failure's diagnostics and
//! writes the envelope. Codes and messages come from the library's shared
//! diagnostics (`darkmatter::markdown::compose::report_diagnostics`); this
//! module only collects and serializes them. Nothing is evaluated or rendered
//! again.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use biscuit_terminal::output::{OutputError, OutputTarget, render_output};
use color_eyre::eyre::{Report, Result};
use darkmatter::markdown::compose::expression::{Diagnostic, Severity};
use darkmatter::findings::{FindingId, FindingSink, Subject, SubjectId};
use darkmatter::markdown::compose::report_diagnostics::{
    error_diagnostics, reference_issue_diagnostics, warning_diagnostics, with_document_fallback,
};
use darkmatter::markdown::compose::{ComposePerfReport, ComposeSource, ComposeWarning, DataRuntime};
use darkmatter::markdown::output::command::{
    DocumentEnvelope, LifecycleOutputEntry, Outcome, PerfData, PerfStage, ReferenceSummary,
};
use darkmatter::markdown::reference::validate::{ReferenceSeverity, ReferenceValidationReport};
use darkmatter::user_events::catalog::EventAttachment;
use renderable::OutputOptions;

use super::{OPEN_FAILED_CODE, ResolvedOutput, SERIALIZATION_CODE, output_diagnostic, stdout_text, width_warning_diagnostic};
use crate::artifact::{ArtifactOpener, OutputArtifact, ProcessOpener, open_artifact_with};

/// The run's envelope, filled as it proceeds.
///
/// Every diagnostic goes through one [`FindingSink`] with the run's document
/// as its one subject, in batches (one report's warnings, one reference
/// check, one failure): a record another batch already holds under the same
/// identity, such as composition's warning about an inclusion the reference
/// check reported, is that record, and only fills what it lacks. Records no
/// producer identified are keyed by what they render, numbered within their
/// batch, so a batch's repeated rows stay apart and a later batch repeating
/// them (a policy stop's earlier warnings) adds nothing.
///
/// Locks because lifecycle delivery requires `Sync`; each field is only ever
/// touched for one push.
pub struct ReportSink {
    target: OutputTarget,
    options: OutputOptions,
    show: bool,
    file: Option<String>,
    source_document: Mutex<Option<PathBuf>>,
    diagnostics: Mutex<(FindingSink, SubjectId)>,
    document: Mutex<Option<String>>,
    summary: Mutex<Option<ReferenceSummary>>,
    perf: Option<Mutex<Vec<PerfStage>>>,
    lifecycle: Mutex<Vec<LifecycleOutputEntry>>,
    data_runtime: Mutex<Option<DataRuntime>>,
    /// Where run notices raised after [`Self::new`] go: after the ones it
    /// took, before the command's own diagnostics.
    notices_end: usize,
}

impl ReportSink {
    /// A collector for `output`, with `file` as the command line gave it and
    /// the run-level notices and width warning already recorded. `perf` makes the envelope carry
    /// timings; `show` also opens the serialized value.
    #[must_use]
    pub fn new(output: &ResolvedOutput, file: Option<String>, show: bool, perf: bool) -> Self {
        let notices = super::take_run_notices();
        let notices_end = notices.len();
        let mut sink = FindingSink::new();
        let subject = sink.register_subject(Subject::document(file.clone().unwrap_or_default(), None));
        let diagnostics = Mutex::new((sink, subject));
        let sink = Self {
            target: output.target,
            options: output.options.clone(),
            show,
            file,
            source_document: Mutex::new(None),
            diagnostics,
            document: Mutex::new(None),
            summary: Mutex::new(None),
            perf: perf.then(|| Mutex::new(Vec::new())),
            lifecycle: Mutex::new(Vec::new()),
            data_runtime: Mutex::new(None),
            notices_end,
        };
        sink.push_batch(notices);
        sink.push_batch(output.width_warning.as_deref().map(width_warning_diagnostic).into_iter().collect());
        sink
    }

    /// Records one batch of `records` through the run's [`FindingSink`].
    fn push_batch(&self, records: Vec<Diagnostic>) {
        self.record_batch(records, |_, _| ());
    }

    fn record_batch<T>(&self, mut records: Vec<Diagnostic>, read: impl FnOnce(&FindingSink, Vec<FindingId>) -> T) -> T {
        darkmatter::findings::number_rendered(records.iter_mut());
        let mut held = self.diagnostics.lock().expect("sink lock");
        let (sink, subject) = &mut *held;
        let ids = sink.push_all(*subject, records);
        read(sink, ids)
    }

    /// Reports the read set of `runtime`, the command's one shared `load_data`
    /// runtime. It is read when the envelope is written, so every way the run
    /// ends, the reference check's failures included, reports every read made
    /// before it. With no runtime the read set is `[]`.
    pub fn reads_from(&self, runtime: &DataRuntime) {
        *self.data_runtime.lock().expect("sink lock") = Some(runtime.clone());
    }

    /// Names the document this run opened, the file of each later record that
    /// knows no file of its own.
    pub fn composes(&self, source: Option<&ComposeSource>) {
        *self.source_document.lock().expect("sink lock") = source.and_then(ComposeSource::document_path);
    }

    /// `diagnostics` with the fallback of [`Self::composes`] applied.
    fn in_document(&self, mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
        with_document_fallback(&mut diagnostics, self.source_document.lock().expect("sink lock").as_deref());
        diagnostics
    }

    /// Records `warnings`, as a formatted run would print them.
    pub fn warnings(&self, warnings: &[ComposeWarning]) {
        let records = self.in_document(warning_diagnostics(warnings));
        self.push_batch(records);
    }

    /// Records `diagnostics` the library produced for a failure.
    pub fn diagnostics(&self, diagnostics: Vec<Diagnostic>) {
        self.push_batch(diagnostics);
    }

    /// Records `diagnostics` that are about the document this run opened.
    pub fn document_diagnostics(&self, diagnostics: Vec<Diagnostic>) {
        let records = self.in_document(diagnostics);
        self.push_batch(records);
    }

    /// Records the reference check's totals and the issues a formatted run
    /// prints: errors, and the missing or empty targets that only warn.
    pub fn references(&self, report: &ReferenceValidationReport) {
        self.summary(ReferenceSummary::from_report(report));
        let reported = report
            .issues
            .iter()
            .filter(|issue| issue.severity == ReferenceSeverity::Error || issue.is_reported_warning());
        self.push_batch(reference_issue_diagnostics(reported));
    }

    /// Records the totals of a reference check that found nothing to report.
    pub fn summary(&self, summary: ReferenceSummary) {
        *self.summary.lock().expect("sink lock") = Some(summary);
    }

    /// Records a failure's diagnostics as one batch: a policy stop repeats
    /// the warnings it was given, which the sink already holds. A lifecycle
    /// handler can reuse the selected occurrence retained by the sink.
    pub fn failure(&self, error: &Report) -> Option<EventAttachment> {
        let (records, located) = failure_records(error);
        let records = if located { records } else { self.in_document(records) };
        self.record_batch(records, |sink, ids| failure_event(error, ids.iter().filter_map(|id| sink.get(*id))))
    }

    /// Holds the document for a successful result.
    pub fn document(&self, text: String) {
        *self.document.lock().expect("sink lock") = Some(text);
    }

    /// Records one timed stage, when timings were asked for.
    pub fn perf_stage(&self, name: &str, elapsed: Duration) {
        if let Some(perf) = &self.perf {
            perf.lock().expect("sink lock").push(PerfStage {
                name: name.to_string(),
                milliseconds: elapsed.as_secs_f64() * 1000.0,
            });
        }
    }

    /// Records the pipeline's per-stage timings.
    pub fn perf_pipeline(&self, report: &ComposePerfReport) {
        for metric in &report.metrics {
            self.perf_stage(&metric.stage.to_string(), metric.elapsed);
        }
    }

    /// Records what one lifecycle step printed.
    pub fn lifecycle_output(&self, stage: &str, step: &str, text: &str) {
        self.lifecycle.lock().expect("sink lock").push(LifecycleOutputEntry {
            stage: stage.to_string(),
            step: step.to_string(),
            text: text.to_string(),
        });
    }

    /// Writes the one value for the run's `result` and returns how the command
    /// ends: `Ok` on success, [`ReportedExit`] on failure.
    ///
    /// An interrupted run (status 130) writes nothing: the status reports a
    /// signal, not an outcome. A write to a closed stdout fails without a
    /// second payload.
    ///
    /// ## Errors
    ///
    /// [`ReportedExit`] for a failed run; a usage error unchanged, since no
    /// command ran.
    pub fn finish(self, result: Result<()>) -> Result<()> {
        self.finish_with(result, &ProcessOpener::detect())
    }

    fn finish_with(self, result: Result<()>, opener: &dyn ArtifactOpener) -> Result<()> {
        let status = match result {
            Ok(()) => None,
            Err(error) if error.downcast_ref::<clap::Error>().is_some() => return Err(error),
            Err(error) => match error.downcast_ref::<ReportedExit>() {
                Some(exit) if exit.0 == INTERRUPTED => return Err(error),
                Some(exit) => Some(exit.0),
                None => {
                    let _ = self.failure(&error);
                    Some(1)
                }
            },
        };
        let (target, options, show) = (self.target, self.options.clone(), self.show);
        let mut status = status;
        let mut envelope = self.into_envelope(status.is_none());

        let mut rendered = match render_output(&envelope, target, &options) {
            Ok(rendered) => rendered.text,
            Err(error) => {
                status = Some(1);
                envelope = serialization_failure(envelope, &error);
                match render_output(&envelope, target, &options) {
                    Ok(rendered) => rendered.text,
                    // The stripped value holds no document and no data of the
                    // run's; nothing else can be said in this format.
                    Err(_) => return Err(ReportedExit(1).into()),
                }
            }
        };

        if show {
            let artifact = OutputArtifact { content: rendered.clone(), extension: target.extension(), label: target.as_str() };
            if let Err(error) = open_artifact_with(&artifact, opener) {
                status = Some(1);
                envelope.outcome = Outcome::Failure;
                envelope.document = None;
                envelope.diagnostics.push(output_diagnostic(OPEN_FAILED_CODE, Severity::Error, &error.to_string()));
                rendered = match render_output(&envelope, target, &options) {
                    Ok(rendered) => rendered.text,
                    Err(_) => return Err(ReportedExit(1).into()),
                };
            }
        }

        // A closed stdout has nowhere to say so; the status reports it.
        if super::write_stdout_text(&stdout_text(rendered, target)).is_err() {
            return Err(ReportedExit(1).into());
        }
        match status {
            None => Ok(()),
            Some(code) => Err(ReportedExit(code).into()),
        }
    }

    fn into_envelope(self, success: bool) -> DocumentEnvelope {
        let (sink, _) = self.diagnostics.into_inner().expect("sink lock");
        let mut diagnostics: Vec<Diagnostic> = sink.finish().diagnostics().into_iter().cloned().collect();
        let late = super::take_run_notices();
        let at = self.notices_end.min(diagnostics.len());
        diagnostics.splice(at..at, late);
        DocumentEnvelope {
            file: self.file,
            outcome: if success { Outcome::Success } else { Outcome::Failure },
            document: self.document.into_inner().expect("sink lock").filter(|_| success),
            diagnostics,
            summary: self.summary.into_inner().expect("sink lock"),
            perf: self.perf.map(|perf| PerfData { stages: perf.into_inner().expect("sink lock") }),
            lifecycle_output: self.lifecycle.into_inner().expect("sink lock"),
            read_set: self.data_runtime.into_inner().expect("sink lock").map(|runtime| runtime.read_set()).unwrap_or_default(),
        }
    }
}

/// `envelope` reduced to what any format can hold, naming what `error` could
/// not write.
fn serialization_failure(mut envelope: DocumentEnvelope, error: &OutputError) -> DocumentEnvelope {
    envelope.outcome = Outcome::Failure;
    envelope.document = None;
    envelope.diagnostics = vec![output_diagnostic(SERIALIZATION_CODE, Severity::Error, &error.to_string())];
    envelope.lifecycle_output = Vec::new();
    envelope
}

/// The status of a run the user interrupted.
pub const INTERRUPTED: i32 = 130;

/// A failed run whose failure is already reported: `md` exits with this status
/// and prints nothing more.
#[derive(Debug)]
pub struct ReportedExit(pub i32);

impl ReportedExit {
    /// The status `md` exits with.
    #[must_use]
    pub fn code(&self) -> i32 {
        self.0
    }
}

impl std::fmt::Display for ReportedExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the command failed (exit {}); see its report", self.0)
    }
}

impl std::error::Error for ReportedExit {}

/// Rewrites a text built from `error`'s chain for a person. A configuration
/// failure's own text names a line and column, which its records keep for data
/// output, and a wrapper repeats that text.
pub fn human_text(error: &Report) -> impl Fn(String) -> String + use<> {
    let numbered: Vec<_> = error.chain().filter_map(configuration_text).collect();
    move |text| numbered.iter().fold(text, |text, (numbered, shown)| text.replace(numbered, shown))
}

/// A configuration failure's text beside the same text without its line and
/// column numbers; `None` for any other cause.
fn configuration_text(cause: &(dyn std::error::Error + 'static)) -> Option<(String, String)> {
    use darkmatter::config::{init::InitError, load::ConfigError};
    use darkmatter::yaml_edit::YamlEditError;
    let config = match cause.downcast_ref::<InitError>() {
        Some(InitError::Invalid(error)) => Some(error),
        _ => cause.downcast_ref::<ConfigError>(),
    };
    if let Some(error) = config {
        return Some((error.to_string(), error.without_positions()));
    }
    let edit = cause.downcast_ref::<YamlEditError>().or_else(|| cause.downcast_ref::<Box<YamlEditError>>().map(AsRef::as_ref))?;
    let reason = match edit.kind {
        darkmatter::yaml_edit::YamlEditErrorKind::Parse => darkmatter::findings::without_positions(&edit.reason).into_owned(),
        _ => edit.reason.clone(),
    };
    Some((edit.to_string(), reason))
}

/// A failure whose human message the CLI words itself, carrying the shared
/// diagnostics of the typed error it replaced.
#[derive(Debug)]
pub struct ClassifiedFailure {
    message: String,
    diagnostics: Vec<Diagnostic>,
    /// The records' `source` is final: a record with none names no file, so
    /// the run's document is never stamped onto it.
    located: bool,
    /// The failure this one classifies, kept so a renderer walking the chain
    /// still finds its typed errors (a [`DocumentArgumentError`]'s block).
    ///
    /// [`DocumentArgumentError`]: crate::io::DocumentArgumentError
    cause: Option<Report>,
    /// The records are about a document an author can fix, so a terminal
    /// shows them as log entries ([`document_failure_records`]); a wrapper
    /// around a configuration failure is not.
    document: bool,
}

impl ClassifiedFailure {
    /// `message`, classified by the replaced error's `diagnostics`.
    pub fn report(message: Report, diagnostics: Vec<Diagnostic>) -> Report {
        Self { message: human_text(&message)(message.to_string()), diagnostics, located: false, cause: None, document: false }.into()
    }

    /// [`Self::report`] for records about something other than the run's
    /// document, such as a `--style` file or a style setter: a record without
    /// a `source` keeps none.
    pub fn located(message: Report, diagnostics: Vec<Diagnostic>) -> Report {
        Self { message: human_text(&message)(message.to_string()), diagnostics, located: true, cause: None, document: false }.into()
    }

    /// `error`, whose records ([`failure_diagnostics`]) are made
    /// [`located`](Self::located); its chain stays reachable.
    pub fn located_from(error: Report) -> Report {
        let diagnostics = failure_diagnostics(&error);
        Self { message: human_text(&error)(error.to_string()), diagnostics, located: true, cause: Some(error), document: false }.into()
    }
}

impl ClassifiedFailure {
    /// `report` tagged as a document failure when it is a
    /// [`ClassifiedFailure`]; any other error is returned unchanged.
    pub fn about_document(report: Report) -> Report {
        match report.downcast::<Self>() {
            Ok(mut classified) => {
                classified.document = true;
                classified.into()
            }
            Err(report) => report,
        }
    }
}

/// A formatted run's failure and the document its route opened, so a
/// terminal names that document on a record that names no file, as the data
/// route does ([`ReportSink::composes`], `CommandRun::set_document`).
///
/// Transparent to every other reader: it displays as `error`, and the chain
/// continues with `error` itself, so `error`'s typed causes and legacy
/// rendering are unchanged.
pub struct InDocument {
    document: PathBuf,
    error: Report,
}

impl InDocument {
    /// `error` carrying `document`; unchanged without a document, and for a
    /// usage error or an already reported result, which `md` matches on the
    /// outermost error.
    pub fn wrap(error: Report, document: Option<&std::path::Path>) -> Report {
        match document {
            Some(document) if error.downcast_ref::<clap::Error>().is_none() && error.downcast_ref::<ReportedExit>().is_none() => {
                Self { document: document.to_path_buf(), error }.into()
            }
            _ => error,
        }
    }
}

/// The document a route attached to `error` ([`InDocument`]).
pub fn failure_document(error: &Report) -> Option<&std::path::Path> {
    error.chain().find_map(|cause| cause.downcast_ref::<InDocument>()).map(|carrier| carrier.document.as_path())
}

impl std::fmt::Debug for InDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.error, f)
    }
}

impl std::fmt::Display for InDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.error, f)
    }
}

impl std::error::Error for InDocument {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error.as_ref())
    }
}

impl std::fmt::Display for ClassifiedFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ClassifiedFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| -> &(dyn std::error::Error + 'static) { cause.as_ref() })
    }
}

/// The shared records a failed run reports for `error`.
pub fn failure_diagnostics(error: &Report) -> Vec<Diagnostic> {
    failure_records(error).0
}

/// Select from the placed records this host reports. A CLI-classified batch
/// may wrap preparatory findings, so it prefers its first attached error.
pub(crate) fn failure_event<'a>(
    error: &Report,
    records: impl Iterator<Item = &'a Diagnostic> + Clone,
) -> Option<EventAttachment> {
    failure_record(error, records).map(|record| record.event.clone())
}

/// The stopping record among the diagnostics produced for `error`.
pub(crate) fn failure_record<'a>(
    error: &Report,
    records: impl Iterator<Item = &'a Diagnostic> + Clone,
) -> Option<&'a Diagnostic> {
    let mut attached = records.filter(|record| record.event.occurrence().is_some());
    let classified = error.chain().any(|cause| cause.downcast_ref::<ClassifiedFailure>().is_some());
    if classified {
        attached.clone().find(|record| record.severity == Severity::Error).or_else(|| attached.next())
    } else {
        attached.next()
    }
}

/// [`failure_diagnostics`], and whether their sources are final (see
/// [`ClassifiedFailure::located`]); otherwise a caller names the run's
/// document on a record that names no file.
pub(crate) fn failure_records(error: &Report) -> (Vec<Diagnostic>, bool) {
    for cause in error.chain() {
        if let Some(input) = cause.downcast_ref::<crate::io::DocumentInputFailure>() {
            return (input.diagnostics(&error.to_string()), false);
        }
        if let Some(classified) = cause.downcast_ref::<ClassifiedFailure>() {
            return (classified.diagnostics.clone(), classified.located);
        }
        if let Some(collection) = cause.downcast_ref::<crate::collection_failure::CollectionFailure>() {
            return (collection.diagnostics().to_vec(), false);
        }
        if let Some(argument) = cause.downcast_ref::<crate::io::DocumentArgumentError>() {
            return (vec![argument.diagnostic()], false);
        }
    }
    let root: &(dyn std::error::Error + 'static) = error.as_ref();
    (error_diagnostics(root), false)
}

/// The records a terminal shows as log entries for `error`, or `None` when
/// `error` is not about a document: a usage error, an already reported
/// result, a configuration failure, or an error no typed document failure
/// explains keeps its own rendering.
///
/// Admits the failures [`failure_records`] classifies (a document
/// [`ClassifiedFailure`], a [`CollectionFailure`], a [`DocumentArgumentError`])
/// and the typed document failures, including a CLI input read or parse.
/// A record that names no file takes `document`, unless its classification
/// says its sources are final. Local expression file misses can offer nearby
/// candidates in this terminal view.
///
/// [`CollectionFailure`]: crate::collection_failure::CollectionFailure
/// [`DocumentArgumentError`]: crate::io::DocumentArgumentError
pub fn document_failure_records(error: &Report, document: Option<&std::path::Path>) -> Option<Vec<Diagnostic>> {
    if error.downcast_ref::<clap::Error>().is_some() || error.downcast_ref::<ReportedExit>().is_some() {
        return None;
    }
    let admitted = error.chain().find_map(|cause| {
        if let Some(classified) = cause.downcast_ref::<ClassifiedFailure>() {
            return Some(classified.document && !classified.diagnostics.is_empty());
        }
        if cause.downcast_ref::<crate::collection_failure::CollectionFailure>().is_some()
            || cause.downcast_ref::<crate::io::DocumentArgumentError>().is_some()
        {
            return Some(true);
        }
        is_typed_document_error(cause).then_some(true)
    });
    if admitted != Some(true) {
        return None;
    }
    let (mut records, located) = failure_records(error);
    if records.is_empty() {
        return None;
    }
    let argument = error.chain().find_map(|cause| cause.downcast_ref::<crate::io::DocumentArgumentError>());
    // An unresolved argument's entry states what its record leaves to data fields.
    if let ([record], Some(argument)) = (records.as_mut_slice(), argument)
        && *record == argument.diagnostic()
    {
        *record = argument.entry();
    }
    if !located {
        with_document_fallback(&mut records, document);
    }
    // Reasons the legacy report printed from the error chain and the record
    // does not say stay visible without changing the published message.
    if let ([record], Some(io)) = (records.as_mut_slice(), error.chain().find_map(|cause| cause.downcast_ref::<std::io::Error>())) {
        let reason = io.to_string();
        if !record.message.contains(&reason) {
            *record = record.clone().with_display_note(format!("io error: {reason}"));
        }
    }
    if let [record] = records.as_mut_slice()
        && let Some(yaml) = error.chain().find_map(|cause| cause.downcast_ref::<serde_yaml_ng::Error>())
    {
        let reason = yaml.to_string();
        if !record.message.contains(&reason) {
            *record = record.clone().with_display_note(format!("yaml error: {reason}"));
        }
    }
    darkmatter::markdown::compose::report_diagnostics::add_terminal_file_suggestions(&mut records, error.as_ref());
    Some(records)
}

/// Whether `cause` is a typed document failure projected by the library.
fn is_typed_document_error(cause: &(dyn std::error::Error + 'static)) -> bool {
    use darkmatter::markdown::MarkdownError;
    cause.downcast_ref::<MarkdownError>().is_some()
        || cause.downcast_ref::<Box<MarkdownError>>().is_some()
        || cause.downcast_ref::<darkmatter::markdown::reference::ReferenceError>().is_some()
        || cause.downcast_ref::<simplified_schema::SchemaError>().is_some()
        || cause.downcast_ref::<crate::io::DocumentInputFailure>().is_some()
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::eyre;
    use renderable::{TerminalProfile, Width};

    use super::*;

    fn sink(target: OutputTarget, show: bool) -> ReportSink {
        let output = ResolvedOutput {
            target,
            options: OutputOptions::new(Width::Source, TerminalProfile::plain()),
            explicit_width: false,
            width_warning: None,
            timestamps: false,
        };
        ReportSink::new(&output, Some("doc.md".to_string()), show, false)
    }

    struct Refusing;

    impl ArtifactOpener for Refusing {
        fn open(&self, _: &std::path::Path) -> std::io::Result<()> {
            Err(std::io::Error::other("no default application"))
        }
    }

    fn fence_mismatch() -> Report {
        // Absolute on every OS: a context naming a relative path is no file.
        let ctx = biscuit_terminal::errors::SourceContext::new(
            std::env::temp_dir().join("doc.md"),
            "doc.md".into(),
            "----\nname: x\n---\nbody\n",
        );
        darkmatter::markdown::MarkdownError::FrontmatterFenceMismatch { ctx: Box::new(ctx), found: "----".into(), line: 1 }.into()
    }

    #[test]
    fn a_typed_document_error_projects_its_located_record() {
        let records = document_failure_records(&fence_mismatch(), Some(std::path::Path::new("/work/other.md")))
            .expect("a typed composition error is about a document");
        assert_eq!(records.len(), 1);
        let source = records[0].source.as_ref().expect("the error names its file");
        // Its own file as the error names it, never the run's fallback document.
        assert_eq!(source.file.as_deref(), Some(std::path::Path::new("doc.md")));
        assert_eq!(source.line, Some(1));
        // The same records a data output reports.
        assert_eq!(records, failure_diagnostics(&fence_mismatch()));
    }

    #[test]
    fn a_classified_failure_is_a_document_failure_only_when_tagged() {
        let record = output_diagnostic("dm.test.document", Severity::Error, "broken");
        let untagged = ClassifiedFailure::report(eyre!("config broke"), vec![record.clone()]);
        assert!(document_failure_records(&untagged, None).is_none(), "a configuration wrapper keeps its rendering");
        let tagged = ClassifiedFailure::about_document(ClassifiedFailure::report(eyre!("doc broke"), vec![record]));
        let records = document_failure_records(&tagged, Some(std::path::Path::new("/work/doc.md"))).unwrap();
        // A record naming no file takes the run's document.
        assert_eq!(records[0].source.as_ref().and_then(|source| source.file.as_deref()), Some(std::path::Path::new("/work/doc.md")));
        // An empty classification is report context: its report is already printed.
        let sentinel = ClassifiedFailure::about_document(ClassifiedFailure::report(eyre!("refused"), Vec::new()));
        assert!(document_failure_records(&sentinel, None).is_none());
    }

    #[test]
    fn non_document_and_reported_failures_keep_their_own_rendering() {
        assert!(document_failure_records(&eyre!("provider broke"), None).is_none());
        let io: Report = std::io::Error::other("cannot write output").into();
        assert!(document_failure_records(&io, None).is_none());
        let yaml: Report = serde_yaml_ng::from_str::<serde_yaml_ng::Value>("[").unwrap_err().into();
        assert!(document_failure_records(&yaml, None).is_none());
        assert!(document_failure_records(&ReportedExit(1).into(), None).is_none());
        use clap::CommandFactory as _;
        let usage: Report = crate::args::Cli::command().error(clap::error::ErrorKind::ArgumentConflict, "bad").into();
        assert!(document_failure_records(&usage, None).is_none());
    }

    #[test]
    fn an_explicitly_plain_stream_draws_entries_without_escape_codes() {
        let environment = super::super::OutputEnvironment {
            stderr_is_terminal: true,
            stderr_columns: Some(80),
            ..Default::default()
        };
        let records = document_failure_records(&fence_mismatch(), None).unwrap();
        let plain = super::super::document_entries_text(&records, Some(std::path::Path::new("/work")), &environment.stderr_entry_terminal(true));
        assert!(!plain.contains('\x1b'), "{plain:?}");
        assert!(plain.starts_with("■ Error: Malformed Frontmatter (frontmatter/malformed)"), "{plain}");
        assert!(plain.contains("┃ doc.md"), "{plain}");
    }

    #[test]
    fn a_failure_keeps_earlier_diagnostics_and_drops_the_document() {
        let sink = sink(OutputTarget::Json, false);
        sink.document("body".to_string());
        sink.diagnostics(vec![output_diagnostic("dm.test.first", Severity::Warning, "first")]);
        let _ = sink.failure(&eyre!("broken"));
        let envelope = sink.into_envelope(false);
        assert_eq!(envelope.outcome, Outcome::Failure);
        assert_eq!(envelope.document, None);
        assert_eq!(envelope.diagnostics[0].code, "dm.test.first");
        assert_eq!(envelope.diagnostics.len(), 2);
    }

    #[test]
    fn an_interrupted_run_writes_no_value_and_keeps_its_status() {
        let result = sink(OutputTarget::Json, false).finish_with(Err(ReportedExit(INTERRUPTED).into()), &Refusing);
        let error = result.unwrap_err();
        assert_eq!(error.downcast_ref::<ReportedExit>().unwrap().code(), INTERRUPTED);
    }

    #[test]
    fn a_usage_error_passes_through_unreported() {
        use clap::CommandFactory as _;
        let usage = crate::args::Cli::command().error(clap::error::ErrorKind::ArgumentConflict, "bad");
        let error = sink(OutputTarget::Json, false).finish_with(Err(usage.into()), &Refusing).unwrap_err();
        assert!(error.downcast_ref::<clap::Error>().is_some());
    }

    #[test]
    fn an_open_failure_fails_the_run() {
        let sink = sink(OutputTarget::Yaml, true);
        sink.document("body".to_string());
        let error = sink.finish_with(Ok(()), &Refusing).unwrap_err();
        assert_eq!(error.downcast_ref::<ReportedExit>().unwrap().code(), 1);
    }

    #[test]
    fn a_serialization_failure_says_what_could_not_be_written() {
        let failure = OutputError::Serialize {
            target: OutputTarget::Toml,
            path: Some("/items/1".to_string()),
            message: "TOML cannot represent a null inside an array".to_string(),
        };
        let envelope = serialization_failure(sink(OutputTarget::Toml, false).into_envelope(true), &failure);
        assert_eq!(envelope.outcome, Outcome::Failure);
        assert_eq!(envelope.diagnostics[0].code, SERIALIZATION_CODE);
        assert!(envelope.diagnostics[0].message.contains("/items/1"));
    }
}
