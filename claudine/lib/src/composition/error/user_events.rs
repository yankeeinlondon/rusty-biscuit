//! Typed execution verdicts beside Claudine's compatibility diagnostics.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::document_schema::ValidationProblemSite;
use darkmatter::user_events::{EventDisposition, EventOrigin};
use serde_json::json;

use super::{CompositionError, MarkdownLoadCause, ShellApprovalFailure, offending_pointer};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::diagnostics::Diagnostic;

mod agent_facts;
mod lifecycle_facts;
mod result_facts;
mod sequence_facts;
mod system_facts;

impl CompositionError {
    /// The selected typed occurrence; collected checks and typed document wrappers
    /// retain the occurrence already observed by their original producer.
    pub fn user_event_occurrence(&self) -> Option<EventOccurrence> {
        self.selected_occurrence().as_ref().map(crate::diagnostics::user_events::attributed)
    }

    fn selected_occurrence(&self) -> Option<EventOccurrence> {
        match self {
            Self::Captured { records, .. } => return records.iter().find_map(|record| record.event.occurrence().cloned()),
            Self::LifecycleActionFailed { info, .. } => return info.event.occurrence().cloned(),
            Self::CheckFailed { report, cause } => {
                let selected = cause.user_event_occurrence()?;
                return report.diagnostics().iter().filter_map(|record| record.event.occurrence())
                    .find(|occurrence| occurrence.facts().classification == selected.facts().classification
                        && occurrence.facts().detail() == selected.facts().detail()
                        && occurrence.facts().location == selected.facts().location)
                    .cloned().or(Some(selected));
            }
            Self::WithFrontmatter { inner, .. }
                if !matches!(self.presented(), Self::SchemaValidation { violations, .. } if violations.len() > 1)
                || inner.captured_records().is_some() =>
            {
                return inner.user_event_occurrence();
            }
            Self::LifecycleEvaluationAlreadyEmitted { inner } => return inner.user_event_occurrence(),
            _ => {}
        }
        failure_diagnostics(self, &ReportContext::default()).into_iter()
            .find_map(|record| record.event.occurrence().cloned())
    }

    /// The occurrence of a failure enriched with its document's frontmatter,
    /// at the location that retained text proves. [`Self::user_event_occurrence`]
    /// answers from the failure as it was first captured, before any text
    /// located it; a lifecycle handler reading `err.location` takes this
    /// one, so it names the line the report shows. `None` without an excerpt.
    pub fn located_user_event_occurrence(&self) -> Option<EventOccurrence> {
        self.frontmatter_excerpt()?;
        failure_diagnostics(self, &ReportContext::default()).into_iter()
            .find_map(|record| record.event.occurrence().cloned())
            .as_ref().map(crate::diagnostics::user_events::attributed)
    }

    /// `finding`, a required-property finding of the prompt at
    /// `source_path`, as one report record placed where a refusal of it is
    /// ([`Self::RequiredProperty`] enriched with `text`): at its
    /// declaration in `text`, the document as the attempt read it, with that
    /// site captured; at the file alone when `text` is unknown or does not
    /// author the declaration. `supplied` names the top-level keys the run
    /// layered over the text.
    #[must_use]
    pub fn required_property_record(
        source_path: &std::path::Path,
        finding: &darkmatter::lifecycle::prompt_completion::RequiredPropertyFinding,
        text: Option<&str>,
        supplied: &std::collections::BTreeSet<String>,
    ) -> Record {
        let error = Self::RequiredProperty { source_path: source_path.to_path_buf(), finding: Box::new(finding.clone()) };
        let site = text
            .map(|text| error.enrich_supplied_frontmatter(text, supplied, false))
            .and_then(|error| error.frontmatter_excerpt().and_then(|excerpt| excerpt.captured().cloned()));
        let mut source = DiagnosticSource::file_only(Some(source_path.to_path_buf()));
        source.line = site.as_ref().map(|site| site.line());
        let mut record = finding.diagnostic(Some(source));
        if let Some(site) = site {
            record.display.captured = Some(std::sync::Arc::new(std::sync::Arc::unwrap_or_clone(site).in_file(source_path.to_path_buf())));
            darkmatter::user_events::document::refresh(&mut record);
        }
        record
    }

    /// Attach a typed verdict after the report boundary proves its authored site.
    /// Claudine delivers the result, so the occurrence is attributed to it.
    pub fn attach_user_event(&self, record: &mut Record) {
        self.attach_classified(record);
        if let Some(occurrence) = record.event.occurrence()
            && occurrence.facts().app != darkmatter::user_events::EventApp::Claudine
        {
            record.event = crate::diagnostics::user_events::attributed(occurrence).into();
        }
    }

    /// Mark an open-window missing approval
    /// (`shell/not-approved/non-interactive`, reason `approval_required`) as
    /// raised while the launch requested the provider's permission bypass:
    /// its occurrence gains `provider_bypass_requested: true`, and the shell
    /// refusal template explains that YOLO approves no Claudine command. Any
    /// other failure is returned unchanged.
    ///
    /// Only a launch boundary that knows the request calls this, before the
    /// failure is rendered or handed to a lifecycle handler. An uncaptured
    /// failure is captured once here; an already captured one keeps its
    /// records, and in both every other fact, location, authored excerpt,
    /// evidence, and delivery claim is preserved.
    #[must_use]
    pub fn with_provider_bypass_requested(self) -> Self {
        if !self.user_event_occurrence().as_ref().is_some_and(open_window_missing_approval) {
            return self;
        }
        let mut error = match self {
            captured if captured.captured_records().is_some() => captured,
            Self::CheckFailed { report, cause } => Self::CheckFailed { report, cause: Box::new(cause.capture_user_event()) },
            other => other.capture_user_event(),
        };
        error.mark_provider_bypass_requested();
        error
    }

    fn mark_provider_bypass_requested(&mut self) {
        match self {
            Self::Captured { records, .. } => {
                for record in records {
                    let Some(occurrence) = record.event.occurrence().filter(|occurrence| open_window_missing_approval(occurrence))
                    else { continue };
                    let mut fields = serde_json::Map::new();
                    fields.insert("provider_bypass_requested".into(), serde_json::Value::Bool(true));
                    record.event = occurrence.with_detail_fields(fields).into();
                    darkmatter::user_events::document::refresh(record);
                }
            }
            Self::WithFrontmatter { inner, .. } | Self::LifecycleEvaluationAlreadyEmitted { inner }
            | Self::CheckFailed { cause: inner, .. } => inner.mark_provider_bypass_requested(),
            _ => {}
        }
    }

    fn attach_classified(&self, record: &mut Record) {
        let error = self.presented();
        if matches!(error, Self::InlineBaselineUnstampable { .. } | Self::AtomicWriteFailed { .. } | Self::InlineRollbackFailed { .. }) {
            record.event = Default::default();
        } else if record.event.occurrence().is_some() { return; }
        if let Self::InlineBaselineUnstampable { path, .. } = error
            && record.source.as_ref().is_none_or(|source| source.file.is_none())
        {
            record.source = Some(DiagnosticSource::file_only(Some(path.clone())));
        }
        if let Self::InlineAgentFrontmatterRejected { path, rejection } = error {
            let mut source = DiagnosticSource::file_only(Some(path.clone()));
            source.line = rejection.line;
            record.source = Some(source);
        }
        match error {
            Self::SchemaValidation { source_path, violations, .. } if !violations.is_empty() => {
                record.detail.get_or_insert_with(|| error.detail());
                let excerpt = self.frontmatter_excerpt()
                    .filter(|excerpt| excerpt.document() == Some(source_path.as_path()));
                let problems_with_sites = violations.iter().enumerate().map(|(index, problem)| {
                    let source = if index == 0 && record.source.is_some() {
                        record.source.clone()
                    } else {
                        let mut source = DiagnosticSource::file_only(Some(source_path.clone()));
                        if problem.default.is_none() && problem.caller_file.is_none() {
                            source.line = excerpt.and_then(|excerpt| excerpt.property_line(&offending_pointer(problem)));
                        }
                        Some(source)
                    };
                    (problem, ValidationProblemSite { source, ..Default::default() })
                }).collect::<Vec<_>>();
                darkmatter::user_events::document_schema::validation_problems(record, problems_with_sites, true);
                return;
            }
            Self::UnresolvedFileReference { problem, .. } => {
                darkmatter::user_events::document_schema::validation_problem(record, problem, true);
                return;
            }
            Self::RequiredProperty { source_path, finding } => {
                // The detail is closed and states its own certainty, so the
                // finding's registered projection is the occurrence; the
                // generic attach would add a boolean `certain` it refuses.
                let source = record.source.clone().filter(|source| source.file.is_some())
                    .unwrap_or_else(|| DiagnosticSource::file_only(Some(source_path.clone())));
                record.event = finding.diagnostic(Some(source)).event;
                darkmatter::user_events::document::refresh(record);
                return;
            }
            Self::LifecycleActionFailed { info, .. } if info.event.occurrence().is_some() => {
                record.event = info.event.clone();
                darkmatter::user_events::document::refresh(record);
                return;
            }
            Self::SequenceTaskPromptLaunch { event, snapshot, .. } | Self::LifecyclePrepFailed { event, snapshot, .. }
            | Self::LoopIterationFailed { event, snapshot, .. } => {
                let occurrence = event.occurrence().cloned().or_else(|| {
                    let runtime = match error {
                        Self::LoopIterationFailed { exit_reason: Some(kind), reason, exit_code, .. } => {
                            crate::diagnostics::user_events::from_runtime_kind(kind, json!({"reason":reason, "exit_code":exit_code}), chrono::Utc::now())
                        }
                        _ => None,
                    };
                    let restored = runtime.or_else(|| snapshot.as_deref().and_then(crate::diagnostics::user_events::from_snapshot))?;
                    Some(event.get_or_init(|| restored).clone())
                });
                if let Some(occurrence) = occurrence {
                    for note in &occurrence.evidence().notes {
                        if !record.display.notes.contains(note) && !record.notes.contains(note) { record.display.notes.push(note.clone()); }
                    }
                    record.event = occurrence.into();
                    darkmatter::user_events::document::refresh(record);
                    return;
                }
            }
            Self::PreFlightShellAuditFailed { source } => {
                record.event = crate::diagnostics::user_events::from_harness_error(source).into();
                darkmatter::user_events::document::refresh(record);
                return;
            }
            Self::SequenceShellFailed { source: super::SequenceShellCause::Approval(source), .. } => {
                record.event = crate::diagnostics::user_events::from_harness_error(source).into();
                darkmatter::user_events::document::refresh(record);
                return;
            }
            Self::SequenceShellFailed { source: super::SequenceShellCause::Refused { refusal, .. }, .. } => {
                refusal.attach_user_event(record);
                return;
            }
            _ => {}
        }
        if let Self::SchemaLoad { diagnostics, .. } | Self::SchemaParse { diagnostics, .. }
            | Self::SchemaSlotFailed { slots: diagnostics, .. } = error
            && let Some(occurrence) = diagnostics.iter().find_map(|record| record.event.occurrence())
        {
            record.event = occurrence.clone().into();
            darkmatter::user_events::document::refresh(record);
            return;
        }
        if let Self::SequenceContainerSchemaViolation { diagnostic, .. } = error {
            record.event = diagnostic.event.clone();
            darkmatter::user_events::document::refresh(record);
            return;
        }
        if let Self::SequenceTaskProviderSelection { problem, .. } = error
            && let super::SequenceTaskProviderProblem::Evaluation(cause) = problem.as_ref()
        {
            let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(cause);
            if let Some(occurrence) = records.iter().find_map(|record| record.event.occurrence()) {
                record.event = occurrence.clone().into();
                darkmatter::user_events::document::refresh(record);
                return;
            }
        }
        // A wrapper does not invent a second category for a document check.
        let typed = match error {
            Self::ComposeFailed(source) | Self::PreFlightDiscoveryFailed(source)
            | Self::FrontmatterParse(source) | Self::InlineArtifactEditFailed(source)
            | Self::InlineHashMalformed(source) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source),
            Self::InlineBaselineUnstampable { source, .. } if !matches!(source.as_ref(), darkmatter::markdown::MarkdownError::FileLoad(_)) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::InlinePromptDirectiveFailed { cause: Some(source), .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::ShellExpansionFailed { error, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error.as_ref()),
            Self::SequenceList { error, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error),
            // A rejected call action's outer verb is classified where it was
            // checked, with the lifecycle facts its source does not carry.
            Self::LifecycleCallRejected { diagnostic, .. } if diagnostic.event.occurrence().is_some() => vec![(**diagnostic).clone()],
            Self::LifecycleCallRejected { source, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            // Darkmatter's projection of its own call failure is the one event
            // builder for it.
            Self::LifecycleCall(failure) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(
                &darkmatter::lifecycle::error::LifecycleError::Call(failure.clone()),
            ),
            // Darkmatter's projection of its own refusal is the one event builder
            // for a bad delay, whether preparation or the executor found it.
            Self::LifecycleInvalidDuration { source_path, property, event, source } => {
                darkmatter::markdown::compose::report_diagnostics::error_diagnostics(
                    &darkmatter::lifecycle::error::LifecycleError::LifecycleInvalidDuration {
                        source_path: source_path.clone().into(), property: property.clone(), event: event.clone(), source: source.clone(),
                    })
            }
            Self::SequenceDeclarationLoad { source, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::MarkdownLoad { source: MarkdownLoadCause::Parse(source), .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::SequenceShellLateValue { source, .. } | Self::SequenceShellResolution { source: Some(source), .. }
            | Self::LifecycleShellResolution { source: Some(source), .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::LoopExpressionInvalid { source, .. } | Self::LoopActionExpressionInvalid { source, .. }
            | Self::LoopMaxTemplateInvalid { source, .. } => match source {
                super::LoopExpressionCause::Evaluate(error) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error.as_ref()),
                super::LoopExpressionCause::Parse(error) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&darkmatter::markdown::compose::expression::ExpressionError::from(error.clone())),
            },
            Self::TaskWhenEvaluationFailed { cause, .. } => match cause {
                super::TaskGuardFailure::Parse(error) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&darkmatter::markdown::compose::expression::ExpressionError::from(error.clone())),
                super::TaskGuardFailure::Evaluate(cause) => match cause.expression_error() {
                    Some(error) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error),
                    None => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(cause.error()),
                },
            },
            Self::LoopEvaluationFailed { source, .. } => failure_diagnostics(source.as_ref(), &ReportContext::default()),
            Self::LifecycleEvaluationError { .. } | Self::SequenceExpressionFailed { .. }
            | Self::SequenceTaskValueResolution { .. } | Self::ResolutionContext(_) => {
                darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error)
            }
            _ => Vec::new(),
        };
        if let Some(projected) = typed.iter().find(|record| record.event.occurrence().is_some()) {
            // A semantic wrapper can add context, but cannot discard its leaf's captured evidence.
            if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
                record.source = projected.source.clone();
            }
            if record.display.excerpt.is_none() { record.display.excerpt = projected.display.excerpt.clone(); }
            if record.display.captured.is_none() { record.display.captured = projected.display.captured.clone(); }
            record.event = projected.event.clone();
            darkmatter::user_events::document::refresh(record);
            return;
        }
        let mut detail = json!({"reason": record.message});
        wrapper_facts(error, &mut detail);
        if let Some(property) = error.sequence_site().and_then(|site| site.property.clone()) { detail["property"] = property.into(); }
        if let Some(file) = record.source.as_ref().and_then(|source| source.file.as_deref()) {
            detail["file"] = biscuit_file::to_forward_slash_string(file).into();
        }
        match error {
            Self::LifecycleProxyWithoutOwningCoordinator { source_path, property, target, command } => {
                detail["property"] = property.clone().into();
                detail["target"] = target.clone().into();
                detail["command"] = command.clone().into();
                detail["file"] = biscuit_file::to_forward_slash_string(source_path).into();
                if record.source.is_none() { record.source = Some(DiagnosticSource::file_only(Some(source_path.clone()))); }
            }
            Self::MarkdownRowAction { document, source_path, property, row, name, .. } => {
                detail["document"] = biscuit_file::to_forward_slash_string(document).into();
                detail["source"] = biscuit_file::to_forward_slash_string(source_path).into();
                detail["property"] = property.clone().into();
                if let Some(row) = row { detail["row"] = (*row).into(); }
                if let Some(name) = name { detail["name"] = name.clone().into(); }
            }
            Self::ListNotRunnable { site, related } => {
                if let Some(source) = &site.file {
                    detail["source"] = biscuit_file::to_forward_slash_string(source).into();
                }
                if let Some(related) = related {
                    if let Some(document) = &related.file {
                        detail["document"] = biscuit_file::to_forward_slash_string(document).into();
                    }
                    if site.property.is_none() && let Some(property) = &related.property {
                        detail["property"] = property.clone().into();
                    }
                }
            }
            Self::MarkdownSequenceWithoutAction { site } => {
                detail["key"] = "sequence".into();
                detail["property"] = "sequence".into();
                if let Some(document) = &site.file {
                    detail["document"] = biscuit_file::to_forward_slash_string(document).into();
                }
            }
            Self::SequenceStepNameMissing { .. } | Self::SequenceOperatorEmptyName { .. } => detail["key"] = "name".into(),
            Self::SequenceStepNotExecutable { .. } => detail["key"] = "executable".into(),
            Self::SequenceUndefined { .. } => detail["key"] = "sequence".into(),
            Self::PromptPropertyMissing | Self::PromptPropertyWrongType(_) => detail["property"] = "prompt".into(),
            Self::LifecycleEditFailed { target, property, .. } => {
                detail["target"] = biscuit_file::to_forward_slash_string(target).into();
                detail["property"] = property.clone().into();
            }
            Self::InlineBaselineUnstampable { path, source } => {
                detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                if matches!(source.as_ref(), darkmatter::markdown::MarkdownError::FileLoad(_)) {
                    detail["operation"] = "write".into();
                }
                if record.source.is_none() { record.source = Some(DiagnosticSource::file_only(Some(path.clone()))); }
            }
            Self::SequenceReferenceResolution { reference, .. } => {
                detail["reference"] = reference.clone().into();
                detail["operation"] = "resolve".into();
            }
            Self::ShellApprovalUnavailable { source_file, authored: Some(at), .. }
            | Self::ShellCommandDenied { source_file, authored: Some(at), .. } if record.source.is_none() => {
                record.source = Some(DiagnosticSource::at(Some(source_file.clone()), at.line(), at.column()));
                if record.display.excerpt.is_none() { record.display.excerpt = at.excerpt(Some(source_file.clone())); }
            }
            Self::ShellCommandDenied { source_file, line, .. }
            | Self::ShellApprovalUnavailable { source_file, line, .. } if record.source.is_none() => {
                record.source = Some(if *line == 0 { DiagnosticSource::file_only(Some(source_file.clone())) }
                    else { DiagnosticSource { line: Some(*line), ..DiagnosticSource::file_only(Some(source_file.clone())) } });
            }
            _ => {}
        }
        // A document key that supplied a refused setting is a related
        // location; `agent_facts` sends who supplied it as typed facts.
        let origins: Vec<_> = match error {
            Self::InteractiveTimeoutConflict { interactive_origin, timeout_origin, .. } => interactive_origin.as_deref().map(|origin| ("interactive", origin))
                .into_iter().chain(timeout_origin.as_deref().map(|origin| ("timeout", origin))).collect(),
            Self::InlineInteractiveUnsupported { origin, .. } => origin.as_deref().map(|origin| ("interactive", origin)).into_iter().collect(),
            Self::ModelRequired { provider_origin, .. } => provider_origin.as_deref().map(|origin| ("provider", origin)).into_iter().collect(),
            _ => Vec::new(),
        };
        for (label, origin) in origins {
            if let super::SettingOrigin::Document { file, key, line, column } = origin {
                let related = darkmatter::findings::DiagnosticRelated {
                    message: format!("{label}: from `{key}`"),
                    source: DiagnosticSource::at(Some(file.clone()), *line, *column),
                };
                if !record.related.contains(&related) { record.related.push(related); }
            }
        }
        if let Some((refusal, source_path)) = lifecycle_refusal(error) {
            // The family's template writes the explanation from these typed
            // facts; the native message and its file are not detail.
            detail = refusal;
            if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
                record.source = Some(DiagnosticSource::file_only(Some(source_path.to_path_buf())));
            }
        }
        let code = classification(error);
        if let Some(facts) = document_facts(error, code) {
            // The schema and frontmatter templates write the explanation from
            // these typed facts; the native message is not detail.
            detail = facts;
        }
        if code.starts_with("parameters/") && let Some(facts) = parameter_facts(error) {
            // The parameters templates write the explanation from these typed
            // facts; the native message, file, and wrapper notes are not detail.
            detail = facts;
        }
        if code.starts_with("expression/") && let Some(facts) = expression_facts(error) {
            // The expression templates write the explanation from these typed
            // facts; the native message and its file are not detail.
            detail = facts;
            // A guard in a referenced `steps:` file, or a nested span in a
            // referenced step document's lifecycle, has no excerpt, and the
            // file named only by the native message must stay the location.
            if let Self::TaskWhenInvalid { source_path, .. } | Self::LifecycleNestedSpanInLiteral { source_path, .. } = error
                && record.source.as_ref().is_none_or(|source| source.file.is_none())
            {
                record.source = Some(DiagnosticSource::file_only(Some(source_path.clone())));
            }
        }
        // The orchestration, run, and runtime templates (`lifecycle/*`,
        // `loop/*`, `sequence/*`, `command/*`, `changes/*`, `output/*`,
        // `agent/*`, `session/*`, `shell/*`, `system/*`, `internal/bug`)
        // write the explanation from these typed facts; the native message
        // is not detail.
        if let Some(facts) = lifecycle_facts::facts(error, code, record)
            .or_else(|| sequence_facts::facts(error, code, record))
            .or_else(|| result_facts::facts(error, code, record))
            .or_else(|| agent_facts::facts(error, code, record))
            .or_else(|| system_facts::facts(error, code, record))
        {
            detail = facts;
        }
        if let Self::LifecycleActionInvalidLongForm { source_path, source: Some(super::ActionExprError::ShellValue(shell)), .. } = error {
            // A `set` value's `$( … )` breaks the shell grammar: the
            // `shell/malformed` template words the parser's typed rule.
            let mut facts = serde_json::Map::new();
            facts.insert("reason".to_string(), "parse_directive".into());
            facts.insert("property".to_string(), shell.property.clone().into());
            facts.insert("command".to_string(), shell.command.clone().into());
            shell.syntax.write_facts(&mut facts);
            detail = facts.into();
            if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
                record.source = Some(DiagnosticSource::file_only(Some(source_path.clone())));
            }
        }
        if let Self::ComposedBodyEmpty { cause, inline_input, provided_overrides, source_path, .. } = error {
            // The template writes the explanation from the typed cause; the
            // native message is not detail, and the prompt file is the
            // location.
            detail = cause.event_detail();
            if let Some(input) = inline_input { detail["input"] = input.token().into(); }
            if !provided_overrides.is_empty() { detail["overrides"] = json!(provided_overrides); }
            if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
                let position = match inline_input {
                    Some(super::InlinePromptInput::Frontmatter { position }) => *position,
                    Some(_) => None,
                    None => cause.authored_position(),
                };
                let file = Some(source_path.to_path_buf());
                record.source = Some(match position {
                    Some((line, column)) => DiagnosticSource::at(file, line, column),
                    None => DiagnosticSource::file_only(file),
                });
                if inline_input.is_none() {
                    record.display.excerpt = cause.authored_excerpt().cloned().map(|excerpt| excerpt.in_file(source_path.to_path_buf()));
                }
            }
        }
        if let Self::InlinePromptDirectiveFailed { source_path, property, facts, .. } = error {
            // The rule the directive broke travels as Darkmatter's typed
            // directive facts; its sentence stays in the native message.
            let mut typed = facts.as_deref().cloned().unwrap_or_default();
            typed.insert("reason".into(), "inline_prompt_directive".into());
            typed.insert("property".into(), property.clone().into());
            detail = typed.into();
            // The native message named the file; the template does not, so
            // the file holding the property stays the location.
            if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
                record.source = Some(DiagnosticSource::file_only(Some(source_path.clone())));
            }
        }
        if let Self::LoopMaxIterationsEnvInvalid { value, source_path, .. } = error {
            // The config template writes the explanation from the value; the
            // native reason is not detail, and the looping document is the
            // location.
            let reason = if value.trim().parse::<usize>() == Ok(0) { "loop_max_iterations_zero" } else { "loop_max_iterations_not_integer" };
            detail = json!({"reason": reason, "name": "CLAUDINE_MAX_ITERATIONS",
                "value": crate::secrets::mask_secrets(value).into_owned()});
            if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
                record.source = Some(DiagnosticSource::file_only(Some(source_path.to_path_buf())));
            }
        }
        darkmatter::user_events::document::attach(record, code, detail, true);
        let occurrence = record.event.occurrence().expect("the typed execution verdict was attached");
        let mut facts = occurrence.facts().clone();
        facts.origin = Some(match code.split('/').next().expect("registered classification") {
            "internal" => EventOrigin::Internal,
            "system" => EventOrigin::Environment,
            "command" => EventOrigin::Caller,
            _ => match error {
                Self::LoopIterationFailed { .. } | Self::LoopRateLimited { .. } | Self::SequenceTaskPromptFailed { .. }
                | Self::CompletionBodyUnchanged { .. } | Self::CompletionSchemaFailed { .. }
                | Self::InlineAgentFrontmatterRejected { .. } => EventOrigin::Provider,
                Self::LoopInterrupted { .. } | Self::AutocompleteCancelled { .. } => EventOrigin::Caller,
                _ => match error.origin() {
                    crate::diagnostics::Origin::Author => EventOrigin::Author,
                    crate::diagnostics::Origin::Caller => EventOrigin::Caller,
                    crate::diagnostics::Origin::Provider => EventOrigin::Provider,
                    crate::diagnostics::Origin::Environment => EventOrigin::Environment,
                    crate::diagnostics::Origin::Internal => EventOrigin::Internal,
                },
            },
        });
        facts.disposition = Some(match code {
            "internal/bug" => EventDisposition::Unrecoverable,
            "agent/rate-limited" => EventDisposition::Throttled,
            "system/network/unreachable" => EventDisposition::Transient,
            _ => EventDisposition::Correctable,
        });
        if let Self::LoopRateLimited { reset_at, .. } = error { facts.retry_at = *reset_at; }
        let mut event = EventOccurrence::new(facts).expect("execution facts have action metadata")
            .with_evidence(occurrence.evidence().clone());
        let cause = match error {
            // The child document already delivered this occurrence; sharing it
            // keeps that delivery claim, so forwarding never prints it again.
            Self::SequenceTaskPromptFailed { cause, .. } => cause.occurrence().cloned(),
            _ => std::error::Error::source(error).and_then(crate::diagnostics::user_events::selected),
        };
        if let Some(cause) = cause {
            event = event.with_cause(cause);
        }
        record.event = event.into();
    }
}

/// Project the wrapper's own facts. Compatibility snapshot detail is owned by
/// the native diagnostic and can include a different field vocabulary.
fn wrapper_facts(error: &CompositionError, detail: &mut serde_json::Value) {
    use CompositionError as E;
    use crate::harness::HarnessError;

    match error {
        E::SequenceSourceShape { actual_type, .. } => detail["actual_type"] = (*actual_type).into(),
        E::SequenceTaskOptionInvalid { option, executable, .. } => {
            detail["option"] = option.clone().into();
            if let Some(field) = executable { detail["executable"] = field.key().into(); }
        }
        E::SequenceOperationMismatch { executable, target, class, .. } => {
            detail["executable"] = executable.key().into();
            detail["target"] = biscuit_file::to_forward_slash_string(target).into();
            if let Some(class) = class { detail["class"] = super::render::document_class_name(*class).into(); }
        }
        E::SequenceDefaultValuesInvalid { key: Some(key), .. }
        | E::SequenceTaskWithReserved { key, .. } => detail["key"] = key.clone().into(),
        E::SequenceTaskTargetInvalid { executable, authored, .. } => {
            detail["executable"] = executable.key().into();
            detail["reference"] = authored.clone().into();
        }
        E::InvalidReference { reference, .. } | E::FileNotFound(reference) => {
            detail["reference"] = reference.clone().into();
        }
        E::FileReferenceNoMatch { reference, resolution, suggestions } => {
            detail["reference"] = reference.clone().into();
            detail["failure"] = "no_match".into();
            detail["suggestions"] = json!(suggestions);
            reference_probe(detail, Some(resolution), None);
            magic_search(detail, resolution);
        }
        E::InvalidFileReference { context, source } => {
            detail["reference"] = context.reference.clone().into();
            detail["property"] = context.property.clone().into();
            if let Some(event) = &context.event { detail["event"] = event.clone().into(); }
            match source {
                HarnessError::PathResolutionFailed { failure, resolution, resolved, .. } => {
                    detail["failure"] = failure.as_str().into();
                    reference_probe(detail, resolution.as_deref(), resolved.as_deref());
                }
                HarnessError::FileReferenceUnresolvable { source, resolution, .. } => {
                    detail["failure"] = crate::harness::error::file_reference_failure_slug(source).into();
                    reference_probe(detail, resolution.as_deref(), None);
                }
                _ => {}
            }
        }
        E::SchemaParse { property: Some(property), .. } | E::InlinePromptDirectiveFailed { property, .. } => {
            detail["property"] = property.clone().into();
        }
        E::InlineAgentFrontmatterRejected { rejection, .. } => {
            if let Some(property) = &rejection.property {
                detail["property"] = property.clone().into();
            }
            if rejection.agent_edit {
                detail["source"] = "agent".into();
            }
        }
        E::LifecycleInvalid { property, .. }
        | E::LifecycleStackInvalidShape { property, .. }
        | E::LifecycleWhenExpressionInvalid { property, .. }
        | E::LifecycleActionInvalidShortForm { property, .. }
        | E::LifecycleActionInvalidLongForm { property, .. }
        | E::LifecycleWrongArity { property, .. }
        | E::LifecycleInvalidArgs { property, .. }
        | E::LifecycleUnknownVerb { property, .. }
        | E::LifecycleActionPlacement { property, .. }
        | E::LifecycleErrNotAvailable { property, .. }
        | E::LifecycleWithUnsupported { property, .. }
        | E::LifecycleSayConflict(property)
        | E::LifecycleUnknownEffect(property, _)
        | E::LifecycleNestedSpanInLiteral { property, .. }
        | E::LifecycleCallRejected { property, .. }
        | E::LifecycleActionOrder { property, .. }
        | E::LifecycleMultipleLifecycleActions { property, .. } => {
            detail["property"] = property.clone().into();
        }
        E::LifecycleWithNotMapping { property, path, .. }
        | E::LifecycleWithWholeMapping { property, path, .. }
        | E::LifecycleWithDynamicKey { property, path, .. }
        | E::LifecycleWithEvaluationFailed { property, path, .. } => {
            detail["property"] = super::with_property_path(property, path).into();
        }
        E::LifecycleSetPositionalRemoved { property, path, .. }
        | E::LifecycleSetInvalidKey { property, path, .. }
        | E::LifecycleSetNotMapping { property, path, .. } => {
            detail["property"] = format!("{property}.{path}").into();
        }
        E::LifecycleRenamedEvent { authored, .. } | E::RemovedGrammar { path: authored, .. } => {
            detail["property"] = authored.clone().into();
        }
        E::LifecycleEvaluationError { property, event, .. } => {
            detail["property"] = property.as_ref().unwrap_or(event).clone().into();
        }
        _ => {}
    }
}

/// The typed facts of a `lifecycle/not-allowed` refusal and the file that
/// holds it: a `reason` token plus the action, event, and authored path each
/// variant proves.
fn lifecycle_refusal(error: &CompositionError) -> Option<(serde_json::Value, &std::path::Path)> {
    use CompositionError as E;
    let (detail, source_path) = match error {
        E::LifecycleActionPlacement { source_path, property, action, event } => {
            let reason = if action == "shell" && event == "initialize" { "initialize_shell" } else { "action_placement" };
            (json!({"reason": reason, "property": property, "action": action, "event": event}), source_path)
        }
        E::LifecycleActionOrder { source_path, property } => (json!({"reason": "action_order", "property": property}), source_path),
        E::LifecycleWithUnsupported { source_path, property, verb } => {
            (json!({"reason": "with_unsupported", "property": property, "action": verb}), source_path)
        }
        E::LifecycleExpressionFunctionKeyValueUnsupported { source_path, property, verb } => {
            (json!({"reason": "function_key_values_unsupported", "property": property, "action": verb}), source_path)
        }
        E::LifecycleResumeWithoutSession { source_path } => (json!({"reason": "no_live_session", "action": "resume"}), source_path),
        E::LifecycleResumeIncompatible { source_path, changed } => (json!({"reason": "resume_incompatible", "changed": changed}), source_path),
        E::LifecycleResumeSettingUnsupported { source_path, provider, settings } => {
            (json!({"reason": "resume_setting_unsupported", "action": "resume", "provider": provider, "settings": settings}), source_path)
        }
        E::LifecycleSetupPhaseRecoveryUnsupported { source_path, event, action } => {
            (json!({"reason": "setup_recovery_unsupported", "action": action, "event": event}), source_path)
        }
        E::LifecycleDeferNotImplemented { source_path } => (json!({"reason": "defer_unsupported", "action": "defer"}), source_path),
        E::LifecycleBreakWithoutLoop { source_path, property } => {
            (json!({"reason": "break_outside_loop", "property": property, "action": "break"}), source_path)
        }
        E::LifecyclePrepUnavailable { source_path, property } => {
            (json!({"reason": "prep_unavailable", "property": property, "action": "prep"}), source_path)
        }
        E::LifecycleProxyWithoutOwningCoordinator { source_path, property, .. } => {
            (json!({"reason": "proxy_without_coordinator", "property": property, "action": "proxy"}), source_path)
        }
        E::WhenMisplaced { source_path, property, .. } => (json!({"reason": "misplaced_when", "property": property}), source_path),
        E::LoopActionWriteRefused { source_path, property, .. } => (json!({"reason": "loop_write_refused", "property": property}), source_path),
        _ => return None,
    };
    Some((detail, source_path.as_path()))
}

/// The typed facts of a wrapper classified `schema/*` or
/// `frontmatter/malformed`: a `reason` token naming the native variant and
/// the operands its template reads. A third-party parser's or the OS's own
/// words travel as `parser_message`/`os_error`.
fn document_facts(error: &CompositionError, code: &str) -> Option<serde_json::Value> {
    use CompositionError as E;
    if !(code.starts_with("schema/") || code == "frontmatter/malformed") { return None; }
    Some(match error {
        E::MarkdownLoad { source: MarkdownLoadCause::Yaml(source), .. } => {
yaml_syntax_facts("yaml_syntax", source)
        }
        E::SequenceReferenceResolution { source, .. } | E::SequenceSourceParse { source, .. } => load_cause_facts(source),
        E::FrontmatterParse(_) => json!({"reason": "frontmatter_parse"}),
        E::SchemaParse { property, .. } => {
            let mut facts = json!({"reason": "schema_parse"});
            if let Some(property) = property { facts["property"] = property.clone().into(); }
            facts
        }
        E::SchemaLoad { .. } => json!({"reason": "schema_load"}),
        E::SchemaValidation { .. } => json!({"reason": "schema_validation"}),
        E::SchemaSlotFailed { .. } => json!({"reason": "schema_slot_failed"}),
        E::InvalidFileReference { context, source } => {
            use crate::harness::HarnessError;
            let mut facts = json!({"reference": context.reference, "property": context.property});
            if let Some(event) = &context.event { facts["event"] = event.clone().into(); }
            match source {
                HarnessError::PathResolutionFailed { failure, resolution, resolved, .. } => {
                    facts["reason"] = failure.as_str().into();
                    reference_probe(&mut facts, resolution.as_deref(), resolved.as_deref());
                }
                HarnessError::FileReferenceUnresolvable { source, resolution, .. } => {
                    facts["reason"] = crate::harness::error::file_reference_failure_slug(source).into();
                    reference_probe(&mut facts, resolution.as_deref(), None);
                }
                _ => return None,
            }
            facts
        }
        _ => return None,
    })
}

/// A sequence source's typed load failure, as `frontmatter/malformed` or
/// `schema/malformed` facts.
fn load_cause_facts(cause: &super::SequenceLoadCause) -> serde_json::Value {
    use super::SequenceLoadCause as C;
    match cause {
        C::Yaml(source) => yaml_syntax_facts("source_yaml_syntax", source),
        // `Parse` holds the JSON5 parser's message; every other arm is a
        // reader refusal the template words from `rule`.
        C::Json5(biscuit_file::Json5Error::Parse(parser)) => json!({"reason": "json5_syntax", "parser_message": parser}),
        C::Json5(biscuit_file::Json5Error::Json(parser)) => json!({"reason": "json5_syntax", "parser_message": parser.to_string()}),
        C::Json5(_) => json!({"reason": "json5_syntax", "rule": "unreadable"}),
        C::JsonLine { source, .. } => json!({"reason": "json_line_syntax", "parser_message": source.to_string()}),
        C::DuplicateKey { key, path, .. } => {
            let mut facts = json!({"reason": "duplicate_key", "key": key});
            // `sequence::data` names the top-level object `<root>`; it has no path.
            if path != "<root>" { facts["property"] = path.clone().into(); }
            facts
        }
        C::Schema(_) => json!({"reason": "sequence_state_schema"}),
        C::Frontmatter(_) => json!({"reason": "frontmatter_assembly"}),
        C::Read(source) => json!({"reason": "read_failed", "os_error": source.to_string()}),
        C::Reference(_) | C::NotFound { .. } | C::HomeDir => json!({"reason": "unresolved_source"}),
    }
}

/// A YAML load failure under `reason`: the YAML parser's own words as
/// `parser_message`, or `rule: unreadable` when the reader refused text the
/// parser accepted (no parser spoke, so nothing is quoted).
fn yaml_syntax_facts(reason: &str, error: &biscuit_file::YamlError) -> serde_json::Value {
    match error {
        biscuit_file::YamlError::Parse(parser) => json!({"reason": reason, "parser_message": parser.to_string()}),
        _ => json!({"reason": reason, "rule": "unreadable"}),
    }
}

/// The typed facts of a `parameters/*` verdict: a `reason` token naming the
/// native variant, plus the operands that variant proves.
fn parameter_facts(error: &CompositionError) -> Option<serde_json::Value> {
    use CompositionError as E;
    use super::SequenceTaskProviderProblem as Problem;
    use crate::composition::AgentResolutionState as State;
    let slugs = |providers: &[crate::provider::Provider]| providers.iter().map(|provider| provider.as_slug()).collect::<Vec<_>>();
    let hint = |reason: &str, property: &str, expected: &str, actual: &str| json!({
        "reason": reason, "property": property, "expected_type": expected, "actual_type": actual,
    });
    Some(match error {
        E::SequenceTaskProviderSelection { property, problem, .. } => match problem.as_ref() {
            Problem::WrongType { found, .. } => hint("provider_hint_wrong_type", property, "string | string[]", found),
            Problem::EmptyAgentList => json!({"reason": "empty_agent_list", "property": property}),
            Problem::Unresolvable { state: State::ListMultipleInstalled { installed, .. }, .. } => {
                json!({"reason": "multiple_installed", "property": property, "suggestions": slugs(installed)})
            }
            _ => return None,
        },
        E::AgentResolutionFailed { state: State::ListMultipleInstalled { installed, .. }, .. } => {
            json!({"reason": "multiple_installed", "property": "agent", "suggestions": slugs(installed)})
        }
        E::SequenceReferenceResolution { reference, source, .. } => match source {
            super::SequenceLoadCause::HomeDir => json!({"reason": "sequence_home_directory", "reference": reference}),
            _ => json!({"reason": "sequence_reference_invalid", "reference": reference}),
        },
        E::PreFlightStateBuildFailed { source: darkmatter::markdown::compose::context::merge::CtxMergeError::InvalidUserCtx { kind } } => {
            json!({"reason": "invalid_user_ctx", "property": "ctx", "expected_type": "object", "actual_type": kind})
        }
        E::InvalidFileReference { context, source } => {
            let mut facts = json!({"reason": "invalid_file_reference", "reference": context.reference, "property": context.property});
            if let Some(event) = &context.event { facts["event"] = event.clone().into(); }
            match source {
                crate::harness::HarnessError::PathResolutionFailed { failure, .. } => facts["failure"] = failure.as_str().into(),
                crate::harness::HarnessError::FileReferenceUnresolvable { source, .. } => {
                    facts["failure"] = crate::harness::error::file_reference_failure_slug(source).into();
                }
                _ => {}
            }
            facts
        }
        E::InvalidReference { reference, source } => json!({"reason": "invalid_reference", "reference": reference,
            "failure": darkmatter::markdown::errors::resolution_failure_name(source.resolution_failure())}),
        E::AutocompleteNoMatches { query } => json!({"reason": "autocomplete_no_matches", "reference": query}),
        E::FileNotFound(reference) => json!({"reason": "file_not_found", "reference": reference}),
        E::FileReferenceNoMatch { reference, resolution, suggestions } => {
            let mut facts = json!({"reason": "file_reference_no_match", "reference": reference, "failure": "no_match"});
            if !suggestions.is_empty() { facts["suggestions"] = json!(suggestions); }
            reference_probe(&mut facts, Some(resolution), None);
            magic_search(&mut facts, resolution);
            facts
        }
        E::PromptPropertyWrongType(actual) => hint("prompt_wrong_type", "prompt", "string", actual),
        E::AgentHintWrongType(actual) => hint("agent_hint_wrong_type", "agent", "string | string[]", actual),
        E::ModelHintWrongType(actual) => hint("model_hint_wrong_type", "model", "string | string[]", actual),
        E::InteractiveHintWrongType(actual) => hint("interactive_hint_wrong_type", "interactive", "boolean", actual),
        E::YoloHintWrongType(actual) => hint("yolo_hint_wrong_type", "yolo", "boolean", actual),
        E::InvalidIncrementType { property, found, .. } => json!({"reason": "increment_type", "property": property, "actual_type": found}),
        E::InvalidDecrementType { property, found, .. } => json!({"reason": "decrement_type", "property": property, "actual_type": found}),
        E::UnsupportedInteractiveSchema { property, shape, .. } => {
            json!({"reason": "unsupported_interactive_schema", "property": property, "actual_type": shape})
        }
        E::AutocompleteOverCap { query, cap } => json!({"reason": "autocomplete_over_cap", "reference": query, "limit": cap}),
        E::PromptPropertyMissing => json!({"reason": "prompt_missing", "property": "prompt"}),
        E::MissingProperties { missing, pointer_paths, .. } => missing_input(missing, pointer_paths),
        E::SequenceMissingProperties { failures, .. } => {
            let first = failures.first()?;
            missing_input(&first.missing, &first.pointer_paths)
        }
        E::AgentHintAmbiguous { hint, providers, .. } => {
            json!({"reason": "agent_hint_ambiguous", "property": "agent", "value": hint, "suggestions": slugs(providers)})
        }
        E::RemovedValidationKey { key, .. } => json!({"reason": "removed_validation_key", "property": key}),
        _ => return None,
    })
}

/// The typed facts of an `expression/*` verdict whose leaf carried no
/// classified occurrence: a `reason` token naming the native variant, plus
/// the operands that variant proves. A parse failure sends the parser's typed
/// syntax rule; an action grammar's untyped rule text travels as `description`.
fn expression_facts(error: &CompositionError) -> Option<serde_json::Value> {
    use CompositionError as E;
    use darkmatter::markdown::compose::directive_failure::with_syntax_facts;
    use super::ActionExprError;
    let mut facts = match error {
        E::LifecycleActionInvalidLongForm { property, action, source: Some(source), .. } => match source {
            ActionExprError::Parse(parse) => with_syntax_facts(&parse.failure, json!({"reason": "action_expression", "property": property, "action": action})),
            ActionExprError::SpanParse(span) => with_syntax_facts(&span.source.failure,
                json!({"reason": "action_expression", "property": property, "action": action, "expression": span.expression})),
            ActionExprError::Invalid(_) | ActionExprError::ShellValue(_) => return None,
        },
        E::LifecycleWhenExpressionInvalid { property, source, .. } => with_syntax_facts(&source.failure, json!({"reason": "when_expression", "property": property})),
        E::TaskWhenInvalid { property, actual_type, source, .. } => {
            let mut facts = json!({"reason": "task_when", "property": property});
            if let Some(source) = source { facts = with_syntax_facts(&source.failure, facts); }
            if let Some(actual) = actual_type { facts["actual_type"] = (*actual).into(); }
            facts
        }
        E::LoopExpressionInvalid { condition, source, .. } => {
            let mut facts = json!({"reason": "loop_expression", "expression": condition});
            if let super::LoopExpressionCause::Parse(parse) = source { facts = with_syntax_facts(&parse.failure, facts); }
            facts
        }
        E::LoopActionExpressionInvalid { expression, source, .. } => {
            let mut facts = json!({"reason": "loop_action_expression", "expression": expression});
            if let super::LoopExpressionCause::Parse(parse) = source { facts = with_syntax_facts(&parse.failure, facts); }
            facts
        }
        E::SequenceExpressionFailed { expression, .. } => json!({"reason": "sequence_expression", "expression": expression}),
        E::LifecycleCallRejected { property, expression, .. } => json!({"reason": "call_rejected", "property": property, "expression": expression}),
        E::LifecycleErrNotAvailable { property, event, .. } => json!({"reason": "err_not_available", "property": property, "event": event}),
        E::LifecycleWithWholeMapping { property, path, raw, .. } => json!({"reason": "with_whole_mapping",
            "property": super::with_property_path(property, path), "expression": raw}),
        E::LifecycleWithDynamicKey { property, path, key, .. } => json!({"reason": "with_dynamic_key",
            "property": super::with_property_path(property, path), "name": key}),
        E::LifecycleShellTemplateRefused { property, command, .. } => json!({"reason": "shell_template_refused", "property": property, "command": command}),
        E::SequenceShellLateBinding { command, root, task, .. } => json!({"reason": "shell_late_binding", "command": command, "name": root, "task": task}),
        E::SequenceShellTargetIdentity { command, root, task, .. } => json!({"reason": "shell_target_identity", "command": command, "name": root, "task": task}),
        E::SequenceTaskProviderSelection { property, problem, task, .. } => match problem.as_ref() {
            super::SequenceTaskProviderProblem::Circular(name) => json!({"reason": "provider_circular", "property": property, "name": name, "task": task}),
            super::SequenceTaskProviderProblem::Evaluation(_) => json!({"reason": "provider_evaluation", "property": property, "task": task}),
            _ => return None,
        },
        E::LifecycleNestedSpanInLiteral { property, literal, nested, suggestion, .. } => {
            let mut facts = json!({"reason": "nested_span_in_literal", "property": property, "literal": literal, "expression": nested});
            if let Some(suggestion) = suggestion { facts["suggestion"] = suggestion.clone().into(); }
            facts
        }
        E::LifecycleWithEvaluationFailed { property, path, target, .. } => json!({"reason": "with_evaluation",
            "property": super::with_property_path(property, path), "name": target}),
        E::TaskWhenEvaluationFailed { property, .. } => json!({"reason": "task_when_evaluation", "property": property}),
        E::LoopEvaluationFailed { property, .. } => json!({"reason": "loop_evaluation", "property": property}),
        E::LifecycleEvaluationError { property, event, reason, .. } => json!({
            "reason": match reason {
                darkmatter::lifecycle::LifecycleEvaluationReason::Expression => "lifecycle_evaluation",
                darkmatter::lifecycle::LifecycleEvaluationReason::BreakWithoutLoop => "break_without_loop",
            },
            "property": property.as_ref().unwrap_or(event), "event": event,
        }),
        E::SequenceTaskValueResolution { task, field, .. } => json!({"reason": "task_value", "task": task, "property": field}),
        E::LifecycleWrongArity { property, verb: action, fault, .. } | E::LifecycleInvalidArgs { property, action, fault, .. } => {
            let reason = if matches!(error, E::LifecycleWrongArity { .. }) { "wrong_arity" } else { "invalid_args" };
            let mut facts = json!({"reason": reason, "property": property, "action": action});
            if let Some(detail) = facts.as_object_mut() { fault.write_facts(detail); }
            facts
        }
        _ => return None,
    };
    if facts.get("property").is_none() && let Some(property) = error.sequence_site().and_then(|site| site.property.clone()) {
        facts["property"] = property.into();
    }
    Some(facts)
}

/// The first missing input of a run that failed for them.
fn missing_input(missing: &[crate::composition::MissingProperty], pointers: &[String]) -> serde_json::Value {
    let property = missing.first().map(|property| property.name.clone())
        .or_else(|| pointers.first().map(|pointer| pointer.trim_start_matches('/').replace('/', ".")));
    let mut facts = json!({"reason": "missing_input", "property": property});
    if let Some(label) = missing.first().and_then(|property| property.type_label.clone()) { facts["expected_type"] = label.into(); }
    if let Some(description) = missing.first().and_then(|property| property.description.clone()) { facts["description"] = description.into(); }
    if facts["property"].is_null() { facts.as_object_mut().expect("typed facts").remove("property"); }
    facts
}

fn reference_probe(
    detail: &mut serde_json::Value,
    resolution: Option<&crate::harness::ResolutionDetail>,
    resolved: Option<&std::path::Path>,
) {
    if resolution.is_none() && resolved.is_none() { return; }
    let mut probe = json!({});
    if let Some(resolution) = resolution {
        resolution.apply_to_diagnostic(&mut probe);
        let fields = probe.as_object_mut().expect("resolver facts form an object");
        fields.remove("reference");
        fields.retain(|_, value| !value.is_null());
    }
    if let Some(path) = resolved { probe["resolved"] = biscuit_file::to_forward_slash_string(path).into(); }
    detail["resolution"] = probe;
}

/// The directories a direct `@` miss searched, in resolution order, as
/// `detail.searched`, with the reference's path without its sigil as
/// `detail.payload`. Nothing for any other reference kind, whose probe
/// already lists each candidate.
fn magic_search(detail: &mut serde_json::Value, resolution: &crate::harness::ResolutionDetail) {
    use biscuit_file::{FileReference, FileReferenceKind, RootProvenance};
    if resolution.kind() != FileReferenceKind::Magic || resolution.magic_search_roots().is_empty() { return; }
    if let Ok(parsed) = FileReference::new(resolution.reference()) { detail["payload"] = parsed.payload().into(); }
    detail["searched"] = resolution.magic_search_roots().iter().map(|root| json!({
        "tier": if root.provenance() == RootProvenance::Magic { "configured" } else { "standard" },
        "path": biscuit_file::to_forward_slash_string(root.path()),
    })).collect();
}

fn classification(error: &CompositionError) -> &'static str {
    use CompositionError as E;
    match error {
        E::LifecycleCall(failure) => failure.code(),
        E::LifecycleActionPlacement { action, event, .. } if action == "shell" && event == "initialize" => "lifecycle/not-allowed/shell",
        E::LifecycleResumeIncompatible { .. } => "lifecycle/not-allowed/resume",
        E::LifecycleResumeSettingUnsupported { .. } => "lifecycle/not-allowed/resume-setting",
        E::LifecycleInvalidDuration { .. } => "lifecycle/invalid-value/duration",
        E::LifecycleActionFailed { .. } => "lifecycle/failed",
        E::ShellApprovalUnavailable { failure: ShellApprovalFailure::Blacklisted(_), .. } => "shell/not-approved/rejected",
        E::MarkdownLoad { source: MarkdownLoadCause::Read(_), .. } => "system/file/not-readable",
        E::MarkdownLoad { source: MarkdownLoadCause::Yaml(_), .. } => "frontmatter/malformed",
        E::InvalidFileReference { context, source } => {
            let schema = context.property == "$schema" || context.property.starts_with("$schema.");
            use crate::harness::error::PathResolutionFailure;
            let failure = match source {
                crate::harness::HarnessError::PathResolutionFailed { failure, .. } => Some(match failure {
                    PathResolutionFailure::EmptyReference => biscuit_file::ResolutionFailure::InvalidReference,
                    PathResolutionFailure::NoSourceParent => biscuit_file::ResolutionFailure::MissingContext,
                    PathResolutionFailure::TargetMissing => biscuit_file::ResolutionFailure::NoMatch,
                }),
                crate::harness::HarnessError::FileReferenceUnresolvable { source, .. } => Some(source.resolution_failure()),
                _ => None,
            };
            match failure {
                Some(biscuit_file::ResolutionFailure::NoMatch) => if schema { "schema/missing-file" } else { "sequence/missing-file" },
                Some(biscuit_file::ResolutionFailure::Io) => if schema { "schema/not-readable" } else { "system/file/not-readable" },
                Some(biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::UnsupportedRemote) => if schema { "schema/malformed-path" } else { "parameters/malformed-path" },
                Some(biscuit_file::ResolutionFailure::MissingContext) | None => "internal/bug",
            }
        }
        E::InlineBaselineUnstampable { source, .. } => match source.as_ref() {
            darkmatter::markdown::MarkdownError::FileLoad(_) => "system/file/not-writable",
            darkmatter::markdown::MarkdownError::FrontmatterParse { .. }
            | darkmatter::markdown::MarkdownError::FrontmatterFenceMismatch { .. }
            | darkmatter::markdown::MarkdownError::FrontmatterMerge(_) => "frontmatter/malformed",
            _ => "internal/bug",
        },
        E::LifecycleInvalid { unknown_field: Some(_), .. } => "lifecycle/unknown",
        E::LifecycleActionInvalidLongForm { source: Some(super::ActionExprError::Parse(_) | super::ActionExprError::SpanParse(_)), .. } => "expression/malformed",
        E::LifecycleActionInvalidLongForm { source: Some(super::ActionExprError::ShellValue(_)), .. } => "shell/malformed",
        E::ResolutionContext(darkmatter::markdown::compose::ContextBuildError::Discovery { .. }) => "system/file/not-readable",
        E::SequenceDefaultValuesInvalid { key: Some(_), .. } => "sequence/not-allowed",
        E::SequenceTaskProviderSelection { problem, .. } => match problem.as_ref() {
            super::SequenceTaskProviderProblem::Unresolvable { state, .. } => agent_state(state),
            super::SequenceTaskProviderProblem::WrongType { .. } => "parameters/invalid-type",
            super::SequenceTaskProviderProblem::Evaluation(_) => "expression/invalid-type",
            super::SequenceTaskProviderProblem::Circular(_) => "expression/not-allowed",
            super::SequenceTaskProviderProblem::EmptyAgentList => "parameters/invalid-value",
        },
        E::AgentResolutionFailed { state, .. } => agent_state(state),
        E::SequenceReferenceResolution { source, .. } => match source {
            super::SequenceLoadCause::Reference(source) => match source.resolution_failure() {
                biscuit_file::ResolutionFailure::NoMatch => "sequence/missing-file",
                biscuit_file::ResolutionFailure::InvalidReference => "parameters/malformed-path",
                biscuit_file::ResolutionFailure::UnsupportedRemote => "sequence/not-allowed",
                biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
                biscuit_file::ResolutionFailure::MissingContext => "internal/bug",
            },
            super::SequenceLoadCause::NotFound { .. } => "sequence/missing-file",
            super::SequenceLoadCause::HomeDir => "parameters/malformed-path",
            super::SequenceLoadCause::Read(_) => "system/file/not-readable",
            super::SequenceLoadCause::Yaml(_) | super::SequenceLoadCause::Json5(_)
            | super::SequenceLoadCause::JsonLine { .. } | super::SequenceLoadCause::DuplicateKey { .. }
            | super::SequenceLoadCause::Frontmatter(_) => "frontmatter/malformed",
            super::SequenceLoadCause::Schema(_) => "schema/malformed",
        },
        E::SequenceShellFailed { source: super::SequenceShellCause::Unavailable, .. } => "shell/not-approved/non-interactive",
        E::SequenceGroupCatalogLookup { failure, .. } => match failure {
            super::GroupCatalogFailure::Missing => "sequence/missing",
            super::GroupCatalogFailure::Duplicate => "sequence/conflict",
            super::GroupCatalogFailure::NotObject => "sequence/invalid-type",
        },
        E::PreFlightStateBuildFailed { .. } => "parameters/invalid-type",
        E::SequenceContainerSchemaViolation { .. } => "parameters/invalid-value",
        E::SequenceTaskPromptLaunch { .. } => "agent/launch-failed",
        E::SequenceTaskPromptFailed { .. } => "agent/exited",
        E::SequenceShellTargetIdentity { .. } => "expression/not-allowed",
        E::InvalidReference { .. }
        | E::AutocompleteNoMatches { .. } => "parameters/malformed-path",
        E::FileNotFound(..)
        | E::FileReferenceNoMatch { .. }
        | E::UnresolvedFileReference { .. } => "parameters/missing-file",
        E::PromptPropertyWrongType(..)
        | E::AgentHintWrongType(..)
        | E::ModelHintWrongType(..)
        | E::InteractiveHintWrongType(..)
        | E::YoloHintWrongType(..)
        | E::InvalidIncrementType { .. }
        | E::InvalidDecrementType { .. } => "parameters/invalid-type",
        E::UnsupportedInteractiveSchema { .. }
        | E::AutocompleteOverCap { .. } => "parameters/invalid-value",
        E::PromptPropertyMissing
        | E::MissingProperties { .. }
        | E::SequenceMissingProperties { .. } => "parameters/missing",
        E::AgentHintAmbiguous { .. } => "parameters/ambiguous",
        E::RemovedValidationKey { .. } => "parameters/removed",
        E::InlineComposeSequenceMismatch { .. }
        | E::AutocompleteNotInteractive => "command/invalid-value",
        E::NotMarkdown(..) => "command/invalid-type",
        E::LoopMaxIterationsEnvInvalid { .. } => "config/invalid-value",
        E::ModelRequired { .. }
        | E::ModelSelectionFailed { .. }
        | E::NoRunnableProviders
        | E::SelectionUnavailable { .. }
        | E::InteractiveSelectionRequired => "agent/missing",
        E::AgentHintInvalid(..) => "agent/unknown",
        E::LoopIterationFailed { .. } => "agent/exited",
        E::LoopRateLimited { .. } => "agent/rate-limited",
        E::InlineAgentFrontmatterRejected { .. }
        | E::CompletionSchemaFailed { .. } => "output/invalid-value",
        E::CompletionBodyUnchanged { reason: crate::composition::BodyRejection::Empty, .. } => "output/empty",
        E::CompletionBodyUnchanged { .. } => "output/unchanged",
        E::RequiredProperty { .. } => darkmatter::lifecycle::prompt_completion::REQUIRED_PROPERTY_CODE,
        E::InlineArtifactUnreadable { .. }
        | E::LaunchRepositoryUnreadable { .. }
        | E::SequenceSourceRead { .. } => "system/file/not-readable",
        E::InlineRollbackFailed { .. }
        | E::AtomicWriteFailed { .. } => "system/file/not-writable",
        E::InsufficientFilePermissions { .. } => "system/file/not-allowed",
        E::SequenceSourceParse { .. }
        | E::FrontmatterParse(..) => "frontmatter/malformed",
        E::SchemaParse { .. } => "schema/malformed",
        E::SchemaLoad { .. } => "schema/missing-file",
        E::SchemaValidation { .. } => "schema/invalid-type",
        E::SchemaSlotFailed { .. } => "schema/not-approved",
        E::InlinePromptDirectiveFailed { .. } => "directive/malformed",
        E::LifecycleSayConflict(..)
        | E::LifecycleMultipleLifecycleActions { .. } => "lifecycle/conflict",
        E::InteractiveTimeoutConflict { .. } => "session/conflict",
        E::ProviderTailMismatch(..) | E::InlineInteractiveUnsupported { .. } => "agent/unsupported",
        E::LifecycleUnknownEffect(..)
        | E::LifecycleUnknownVerb { .. } => "lifecycle/unknown",
        E::LifecycleInvalid { .. }
        | E::LifecycleStackInvalidShape { .. }
        | E::LifecycleActionInvalidShortForm { .. }
        | E::LifecycleActionInvalidLongForm { .. }
        | E::LifecycleSetNotMapping { .. }
        | E::LifecycleWithNotMapping { .. }
        | E::LifecycleObjectDataThroughInterpolationPositional { .. }
        | E::LifecycleObjectDataThroughInterpolationParameter { .. } => "lifecycle/invalid-type",
        E::LifecycleSetInvalidKey { .. }
        | E::LifecycleCancellationRecovery { .. }
        | E::LoopInvalid { .. }
        | E::LoopMaxTemplateInvalid { .. }
        | E::LoopRateLimitPolicyNotAccepted { .. }
        | E::InvalidAction { .. } => "lifecycle/invalid-value",
        E::LifecycleWrongArity { .. } | E::LifecycleInvalidArgs { .. } => "expression/arguments/invalid-value",
        E::RemovedGrammar { .. }
        | E::LifecycleSetPositionalRemoved { .. }
        | E::LifecycleRenamedEvent { .. } => "lifecycle/removed",
        E::LifecycleActionPlacement { .. }
        | E::LifecycleActionOrder { .. }
        | E::LifecycleWithUnsupported { .. }
        | E::LifecycleResumeWithoutSession { .. }
        | E::LifecycleSetupPhaseRecoveryUnsupported { .. }
        | E::LifecycleDeferNotImplemented { .. }
        | E::LifecycleBreakWithoutLoop { .. }
        | E::LifecyclePrepUnavailable { .. }
        | E::LifecycleProxyWithoutOwningCoordinator { .. }
        | E::WhenMisplaced { .. }
        | E::LoopActionWriteRefused { .. }
        | E::LifecycleExpressionFunctionKeyValueUnsupported { .. } => "lifecycle/not-allowed",
        E::LifecyclePrepFailed { .. }
        | E::LifecycleEditFailed { .. }
        | E::LifecycleRequeueEnqueueFailed { .. }
        | E::LifecycleProxyTargetBootstrapFailed { .. }
        | E::LifecycleInitializeFailed { .. }
        | E::LifecycleLoopGateFailed { .. } => "lifecycle/failed",
        E::SequenceExclusiveExecutable { .. }
        | E::SequenceWriteBackCollision { .. }
        | E::SequenceReferenceCycle { .. }
        | E::LifecyclePrepCycle { .. }
        | E::LifecycleProxyCycle { .. } => "sequence/conflict",
        E::SequenceOperationMismatch { .. } => "sequence/invalid-type",
        E::SequenceSourceShape { .. }
        | E::SequenceExternalWrongType { .. }
        | E::SequenceStepNameWrongType { .. }
        | E::SequenceDefaultValuesInvalid { .. }
        | E::SequenceOffsetNotAList { .. }
        | E::SequenceOperatorItemNotObject { .. }
        | E::SequenceNullItem { .. }
        | E::SequenceDeclarationShape { .. }
        | E::SequenceGroupInvalid { .. }
        | E::SequenceTaskTimeoutInvalid { .. }
        | E::SequenceTaskInvalidSideEffect { .. }
        | E::SequenceInvalid { .. } => "sequence/invalid-type",
        E::SequenceEmpty { .. }
        | E::SequenceStepNameMissing { .. }
        | E::SequenceOffsetMissing { .. }
        | E::SequenceOperatorMissingField { .. }
        | E::SequenceOperatorEmptyName { .. }
        | E::SequenceUndefined { .. }
        | E::SequenceStepNotExecutable { .. }
        | E::MarkdownSequenceWithoutAction { .. }
        => "sequence/missing",
        E::SequenceReservedTemplateKey { .. }
        | E::SequenceTaskOptionInvalid { .. }
        | E::SequenceTaskTargetInvalid { .. }
        | E::SequenceReservedStateKey { .. }
        | E::SequenceUnknownTaskField { .. }
        | E::SequenceSourceSyntax { .. }
        | E::SequenceUnknownOperator { .. }
        | E::SequenceOperatorArity { .. }
        | E::SequenceOffsetUnsupported { .. }
        | E::SequenceDeclarationMisplaced { .. }
        | E::SequenceReferenceInvalid { .. }
        | E::SequenceNestedSequence { .. }
        | E::MarkdownRowAction { .. }
        | E::ListNotRunnable { .. }
        | E::SequenceUnsupportedConstruct { .. }
        | E::SequenceTaskWithReserved { .. }
        | E::SequenceTaskUnsupported { .. }
        | E::SequenceInteractiveRejected { .. } => "sequence/not-allowed",
        E::SequenceDeclarationLoad { .. } => "sequence/missing-file",
        E::LifecycleWhenExpressionInvalid { .. }

        | E::TaskWhenInvalid { .. }
        | E::LoopExpressionInvalid { .. }
        | E::LoopActionExpressionInvalid { .. }
        | E::SequenceExpressionFailed { .. }
        | E::LifecycleCallRejected { .. } => "expression/malformed",
        E::LifecycleErrNotAvailable { .. }
        | E::LifecycleWithWholeMapping { .. }
        | E::LifecycleWithDynamicKey { .. }
        | E::LifecycleShellTemplateRefused { .. }
        | E::SequenceShellLateBinding { .. } => "expression/not-allowed",
        E::LifecycleWithEvaluationFailed { .. }
        | E::TaskWhenEvaluationFailed { .. }
        | E::LoopEvaluationFailed { .. }
        | E::LifecycleEvaluationError { .. }
        | E::SequenceTaskValueResolution { .. } => "expression/invalid-type",
        E::LifecycleNestedSpanInLiteral { .. } => "expression/not-allowed",
        E::ShellApprovalUnavailable { .. }
        | E::SequenceShellApprovalChanged { .. } => "shell/not-approved/non-interactive",
        E::ShellCommandDenied { .. } => "shell/not-approved/rejected",
        E::ShellExpansionFailed { .. }
        | E::SequenceShellFailed { .. }
        | E::SequenceTaskShellExit { .. }
        | E::SequenceTaskShellSpawn { .. }
        | E::SequenceTaskShellWait { .. }
        | E::SequenceTaskShellIsolation { .. }
        | E::LifecycleShellResolution { .. }
        | E::SequenceShellResolution { .. } => "shell/failed",
        E::SequenceTaskShellTimeout { .. } => "shell/timed-out",
        E::SequenceTaskShellRunaway { .. } => "session/runaway",
        E::LoopLimitExceeded { .. } => "loop/never-ends",
        E::LoopInterrupted { .. }
        | E::AutocompleteCancelled { .. } => "session/interrupted",
        E::ComposedBodyEmpty { .. } => "body/empty",
        E::ResolutionContext(..)
        | E::InlineGuardMissing { .. }
        | E::InlineHashMalformed(..)
        | E::InlineArtifactEditFailed(..)
        | E::PreFlightFailed(..)


        | E::SequenceShellLateValue { .. }
        | E::LifecycleTransitionUnownedAtStage { .. }
        | E::ComposeFailed(..)
        | E::PreFlightDiscoveryFailed(..)
        | E::PreFlightShellAuditFailed { .. }
        | E::MarkdownLoad { .. }
        | E::SequenceList { .. }


        | E::LifecycleEvaluationAlreadyEmitted { .. }
        | E::Captured { .. } | E::WithFrontmatter { .. }
        | E::CheckFailed { .. } => "internal/bug",
    }
}

fn agent_state(state: &crate::composition::AgentResolutionState) -> &'static str {
    use crate::composition::AgentResolutionState as State;
    match state {
        State::NoAgent => "agent/missing",
        State::SingleInvalid { .. } => "agent/unknown",
        State::SingleNotInstalled { .. } | State::ZeroInstalledList { .. } => "agent/not-installed",
        State::ListMultipleInstalled { .. } => "parameters/ambiguous",
        State::Selected { .. } | State::ListOneInstalled { .. } => "internal/bug",
    }
}

/// The refusal [`CompositionError::with_provider_bypass_requested`] marks: a
/// command that needed a decision while the approval window was open and no
/// one could be asked.
fn open_window_missing_approval(occurrence: &EventOccurrence) -> bool {
    occurrence.facts().classification.as_str() == "shell/not-approved/non-interactive"
        && occurrence.facts().detail().get("reason").and_then(serde_json::Value::as_str) == Some("approval_required")
}
