//! `md compose` as Darkmatter's core-only lifecycle host.
//!
//! A root document that authors `initialize`, `composed`, `failed`,
//! `cancelled`, or `finalize` composes as a lifecycle run: the shell-free
//! frontmatter bootstrap, `initialize`, reference validation with the shell
//! approval and composition, `composed`, the document write, then
//! `finalize`. The run itself is [`darkmatter::lifecycle::md_host::drive`];
//! this module performs its requests on the terminal and the filesystem.
//!
//! - Stdout holds only the deliverable. In Markdown mode, every communication
//!   action and lifecycle command's output goes to stderr; in a data output
//!   they are collected, in run order, into the payload's `lifecycle_output`.
//! - Every step reuses the invocation's one [`ComposeRequest`]: nothing here
//!   captures a context of its own.
//! - File-writing actions may write only inside the launch scope's local root
//!   (the Git working tree containing the launch directory, else that
//!   directory); relative targets still resolve against the document.
//! - The first Ctrl-C cancels the run (cleanup still runs, exit 130); a
//!   second one exits at once.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::terminal::Terminal;
use color_eyre::eyre::{Report, Result, eyre};
use darkmatter::lifecycle::error::ActionFault;
use darkmatter::config::registration::RegisteredHostProfile;
use darkmatter::editor::{EditorHostFacts, EditorOutput, ProcessEditorService};
use darkmatter::effects::EffectEngine;
use darkmatter::lifecycle::md_host::{
    self, CommandOutput, MdEvent, MdRunHost, MdRuntimeState, MdStackContext,
};
use darkmatter::lifecycle::{
    LifecycleConfig, LifecycleEffects, LifecycleErrorInfo, LifecycleSignal, LifecycleTiming, render_prose_line,
    render_status_line,
};
use darkmatter::lifecycle::executor::LifecycleEventOutcome;
use darkmatter::lifecycle::run::ApprovalEpoch;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals;
use darkmatter::markdown::compose::shell_expansion::{ShellApprovalHandler, ShellCommandEntry};
use darkmatter::markdown::compose::report_diagnostics::{lifecycle_failure_diagnostics, reference_issue_diagnostic};
use darkmatter::markdown::compose::{ComposeOperation, ComposeReport, ComposeRequest, ComposeWarning};
use darkmatter::user_events::catalog::EventAttachment;
use serde_json::Value;

use crate::args::policy::ResolvedPolicy;

use super::{
    combined, ComposedDocument, Initialized, PendingTriggerWarnings, ReferenceCheck, blocked_diagnostics, check_references, compose_error,
    deliver_check_failure_warnings, deliver_refused_check_warnings,
    open_output_artifact, preflight_approval_error, render_reference_report,
    report_compose_diagnostics, report_compose_failure, report_deferred_references, StderrEntries,
};
use crate::output::report::{ClassifiedFailure, ReportSink, ReportedExit, document_failure_records, failure_event};
use crate::output::stderr_terminal;

/// The root document's lifecycle under the `md` profile, or `None` when it
/// authors none of `md`'s events.
///
/// A document the registered host `foreign` identifies is read through its
/// execution-only projection ([`md_host::execution_projection`]): only the
/// events `md` shares with that host are stacks; the host's own events and
/// its renamed spellings of `composed` and `failed` never run here.
///
/// ## Errors
///
/// A malformed lifecycle, before anything runs.
pub(super) fn root_lifecycle(
    md: &Markdown,
    source_path: &Path,
    foreign: Option<&RegisteredHostProfile>,
) -> Result<Option<LifecycleConfig>> {
    let frontmatter = lifecycle_frontmatter(md, foreign);
    if !md_host::authors_lifecycle(&frontmatter) {
        return Ok(None);
    }
    md_host::parse_lifecycle(&frontmatter, source_path, Some(md.frontmatter()))
        .map(Some)
        .map_err(|error| {
            use darkmatter::markdown::compose::report_diagnostics::{WithAuthoredSource, error_diagnostics};
            let message = eyre!("{error}");
            // The refusal's records capture the property it names from the text
            // already loaded, never by reading the file again. They are prepared
            // once here, so a terminal draws the entry a data output reports.
            let records = error_diagnostics(&WithAuthoredSource::new(error, source_path, md));
            ClassifiedFailure::about_document(ClassifiedFailure::report(message, records))
        })
}

/// A failure of the lifecycle shell walk as the run reports it: a refused
/// `shell` call is classified at its authored call, as a grammar refusal is.
fn shell_walk_failure(error: darkmatter::lifecycle::preflight::PreflightError, md: &Markdown, source_path: &Path) -> Report {
    match error {
        darkmatter::lifecycle::preflight::PreflightError::LifecycleCall(error) => {
            use darkmatter::markdown::compose::report_diagnostics::{WithAuthoredSource, error_diagnostics};
            let message = eyre!("{error}");
            let records = error_diagnostics(&WithAuthoredSource::new(*error, source_path, md));
            ClassifiedFailure::about_document(ClassifiedFailure::report(message, records))
        }
        other => Report::new(other),
    }
}

/// Rejects a lifecycle call the design-time check proves wrong, against the
/// effective schema `request` composes `md` with, before the run starts.
///
/// The skipped triggers the schema's discovery found are held in
/// `pending_triggers`, before the check can reject.
///
/// ## Returns
///
/// The lifecycle surfaces' call warnings (category 3, always-false calls),
/// which the caller reports with composition's own.
///
/// ## Errors
///
/// The first rejected call, or a schema composition would refuse.
pub(super) fn reject_incompatible_calls(
    md: &Markdown,
    config: &LifecycleConfig,
    source_path: &Path,
    request: &ComposeRequest,
    pending_triggers: &mut PendingTriggerWarnings,
) -> Result<Vec<ComposeWarning>> {
    let (schema, triggers) = darkmatter::markdown::compose::effective_schema_for(md, request).map_err(compose_error)?;
    pending_triggers.hold(&triggers);
    let foreign = request.options().selected_host().map(AsRef::as_ref);
    darkmatter::lifecycle::reject_incompatible_calls(
        &lifecycle_frontmatter(md, foreign),
        config,
        source_path,
        md.loaded_text(),
        md_host::registry(),
        schema.as_ref(),
    )
    .map_err(|error| {
        let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&error);
        ClassifiedFailure::about_document(ClassifiedFailure::report(eyre!("{error}"), records))
    })
}

/// The keys composition keeps deferred: `md`'s event keys for a lifecycle
/// run, or every event key of the registered host `foreign` identifies the
/// document for ([`md_host::foreign_deferred_keys`]), whether or not `md`
/// runs a lifecycle; `None` when nothing is deferred.
pub(super) fn deferred_keys(lifecycle: bool, foreign: Option<&RegisteredHostProfile>) -> Option<Vec<String>> {
    match foreign {
        Some(profile) => Some(md_host::foreign_deferred_keys(profile.lifecycle().registry())),
        None => lifecycle.then(|| md_host::registry().authored_event_keys().into_iter().map(str::to_string).collect()),
    }
}

/// The frontmatter `md` reads a lifecycle from: the whole frontmatter, or the
/// execution-only projection of a document the registered host `foreign`
/// identifies.
fn lifecycle_frontmatter(md: &Markdown, foreign: Option<&RegisteredHostProfile>) -> Value {
    let frontmatter = frontmatter_value(md);
    match foreign {
        Some(profile) => md_host::execution_projection(&frontmatter, profile.lifecycle().registry()),
        None => frontmatter,
    }
}

/// The lifecycle's shell commands for the report-only `--shell` mode,
/// collected without running a stack.
pub(super) fn report_candidates(config: &LifecycleConfig, source_path: &Path) -> Vec<ShellCommandEntry> {
    let sources = md_host::lifecycle_shell_sources(config, source_path);
    sources.entries.into_iter().chain(sources.exact).collect()
}

fn frontmatter_value(md: &Markdown) -> Value {
    Value::Object(md.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
}

/// Everything a lifecycle compose needs from `run_compose`.
pub(super) struct LifecycleCompose<'a> {
    pub(super) md: &'a Markdown,
    pub(super) request: ComposeRequest,
    pub(super) config: LifecycleConfig,
    pub(super) source_path: PathBuf,
    pub(super) launch_dir: PathBuf,
    pub(super) approval_handler: Option<Arc<dyn ShellApprovalHandler>>,
    /// The policy, when the root is a file whose references are checked.
    pub(super) check_references: Option<&'a ResolvedPolicy>,
    pub(super) document: ComposedDocument<'a>,
    pub(super) verbose: u8,
    /// The lifecycle surfaces' call warnings ([`reject_incompatible_calls`]),
    /// reported ahead of composition's own.
    pub(super) call_warnings: Vec<ComposeWarning>,
    /// The skipped triggers the call check found, which the bootstrap adds to.
    pub(super) pending_triggers: PendingTriggerWarnings,
    /// When the command started, when timings were asked for.
    pub(super) started: Option<Instant>,
    /// The document was read from stdin, so an editor cannot read from it.
    pub(super) stdin_is_input: bool,
}

/// Runs the lifecycle.
///
/// ## Errors
///
/// A bootstrap failure, before `initialize` runs, and [`ReportedExit`] with the
/// run's status when it did not succeed.
pub(super) fn run(mut compose: LifecycleCompose<'_>) -> Result<()> {
    let sink = compose.document.sink;
    let entries = StderrEntries::new(&compose.launch_dir, compose.md.source().as_ref());
    let bootstrap = bootstrap_frontmatter(compose.md, &compose.request, &mut compose.pending_triggers, sink, &entries)?;
    let interrupted = install_interrupt_handler();
    ignore_broken_pipe_signal();
    let term = entries.stderr_terminal().clone();
    let started = compose.started;
    let effects = TerminalEffects { term: &term, sink, stage: Mutex::new("") };
    let mut host = ComposeHost::new(compose, bootstrap, &effects, entries, interrupted);
    let config = host.config.clone();
    let end = md_host::drive(&mut host, &config);
    // A run that never reached composition (`initialize` skipped or failed)
    // still delivers what the bootstrap found.
    host.pending_triggers.deliver(sink, None, &host.entries);
    if let Some(error) = &end.error
        && !host.reported.as_ref().is_some_and(|reported| reported.shares_capture_with(&error.event))
    {
        match sink {
            Some(sink) if error.cause.is_some() => sink.document_diagnostics(lifecycle_failure_diagnostics(error)),
            Some(sink) => sink.diagnostics(lifecycle_failure_diagnostics(error)),
            None if error.cause.is_some() => host.entries.records(lifecycle_failure_diagnostics(error)),
            None if error.event.occurrence().is_some() => host.entries.show(lifecycle_failure_diagnostics(error)),
            None => effects.status(StatusState::Error, error.msg.as_str()),
        }
    }
    if let (Some(sink), Some(started)) = (sink, started) {
        sink.perf_stage("elapsed", started.elapsed());
    }
    match end.exit_code() {
        0 => Ok(()),
        code => Err(ReportedExit(code).into()),
    }
}

/// The shell-free frontmatter bootstrap `initialize` reads: the frontmatter
/// surface only, with frontmatter `$( … )` disabled and the event keys still
/// deferred.
///
/// Its skipped triggers join `pending_triggers`; a failed bootstrap delivers
/// them with its failure.
fn bootstrap_frontmatter(
    md: &Markdown,
    request: &ComposeRequest,
    pending_triggers: &mut PendingTriggerWarnings,
    sink: Option<&ReportSink>,
    entries: &StderrEntries,
) -> Result<darkmatter::markdown::compose::SharedFrontmatter> {
    let bootstrap = request.clone().map_options(|options| {
        options
            .with_deferred_schema_verdict(true)
            .only_frontmatter_surface()
            .disable(ComposeOperation::FrontmatterShellExpansion)
            .with_pre_approved_commands(ShellPreApprovals::new())
    });
    let (projected, report) = md.compose_with_warnings(&bootstrap).map_err(|failure| {
        pending_triggers.hold(&failure.warnings);
        pending_triggers.deliver(sink, failure.error.blocked_diagnostics(), entries);
        compose_error(failure.error)
    })?;
    pending_triggers.hold(&report.warnings);
    Ok(bound_frontmatter(projected.frontmatter().as_map(), &report.file_values))
}

/// The composed frontmatter `map` with the files `files` binds to its leaves,
/// so a lifecycle action reads a bound property's selected file rather than
/// looking its spelling up again.
fn bound_frontmatter<'m>(
    map: impl IntoIterator<Item = (&'m String, &'m Value)>,
    files: &darkmatter::markdown::compose::FileValueBindings,
) -> darkmatter::markdown::compose::SharedFrontmatter {
    let mut frontmatter = darkmatter::markdown::compose::SharedFrontmatter::default();
    for (key, value) in map {
        let bound = files.select(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())]);
        frontmatter.insert_evaluated(key.clone(), darkmatter::markdown::compose::EvaluatedValue::new(value.clone(), bound));
    }
    frontmatter
}

/// The process's interrupt flag. The first Ctrl-C sets it; a second exits
/// with the interrupted status without waiting for cleanup.
fn install_interrupt_handler() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let handler_flag = Arc::clone(&flag);
    // A handler that cannot install leaves the run uninterruptible by
    // cleanup, as `md compose` was before; Ctrl-C then ends it outright.
    let _ = ctrlc::set_handler(move || {
        if handler_flag.swap(true, Ordering::SeqCst) {
            std::process::exit(130);
        }
    });
    flag
}

/// A write to a closed stdout must fail as an error the run reports, then
/// `finalize`, instead of the signal ending the process mid-run.
#[cfg(unix)]
fn ignore_broken_pipe_signal() {
    // SAFETY: setting a signal's disposition to SIG_IGN installs no handler
    // code and is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}

#[cfg(not(unix))]
fn ignore_broken_pipe_signal() {}

/// Lifecycle communication: on stderr, or into a data output's payload.
struct TerminalEffects<'t> {
    term: &'t Terminal,
    /// A data output collects what every step prints; nothing reaches a stream.
    sink: Option<&'t ReportSink>,
    /// The event being evaluated, which names the stage of collected output.
    stage: Mutex<&'static str>,
}

impl TerminalEffects<'_> {
    fn status(&self, state: StatusState, text: &str) {
        eprintln!("{}", render_status_line(state, text, self.term));
    }

    fn prose_to_stderr(&self, text: &str) {
        eprintln!("{}", render_prose_line(text, self.term));
    }

    /// Collects `text` for `step`; false when nothing collects, and the caller
    /// delivers it.
    fn collected(&self, step: &str, text: &str) -> bool {
        let Some(sink) = self.sink else { return false };
        sink.lifecycle_output(&self.stage.lock().expect("stage lock"), step, text);
        true
    }
}

impl LifecycleEffects for TerminalEffects<'_> {
    fn stdout(&self, text: &str) {
        if !self.collected("stdout", text) {
            self.prose_to_stderr(text);
        }
    }

    fn stderr(&self, _signal: LifecycleSignal, text: &str) {
        if !self.collected("stderr", text) {
            self.prose_to_stderr(text);
        }
    }

    fn info(&self, text: &str) {
        if !self.collected("info", text) {
            self.status(StatusState::Info, text);
        }
    }

    fn warn(&self, text: &str) {
        if !self.collected("warn", text) {
            self.status(StatusState::Warning, text);
        }
    }

    fn success(&self, text: &str) {
        if !self.collected("success", text) {
            self.status(StatusState::Success, text);
        }
    }

    fn message(&self, text: &str) {
        if !self.collected("message", text) {
            self.prose_to_stderr(text);
        }
    }

    // `md` parses `say`, `effect`, and `notify` as ignored actions, so these
    // are never reached.
    fn speech(&self, _text: &str) {}

    fn effect(&self, _name: &str) {}

    fn notification(&self, _title: &str) {}
}

impl CommandOutput for TerminalEffects<'_> {
    fn stdout(&self, text: &str) {
        let _ = std::io::stderr().write_all(text.as_bytes());
    }

    fn stderr(&self, text: &str) {
        let _ = std::io::stderr().write_all(text.as_bytes());
    }

    /// A data output keeps a command's output as one entry: stdout, then
    /// stderr, as they would be delivered.
    fn command(&self, command: &str, stdout: &str, stderr: &str) {
        if stdout.is_empty() && stderr.is_empty() {
            return;
        }
        if !self.collected(command, &format!("{stdout}{stderr}")) {
            CommandOutput::stdout(self, stdout);
            CommandOutput::stderr(self, stderr);
        }
    }
}

/// The work of one `md compose` lifecycle run.
struct ComposeHost<'a> {
    md: &'a Markdown,
    /// The request before `initialize`: the bootstrap's, which only the
    /// events before preparation read.
    bootstrap: ComposeRequest,
    /// The state after `initialize`, from preparation on: every check,
    /// composition, and later event reads it.
    initialized: Option<Initialized>,
    config: LifecycleConfig,
    source_path: PathBuf,
    launch_dir: PathBuf,
    approval_handler: Option<Arc<dyn ShellApprovalHandler>>,
    check_references: Option<&'a ResolvedPolicy>,
    document: ComposedDocument<'a>,
    verbose: u8,
    call_warnings: Vec<ComposeWarning>,
    /// Delivered with the first report or failure of the composition pass,
    /// or at the run's end when it never composes.
    pending_triggers: PendingTriggerWarnings,
    frontmatter: darkmatter::markdown::compose::SharedFrontmatter,
    live: Mutex<darkmatter::markdown::compose::SharedFrontmatter>,
    state: MdRuntimeState,
    approved: ShellPreApprovals,
    effect_engine: EffectEngine,
    effects: &'a TerminalEffects<'a>,
    /// Where a formatted run shows the document's findings.
    entries: StderrEntries,
    interrupted: Arc<AtomicBool>,
    started: Instant,
    stdin_is_input: bool,
    composed: Option<(Markdown, ComposeReport)>,
    deferred_report: Option<darkmatter::markdown::reference::validate::ReferenceValidationReport>,
    /// The preparation failure already delivered to the run's output.
    reported: Option<EventAttachment>,
}

enum PrepareFailure {
    Undelivered(&'static str, Report),
    ReferenceReport { error: Report, selected: Option<EventAttachment> },
}

impl From<(&'static str, Report)> for PrepareFailure {
    fn from((step, error): (&'static str, Report)) -> Self {
        Self::Undelivered(step, error)
    }
}

impl<'a> ComposeHost<'a> {
    fn new(
        compose: LifecycleCompose<'a>,
        frontmatter: darkmatter::markdown::compose::SharedFrontmatter,
        effects: &'a TerminalEffects<'a>,
        entries: StderrEntries,
        interrupted: Arc<AtomicBool>,
    ) -> Self {
        // The boundary is the caller's launch scope, not the document's
        // directory, so a document writes the same files under every host.
        let mutation_root = compose
            .request
            .resolution_context()
            .launch_scope()
            .local_root()
            .to_path_buf();
        Self {
            md: compose.md,
            bootstrap: compose.request,
            initialized: None,
            config: compose.config,
            source_path: compose.source_path,
            launch_dir: compose.launch_dir,
            approval_handler: compose.approval_handler,
            check_references: compose.check_references,
            document: compose.document,
            verbose: compose.verbose,
            call_warnings: compose.call_warnings,
            pending_triggers: compose.pending_triggers,
            live: Mutex::new(frontmatter.clone()),
            frontmatter,
            state: MdRuntimeState::default(),
            approved: ShellPreApprovals::new(),
            effect_engine: EffectEngine::builder().mutation_root(mutation_root).build(),
            effects,
            entries,
            interrupted,
            started: Instant::now(),
            stdin_is_input: compose.stdin_is_input,
            composed: None,
            deferred_report: None,
            reported: None,
        }
    }

    /// Reports the failure and passes the rendered occurrence to the handler.
    /// A formatted run shows document failures as log entries. Other reports
    /// keep their own rendering and fall back to selecting from the chain.
    fn fail(&self, verb: &str, report: Report) -> LifecycleErrorInfo {
        let event = match self.document.sink {
            Some(sink) => sink.failure(&report),
            None => match document_failure_records(&report, self.entries.document.as_deref()) {
                Some(records) => {
                    let event = failure_event(&report, records.iter());
                    self.entries.show(records);
                    event
                }
                None => {
                    eprintln!("{}", render_report(&report));
                    None
                }
            },
        };
        let chain: &(dyn std::error::Error + 'static) = report.as_ref();
        match event {
            Some(event) => LifecycleErrorInfo::from_reported_error_with(&md_host::MdDiagnostics, verb, chain, event),
            None => LifecycleErrorInfo::from_error_or_action_with(&md_host::MdDiagnostics, verb, chain),
        }
    }

    /// Every check and composition after `initialize`, all judging `state`,
    /// which [`Initialized::after_initialize`] formed once; the approvals and
    /// the slot session are added to it for composition and the later events.
    fn try_prepare(&mut self, state: &mut Initialized) -> std::result::Result<(), PrepareFailure> {
        if let Some(allow) = self.check_references {
            let check = check_references(self.md, state, allow).map_err(|error| {
                deliver_check_failure_warnings(&error, state.request(), &mut self.pending_triggers, self.document.sink, &self.entries);
                match combined::after_check_failure(self.md, state, allow, &error, &self.launch_dir) {
                    Some(combined) => {
                        combined.deliver(self.document.sink, &self.launch_dir);
                        PrepareFailure::ReferenceReport { error, selected: combined.selected_failure() }
                    }
                    None => PrepareFailure::Undelivered("references", error),
                }
            })?;
            match check {
                ReferenceCheck::Clean(summary) => {
                    if let Some(sink) = self.document.sink {
                        sink.summary(summary);
                    }
                }
                ReferenceCheck::Report(mut report) => {
                    self.pending_triggers.hold(&report.trigger_warnings);
                    if let Some(sink) = self.document.sink {
                        sink.references(&report);
                    } else {
                        super::add_recovered_reference_hints(&mut report);
                    }
                    self.deferred_report = Some(report);
                }
                ReferenceCheck::Refused { report, selected } => {
                    deliver_refused_check_warnings(&report, &mut self.pending_triggers, self.document.sink, &self.entries);
                    let combined = combined::after_refusal(self.md, state, &report, &self.launch_dir);
                    let selected = reference_issue_diagnostic(&report.issues[selected]).event;
                    match (self.document.sink, combined) {
                        (Some(sink), Some(combined)) => {
                            sink.summary(darkmatter::markdown::output::command::ReferenceSummary::from_report(&report));
                            combined.deliver(Some(sink), &self.launch_dir);
                        }
                        (Some(sink), None) => sink.references(&report),
                        (None, Some(combined)) => combined.deliver(None, &self.launch_dir),
                        (None, None) => {
                            eprint!("{}", render_reference_report(&report, &self.launch_dir));
                            self.entries.references(&report);
                        }
                    }
                    return Err(PrepareFailure::ReferenceReport {
                        error: eyre!("the document has unresolved references"),
                        selected: Some(selected),
                    });
                }
            }
        }

        let (effective, files) = {
            let live = self.live.lock().expect("live frontmatter lock");
            (Value::Object(live.to_map()), live.bindings().clone())
        };
        // Pre-flight renders `{{ absolute(spec) }}` from the same bound file
        // the event later reads.
        md_host::stamp_bound_lifecycle_shells(&mut self.config, &effective, &files, self.md, state.request(), &self.source_path)
            .map_err(|error| ("shell", shell_walk_failure(error, self.md, &self.source_path)))?;

        let extra = md_host::lifecycle_shell_sources(&self.config, &self.source_path);
        let options = state.request().options();
        let body_shells = options.is_enabled(ComposeOperation::ShellExpansion)
            || options.is_enabled(ComposeOperation::ShellBlocks)
            || options.is_enabled(ComposeOperation::FrontmatterShellExpansion);
        // Lifecycle shells are audited whether or not a body shell operation
        // is enabled; disabling one never authorizes the other.
        let slot_grants = if body_shells || !extra.entries.is_empty() || !extra.candidates.is_empty() || !extra.exact.is_empty() {
            let approvals = self
                .md
                .compose_preflight_approvals_with(state.request(), self.approval_handler.clone(), extra)
                .map_err(|error| {
                    let mut warnings = state.request().options().take_preflight_failure_warnings();
                    self.pending_triggers.merge_into(&mut warnings);
                    match self.document.sink {
                        Some(sink) => sink.warnings(&warnings),
                        None => super::report_failure_trigger_warnings(&warnings, super::preflight_blocked(&error), &self.entries),
                    }
                    let error = preflight_approval_error(error);
                    // The condition-blind walk can stop at an inclusion the
                    // reference check left out with its block.
                    match self.check_references.and_then(|policy| {
                        combined::after_inclusion_stop(self.md, state, policy, &error, &self.launch_dir, self.document.sink.is_some())
                    }) {
                        Some(combined) => {
                            if self.document.sink.is_none() && let Some(report) = self.deferred_report.take() {
                                // The combined stop already lists the reference warnings.
                                eprint!("{}", render_reference_report(&report, &self.launch_dir));
                            }
                            combined.deliver(self.document.sink, &self.launch_dir);
                            PrepareFailure::ReferenceReport { error, selected: combined.selected_failure() }
                        }
                        None => PrepareFailure::Undelivered("shell", error),
                    }
                })?;
            // A trigger only a child composition skips holds is reported by
            // this walk alone, whatever the bootstrap found.
            self.pending_triggers.hold(&approvals.warnings);
            if self.verbose > 0 && self.document.sink.is_none() {
                eprintln!(
                    "pre-flight: {} discovered, {} whitelisted, {} approved",
                    approvals.stats.total_discovered, approvals.stats.already_whitelisted, approvals.stats.user_approved
                );
            }
            md_host::settle_lifecycle_shells(&self.config, &approvals.pre_approved_commands);
            self.approved = approvals.pre_approved_commands.clone();
            *state = state.map_options(|options| {
                options
                    .with_pre_approved_commands(approvals.pre_approved_commands)
                    .with_preflight_graph(approvals.preflight_graph)
            });
            approvals.slot_grants
        } else {
            self.md
                .compose_slot_approvals(state.request(), self.approval_handler.clone())
                .map_err(|error| ("shell", preflight_approval_error(error)))?
        };
        *state = state.map_request(|request| super::with_command_slot_session(request, slot_grants, self.approval_handler.clone()));

        let (composed, mut report) =
            self.md.compose_with_warnings(state.request()).map_err(|failure| {
                let error = report_compose_failure(
                    *failure, self.deferred_report.as_ref(), &mut self.pending_triggers,
                    self.document.sink, &self.entries,
                );
                ("compose", error)
            })?;
        self.pending_triggers.merge_into(&mut report.warnings);
        if let Some(warning) = combined::empty_body_warning(self.md, composed.content(), &report) {
            report.add_warning(warning);
        }
        if let Some(checked) = &self.deferred_report {
            super::drop_held_by_references(&mut report.warnings, checked);
        }
        if let Some(sink) = self.document.sink {
            sink.warnings(&report.warnings);
            if let Some(perf_report) = &report.perf {
                sink.perf_pipeline(perf_report);
            }
        }
        report.warnings.splice(0..0, self.call_warnings.iter().cloned());
        // Composition stops at a blocking warning before its next effect; one
        // reported by its last stages stops the run here, before `write`.
        blocked_diagnostics(state.request().options().blocking_policy(), &report.warnings, &[])
            .map_err(|error| ("compose", error))?;
        self.frontmatter = bound_frontmatter(composed.frontmatter().as_map(), &report.file_values);
        let mut live = self.live.lock().expect("live frontmatter lock");
        for key in self.frontmatter.keys() {
            if let Some(value) = self.frontmatter.evaluated(key) {
                live.insert_evaluated(key.clone(), value);
            }
        }
        drop(live);
        self.composed = Some((composed, report));
        Ok(())
    }

    fn try_write(&self) -> std::result::Result<(), (Report, ActionFault)> {
        let (composed, report) = self.composed.as_ref().expect("the run writes only after a preparation");
        let artifact = self.document.artifact(composed);
        if let Some(sink) = self.document.sink {
            sink.document(artifact.content);
            return Ok(());
        }
        let mut stdout = std::io::stdout().lock();
        writeln!(stdout, "{}", artifact.content)
            .and_then(|()| stdout.flush())
            .map_err(|error| {
                let fault = ActionFault::OutputWrite { os_error: error.to_string() };
                (eyre!("failed to write the composed document: {error}"), fault)
            })?;
        drop(stdout);
        if self.document.show {
            open_output_artifact(&artifact).map_err(|report| {
                let os_error = report.chain().find_map(|cause| cause.downcast_ref::<std::io::Error>()).map(ToString::to_string);
                (report, ActionFault::OutputOpen { os_error })
            })?;
        }
        report_compose_diagnostics(report, self.deferred_report.as_ref(), &self.entries);
        Ok(())
    }
}

impl MdRunHost for ComposeHost<'_> {
    fn event(&mut self, event: MdEvent) -> LifecycleEventOutcome {
        *self.effects.stage.lock().expect("stage lock") = event.name;
        let interrupted = Arc::clone(&self.interrupted);
        let probe = move || interrupted.load(Ordering::SeqCst);
        let timing = LifecycleTiming::from_instants(self.started, Some(self.started), Instant::now());
        // A data output owns both streams for its one result; otherwise
        // stdout carries the document, so an editor's output goes to stderr.
        let editor = ProcessEditorService::new(EditorHostFacts {
            output: if self.document.sink.is_some() { EditorOutput::Structured } else { EditorOutput::MarkdownDocument },
            stdin_reserved: self.stdin_is_input,
        });
        let context = MdStackContext {
            request: self.initialized.as_ref().map_or(&self.bootstrap, Initialized::request),
            source_path: &self.source_path,
            frontmatter: &self.frontmatter,
            live_frontmatter: &self.live,
            state: &self.state,
            approved: &self.approved,
            effect_engine: &self.effect_engine,
            effects: self.effects,
            output: self.effects,
            timing: &timing,
            interrupted: &probe,
            editor: Some(&editor),
        };
        md_host::evaluate(&context, &self.config, &event)
    }

    fn prepare(&mut self) -> std::result::Result<ApprovalEpoch, LifecycleErrorInfo> {
        // The one post-`initialize` state: what the stack assigned is data
        // over the document as loaded, which composition composes.
        let mut state = Initialized::after_initialize(self.bootstrap.clone(), &self.state);
        let prepared = self.try_prepare(&mut state);
        self.initialized = Some(state);
        match prepared {
            Ok(()) => Ok(ApprovalEpoch(1)),
            Err(failure) => {
                // A preparation that stopped before composing (a lifecycle
                // shell that cannot be stamped) delivers the bootstrap's
                // findings ahead of its failure; refused references
                // delivered them with their own report.
                self.pending_triggers.deliver(self.document.sink, None, &self.entries);
                if self.document.sink.is_none() {
                    report_deferred_references(self.deferred_report.as_ref(), &self.entries);
                }
                let error = match failure {
                    PrepareFailure::Undelivered(verb, report) => self.fail(verb, report),
                    PrepareFailure::ReferenceReport { error, selected } => {
                        LifecycleErrorInfo::from_reported_error_with(
                            &md_host::MdDiagnostics, "references", error.as_ref(), selected.unwrap_or_default(),
                        )
                    }
                };
                self.reported = Some(error.event.clone());
                Err(error)
            }
        }
    }

    fn write(&mut self) -> std::result::Result<(), LifecycleErrorInfo> {
        self.try_write().map_err(|(report, fault)| {
            // The composition's warnings follow the document; one that could
            // not be written still delivers its skipped triggers.
            if self.document.sink.is_none()
                && let Some((_, composed_report)) = &self.composed
            {
                super::report_failure_trigger_warnings(&composed_report.warnings, None, &self.entries);
                report_deferred_references(self.deferred_report.as_ref(), &self.entries);
            }
            LifecycleErrorInfo::from_action_fault_with(&md_host::MdDiagnostics, "write", report.to_string(), fault)
        })
    }

    fn interrupted(&self) -> bool {
        self.interrupted.load(Ordering::SeqCst)
    }
}

/// `report` as `md` renders an error: the styled block of a Darkmatter error
/// in its chain, or the chain's messages.
fn render_report(report: &Report) -> String {
    if let Some(block) = report.chain().find_map(darkmatter::markdown::errors::as_block_error) {
        return block.report_block_error(&stderr_terminal());
    }
    let mut rows = vec![format!("Error: {report}")];
    let mut seen = report.to_string();
    for cause in report.chain().skip(1) {
        let message = cause.to_string();
        if !seen.contains(&message) {
            seen.push_str(&message);
            rows.push(format!("  ▸ {message}"));
        }
    }
    rows.join("\n")
}
