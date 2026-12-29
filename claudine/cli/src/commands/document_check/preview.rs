//! The passive preview of one prompt task.
//!
//! The prompt is prepared through the canonical preparer
//! ([`composition::prepare_direct`] or [`composition::prepare_inline`]) with a
//! passive session, so the preview is what the real command would compose,
//! except that work needing an effect is left as written. Each thing left
//! as written is its own `not checked` row, and the human preview marks it.
//! A warning the preparation reports, which a real run would print, is a
//! warning row.
//!
//! The prompt's inclusions are checked apart from the preparation, by a
//! reference walk that follows the guards composition follows
//! ([`composition::unresolved_inclusions`]), so a broken `::file`, `::code`,
//! `prologue:`, or `epilogue:` the run would read is reported even when the
//! preparation fails first (an expression such as `{{ 3 / 0 }}`); one a
//! false `when=` leaves out is not read. The preparation's own failure on
//! the same reference is not a second row. A preparation failure that names
//! no file names the prompt's, so the input check's located copy of the
//! same failure (an inline `prompt:` read as a frontmatter value) is held
//! once.

use std::borrow::Cow;

use claudine::composition::{CallerInputLayers, InlinePromptInput};
use darkmatter::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct, PassiveSession};
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, reference_issue_row};

use super::*;
use crate::commands::wrap::env::canonical_or_self;

mod marks;

use marks::{check_name, marked};

/// Why a document with an unknown frontmatter rewrite has no preview.
pub(super) const REWRITTEN_UNKNOWN: &str =
    "a lifecycle write rewrites the document's frontmatter with keys known only at launch";

#[derive(Default)]
pub(super) struct WalkedReferences {
    /// The walk's rows, numbered as one traversal's findings: each carries
    /// its occurrence's identity.
    pub(super) rows: Vec<Diagnostic>,
}

impl WalkedReferences {
    /// Whether the walk reported the occurrence and cause `finding` reports
    /// (composition's warning about an inclusion it removed), by identity.
    fn holds(&self, finding: &Diagnostic) -> bool {
        finding.identity.key().is_some_and(|key| self.rows.iter().any(|row| row.identity.key() == Some(key)))
    }
}

impl Check {
    /// An unknown-key rewrite can change inputs and composition at the
    /// task's reread, including by supplying an absent property: one
    /// declared before the task's turn, or one of the prompt's own
    /// `initialize`, which runs before the reread the task is judged on.
    pub(super) fn rewrites_unknown_keys(&self, task: &PromptTask<'_>) -> bool {
        self.turn_session(task).rewrites_unknown_keys(&task.prompt.resolved_path)
            || self.invocation.as_ref().is_some_and(|invocation| super::initialized::own_rewrites(task.prompt, invocation).unknown_keys)
    }

    /// Prepares the task's prompt passively and keeps its preview, or records
    /// why it could not be previewed. `missing` names inputs with no value,
    /// beside the task's own [`PromptTask::absent`]: they are findings of
    /// their own, so what reads one stays as written and marked, and the
    /// rest of the prompt composes.
    pub(super) fn preview(&mut self, task: &PromptTask<'_>, missing: &[(String, DeferralReason)]) {
        if self.purpose == Purpose::Advisory {
            return;
        }
        // The reference walk stands on its own: a preparation that fails
        // before it reaches an inclusion does not hide it.
        let references = self.reference_rows(task, missing);
        let walked = &references.rows;
        // A schema the run's initializer writes first leaves the
        // composition it judges unchecked too.
        if let Some(reason) = self.schema_created_later(task) {
            self.not_checked(task.subject, "preview", &reason.describe(), None);
            return;
        }
        if self.rewrites_unknown_keys(task) {
            if self.mode == Mode::Sequence && !self.approval_rows(task, missing, walked) {
                self.later_state_rows(task, missing, &[], walked, true);
            }
            self.not_checked(task.subject, "preview", REWRITTEN_UNKNOWN, None);
            return;
        }
        // A preflight inclusion refusal stops before these writes. The
        // nested body walk has already reached the task's own turn.
        let turn_session = |check: &Self| {
            if walked.is_empty() || task.references_at_turn() { check.turn_session(task) } else { check.task_session(task) }
        };
        let Some((session, prepared)) =
            self.prepare_preview(task, preview_session(turn_session(self), task, missing), false)
        else {
            return;
        };
        let deferrals = session.deferrals();
        self.deferral_rows(task, &deferrals, &[]);
        // The approval discovery (and a `prompt:` document's blacklist)
        // judges the document's shape, not what the composition evaluates,
        // so a preview that fails does not hide its refusal.
        let refused_before = self.approval_rows(task, missing, walked);
        // A pass the run makes before any task starts reads a value the
        // preview left for launch as it is then; what that pass refuses
        // stops the run there. A preview that fails on its own already
        // fails what that pass composes.
        let stopped_before =
            refused_before || (prepared.is_ok() && self.later_state_rows(task, missing, &deferrals, walked, false));
        match prepared {
            Ok(prepared) => {
                let launch = self.launch_values(task, Some((&prepared, &deferrals)));
                self.prepared_launch.insert(task.subject, launch);
                // A run its approval discovery stops never composes, so it
                // prints none of the composition's warnings.
                if !stopped_before {
                    self.warning_rows(task, &prepared, &references);
                }
                let assigned = self.assigned_schema_rows(task, &prepared);
                self.completion_rows(task, &prepared, missing, &assigned);
                // A document's own lifecycle `shell` actions are audited
                // before it launches; a sequence root's events are the
                // walk's.
                if matches!(task.earlier, EarlierCheck::Approval | EarlierCheck::Discovery(_)) {
                    let refusals = composition::lifecycle_blacklist_refusals(&prepared.lifecycle, &task.prompt.resolved_path);
                    self.push_blacklisted(task, refusals);
                }
                self.previews.push(marked(&prepared.prompt, &deferrals));
            }
            Err(CompositionError::ComposedBodyEmpty { source_path, inline_input, cause, .. }) => {
                self.push_empty_body(task, &source_path, inline_input, &cause);
            }
            Err(error) => {
                // A task's barrier judges its schema before it composes, so
                // a literal hint that schema refuses is that verdict.
                let schema_first = !matches!(task.launch, LaunchStage::Direct) && self.push_launch_schema_refusal(task, &error);
                if !schema_first && !reported_by_walk(&error, walked) && !self.schema_reported_for(task, &error)
                    && !self.report_repeated_body_schema(task, &error, true)
                {
                    self.push_error_in(task.subject, &error, task.trail.clone(), Some(&task.prompt.resolved_path));
                }
                // A missing transclusion target is its own finding; the
                // content beside it is still previewed, the inclusion left
                // out. A failure the retry meets past that inclusion is its
                // own finding too; one it meets again is held once.
                match self.prepare_preview(task, preview_session(turn_session(self), task, missing), true) {
                    Some((retried, Ok(prepared))) => {
                        let retried = retried.deferrals();
                        let launch = self.launch_values(task, Some((&prepared, &retried)));
                        self.prepared_launch.insert(task.subject, launch);
                        self.deferral_rows(task, &retried, &deferrals);
                        self.warning_rows(task, &prepared, &references);
                        let assigned = self.assigned_schema_rows(task, &prepared);
                        self.completion_rows(task, &prepared, missing, &assigned);
                        self.previews.push(marked(&prepared.prompt, &retried));
                    }
                    Some((_, Err(CompositionError::ComposedBodyEmpty { .. }))) | None => {}
                    Some((_, Err(retried))) => {
                        if !reported_by_walk(&retried, walked) && !self.schema_reported_for(task, &retried)
                            && !self.report_repeated_body_schema(task, &retried, true)
                        {
                            self.push_error_in(
                                task.subject,
                                &retried,
                                task.trail.clone(),
                                Some(&task.prompt.resolved_path),
                            );
                        }
                    }
                }
            }
        }
    }

    /// The checks of a pass that composes `task`'s prompt and keeps
    /// nothing (Phase 1c's probe of the invocation document at a step
    /// naming another executable): the approval discovery and the
    /// composition, each reporting what it proves under the document's
    /// subject, beside `walked`, the reference walk's rows,
    /// which no step position changes. No preview is kept.
    ///
    /// A real run stops at the first of these that refuses; each proves
    /// its own defect, so none hides the next. The composition leaves out
    /// an inclusion the walk refused, as the preview's retry does, and the
    /// approval discovery judges a shape the passive composition defers.
    pub(super) fn probe(&mut self, task: &PromptTask<'_>, walked: &[Diagnostic]) {
        if let Some(reason) = self.schema_created_later(task) {
            self.not_checked(task.subject, "preview", &reason.describe(), None);
            return;
        }
        self.approval_refused(task, &[], walked);
        let Some((session, prepared)) =
            self.prepare_preview_with(task, probe_session(self.task_session(task), task), !walked.is_empty(), false)
        else {
            return;
        };
        self.deferral_rows(task, &session.deferrals(), &[]);
        if let Err(error) = prepared {
            self.push_refusal(task, error, walked);
        }
    }

    /// The finding of `task`'s prompt composing to nothing.
    fn push_empty_body(
        &mut self,
        task: &PromptTask<'_>,
        file: &Path,
        inline_input: Option<InlinePromptInput>,
        cause: &darkmatter::findings::EmptyBodyCause,
    ) {
        let mut detail = cause.event_detail();
        let (message, hint, source, excerpt) = if let Some(input) = inline_input {
            let (input, source) = match input {
                InlinePromptInput::Frontmatter { position: Some((line, column)) } => {
                    (input, DiagnosticSource::at(Some(file.to_path_buf()), line, column))
                }
                InlinePromptInput::Frontmatter { position: None } => {
                    (input, DiagnosticSource::file_only(Some(file.to_path_buf())))
                }
                // A passive preview's data override came from this task's
                // evaluated `with`. Runtime values and handoffs are deferred.
                InlinePromptInput::Overlay | InlinePromptInput::TaskWith => {
                    let source = self.with_field_source(task, "prompt", true)
                        .unwrap_or_else(|| DiagnosticSource::file_only(None));
                    (InlinePromptInput::TaskWith, source)
                }
                InlinePromptInput::Caller | InlinePromptInput::LifecycleOverlay => {
                    (input, DiagnosticSource::file_only(None))
                }
            };
            let (message, hint) = input.finding_text(cause);
            detail["input"] = input.token().into();
            (message, hint, source, None)
        } else {
            let excerpt = cause.authored_excerpt().cloned().map(|excerpt| excerpt.in_file(file.to_path_buf()));
            let file = Some(file.to_path_buf());
            let source = match cause.authored_position() {
                Some((line, column)) => DiagnosticSource::at(file, line, column),
                None => DiagnosticSource::file_only(file),
            };
            (
                format!("the prompt for this task is empty: {}", cause.phrase()),
                cause.hint(claudine::composition::prompt_body()),
                source,
                excerpt,
            )
        };
        self.push_row(
            task.subject,
            classified(Diagnostic::actionable(EMPTY_BODY_CODE, Severity::Error, message, hint)
                .with_source(source)
                .with_excerpt(excerpt)
                .with_trail(task.trail.clone()), "body/empty", detail),
        );
    }

    /// Whether `error` is the failure to prepare `task`'s `$schema` that
    /// the input check already reported for it.
    fn schema_reported_for(&self, task: &PromptTask<'_>, error: &CompositionError) -> bool {
        matches!(
            error.presented(),
            CompositionError::ComposeFailed(darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. })
                if problems.is_empty()
        ) && self.schema_reported.contains(&(task.subject, task.prompt.resolved_path.clone()))
    }

    /// A `not checked` schema row for each property `prepared`'s schema
    /// declares whose value the root's `initialize` assigns before this
    /// composition, which it returns. The preview judged the value held
    /// before that stack ran, which passing proves nothing about the one the
    /// run judges.
    fn assigned_schema_rows(&mut self, task: &PromptTask<'_>, prepared: &composition::PreparedComposition) -> std::collections::BTreeSet<String> {
        let Some(launch) = &prepared.launch_schema else { return std::collections::BTreeSet::new() };
        let sequence = self.mode == super::Mode::Sequence;
        let assigned: std::collections::BTreeSet<String> = self
            .root_initialize
            .composed_assignments(sequence)
            .filter(|key| launch.effective.declares_top_level_property(key))
            .filter(|key| !sequence || self.root_write_reaches(task, key))
            .cloned()
            .collect();
        for name in &assigned {
            let reason = DeferralReason::WrittenAtLaunch { name: name.clone() };
            self.not_checked(task.subject, "schema check", &reason.describe(), None);
        }
        assigned
    }

    /// A warning row for each warning of `prepared` (a tolerated
    /// transclusion failure, for one) that a real run would print, whichever
    /// preparation, first or retried, produced it. Skipped triggers are
    /// reported once per invocation elsewhere. A child's failure the
    /// preparation tolerated past an inclusion the walk refuses is that
    /// refusal, which stops a real run before composition could warn.
    fn warning_rows(&mut self, task: &PromptTask<'_>, prepared: &composition::PreparedComposition, walked: &WalkedReferences) {
        let warnings: Vec<_> = prepared.warnings.iter().filter(|warning| warning.invalid_trigger_source().is_none()).collect();
        let records = claudine::composition::report_diagnostics::composition_warning_diagnostics(&prepared.warnings);
        for (warning, diagnostic) in warnings.into_iter().zip(records) {
            // The repository's guardrails file is one subject for every
            // inline prompt that reads it: one row under the root, at it.
            if warning.stage == composition::RETIRED_GUARDRAILS_STAGE
                && let Some(path) = &warning.path
            {
                let subject = self.root_subject();
                let diagnostic = diagnostic.with_source(DiagnosticSource::file_only(Some(path.clone())));
                self.sink.push(subject, diagnostic);
                continue;
            }
            // The walk's row for the same occurrence is this warning: the
            // real run's reference check refuses or reports it first.
            if walked.holds(&diagnostic) {
                continue;
            }
            let mut diagnostic = diagnostic.with_trail(task.trail.clone());
            if diagnostic.source.is_none() {
                diagnostic = diagnostic.with_source(DiagnosticSource::file_only(Some(task.prompt.resolved_path.clone())));
            }
            self.sink.push(task.subject, diagnostic);
        }
    }

    /// One finding for each inclusion of `task`'s prompt that does not
    /// resolve ([`composition::unresolved_inclusions`]), which it returns.
    /// A walk that cannot run leaves the preparation to report why. When
    /// an earlier write rewrites its `ignore_invalid`, the
    /// findings are returned but reported as one `not checked` row: whether
    /// they stop the run is decided only at launch.
    pub(super) fn reference_rows(&mut self, task: &PromptTask<'_>, missing: &[(String, DeferralReason)]) -> WalkedReferences {
        self.walk_reference_rows(task, missing, false)
    }

    /// Checks inclusions when there will be no preparation to report the
    /// transclusion deferrals, such as after an unread invocation list.
    pub(super) fn reference_only_rows(&mut self, task: &PromptTask<'_>, missing: &[(String, DeferralReason)]) -> WalkedReferences {
        self.walk_reference_rows(task, missing, true)
    }

    fn walk_reference_rows(
        &mut self,
        task: &PromptTask<'_>,
        missing: &[(String, DeferralReason)],
        report_deferrals: bool,
    ) -> WalkedReferences {
        // The invocation and explicit prompt files are walked before tasks
        // run. A nested body is read at its turn, so its walk uses the
        // declarations then in force. A direct composition resolves its
        // inclusions under its target.
        let at_turn = task.references_at_turn();
        let session = if at_turn { self.turn_session(task) } else { self.task_session(task) };
        let launch = at_turn || self.mode != Mode::Sequence;
        let observed = if at_turn {
            preview_session(session.clone(), task, missing)
        } else {
            preflight_session(session.clone(), task, missing)
        };
        let Some(mut options) = self.passive_prepare_options(task, observed, launch) else {
            return WalkedReferences::default();
        };
        if !at_turn {
            options.sequence_binding = None;
            options.loop_values = None;
            options.lifecycle_group = None;
        }
        let (source, _) = self.prompt_at_read(task, &session, launch);
        let Ok(issues) = composition::unresolved_inclusions(&source, &options, task.mode) else { return WalkedReferences::default() };
        if report_deferrals {
            let deferrals: Vec<_> = session.deferrals().into_iter()
                .filter(|deferral| deferral.construct == DeferredConstruct::Transclusion)
                .collect();
            self.deferral_rows(task, &deferrals, &[]);
        }
        let mut rows: Vec<Diagnostic> = issues.iter().map(reference_issue_row).collect();
        darkmatter::findings::number_occurrences(rows.iter_mut());
        // A failure governed by a rewritten `ignore_invalid` waits for the
        // reread's policy. Hold the observed rows to deduplicate the
        // preparation's copy of each failure.
        if let Some(reason) = session.rewritten_field(&task.prompt.resolved_path, "ignore_invalid") {
            if !rows.is_empty() {
                self.not_checked(task.subject, "transclusion", &reason.describe(), None);
            }
            return WalkedReferences { rows };
        }
        self.push_reference_occurrences(
            task.subject,
            rows.iter().cloned().map(|row| row.with_trail(task.trail.clone())),
        );
        WalkedReferences { rows }
    }

    /// The refusals of the approval discovery a real `compose`,
    /// `inline-compose`, or root step makes of `task`'s prompt before it
    /// composes, and of the built-in blacklist over a `prompt:` task's
    /// document before any task runs: whether either refused, which stops
    /// the run before it composes. The walk's own refusals (`walked`) are
    /// not a second row.
    fn approval_rows(&mut self, task: &PromptTask<'_>, missing: &[(String, DeferralReason)], walked: &[Diagnostic]) -> bool {
        // The approval discovery refuses a command or directive whose shape
        // depends on a value discovery does not evaluate (a shell probe,
        // `as_markdown`, a pending `$(…)`), whatever that value is, so it
        // is made whatever the preview deferred.
        match &task.earlier {
            EarlierCheck::Approval | EarlierCheck::Probe { .. } => self.approval_refused(task, missing, walked),
            EarlierCheck::Discovery(_) => self.blacklist_rows(task, missing, walked),
            EarlierCheck::None => false,
        }
    }

    /// The refusal of the pass a real run makes of `task`'s prompt before
    /// any task starts ([`EarlierCheck`]), when the preview's `deferrals`
    /// left a value for launch that the pass reads as it is then, when an
    /// unknown rewrite prevents previewing, or when the prompt's discovery
    /// reads a host root that pass leaves unbound. The walk's own refusals
    /// (`walked`) are not a second row.
    fn later_state_rows(
        &mut self,
        task: &PromptTask<'_>,
        missing: &[(String, DeferralReason)],
        deferrals: &[Deferral],
        walked: &[Diagnostic],
        unknown_rewrite: bool,
    ) -> bool {
        let known_then: &[String] = match &task.earlier {
            EarlierCheck::None | EarlierCheck::Approval => return false,
            EarlierCheck::Discovery(_) => &[],
            EarlierCheck::Probe { written } => written,
        };
        // Phase 1c's probe binds no `loop` values, so a read of `loop` the
        // preview left for its pass reads differently there too.
        let reads_later_state = deferrals.iter().any(|deferral| {
            matches!(&deferral.reason, DeferralReason::WrittenAtLaunch { name } if !known_then.contains(name))
        });
        let rereads_root = matches!(task.earlier, EarlierCheck::Probe { .. }) && {
            let document = &task.prompt.resolved_path;
            let turn = self.turn_session(task);
            let early = self.task_session(task);
            deferrals.iter().any(|deferral| {
                deferral.construct == DeferredConstruct::AppendedBody || deferral.key.as_deref().is_some_and(|key| {
                    turn.rewritten_field(document, key).is_some() && early.rewritten_field(document, key).is_none()
                })
            })
        };
        // Discovery binds no `seq`, `loop`, or `group` at all, so even a
        // member the preview reads statically (`seq.index`) reads `null`
        // there: a prompt reading one is walked whatever the preview deferred.
        // Nor does it bind the launch identity the preview composes under
        // (`env.AGENT`, `ctx.agent`), so a prompt reading `env` or `ctx` is
        // walked too.
        let unbound_there = matches!(task.earlier, EarlierCheck::Discovery(_))
            && (composition::reads_sequence_late_root(&task.prompt.markdown)
                || composition::reads_root(&task.prompt.markdown, &["env", "ctx"]));
        if !unknown_rewrite && !reads_later_state && !rereads_root && !unbound_there {
            return false;
        }
        let refusal = match &task.earlier {
            EarlierCheck::None | EarlierCheck::Approval => return false,
            EarlierCheck::Discovery(reference) => {
                let Some(invocation) = self.invocation.clone() else { return false };
                let session = preflight_session(self.task_session(task), task, missing);
                reference.defer_approval_inputs(&session);
                let epoch = invocation.begin_document_epoch();
                let graph_context = invocation.capture_launch_context(&ContextRequirements::for_document(&task.prompt.markdown));
                let mode = task.mode;
                match crate::commands::wrap::sequence::approval_compose_request(
                    &invocation,
                    &graph_context,
                    &epoch,
                    Some(invocation.launch_cwd()),
                    reference,
                    &task.prompt.markdown,
                    &self.approval_values(&invocation),
                ) {
                    Ok(request) => composition::discover_prompt_document(
                        &task.prompt.markdown,
                        &task.prompt.resolved_path,
                        mode,
                        &request.map_options(|options| options.with_passive_session(session)),
                    )
                    .err(),
                    Err(error) => Some(error),
                }
            }
            EarlierCheck::Probe { written } => {
                let session = preflight_session(self.task_session(task), task, missing);
                for name in written {
                    session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.clone() });
                }
                let Some((_, prepared)) = self.prepare_unlooped(task, session) else { return false };
                prepared.err()
            }
        };
        if let Some(error) = refusal {
            self.push_refusal(task, error, walked);
        }
        false
    }

    /// Whether the approval discovery a real `compose`, `inline-compose`,
    /// or root step makes of `task`'s prompt before it composes refused it:
    /// a walk failure, or a command the built-in blacklist refuses (each
    /// one is a row).
    fn approval_refused(&mut self, task: &PromptTask<'_>, missing: &[(String, DeferralReason)], walked: &[Diagnostic]) -> bool {
        // Made under the stage's target: `compose/prep.rs` installs it
        // before its shell pre-flight, and Phase 1c's probe before it
        // composes.
        let session = preflight_session(self.task_session(task), task, missing);
        let Some(options) = self.passive_prepare_options(task, session.clone(), true) else {
            return false;
        };
        let (source, _) = self.prompt_at_read(task, &session, matches!(task.earlier, EarlierCheck::Approval));
        match composition::document_shell_blacklist(&source, &options, task.mode) {
            Ok(refusals) => self.push_blacklisted(task, refusals),
            Err(error) => {
                self.push_refusal(task, error, walked);
                true
            }
        }
    }

    /// Caller values for approval discovery without a graph-backed call.
    fn approval_values(&self, invocation: &claudine::invocation_context::InvocationContext) -> crate::commands::wrap::sequence::ApprovalValues {
        let layers = self.caller_layers(invocation.launch_file_resolution_context());
        crate::commands::wrap::sequence::ApprovalValues {
            overrides: layers.layered_overrides(),
            records: layers.caller_input_records,
        }
    }

    /// The built-in blacklist's refusals of the commands `task`'s prompt
    /// can run (its `::shell` directives and `::shell-block` commands), as
    /// rows; whether there were any, or the discovery walking them refused
    /// (a command whose shape a shell probe decides, which the passive
    /// preview leaves as written): the run's pre-flight approval of the
    /// prompt refuses it before any task runs. The walk's own refusals
    /// (`walked`) are not a second row.
    fn blacklist_rows(&mut self, task: &PromptTask<'_>, missing: &[(String, DeferralReason)], walked: &[Diagnostic]) -> bool {
        // A `prompt:` document's approval discovery runs before any task's
        // target is selected.
        let Some(options) = self.passive_prepare_options(task, preflight_session(self.task_session(task), task, missing), false) else {
            return false;
        };
        match composition::document_shell_blacklist(task.prompt, &options, task.mode) {
            Ok(refusals) => self.push_blacklisted(task, refusals),
            Err(error) => {
                self.push_refusal(task, error, walked);
                true
            }
        }
    }

    /// A row for each of `refusals` at `task`; whether there were any.
    fn push_blacklisted(&mut self, task: &PromptTask<'_>, refusals: Vec<CompositionError>) -> bool {
        let refused = !refusals.is_empty();
        for error in refusals {
            self.push_error_in(task.subject, &error, task.trail.clone(), Some(&task.prompt.resolved_path));
        }
        refused
    }

    /// The row of `error`, a refusal of a pass the run makes before `task`
    /// composes, unless the walk or the input check already reported it.
    fn push_refusal(&mut self, task: &PromptTask<'_>, error: CompositionError, walked: &[Diagnostic]) {
        match error {
            CompositionError::ComposedBodyEmpty { source_path, inline_input, cause, .. } => {
                self.push_empty_body(task, &source_path, inline_input, &cause);
            }
            error if !reported_by_walk(&error, walked) && !self.schema_reported_for(task, &error)
                && !self.report_repeated_body_schema(task, &error, true) => {
                self.push_error_in(task.subject, &error, task.trail.clone(), Some(&task.prompt.resolved_path));
            }
            _ => {}
        }
    }

    /// Project the text known at a reread. An append can complete open
    /// Markdown or directive syntax, so the cached body cannot prove what
    /// it contributes. A sequence task evaluates expressions from its
    /// reread frontmatter. Direct commands already check the original
    /// expressions during bootstrap.
    pub(super) fn prompt_at_read<'a>(
        &self, task: &PromptTask<'a>, session: &PassiveSession, rereads: bool,
    ) -> (Cow<'a, ResolvedCompositionSource>, bool) {
        let mut source = Cow::Borrowed(task.prompt);
        if !rereads {
            return (source, false);
        }
        let path = &task.prompt.resolved_path;
        if matches!(task.launch, LaunchStage::Task | LaunchStage::RootStep) {
            for (key, _) in session.named_rewrites(path) {
                if source.markdown.frontmatter().as_map().contains_key(&key) {
                    source.to_mut().markdown.frontmatter_mut().as_map_mut().shift_remove(&key);
                }
            }
            if session.rewrites_unknown_keys(path) {
                for key in ["prologue", "epilogue", "prompt"] {
                    if source.markdown.frontmatter().as_map().contains_key(key) {
                        source.to_mut().markdown.frontmatter_mut().as_map_mut().shift_remove(key);
                    }
                }
            }
        }
        if task.mode == composition::CompositionMode::ChainedDocument && !composition::is_yaml_source(path)
            && let Some(reason) = session.appended_body(path) {
            session.record(Deferral {
                construct: DeferredConstruct::AppendedBody,
                reason,
                authored: String::new(),
                key: None,
                line: None,
            });
            source.to_mut().markdown.content_mut().clear();
            return (source, true);
        }
        (source, false)
    }

    /// One passive preparation of `task`'s prompt recording into `session`,
    /// and the result. `None` once an error is recorded.
    fn prepare_preview(
        &mut self,
        task: &PromptTask<'_>,
        session: PassiveSession,
        allow_missing_transclusions: bool,
    ) -> Option<(PassiveSession, Result<composition::PreparedComposition, CompositionError>)> {
        self.prepare_preview_with(task, session, allow_missing_transclusions, true)
    }

    /// [`Self::prepare_preview`], at the task's turn or at its earlier
    /// probe. The probe reads the original body and binds no loop pass.
    fn prepare_preview_with(
        &mut self,
        task: &PromptTask<'_>,
        session: PassiveSession,
        allow_missing_transclusions: bool,
        at_turn: bool,
    ) -> Option<(PassiveSession, Result<composition::PreparedComposition, CompositionError>)> {
        let mut options = self.passive_prepare_options(task, session.clone(), true)?;
        options.allow_missing_transclusions = allow_missing_transclusions;
        if !at_turn {
            options.loop_values = None;
        }
        let (source, appended) = self.prompt_at_read(task, &session, at_turn);
        options.allow_empty_body |= appended;
        let mode = task.mode;
        if !task.drops_invalid_optionals {
            let prepared = match mode {
                composition::CompositionMode::InlineFrontmatterPrompt => composition::prepare_inline(&source, options),
                composition::CompositionMode::ChainedDocument => composition::prepare_direct(&source, options),
            };
            return Some((session, prepared));
        }
        // The real route's two drops, in its order: the pre-launch check's
        // of a literal value, then the composition's of what it still refuses.
        let invocation = self.invocation.clone()?;
        let (scrubbed, _, mut dropped) = composition::drop_invalid_optionals(
            source.into_owned(),
            options.set_overrides.clone(),
            options.file_ref_fallback_dir.as_deref(),
            &options.file_resolution_context,
            invocation.trigger_findings(),
        );
        // A caller's value stays for the composition to drop, which keeps the
        // caller records it was supplied with.
        dropped.retain(|drop| drop.source != composition::DroppedOptionalSource::Override);
        // A value a looping root's `initialize` replaces is never the one the
        // run judges, so its drop is not the run's.
        dropped.retain(|drop| !self.root_initialize.replaces_caller_value(&drop.property));
        let (prepared, composed) = composition::prepare_passive_with_schema(&scrubbed, options, mode);
        dropped.extend(composed);
        self.dropped_rows(task, &dropped);
        Some((session, prepared))
    }

    /// [`Self::prepare_preview`] as Phase 1c's probe composes: with no
    /// `loop` values bound, a looping root's included.
    fn prepare_unlooped(
        &mut self,
        task: &PromptTask<'_>,
        session: PassiveSession,
    ) -> Option<(PassiveSession, Result<composition::PreparedComposition, CompositionError>)> {
        self.prepare_preview_with(task, session, false, false)
    }

    /// A `composition.optional_dropped` warning for each of `dropped`, the
    /// warning the real run prints for it, once per document and property.
    pub(super) fn dropped_rows(&mut self, task: &PromptTask<'_>, dropped: &[composition::DroppedOptional]) {
        if self.purpose != Purpose::DryRun {
            return;
        }
        for drop in dropped {
            if !self.dropped_reported.insert((task.prompt.resolved_path.clone(), drop.property.clone())) {
                continue;
            }
            let row = dropped_row(self, &task.prompt.resolved_path, drop).with_trail(task.trail.clone());
            self.sink.push(task.subject, row);
        }
    }

    /// A `not checked` row for each of `deferrals` not in `reported`. A read
    /// of a missing input is that input's own finding, so the preview only
    /// marks it; an inclusion whose target reads one is still a reference
    /// the check could not make.
    fn deferral_rows(&mut self, task: &PromptTask<'_>, deferrals: &[Deferral], reported: &[Deferral]) {
        for deferral in deferrals {
            let marked_only = matches!(deferral.reason, DeferralReason::MissingInput { .. })
                && deferral.construct != DeferredConstruct::Transclusion;
            if marked_only || reported.contains(deferral) {
                continue;
            }
            self.not_checked(task.subject, check_name(deferral), &deferral.reason.describe(), None);
        }
    }

    /// Whether an invocation setter names `key`, which then outranks a
    /// task's `with:` entry for it; a `null` setter clears the key.
    pub(super) fn setter_decides(&self, key: &str) -> bool {
        self.setters.contains_key(key)
    }

    /// The canonical preparation options of `task`'s prompt as a dry run
    /// recording into `session`: the caller fold with explicit `with:` data
    /// above inherited values. With `launch`, it also sets the selected
    /// target's environment ([`Self::launch_env`]).
    pub(super) fn passive_prepare_options(
        &mut self,
        task: &PromptTask<'_>,
        session: PassiveSession,
        launch: bool,
    ) -> Option<composition::PrepareOptions> {
        let invocation = self.invocation.clone()?;
        let context = match invocation.derive_composition_source(task.prompt) {
            Ok(source) => source.file_resolution_context().clone(),
            Err(error) => {
                self.push_error(task.subject, &error, task.trail.clone());
                return None;
            }
        };
        let call = task.caller_inputs;
        let (overrides, data_keys) = if let Some(call) = call {
            let mut values = call.overrides.values().clone();
            values.retain(|key, _| !task.with_late.contains(key));
            (values, call.overrides.data_keys().clone())
        } else {
            let mut values = task.with_evaluated.clone();
            values.extend(self.setters.iter().map(|(key, value)| (key.clone(), value.clone())));
            (values, task.with_evaluated.keys().filter(|key| !self.setter_decides(key)).cloned().collect())
        };
        // A task's own file can change independently of its caller's
        // values. Expressions and schema checks read the same rewrite
        // facts as the structural prompt fields.
        for (key, reason) in session.named_rewrites(&task.prompt.resolved_path) {
            if !overrides.contains_key(&key) && !task.with_late.contains(&key) {
                session.defer_written(&key, reason);
            }
        }
        let mut layers = CallerInputLayers::from_caller_overrides(
            Some(Value::Object(overrides)),
            invocation.launch_file_resolution_context().clone(),
        );
        if let Some(call) = call {
            layers.caller_input_records.clone_from(&call.records);
            layers.caller_input_records.retain(|key, _| !task.with_late.contains(key));
            layers.data_defaults.clone_from(&call.defaults);
            layers.inherited.clone_from(&call.inherited);
            // A late `with:` value replaces its key at the task's turn, so
            // the sender's value for that key must not fill it here.
            if let Some(inherited) = layers.inherited.as_mut()
                && task.with_late.iter().any(|key| inherited.values.contains_key(key))
            {
                std::sync::Arc::make_mut(&mut inherited.values).retain(|key, _| !task.with_late.contains(key));
            }
            layers.value_tiers.clone_from(&call.tiers);
            layers.value_tiers.retain(|key, _| !task.with_late.contains(key));
            layers.value_suppliers.clone_from(call.overrides.suppliers());
        }
        let epoch = invocation.begin_document_epoch();
        // The source repository anchors the document's own references, as
        // `compose/prep.rs` sets it for a real run.
        let source_repo_root = context.repository_root().map(std::path::Path::to_path_buf);
        // `apply_to` installs the layers' (launch) context; the document's
        // own references resolve from its source context, as a real run's
        // preparation resolves them, while the caller's setters keep their
        // launch-anchored records.
        let mut options = layers.apply_to(composition::PrepareOptions::new(context.clone()));
        options.file_resolution_context = context;
        options.source_repo_root = source_repo_root;
        options.file_ref_fallback_dir = Some(invocation.launch_cwd().to_path_buf());
        // A key the invocation set keeps the setter as its supplier.
        options.value_suppliers.extend(
            task.with_evaluated.keys().filter(|key| !self.setter_decides(key))
                .map(|key| (key.clone(), composition::task_with_supplier(key))),
        );
        options.data_override_keys.extend(data_keys);
        // Runtime writes replace caller values below explicit task inputs in
        // the root's own view. A called document inherits them beneath its
        // own values instead, through the walk's call (`caller_layers`).
        for key in self.assigned_at_run.iter().filter(|key| {
            call.is_none() && !task.with_evaluated.contains_key(*key) && !task.with_late.contains(key)
        }) {
            if key != "model" {
                options.caller_input_records.remove(key);
            }
            options.data_override_keys.insert(key.clone());
            options.value_suppliers.insert(key.clone(), composition::runtime_set_supplier());
        }
        options.sequence_binding = task.seq.clone();
        // Shell approval uses the task's graph reference to identify which
        // values become available only when the task runs.
        if let EarlierCheck::Discovery(reference) = &task.earlier {
            options.deferred_shell_roots = reference.deferred_shell_roots();
        }
        // A looping container's pass binds `loop`; its values are declared
        // written at launch (`preview_session`), so this placeholder is never
        // read.
        if task.in_loop {
            options.loop_values = Some(claudine::composition::LoopAmbient::new(1, true, false, Value::Null, 0));
        }
        // A group leg reads its group's `group`, which is in scope; it is
        // declared written at launch (`PromptTask::written`), so this empty
        // placeholder is never read. Outside a group it stays the scope
        // error the real run reports.
        if task.in_group {
            options.lifecycle_group = Some(Map::new());
        }
        let mut prepared_context = epoch.capture_launch_context(&ContextRequirements::for_document(&task.prompt.markdown));
        options.invocation_context = Some(invocation);
        options.document_epoch = Some(epoch);
        if launch {
            let identity = match &task.launch {
                LaunchStage::Probe(identity) => Some(identity),
                _ => self.identities.get(&task.subject),
            };
            if let Some(LaunchIdentity::Known(target)) = identity {
                prepared_context.set_model_identity(Some(target.model.clone().unwrap_or_else(|| "default".into())));
            }
            // The bypass the launch requests comes from the document's
            // effective state under these caller layers, read as the live
            // preparation reads it: frontmatter only, nothing run, and every
            // read observed through this dry run's session. The invocation's
            // request decides it alone.
            let yolo = if self.shared.yolo {
                Some(true)
            } else {
                options.prepared_context = Some(prepared_context.clone());
                options.passive = Some(session.clone());
                composition::read_selection_hints(task.prompt, &options)
                    .map(|hints| hints.yolo_enabled(false))
            };
            for (key, value) in self.launch_env(task, &session, yolo) {
                prepared_context.env_mut().insert(key, value);
            }
        }
        options.prepared_context = Some(prepared_context);
        options.passive = Some(session);
        options.allow_empty_body = task.allow_empty_body;
        Some(options)
    }
}

impl Check {
    /// The environment overrides `task`'s stage installs before it composes
    /// ([`LaunchStage`]), from the target its selection chose, by the live
    /// builders, and a looping `prompt:` document's `OPERATION`. A target
    /// chosen only at launch declares `AGENT`, `MODEL`, and the
    /// `ctx.agent`/`ctx.model` derived from them written at launch in
    /// `session`, so what reads one is not checked; so is an operation only
    /// a group supplies. `yolo` is the bypass the document's effective hints
    /// request; `None` when they could not be read, which leaves `env.YOLO`
    /// written at launch unless the invocation requested the bypass.
    fn launch_env(
        &self, task: &PromptTask<'_>, session: &PassiveSession, yolo: Option<bool>,
    ) -> std::collections::BTreeMap<String, String> {
        let identity = match &task.launch {
            LaunchStage::Probe(identity) => identity.clone(),
            LaunchStage::Direct | LaunchStage::RootStep | LaunchStage::Task => {
                self.identities.get(&task.subject).cloned().unwrap_or(LaunchIdentity::AtLaunch)
            }
        };
        let target = match &identity {
            LaunchIdentity::Known(target) => Some(target),
            LaunchIdentity::None => None,
            LaunchIdentity::AtLaunch => {
                for name in ["env.AGENT", "env.MODEL", "ctx.agent", "ctx.model"] {
                    session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.to_string() });
                }
                None
            }
        };
        let mut env = match task.launch {
            LaunchStage::Direct => {
                let mut env = std::collections::BTreeMap::new();
                if let Some(target) = target {
                    crate::commands::wrap::composition::install_agent_env_for_composition(target, self.shared.yolo, &mut env);
                }
                env
            }
            LaunchStage::RootStep | LaunchStage::Probe(_) => crate::commands::wrap::sequence::root_step_env(&self.shared, target),
            LaunchStage::Task => {
                let mut env = crate::commands::wrap::sequence::task_env(&self.shared, target);
                // A document running its own `loop:` composes inside the
                // task's scope, whose environment names its operation
                // (`task_run.rs::run_looping_document`).
                if task.prompt.markdown.frontmatter().as_map().contains_key("loop") {
                    match &task.operation {
                        TaskOperation::Known(operation) => {
                            env.insert("OPERATION".to_string(), operation.clone());
                        }
                        TaskOperation::FromGroup => {
                            session.defer_written("env.OPERATION", DeferralReason::WrittenAtLaunch { name: "env.OPERATION".to_string() });
                        }
                        TaskOperation::None => {}
                    }
                }
                env
            }
        };
        match yolo {
            Some(yolo) => {
                env.insert("YOLO".to_string(), yolo.to_string());
            }
            None if self.shared.yolo => {
                env.insert("YOLO".to_string(), "true".to_string());
            }
            None => {
                env.remove("YOLO");
                session.defer_written("env.YOLO", DeferralReason::WrittenAtLaunch { name: "env.YOLO".to_string() });
            }
        }
        env
    }
}

/// The warning row of `drop` in `document`, at the property the document
/// wrote (where its value starts on the key's line, else its key, as the
/// real run locates it), or naming the document alone for a caller's or a
/// composed value.
pub(super) fn dropped_row(check: &Check, document: &Path, drop: &composition::DroppedOptional) -> Diagnostic {
    let authored = (drop.source == composition::DroppedOptionalSource::Frontmatter).then(|| {
        let key = check.locate_in(document, "", Some(&drop.property), false);
        let value = check.locate_in(document, "", Some(&drop.property), true);
        (if key.line.is_none() || value.line == key.line { value } else { key }, None)
    });
    claudine::composition::report_diagnostics::dropped_optional_diagnostic(document, drop, authored)
}

/// `session` declaring `task`'s absent values and `missing`, and each value
/// the run writes before the task composes as known only at launch
/// ([`PromptTask::written`], [`PromptTask::own_rewritten`], and `loop`
/// inside a loop).
fn preview_session(session: PassiveSession, task: &PromptTask<'_>, missing: &[(String, DeferralReason)]) -> PassiveSession {
    let session = preflight_session(session, task, missing);
    for name in task.written.iter().chain(&task.own_rewritten) {
        session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.clone() });
    }
    // Each pass of a loop, the enclosing container's or the document's own,
    // reads its own `loop` values.
    if task.in_loop || task.prompt.markdown.frontmatter().as_map().get("loop").is_some_and(|value| !value.is_null()) {
        session.defer_written("loop", DeferralReason::WrittenAtLaunch { name: "loop".to_string() });
    }
    session
}

/// `session` as Phase 1c's probe of the root reads it: [`preview_session`]
/// with no `loop` declared, since the probe binds no `loop` values and a
/// read of one reads as it does then, a looping root's included.
fn probe_session(session: PassiveSession, task: &PromptTask<'_>) -> PassiveSession {
    let session = preflight_session(session, task, &[]);
    for name in &task.written {
        session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.clone() });
    }
    session
}

/// `session` declaring only `task`'s absent values and `missing`: the
/// values as they are before any task starts (the root's `initialize`
/// writes are the session's own, [`Check::session`]).
fn preflight_session(session: PassiveSession, task: &PromptTask<'_>, missing: &[(String, DeferralReason)]) -> PassiveSession {
    for (name, reason) in task.absent.iter().chain(missing) {
        session.defer_absent(name, reason.clone());
    }
    // A `with:` value known only at the task's turn has none here.
    for key in &task.with_late {
        session.defer_absent(key, DeferralReason::DependsOn { name: key.clone() });
    }
    session
}

/// Whether every record of the preparation's `error` is a reference failure
/// the walk already reported: the same code, the same reference resolved to
/// the same target, at the same authored line of the same file (each may
/// spell its path differently) where both know one. The two
/// projections differ in the span they carry (and an inline prompt's
/// failure in whether it names the file), so the sink's own equivalence
/// would keep both.
fn reported_by_walk(error: &CompositionError, walked: &[Diagnostic]) -> bool {
    let cause = |diagnostic: &Diagnostic| {
        diagnostic
            .reference_details
            .as_ref()
            .map(|details| (details.reference.clone(), details.resolved.clone(), details.construct.clone()))
    };
    let file = |diagnostic: &Diagnostic| diagnostic.source.as_ref().and_then(|source| source.file.as_deref().map(canonical_or_self));
    let line = |diagnostic: &Diagnostic| {
        diagnostic.source.as_ref().and_then(|source| source.line.map(|line| (file(diagnostic), line, source.column)))
    };
    let records = error_diagnostics(error.presented());
    // A `::toc-linking` chain no alternative of which resolves carries its
    // own code and no reference details (and an inline prompt's, the
    // catch-all code); the walk reports the same chain at its first
    // alternative, in the same file and at the same line where both know one.
    if let Some(first) = error.toc_linking_failure().and_then(|toc| toc.unresolved_targets()).and_then(<[String]>::first)
    {
        let line = |diagnostic: &Diagnostic| diagnostic.source.as_ref().and_then(|source| source.line);
        return !records.is_empty()
            && records.iter().all(|record| {
                walked.iter().any(|row| {
                    row.severity == Severity::Error
                        && row.code.starts_with("dm.reference.")
                        && row.reference_details.as_ref().and_then(|details| details.reference.as_deref())
                            == Some(first.as_str())
                        && match (file(row), file(record)) {
                            (Some(row), Some(record)) => row == record,
                            _ => true,
                        }
                        && match (line(row), line(record)) {
                            (Some(row), Some(record)) => row == record,
                            _ => true,
                        }
                })
            });
    }
    !records.is_empty()
        && records.iter().all(|record| {
            record.code.starts_with("dm.reference.")
                && walked.iter().any(|row| {
                    row.code == record.code
                        && cause(row) == cause(record)
                        && match (line(row), line(record)) {
                            (Some(row), Some(record)) => row == record,
                            _ => true,
                        }
                })
        })
}

