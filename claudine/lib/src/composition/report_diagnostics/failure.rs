//! Report records for a composition failure.

use std::error::Error as StdError;
use std::path::Path;

use darkmatter::findings::{Diagnostic, DiagnosticRelated, DiagnosticSource, ReferenceDetails, Severity};
use darkmatter::markdown::compose::report_diagnostics::document_events::RefusedRead;
use darkmatter::markdown::compose::report_diagnostics::{COMPOSE_FAILURE_CODE, error_diagnostics_as, with_document_fallback};
use simplified_schema::ValidationProblemCode;

use super::ReportContext;
use crate::composition::{CompositionError, ExecutableField, MissingProperty, ShellApprovalFailure};
use crate::diagnostics::as_diagnostic;

/// The code of a failure neither Claudine nor Darkmatter types: a defect.
pub const INTERNAL_BUG: &str = "internal.bug";
/// The hint of an [`INTERNAL_BUG`] record.
pub const BUG_HINT: &str = "this is a defect in Claudine; please report it with the command you ran";
/// The code of one required input a run has no value for.
pub const MISSING_INPUT: &str = "composition.missing_properties";

/// The report records for `error`, in report order.
///
/// A display wrapper ([`CompositionError::presented`]) is followed to the
/// failure it presents. A prompt-property failure, a blacklisted command,
/// and a missing input are Claudine's records; any other failure Darkmatter
/// types is reported by Darkmatter's records (a slot refusal by each slot's
/// own); what remains is Claudine's typed record, or [`INTERNAL_BUG`]. A
/// wrapper's retained authored site is attached only to a record located in
/// that document, at the line the site proves; it supplies a line, the
/// site's own lines and their neighbors, and a column only for a site whose
/// capture proved the byte (its caret).
#[must_use]
pub fn failure_diagnostics(error: &(dyn StdError + 'static), context: &ReportContext<'_>) -> Vec<Diagnostic> {
    let mut context = context.clone();
    if context.document.is_none() {
        context.document = error.downcast_ref::<CompositionError>()
            .and_then(CompositionError::frontmatter_excerpt).and_then(|excerpt| excerpt.document());
    }
    let context = &context;
    let mut records = match error.downcast_ref::<CompositionError>().and_then(CompositionError::captured_records) {
        Some(records) => records.iter().cloned().map(|mut record| {
            if record.source.is_none() { record.source = context.source.clone().or_else(|| context.document.map(|file| DiagnosticSource::file_only(Some(file.to_path_buf())))); }
            with_context(record, context)
        }).collect(),
        None => project_failure_diagnostics(error, context),
    };
    if let Some(composition) = error.downcast_ref::<CompositionError>().map(CompositionError::presented) {
        let scope = match composition {
            CompositionError::LifecyclePrepFailed { source_path, property, target, .. } => Some((
                format!("`prep` of `{target}` failed"), Some(("task", format!("prep {target}"), property.clone(), Some(source_path.clone()))),
            )),
            CompositionError::SequenceTaskPromptLaunch { task, site, .. } => Some((
                format!("task `{task}` failed"), Some(("task", task.clone(), site.property.clone().unwrap_or_default(), site.file.clone())),
            )),
            CompositionError::SequenceTaskProviderSelection { task, task_path, site, property, .. } => Some((
                format!("while selecting the provider for task `{task}`"), Some(("task", task.clone(), site.property.clone().unwrap_or_else(|| property.clone()), Some(task_path.clone()))),
            )),
            CompositionError::SequenceContainerSchemaViolation { source_path, container, property, .. } => Some((
                format!("sequence container `{container}` failed its schema check at `{property}`"), Some(("sequence", container.clone(), container.clone(), Some(source_path.clone()))),
            )),
            CompositionError::LoopIterationFailed { iteration, exit_code, exit_reason, .. } => Some((
                format!("iteration {iteration} failed with exit code {exit_code}{}", exit_reason.as_ref().map(|kind| format!(" ({kind})")).unwrap_or_default()), None,
            )),
            CompositionError::LoopEvaluationFailed { source_path, property, iteration, .. } => Some((
                format!("`{property}` failed after pass {iteration}"), Some(("task", format!("loop pass {iteration}"), property.clone(), Some(source_path.clone()))),
            )),
            CompositionError::TaskWhenEvaluationFailed { source_path, property, .. } => Some((
                format!("task guard `{property}` could not be evaluated"), Some(("task", "guard".into(), property.clone(), Some(source_path.clone()))),
            )),
            CompositionError::LoopMaxTemplateInvalid { source_path, property, .. } => Some((
                format!("`{property}` could not be evaluated"), Some(("task", "loop cap".into(), property.clone(), Some(source_path.clone()))),
            )),
            _ => None,
        };
        if let CompositionError::SequenceTaskProviderSelection { containers, .. } = composition {
            for record in &mut records {
                for container in containers.iter() {
                    let note = format!("inside {container}");
                    if !record.display.notes.contains(&note) { record.display.notes.push(note); }
                }
            }
        }
        if let Some((note, frame)) = scope {
            for record in &mut records {
                if !record.display.notes.contains(&note) { record.display.notes.push(note.clone()); }
                if let Some((host, label, property, file)) = &frame {
                    let source = file.as_ref().map(|file| DiagnosticSource::file_only(Some(file.clone())));
                    let frame = darkmatter::findings::TrailFrame::Host { host, label: label.clone(), property: property.clone(), source: source.clone() };
                    if !record.trail.frames().contains(&frame) {
                        let mut frames = vec![frame];
                        frames.extend_from_slice(record.trail.frames());
                        record.trail = darkmatter::findings::Trail::new(frames);
                    }
                    if record.source.is_none() { record.source = source; }
                }
            }
        }
    }
    // The authored property table is display evidence; the problems
    // themselves are typed facts the `output/invalid-value` template lists.
    if let Some(CompositionError::CompletionSchemaFailed { status, .. }) = error.downcast_ref::<CompositionError>().map(CompositionError::presented) {
        let mut notes = Vec::new();
        if !status.raw_json_schema {
            notes.push("Authored schema:".to_string());
            for property in status.required.iter().chain(&status.optional) {
                let state = match property.state {
                    crate::composition::schema::PropertyState::Valid => "valid",
                    crate::composition::schema::PropertyState::Invalid => "invalid",
                    crate::composition::schema::PropertyState::Missing => "missing",
                    crate::composition::schema::PropertyState::Deferred => "deferred",
                    crate::composition::schema::PropertyState::Defaulted => "defaulted",
                };
                let description = property.description.as_ref().map(|text| format!(" — {text}")).unwrap_or_default();
                notes.push(format!("{}: {} ({state}){description}", property.name, property.type_label));
            }
        }
        for record in &mut records {
            for note in &notes {
                if !record.display.notes.contains(note) { record.display.notes.push(note.clone()); }
            }
        }
    }
    if let Some(CompositionError::LifecycleEvaluationError { source_path, event, surface, property, .. }) = error.downcast_ref::<CompositionError>().map(CompositionError::presented) {
        let site = property.clone().unwrap_or_else(|| format!("{event}.{surface}"));
        for record in &mut records {
            let note = format!("in `{site}` ({event} event)");
            if !record.display.notes.contains(&note) { record.display.notes.push(note); }
            if record.source.is_none() {
                record.source = Some(DiagnosticSource::file_only(Some(source_path.clone())));
            }
        }
    }
    // A required property is reported in the prompt; its excerpt (below)
    // places it at the declaration.
    if let Some(CompositionError::RequiredProperty { source_path, .. }) = error.downcast_ref::<CompositionError>().map(CompositionError::presented) {
        for record in &mut records {
            if record.source.is_none() { record.source = Some(DiagnosticSource::file_only(Some(source_path.clone()))); }
        }
    }
    if let Some(CompositionError::LifecycleNestedSpanInLiteral { source_path, suggestion, .. }) = error.downcast_ref::<CompositionError>().map(CompositionError::presented) {
        for record in &mut records {
            if let Some(suggestion) = suggestion {
                let note = format!("suggestion: {suggestion}");
                if !record.display.notes.contains(&note) { record.display.notes.push(note); }
            }
            if record.source.is_none() { record.source = Some(DiagnosticSource::file_only(Some(source_path.clone()))); }
        }
    }
    if let Some(composition) = error.downcast_ref::<CompositionError>()
        && let Some(excerpt) = composition.frontmatter_excerpt()
    {
        let document = match composition.presented() {
            CompositionError::SchemaParse { source_path, .. }
            | CompositionError::SchemaLoad { source_path, .. }
            | CompositionError::SchemaSlotFailed { source_path, .. }
            | CompositionError::MissingProperties { source_path, .. }
            | CompositionError::SchemaValidation { source_path, .. }
            | CompositionError::RequiredProperty { source_path, .. } => Some(source_path.as_path()),
            CompositionError::InvalidFileReference { context, .. } => Some(context.source_path.as_path()),
            _ => context.document,
        };
        // An outer preparation layer may retain the parent's text while the
        // typed failure still names its child. Their lines are not interchangeable.
        if excerpt.document().is_some_and(|captured| Some(captured) != document) {
            attach_events(error, &mut records);
            return records;
        }
        // A problem about a value the document wrote. A default, a caller's
        // file, and a supplied value have no site in this document.
        let authored = |problem: &simplified_schema::ValidationProblem| {
            problem.default.is_none() && problem.caller_file.is_none() && problem.supplier.is_none()
        };
        // One record per missing input, in the order the names are reported.
        let missing_names: Vec<String> = match composition.presented() {
            CompositionError::MissingProperties { missing, pointer_paths, .. } if missing.is_empty() => {
                pointer_paths.iter().map(|pointer| crate::composition::error::pointer_to_dotted(pointer)).collect()
            }
            CompositionError::MissingProperties { missing, .. } => missing.iter().map(|property| property.name.clone()).collect(),
            _ => Vec::new(),
        };
        let per_input = !missing_names.is_empty() && missing_names.len() == records.len();
        for (index, record) in records.iter_mut().enumerate() {
            if context.supplied.is_some() {
                continue;
            }
            let own_excerpt = record.excerpt().is_some();
            let Some(source) = record.source.as_mut().filter(|source| !source.inserted && source.file.as_deref() == document && document.is_some()) else { continue };
            // The record's own site and line: a schema problem's and a
            // missing input's by its property, any other failure's by the
            // capture's one anchor.
            let (site, focus) = match composition.presented() {
                CompositionError::SchemaValidation { violations, .. } if !violations.is_empty() => {
                    let problem = violations.get(index).filter(|problem| authored(problem));
                    let pointer = problem.map(crate::composition::error::offending_pointer);
                    (pointer.as_deref().and_then(|pointer| excerpt.property_site(pointer)), pointer.as_deref().and_then(|pointer| excerpt.property_line(pointer)))
                }
                CompositionError::MissingProperties { .. } if per_input => {
                    (excerpt.property_site(&missing_names[index]), excerpt.property_line(&missing_names[index]))
                }
                _ => (excerpt.captured(), excerpt.single_focus()),
            };
            let Some(line) = source.line.or(focus).or_else(|| site.map(|site| site.line())) else { continue };
            if !own_excerpt && let Some(text) = excerpt.retained_line(line) {
                source.line = Some(line);
                record.display.excerpt = Some(darkmatter::findings::DiagnosticExcerpt::of_line(
                    source.file.clone(), text, line, source.column, source.column.map(|column| column.saturating_sub(1)),
                ));
            }
            if record.display.captured.is_some() {
                continue;
            }
            // A record that brought its own line keeps that capture; one
            // located only here takes the line whole when no property site
            // resolves in the source.
            let site = site.cloned().or_else(|| (!own_excerpt).then(|| excerpt.site_at_line(line)).flatten());
            let Some(site) = site else { continue };
            // An excerpt captured without its file is this document's, as
            // the retained lines above are.
            let site = match (site.file(), document) {
                (None, Some(file)) => std::sync::Arc::new(site.as_ref().clone().in_file(file.to_path_buf())),
                _ => site,
            };
            if site.proves(document, source.line) {
                // A caret is a byte the capture proved, so it is the column.
                if source.column.is_none()
                    && let Some(caret) = site.caret()
                    && let Some(before) = site.source().get(..caret)
                {
                    source.column = Some(before.rsplit('\n').next().unwrap_or_default().chars().count() + 1);
                }
                record.display.captured = Some(site);
            }
        }
    }
    // The projection attached the refusal's occurrence before the excerpt
    // placed it, so it is rebuilt at the declaration. A captured record's
    // occurrence was placed at capture and keeps its delivery claim.
    if let Some(CompositionError::RequiredProperty { finding, .. }) = error.downcast_ref::<CompositionError>().map(CompositionError::presented)
        && error.downcast_ref::<CompositionError>().and_then(CompositionError::captured_records).is_none()
    {
        for record in &mut records {
            record.event = finding.diagnostic(record.source.clone()).event;
        }
    }
    attach_events(error, &mut records);
    records
}

fn attach_events(error: &(dyn StdError + 'static), records: &mut [Diagnostic]) {
    for record in &mut *records {
        if let Some(composition) = error.downcast_ref::<CompositionError>() {
            composition.attach_user_event(record);
        } else if let Some(occurrence) = error.downcast_ref::<crate::diagnostics::RestoredDiagnostic>()
            .and_then(crate::diagnostics::RestoredDiagnostic::occurrence)
        {
            for note in &occurrence.evidence().notes {
                if !record.display.notes.contains(note) { record.display.notes.push(note.clone()); }
            }
            record.event = occurrence.clone().into();
        }
        darkmatter::user_events::document::refresh(record);
    }
    let Some(CompositionError::SchemaValidation { violations, .. }) =
        error.downcast_ref::<CompositionError>().map(CompositionError::presented)
    else {
        return;
    };
    // The ordinary projection publishes one record per validator problem
    // in that order. Its first occurrence also serves the lifecycle reader.
    if violations.len() > 1 && violations.len() == records.len() {
        use darkmatter::user_events::document_schema::{ValidationProblemSite, retain_validation_problems};
        let sites = violations.iter().zip(records.iter().map(|record| ValidationProblemSite {
            source: record.source.clone(), ..Default::default()
        })).collect::<Vec<_>>();
        retain_validation_problems(&mut records[0], &sites);
    }
}

fn project_failure_diagnostics(error: &(dyn StdError + 'static), context: &ReportContext<'_>) -> Vec<Diagnostic> {
    // The outer layer retains the document's text; the presented failure does not.
    let retained = error.downcast_ref::<CompositionError>().and_then(CompositionError::frontmatter_excerpt);
    let error = presented(error);
    if let Some(composition) = error.downcast_ref::<CompositionError>() {
        let file_only = || DiagnosticSource::file_only(context.document.map(Path::to_path_buf));
        let source = context.supplied.clone().or_else(|| context.source.clone()).unwrap_or_else(file_only);
        if let Some(record) = prompt_property_diagnostic(composition, source) {
            return vec![with_context(record.with_excerpt(context.excerpt.clone()), context)];
        }
        if let CompositionError::ShellApprovalUnavailable {
            command,
            source_file,
            line,
            failure: ShellApprovalFailure::Blacklisted(reason),
            authored,
            ..
        } = composition
        {
            let source = context.source.clone().unwrap_or_else(|| match (authored, *line) {
                (Some(at), _) => DiagnosticSource::at(Some(source_file.clone()), at.line(), at.column()),
                (None, 0) => DiagnosticSource::file_only(Some(source_file.clone())),
                (None, line) => DiagnosticSource { line: Some(line), ..DiagnosticSource::file_only(Some(source_file.clone())) },
            });
            let excerpt = context.excerpt.clone().or_else(|| authored.as_ref()?.excerpt(Some(source_file.clone())));
            let record = blacklisted_shell_diagnostic(command, reason, source).with_excerpt(excerpt);
            return vec![with_context(record, context)];
        }
        if let Some(records) = missing_properties_diagnostics(composition) {
            return records.into_iter().map(|record| with_context(record, context)).collect();
        }
        // Each problem is its own record; the validator's positions count
        // the frontmatter it was handed, not the document, so the record
        // names the document alone.
        if let CompositionError::SchemaValidation { source_path, violations, .. } = composition
            && !violations.is_empty()
        {
            // The retained frontmatter proves which problems are about a
            // value the document wrote. A problem found in the parsed value
            // carries no line, and without one the event would not say the
            // value is the document's own, as the same failure does when
            // Darkmatter validates the text (a proxied target).
            let authored = retained
                .filter(|excerpt| context.supplied.is_none() && excerpt.document().is_none_or(|file| file == source_path.as_path()));
            return violations
                .iter()
                .map(|problem| {
                    let mut problem = problem.clone();
                    if problem.line.is_none() && problem.default.is_none()
                        && problem.caller_file.is_none() && problem.supplier.is_none()
                    {
                        problem.line = authored.and_then(|excerpt| excerpt.property_line(&crate::composition::error::offending_pointer(&problem)))
                            .and_then(|line| u32::try_from(line).ok());
                    }
                    let problem = &problem;
                    let mut record = Diagnostic::projected(
                        problem.code.diagnostic_code(),
                        Severity::Error,
                        problem.message.clone(),
                        problem.hint.clone(),
                    )
                    .with_source(DiagnosticSource::file_only(Some(source_path.clone())))
                    .with_display_note(format!("property: {}", problem.path));
                    darkmatter::user_events::document_schema::validation_problem(&mut record, problem, true);
                    with_context(record, context)
                })
                .collect();
        }
    }
    let document = match error.downcast_ref::<CompositionError>() {
        Some(CompositionError::InvalidFileReference { context: site, .. }) => Some(site.source_path.as_path()),
        _ => context.document,
    };
    if let Some(records) = darkmatter_diagnostics(error, document) {
        return records.into_iter().map(|record| with_context(record, context)).collect();
    }
    let mut record = typed_failure_diagnostic(error, context);
    if let Some(CompositionError::InvalidFileReference { context: site, source }) = error.downcast_ref::<CompositionError>() {
        // These were facts of the legacy terminal block, not fields of the
        // published passive record. Keep the fallback here, after that
        // record's shared projection, so dry-run data stays unchanged.
        record.source.get_or_insert_with(|| DiagnosticSource::file_only(Some(site.source_path.clone())));
        if record.hint.is_none() && !site.hint.is_empty() {
            record.hint = Some(site.hint.clone());
        }
        let failure = match source {
            crate::harness::HarnessError::PathResolutionFailed { failure, .. } => Some(match failure {
                crate::harness::PathResolutionFailure::EmptyReference => biscuit_file::ResolutionFailure::InvalidReference,
                crate::harness::PathResolutionFailure::NoSourceParent => biscuit_file::ResolutionFailure::MissingContext,
                crate::harness::PathResolutionFailure::TargetMissing => biscuit_file::ResolutionFailure::NoMatch,
            }),
            crate::harness::HarnessError::FileReferenceUnresolvable { source, .. } => Some(source.resolution_failure()),
            _ => None,
        };
        if let Some(failure) = failure {
            record = record.with_display_note(format!("failure: {}", darkmatter::markdown::errors::resolution_failure_name(failure)));
        }
        // The template names the reference as written; these rows are the
        // only place the probed paths appear, so a single candidate (an
        // explicit, source-relative reference) is listed too.
        let candidates = source.resolution_candidates();
        let unprobed = match source {
            crate::harness::HarnessError::PathResolutionFailed { resolved, .. } if candidates.is_empty() => resolved.as_deref(),
            _ => None,
        };
        for path in candidates.iter().map(|candidate| candidate.candidate().path()).chain(unprobed) {
            record = record.with_display_note(format!("tried: {}", biscuit_file::to_forward_slash_string(path)));
        }
    }
    if let Some(CompositionError::FileReferenceNoMatch { resolution, .. }) = error.downcast_ref::<CompositionError>() {
        use biscuit_file::{FileReferenceKind, RootProvenance};
        // A direct `@` miss is worded by its template from `detail.searched`;
        // every other kind shows the resolver's probe as fact rows.
        if resolution.kind() != FileReferenceKind::Magic || resolution.magic_search_roots().is_empty() {
            record = record.with_display_note(format!("relative to {}", biscuit_file::to_forward_slash_string(resolution.base_dir())));
            for candidate in resolution.candidates() {
                let provenance = match candidate.candidate().provenance() {
                    RootProvenance::Repository => "repository",
                    RootProvenance::Source => "launch directory",
                    RootProvenance::PackageRoot => "package",
                    RootProvenance::PackageArea => "package area",
                    RootProvenance::Home => "home",
                    RootProvenance::Magic => "magic",
                    RootProvenance::Vault => "vault",
                    RootProvenance::Absolute => "absolute",
                    RootProvenance::LocalRoot => "local root",
                };
                record = record.with_display_note(format!("tried: {provenance}: `{}`", biscuit_file::to_forward_slash_string(candidate.candidate().path())));
            }
        }
        if record.hint.is_none() {
            record.hint = Some(error.downcast_ref::<CompositionError>().and_then(CompositionError::glob_hint).unwrap_or("Correct the reference and try again.").to_string());
        }
    }
    if record.source.is_none()
        && let Some(CompositionError::FileNotFound(path)) = error.downcast_ref::<CompositionError>()
    {
        record.source = Some(DiagnosticSource::file_only(Some(path.into())));
    }
    if record.source.is_none()
        && let Some(document) = context.document
    {
        record.source = Some(DiagnosticSource::file_only(Some(document.to_path_buf())));
    }
    vec![with_context(record, context)]
}

/// Whether `error` is about a document an author wrote, which a real run
/// reports as log entries like a dry run: reading, parsing, or composing it,
/// its schema and inputs, its sequence, task, loop, and lifecycle grammar,
/// the selection values it authors, and a command the blacklist refuses.
///
/// Configuration, usage, approval prompts and consent decisions, provider
/// and runner execution, rate limiting, hand-off, and agent-produced
/// artifacts keep their own output, even when they name a document.
#[must_use]
pub fn is_document_failure(error: &CompositionError) -> bool {
    use CompositionError as E;
    match error.presented() {
        E::ShellApprovalUnavailable { failure, .. } => matches!(failure, ShellApprovalFailure::Blacklisted(_)),
        E::InvalidReference { .. }
        | E::InvalidFileReference { .. }
        | E::FileNotFound(_)
        | E::FileReferenceNoMatch { .. }
        | E::NotMarkdown { .. }
        | E::MarkdownLoad { .. }
        | E::FrontmatterParse { .. }
        | E::PromptPropertyMissing
        | E::PromptPropertyWrongType(_)
        | E::InlineComposeSequenceMismatch { .. }
        | E::ComposeFailed(_)
        | E::PreFlightDiscoveryFailed(_)
        | E::InlinePromptDirectiveFailed { .. }
        | E::AgentHintInvalid { .. }
        | E::AgentHintWrongType { .. }
        | E::ModelHintWrongType { .. }
        | E::InteractiveHintWrongType { .. }
        | E::YoloHintWrongType { .. }
        | E::AgentHintAmbiguous { .. }
        | E::RemovedValidationKey { .. }
        | E::RemovedGrammar { .. }
        | E::SchemaLoad { .. }
        | E::SchemaSlotFailed { .. }
        | E::SchemaParse { .. }
        | E::SchemaValidation { .. }
        | E::MissingProperties { .. }
        | E::RequiredProperty { .. }
        | E::UnresolvedFileReference { .. }
        | E::ComposedBodyEmpty { .. }
        | E::TaskWhenInvalid { .. }
        | E::WhenMisplaced { .. }
        | E::LoopInvalid { .. }
        | E::LoopMaxTemplateInvalid { .. }
        | E::LoopExpressionInvalid { .. }
        | E::LoopActionExpressionInvalid { .. }
        | E::InvalidAction { .. }
        | E::MarkdownRowAction { .. }
        | E::MarkdownSequenceWithoutAction { .. }
        | E::ListNotRunnable { .. }
        | E::LifecycleEvaluationError { .. }
        | E::LifecycleInvalid { .. }
        | E::LifecycleSayConflict (..)
        | E::LifecycleUnknownEffect (..)
        | E::LifecycleNestedSpanInLiteral { .. }
        | E::LifecycleCallRejected { .. }
        | E::LifecycleCall(_)
        | E::LifecycleStackInvalidShape { .. }
        | E::LifecycleWhenExpressionInvalid { .. }
        | E::LifecycleActionInvalidShortForm { .. }
        | E::LifecycleActionInvalidLongForm { .. }
        | E::LifecycleUnknownVerb { .. }
        | E::LifecycleObjectDataThroughInterpolationPositional { .. }
        | E::LifecycleSetPositionalRemoved { .. }
        | E::LifecycleSetNotMapping { .. }
        | E::LifecycleSetInvalidKey { .. }
        | E::LifecycleObjectDataThroughInterpolationParameter { .. }
        | E::LifecycleWithNotMapping { .. }
        | E::LifecycleWithWholeMapping { .. }
        | E::LifecycleWithDynamicKey { .. }
        | E::LifecycleWithEvaluationFailed { .. }
        | E::LifecycleWithUnsupported { .. }
        | E::LifecycleWrongArity { .. }
        | E::LifecycleExpressionFunctionKeyValueUnsupported { .. }
        | E::LifecycleActionPlacement { .. }
        | E::LifecycleRenamedEvent { .. }
        | E::LifecycleMultipleLifecycleActions { .. }
        | E::LifecycleActionOrder { .. }
        | E::LifecycleInvalidArgs { .. }
        | E::LifecycleErrNotAvailable { .. }
        | E::LifecycleShellTemplateRefused { .. }
        | E::LifecycleBreakWithoutLoop { .. }
        | E::LifecyclePrepCycle { .. }
        | E::LifecycleProxyCycle { .. }
        | E::SequenceInvalid { .. }
        | E::SequenceSourceShape { .. }
        | E::SequenceEmpty { .. }
        | E::SequenceInteractiveRejected { .. }
        | E::SequenceReferenceResolution { .. }
        | E::SequenceSourceRead { .. }
        | E::SequenceSourceParse { .. }
        | E::SequenceExternalWrongType { .. }
        | E::SequenceList { .. }
        | E::SequenceStepNameMissing { .. }
        | E::SequenceStepNameWrongType { .. }
        | E::SequenceReservedTemplateKey { .. }
        | E::SequenceExclusiveExecutable { .. }
        | E::SequenceReservedStateKey { .. }
        | E::SequenceTaskOptionInvalid { .. }
        | E::SequenceOperationMismatch { .. }
        | E::SequenceDefaultValuesInvalid { .. }
        | E::SequenceTaskTargetInvalid { .. }
        | E::SequenceUnknownTaskField { .. }
        | E::SequenceSourceSyntax { .. }
        | E::SequenceUnknownOperator { .. }
        | E::SequenceOperatorArity { .. }
        | E::SequenceOffsetMissing { .. }
        | E::SequenceOffsetNotAList { .. }
        | E::SequenceOffsetUnsupported { .. }
        | E::SequenceOperatorItemNotObject { .. }
        | E::SequenceOperatorMissingField { .. }
        | E::SequenceOperatorEmptyName { .. }
        | E::SequenceNullItem { .. }
        | E::SequenceDeclarationMisplaced { .. }
        | E::SequenceDeclarationShape { .. }
        | E::SequenceDeclarationLoad { .. }
        | E::SequenceContainerSchemaViolation { .. }
        | E::SequenceReferenceCycle { .. }
        | E::SequenceReferenceInvalid { .. }
        | E::SequenceNestedSequence { .. }
        | E::SequenceUndefined { .. }
        | E::SequenceUnsupportedConstruct { .. }
        | E::SequenceStepNotExecutable { .. }
        | E::SequenceGroupInvalid { .. }
        | E::SequenceTaskTimeoutInvalid { .. }
        | E::SequenceTaskInvalidSideEffect { .. }
        | E::SequenceTaskWithReserved { .. }
        | E::SequenceTaskUnsupported { .. }
        | E::SequenceMissingProperties { .. } => true,
        _ => false,
    }
}

/// Darkmatter's records for `error`, each naming `document` when it names
/// no file of its own: a slot refusal's own typed records, else
/// [`error_diagnostics_as`]. `None` when Darkmatter has no record for it but
/// its catch-all, which never speaks for a failure Claudine reports.
#[must_use]
pub fn darkmatter_diagnostics(error: &(dyn StdError + 'static), document: Option<&Path>) -> Option<Vec<Diagnostic>> {
    darkmatter_diagnostics_as(error, document, RefusedRead::ConfigurationFinding)
}

/// [`darkmatter_diagnostics`], recording a remote read an invalid
/// `permissions` setting refused as `refused`.
#[must_use]
pub fn darkmatter_diagnostics_as(
    error: &(dyn StdError + 'static), document: Option<&Path>, refused: RefusedRead,
) -> Option<Vec<Diagnostic>> {
    let error = presented(error);
    let mut records = match error.downcast_ref::<CompositionError>() {
        Some(CompositionError::SchemaSlotFailed { slots, .. }) if !slots.is_empty() => slots.clone(),
        // The authored edit owns the primary record. Its I/O verdict
        // belongs to the independently classified cause.
        Some(CompositionError::LifecycleEditFailed { .. }) => return None,
        // A rejected call action's outer verb is classified where it was
        // checked, with the lifecycle facts its source does not carry.
        Some(CompositionError::LifecycleCallRejected { diagnostic, .. }) if diagnostic.event.occurrence().is_some() => {
            vec![(**diagnostic).clone()]
        }
        _ => error_diagnostics_as(error, refused),
    };
    // The check that rejected the call located it; its verdict names no file.
    if let Some(CompositionError::LifecycleCallRejected { source_path, diagnostic, .. }) = error.downcast_ref::<CompositionError>() {
        for record in &mut records {
            record.source = diagnostic.source.clone()
                .or_else(|| Some(DiagnosticSource::file_only(Some(source_path.clone()))));
            record.display.excerpt.clone_from(&diagnostic.display.excerpt);
            darkmatter::user_events::document::refresh(record);
        }
    }
    with_document_fallback(&mut records, document);
    let unclassified = matches!(records.as_slice(), [only] if only.code == COMPOSE_FAILURE_CODE);
    (!records.is_empty() && !unclassified).then_some(records)
}

/// Claudine's record for a failure it types: the registered code, its
/// message (a selected task's grammar failure names the effective construct,
/// [`task_grammar_message`]), its hint ([`CompositionError::remedy`]), and the
/// caller's location; [`INTERNAL_BUG`] for a failure neither crate types.
#[must_use]
pub fn typed_failure_diagnostic(error: &(dyn StdError + 'static), context: &ReportContext<'_>) -> Diagnostic {
    let error = presented(error);
    let Some(known) = as_diagnostic(error) else {
        return Diagnostic::actionable(INTERNAL_BUG, Severity::Error, error.to_string(), BUG_HINT);
    };
    let composition = error.downcast_ref::<CompositionError>();
    let hint = composition.and_then(CompositionError::remedy);
    let message = composition
        .filter(|_| context.selected_task)
        .and_then(task_grammar_message)
        .unwrap_or_else(|| error.to_string());
    let mut record = Diagnostic::projected(known.code(), Severity::Error, message, hint);
    if matches!(
        composition,
        Some(
            CompositionError::MarkdownRowAction { .. }
                | CompositionError::MarkdownSequenceWithoutAction { .. }
                | CompositionError::ListNotRunnable { .. }
                | CompositionError::SequenceTaskWithReserved { .. }
                | CompositionError::SequenceDefaultValuesInvalid { .. }
        )
    ) {
        record.detail = Some(known.detail());
    }
    if let Some(CompositionError::SequenceSourceShape { actual_type, .. }) = composition {
        record.actual_type = Some((*actual_type).to_string());
    }
    let source = context.source.clone().or_else(|| {
        match composition? {
            CompositionError::SchemaParse { source_path, .. }
            | CompositionError::SchemaLoad { source_path, .. }
            | CompositionError::SchemaSlotFailed { source_path, .. }
            | CompositionError::LifecycleEditFailed { source_path, .. } => {
                return Some(DiagnosticSource::file_only(Some(source_path.clone())));
            }
            _ => {}
        }
        let site = carried_site(composition?)?;
        let file = site.file.clone()?;
        Some(match site.position {
            Some((line, column)) => DiagnosticSource::at(Some(file), line, column),
            None => DiagnosticSource::file_only(Some(file)),
        })
    });
    if let Some(source) = source {
        // The line a parser proved in text only it held; it shows only at
        // the position it was cut for.
        let carried = || carried_site(composition?)?.captured.as_deref().cloned();
        record = record.with_source(source).with_excerpt(context.excerpt.clone().or_else(carried));
    }
    let related = context.related.clone().or_else(|| {
        let related = composition?.sequence_related_site()?;
        let file = related.file.clone()?;
        Some(match related.position {
            Some((line, column)) => DiagnosticSource::at(Some(file), line, column),
            None => DiagnosticSource::file_only(Some(file)),
        })
    });
    if let Some(source) = related {
        record.related.push(DiagnosticRelated { message: "referenced here".into(), source });
    }
    if let Some(failure) = composition.and_then(CompositionError::resolution_failure) {
        record.reference_details = Some(ReferenceDetails {
            failure: Some(darkmatter::markdown::errors::resolution_failure_name(failure).to_string()),
            ..Default::default()
        });
    }
    if let Some(composition) = composition { composition.attach_user_event(&mut record); }
    record
}

/// The site `error` carries from the layer that raised it: a `Sequence…`
/// error's, or the position a retired read was found at.
fn carried_site(error: &CompositionError) -> Option<&crate::composition::SequenceSite> {
    error.sequence_site().or_else(|| match error.presented() {
        CompositionError::RemovedGrammar { site: Some(site), .. } if site.position.is_some() => Some(site),
        _ => None,
    })
}

/// The record of a `prompt` property the composition refused, at `source`:
/// the value the document wrote, or where a supplied value came from.
/// `None` for any other failure.
#[must_use]
pub fn prompt_property_diagnostic(error: &CompositionError, source: DiagnosticSource) -> Option<Diagnostic> {
    let record = match error.presented() {
        CompositionError::PromptPropertyWrongType(actual) => {
            let mut record = Diagnostic::actionable(
                ValidationProblemCode::TypeMismatch.diagnostic_code(),
                Severity::Error,
                error.presented().to_string(),
                "write a string such as `prompt: Review this draft.`",
            );
            record.expected_type = Some("string".into());
            record.actual_type = Some(actual.clone());
            record
        }
        CompositionError::PromptPropertyMissing => Diagnostic::actionable(
            ValidationProblemCode::MissingRequired.diagnostic_code(),
            Severity::Error,
            error.presented().to_string(),
            "add a `prompt:` string to frontmatter or pass `prompt=<text>` after the file",
        ),
        CompositionError::InlineComposeSequenceMismatch { .. } => Diagnostic::actionable(
            "composition.inline_sequence_mismatch",
            Severity::Error,
            error.presented().to_string(),
            "run the document with `claudine sequence <file>`",
        ),
        _ => return None,
    };
    let mut record = record.with_source(source);
    error.attach_user_event(&mut record);
    Some(record)
}

/// The record of `command`, refused by the built-in blacklist for `reason`.
/// The message says what was refused; `source` says where.
#[must_use]
pub fn blacklisted_shell_diagnostic(command: &str, reason: &str, source: DiagnosticSource) -> Diagnostic {
    Diagnostic::actionable(
        "composition.shell_approval",
        Severity::Error,
        format!("shell command `{command}` is refused by the built-in blacklist: {reason}"),
        "remove the command or run another; no approval or `--yolo` runs a blacklisted command",
    )
    .with_source(source)
}

/// The hint of a missing input a caller can pass after the file.
#[must_use]
pub fn missing_input_hint(name: &str) -> String {
    format!("pass `{name}=<value>` after the file, or give it a default")
}

/// The record of one missing input of `declared_in`, at `severity`: a
/// warning when the real run asks for it, an error when it fails there.
#[must_use]
pub fn missing_property_diagnostic(
    property: &MissingProperty,
    severity: Severity,
    declared_in: &Path,
    hint: String,
) -> Diagnostic {
    let note = match (property.type_label.as_deref(), property.description.as_deref()) {
        (Some(label), Some(description)) => format!(" ({label} — {description})"),
        (Some(note), None) | (None, Some(note)) => format!(" ({note})"),
        (None, None) => String::new(),
    };
    let message = match severity {
        Severity::Warning => format!("`{}`{note} has no value; an interactive run asks for it", property.name),
        _ => format!("`{}`{note} is required and has no value; a non-interactive run fails here", property.name),
    };
    let mut detail = serde_json::json!({"reason": "missing_input", "property": property.name});
    if let Some(label) = &property.type_label { detail["expected_type"] = label.clone().into(); }
    if let Some(description) = &property.description { detail["description"] = description.clone().into(); }
    let mut record = Diagnostic::actionable(MISSING_INPUT, severity, message, hint)
        .with_source(DiagnosticSource::file_only(Some(declared_in.to_path_buf())));
    darkmatter::user_events::document::attach(&mut record, "parameters/missing", detail, severity != Severity::Warning);
    record
}

/// One error record per missing input of a run that failed for them, in
/// declared order and sequence-owner order; `None` for any other failure.
/// A raw JSON Schema names its inputs by pointer, with neither type nor
/// description.
fn missing_properties_diagnostics(error: &CompositionError) -> Option<Vec<Diagnostic>> {
    let records = |declared_in: &Path, missing: &[MissingProperty], pointers: &[String]| -> Vec<Diagnostic> {
        let by_pointer: Vec<MissingProperty>;
        let missing = if missing.is_empty() {
            by_pointer = pointers
                .iter()
                .map(|pointer| MissingProperty {
                    name: pointer.trim_start_matches('/').replace('/', "."),
                    type_label: None,
                    description: None,
                    interactive_shape: None,
                })
                .collect();
            &by_pointer
        } else {
            missing
        };
        missing
            .iter()
            .map(|property| {
                missing_property_diagnostic(property, Severity::Error, declared_in, missing_input_hint(&property.name))
            })
            .collect()
    };
    match error.presented() {
        CompositionError::MissingProperties { source_path, missing, pointer_paths, .. } => {
            Some(records(source_path, missing, pointer_paths))
        }
        CompositionError::SequenceMissingProperties { failures, .. } => Some(
            failures
                .iter()
                .flat_map(|entry| records(&entry.source_path, &entry.missing, &entry.pointer_paths))
                .collect(),
        ),
        _ => None,
    }
}

/// A grammar failure's message under its effective construct name; where it
/// was written is the record's location and trail. `None` for any failure
/// whose own message already says it.
#[must_use]
pub fn task_grammar_message(error: &CompositionError) -> Option<String> {
    fn field_name(property: &str) -> &str {
        property.rsplit('.').next().unwrap_or(property)
    }
    match error.presented() {
        CompositionError::TaskWhenInvalid { message, .. } => Some(format!("invalid task guard: {message}")),
        CompositionError::LifecycleWithNotMapping { path, actual, .. } => {
            Some(format!("`{path}` must be a mapping, got {actual}"))
        }
        CompositionError::LifecycleWithWholeMapping { path, raw, .. } => {
            Some(format!("`{path}` cannot be supplied as a whole-mapping interpolation `{raw}`"))
        }
        CompositionError::LifecycleWithDynamicKey { key, .. } => {
            Some(format!("`with:` has a dynamic key `{key}`; keys must be static strings"))
        }
        CompositionError::LifecycleWithEvaluationFailed { path, message, .. } => {
            Some(format!("`{path}` could not be resolved: {message}"))
        }
        CompositionError::LifecycleStackInvalidShape { property, message, .. } => {
            Some(format!("invalid lifecycle stack item in `{}`: {message}", field_name(property)))
        }
        CompositionError::LoopInvalid { property, message, .. } => {
            let message = match property.rsplit_once(".loop") {
                Some((owner, _)) => message.replace(&format!("`{owner}.loop"), "`loop"),
                None => message.clone(),
            };
            Some(format!("invalid loop definition: {message}"))
        }
        CompositionError::WhenMisplaced { property, hint, .. }
        | CompositionError::SequenceDeclarationMisplaced { property, hint, .. } => {
            Some(format!("`{}` is not accepted here: {hint}", field_name(property)))
        }
        CompositionError::SequenceDeclarationShape { property, message, .. } => {
            Some(format!("invalid sequence declaration `{}`: {message}", field_name(property)))
        }
        CompositionError::SequenceDeclarationLoad { property, source, .. } => {
            Some(format!("sequence declaration `{}` could not be loaded: {source}", field_name(property)))
        }
        CompositionError::SequenceReferenceInvalid { path, problem, site, .. } if site.file.as_ref() == Some(path) => {
            let field = site.property.as_deref()?.rsplit('.').next()?;
            ExecutableField::from_key(field).map(|field| format!("`{}:` {problem}", field.key()))
        }
        _ => None,
    }
}

/// `error`, or the failure a display wrapper around it presents.
fn presented<'a>(error: &'a (dyn StdError + 'static)) -> &'a (dyn StdError + 'static) {
    match error.downcast_ref::<CompositionError>() {
        Some(composition) if !std::ptr::eq(composition.presented(), composition) => composition.presented(),
        _ => error,
    }
}

fn with_context(record: Diagnostic, context: &ReportContext<'_>) -> Diagnostic {
    if context.trail.is_empty() { record } else { record.with_trail(context.trail.clone()) }
}
