//! Diagnostics for a whole YAML document (`.yaml`, `.yml`), projected from
//! the library's judgment of it against the schema it selects
//! ([`YamlDocumentOverlay`]).
//!
//! - A document that does not load gets one located parse error and nothing
//!   else: no schema is judged. It is the loader's `dm.frontmatter.yaml_parse`
//!   (a repeated key ranged at the repetition, its first spelling as related
//!   information), unless a schema envelope claims the text and reports the
//!   failure itself (under its own `dm.schema.*` code).
//! - A `kind` that cannot select a definition (claimed twice, reserved by a
//!   failed definition, or unavailable) is one `dm.schema.prepare` error on
//!   the `kind` value, with the definitions involved as related information.
//!   A root `$schema` that does not resolve is ranged and related exactly as
//!   in Markdown frontmatter: on the `$schema` value, with a failure inside a
//!   referenced definition as related information in that file.
//! - A callable catalog (`kind: expression-schema` / `mutation-schema`) whose
//!   callable semantics fail is one `dm.schema.callable_catalog` error per
//!   failure, ranged where the library located it, with each location the
//!   failure involves (an earlier declaration, a built-in function) as
//!   related information. The kind keeps its claim: no root `$schema`
//!   fallback is judged.
//! - A list document (`kind: list`, or a registered host's list kind) adds
//!   one error per structural list finding, under its `dm.list.*` code,
//!   ranged at the token the library located (a refused key's key, the
//!   mapping that lacks a missing value, otherwise the value). The report
//!   no longer holds a generic problem at the same pointer.
//! - Each problem of the selected schema's report is coded and ranged as a
//!   frontmatter problem is (a missing key ranges its parent mapping, an
//!   unknown key the key, a value problem the value), except that a missing
//!   required key is always an error, and a kind check
//!   (`dm.schema.kind_check`) is ranged where the library located it.
//! - A namespace's category failure (a kind check carrying the typed
//!   category error) is published under its registered `schema/*` event
//!   code, like every diagnostic carrying an event. It is ranged at the
//!   entry or annotation this document wrote, or, for an annotation an
//!   imported file wrote, at this document's `categories:` list with the
//!   annotation as related information. Its
//!   event is located at the failure's own site (the annotation, whichever
//!   file wrote it), with the failure's other sites as related.
//!
//! The selected schema is the only judge of the document's shape. Only a
//! claimed schema kind makes a document a schema document, so a root
//! `$schema` with no such `kind` never adds envelope findings: its other
//! fields are data. Beside the report, a `kind: schema` / `kind: yaml-schema`
//! document keeps the findings of reading its declarations (as its selected
//! definition accepted it, never admitted again), and each problem is
//! published once:
//!
//! - a definition problem is the report's: the document's own reading, which
//!   cannot interpret a shape the definition rejects, is not published
//!   beside it ([`reports_definition_problems`]);
//! - once that reading has reported any other error, which locates the
//!   offending token, the report's coarser meta-type problem for the same
//!   text is not repeated;
//! - a schema document's own parse or named-type failure (ranged at the
//!   reference, with its declarations as related information) stands in for
//!   the `schema` / `yaml-schema` kind check reporting the same failure;
//! - a schema-trigger file's strict envelope error is published only while no
//!   definition has judged the document; once one has, its report (with the
//!   `schema-trigger` kind check located on the offending node) is the only
//!   verdict.

use std::sync::Arc;

use biscuit_file::PathIdentity;
use darkmatter::findings::{DiagnosticRelated, DiagnosticSource};
use darkmatter::markdown::schemas::{CALLABLE_CATALOG_CODE, ValidationReport, YamlValidation};
use lsp_types::{Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Location, Range};
use simplified_schema::errors::CatalogRelated;
use simplified_schema::yaml_documents::duplicate_key;
use simplified_schema::{
    CategorySite, KindSelectionCause, NamespaceCategoryError, NamespaceCategoryReason, SchemaError, ValidationEvidence,
    ValidationProblem, ValidationProblemCode,
};

use crate::diagnostics::codes::{code, source};
use crate::diagnostics::frontmatter::{
    ProblemGrading, diagnostic, is_meta_type_problem, position_range, problem_message, schema_advisory_diagnostics,
    schema_prepare_diagnostic, schema_problem_data, schema_problem_diagnostics,
};
use crate::overlay::{SuggestionState, YamlDocumentOutcome, YamlDocumentOverlay};
use crate::providers::DocumentContext;
use crate::source_map::SourceMap;
use crate::workspace::file_path_to_uri;

/// Appends the diagnostics of the YAML document in `ctx` to `out`.
pub(crate) fn diagnostics(ctx: &DocumentContext, yaml: &YamlDocumentOverlay, out: &mut Vec<Diagnostic>) {
    let Some(overlay) = ctx.overlay else {
        return;
    };
    crate::diagnostics::observed::sequence_diagnostics(ctx, &yaml.sequence_findings, out);
    match &yaml.outcome {
        // A schema envelope that claims the text reports its own parse
        // failure, under the code its clients already key on.
        YamlDocumentOutcome::LoadFailed(_) if envelope_error(&overlay.suggestions) => {}
        YamlDocumentOutcome::LoadFailed(error) => out.push(load_diagnostic(ctx, error)),
        YamlDocumentOutcome::Unvalidated | YamlDocumentOutcome::Pending | YamlDocumentOutcome::NoSchema => {}
        YamlDocumentOutcome::Failed(error) => match &**error {
            SchemaError::KindSelection { cause, .. } => out.push(selection_diagnostic(ctx, error, cause)),
            SchemaError::CallableCatalog { message, span, related, .. } => {
                out.push(catalog_diagnostic(ctx, yaml, message, span.clone(), related));
            }
            _ => schema_prepare_diagnostic(ctx, overlay.ast.as_deref(), error, out),
        },
        YamlDocumentOutcome::Validated(validation) => {
            let (Some(ast), Some(bundle)) = (overlay.ast.as_deref(), overlay.bundle()) else {
                return;
            };
            schema_advisory_diagnostics(ctx, ast, bundle, out);
            let standalone_reported = overlay.standalone_resolution.is_some()
                || matches!(&overlay.suggestions, SuggestionState::Standalone { error: Some(_), .. });
            let envelope_reported = !reports_definition_problems(yaml)
                && matches!(
                    &overlay.suggestions,
                    SuggestionState::Standalone { error: Some(_), .. }
                        | SuggestionState::TriggerError(_)
                        | SuggestionState::TriggerWarning(_)
                );
            let report = reported_problems(&validation.report, envelope_reported, standalone_reported);
            let expressions = if overlay.host.is_some() {
                crate::providers::frontmatter::expression_values(ctx)
            } else {
                Vec::new()
            };
            let (categories, problems): (Vec<_>, Vec<_>) =
                report.problems.into_iter().partition(|problem| category_error(problem).is_some());
            let report = ValidationReport { problems, ..report };
            schema_problem_diagnostics(ctx, ast, bundle, &report, &expressions, ProblemGrading::YamlDocument(validation), out);
            out.extend(categories.iter().map(|problem| category_diagnostic(ctx, validation, problem)));
            list_diagnostics(ctx, validation, out);
        }
    }
}

/// A list document's structural findings, each an error under its own
/// `dm.list.*` code, ranged where the library located it.
fn list_diagnostics(ctx: &DocumentContext, validation: &YamlValidation, out: &mut Vec<Diagnostic>) {
    for finding in &validation.list_findings {
        let range = validation
            .list_finding_range(finding)
            .and_then(|span| ctx.source_map.byte_range_to_lsp(span))
            .unwrap_or_default();
        let diagnostic = diagnostic(range, DiagnosticSeverity::ERROR, source::SCHEMA, finding.code().as_str(), finding.message().to_string());
        out.push(super::document_events::project(ctx, diagnostic, |record| {
            darkmatter::user_events::document_schema::list_error(record, finding, false);
        }));
    }
}

/// Whether the YAML document's `kind` selected a definition that reported
/// structural problems with the document: neither kind checks (which run
/// only once there are none) nor meta-type problems (a declaration the type
/// grammar rejects, which the envelope locates at its token). The envelope
/// parser of a shipped kind admits the document against that same
/// definition, so its error would repeat them.
pub(crate) fn reports_definition_problems(yaml: &YamlDocumentOverlay) -> bool {
    yaml.kind_route()
        && yaml.validation().is_some_and(|validation| {
            validation
                .report
                .problems
                .iter()
                .any(|problem| problem.code != ValidationProblemCode::KindCheck && !is_meta_type_problem(problem))
        })
}

/// `report` without the problems an envelope diagnostic already reports:
/// the meta-type problems of a published envelope error
/// (`envelope_reported`), and the kind checks of a standalone schema's own
/// failure (`standalone_reported`). An undeclared category is never the
/// envelope's: a namespace envelope does not judge annotations, so that
/// kind check stays.
fn reported_problems(report: &ValidationReport, envelope_reported: bool, standalone_reported: bool) -> ValidationReport {
    let mut report = report.clone();
    report.problems.retain(|problem| {
        let undeclared = category_error(problem)
            .is_some_and(|error| matches!(error.reason, NamespaceCategoryReason::Undeclared { .. }));
        !(envelope_reported && is_meta_type_problem(problem))
            && !(standalone_reported && problem.code == ValidationProblemCode::KindCheck && !undeclared)
    });
    report
}

/// The typed namespace category failure a kind check carries.
fn category_error(problem: &ValidationProblem) -> Option<&NamespaceCategoryError> {
    match &problem.evidence {
        Some(ValidationEvidence::NamespaceCategory(error)) => Some(error),
        _ => None,
    }
}

/// A namespace category failure, published under its registered event code
/// (the `schema/*` event it carries), ranged at its site when this document
/// wrote it, else where the library placed the problem in this document.
/// When the failure's site is in another file (an imported annotation),
/// that site is the related information; otherwise the failure's own
/// related sites are.
fn category_diagnostic(ctx: &DocumentContext, validation: &YamlValidation, problem: &ValidationProblem) -> Diagnostic {
    let error = category_error(problem).expect("a category problem carries its typed error");
    let own_site = PathIdentity::new(&error.site.file) == PathIdentity::new(ctx.path);
    // The site spans the token itself (the annotation, not the whole type
    // string the problem's pointer names) when this document wrote it.
    let own = error.site.position.as_ref().filter(|_| own_site).map(|position| position.span.clone());
    let range = own
        .or_else(|| validation.byte_range(problem))
        .and_then(|span| ctx.source_map.byte_range_to_lsp(span))
        .unwrap_or_default();
    let mut out = diagnostic(range, DiagnosticSeverity::ERROR, source::SCHEMA, code::SCHEMA_KIND_CHECK, problem_message(problem));
    let related: Vec<DiagnosticRelatedInformation> = if own_site {
        error.related.iter().filter_map(|site| category_related(ctx, site, site.related_note())).collect()
    } else {
        category_related(ctx, &error.site, format!("the annotation `{}` is written here", error.site.path)).into_iter().collect()
    };
    out.related_information = (!related.is_empty()).then_some(related);
    out.data = Some(schema_problem_data(problem));
    super::document_events::project(ctx, out, |finding| {
        // The event is placed at the failure's own site, whichever file
        // wrote it, and relates the failure's other sites.
        finding.source = Some(category_source(ctx, &error.site));
        if !own_site {
            finding.display.excerpt = None;
        }
        finding.related = error
            .related
            .iter()
            .map(|site| DiagnosticRelated { message: site.related_note(), source: category_source(ctx, site) })
            .collect();
        darkmatter::user_events::document_schema::validation_problem(finding, problem, false);
    })
}

/// A category site as related information: ranged in this document's
/// buffer, or at its line and the column its line prefix spans in the
/// client's encoding in another file. A compiled-in source is shown in the
/// repository's matching copy of it; without one there is no file to link,
/// and the event's textual location stands alone.
fn category_related(ctx: &DocumentContext, site: &CategorySite, message: String) -> Option<DiagnosticRelatedInformation> {
    let position = site.position.as_ref();
    let (uri, range) = if PathIdentity::new(&site.file) == PathIdentity::new(ctx.path) {
        (ctx.uri.clone(), position.and_then(|position| ctx.source_map.byte_range_to_lsp(position.span.clone())))
    } else {
        // An editor's buffer holds no byte order mark.
        let prefix = position.map(|position| position.line_prefix.trim_start_matches('\u{feff}'));
        let file = ctx.shipped_checkout_copy(&site.file);
        (file_path_to_uri(file.as_deref().unwrap_or(&site.file))?, position_range(position.map(|position| position.line), prefix, ctx.source_map.encoding()))
    };
    Some(DiagnosticRelatedInformation { location: Location::new(uri, range.unwrap_or_default()), message })
}

/// A category site as an event location: its line and character column,
/// a leading byte order mark excluded, as host registration counts it. A
/// compiled-in source is named by the repository's matching copy of it,
/// else by its virtual path.
fn category_source(ctx: &DocumentContext, site: &CategorySite) -> DiagnosticSource {
    let file = Some(ctx.shipped_checkout_copy(&site.file).unwrap_or_else(|| site.file.clone()));
    match &site.position {
        Some(position) => DiagnosticSource::at(file, position.line, position.character_column()),
        None => DiagnosticSource::file_only(file),
    }
}

/// Whether a schema envelope claiming the document reported its own error.
fn envelope_error(suggestions: &SuggestionState) -> bool {
    matches!(suggestions, SuggestionState::Standalone { error: Some(_), .. } | SuggestionState::TriggerError(_))
}

/// The loader's error, ranged at the position it names. A repeated key is
/// ranged at the repetition, with its first spelling as related information.
fn load_diagnostic(ctx: &DocumentContext, error: &SchemaError) -> Diagnostic {
    let (message, span) = match error {
        SchemaError::SchemaDocument { message, span, .. } => (message.clone(), span.clone()),
        other => (other.to_string(), None),
    };
    let range = span.clone().and_then(|span| ctx.source_map.byte_range_to_lsp(span)).unwrap_or_default();
    let mut out = diagnostic(range, DiagnosticSeverity::ERROR, source::FRONTMATTER, code::FM_YAML_PARSE, message);
    // Only the repetition the loader ranged: the same text may fail to load
    // for another reason before any key repeats.
    if let Some(duplicate) = duplicate_key(ctx.text)
        && span.is_some_and(|span| span.start == duplicate.repeated)
        && let Some(first) = ctx.source_map.byte_range_to_lsp(duplicate.first..duplicate.first)
    {
        out.related_information = Some(vec![DiagnosticRelatedInformation {
            location: Location::new(ctx.uri.clone(), first),
            message: "the key is first written here".to_string(),
        }]);
    }
    // The quotation is the YAML parser's words alone, without the loader's
    // lead-in or its note on a repeated key; the loader's own refusal is a
    // rule token.
    let mut detail = serde_json::json!({"reason": "yaml_syntax"});
    match error {
        SchemaError::SchemaDocument { parser_message: Some(quoted), .. } => detail["parser_message"] = quoted.clone().into(),
        _ => {
            let fault = simplified_schema::yaml_documents::yaml_load_fault(ctx.text);
            for (field, value) in fault.map(|fault| fault.facts()).unwrap_or_else(|| vec![("rule", "unreadable".to_string())]) {
                detail[field] = value.into();
            }
        }
    }
    super::document_events::attach(ctx, out, "frontmatter/malformed", detail)
}

/// A callable catalog's failed callable check, ranged where the library
/// located it (else on the `kind` value), with each related location: in
/// this document, in a matching file, or as a textual embedded location.
fn catalog_diagnostic(
    ctx: &DocumentContext,
    yaml: &YamlDocumentOverlay,
    message: &str,
    span: Option<std::ops::Range<usize>>,
    related: &[CatalogRelated],
) -> Diagnostic {
    let range = span
        .and_then(|span| ctx.source_map.byte_range_to_lsp(span))
        .or_else(|| {
            let entry = ctx.overlay?.ast.as_deref()?.entry_by_pointer("/kind")?;
            ctx.source_map.byte_range_to_lsp(entry.value_span.clone())
        })
        .unwrap_or_default();
    let mut out = diagnostic(range, DiagnosticSeverity::ERROR, source::SCHEMA, CALLABLE_CATALOG_CODE, message.to_string());
    let related: Vec<DiagnosticRelatedInformation> = related
        .iter()
        .filter_map(|entry| {
            let (uri, range) = if entry.file == ctx.path {
                let range = entry.span.clone().and_then(|span| ctx.source_map.byte_range_to_lsp(span));
                (ctx.uri.clone(), range)
            } else if let (Some(uri), Some(text)) = (file_path_to_uri(&entry.file), yaml.catalog_sources.get(&entry.file)) {
                let map = SourceMap::new(uri.clone(), 0, ctx.source_map.encoding(), Arc::clone(text));
                let range = entry.span.clone().and_then(|span| map.byte_range_to_lsp(span));
                (uri, range)
            } else {
                let source = darkmatter::markdown::compose::expression::catalog::embedded_catalog_source(&entry.file);
                let position = source.zip(entry.span.as_ref()).map(|(source, span)| {
                    let (line, column) = simplified_schema::line_col_of_offset(source, span.start);
                    format!(":{line}:{column}")
                }).unwrap_or_default();
                out.message.push_str(&format!("\n{} (at {}{position})", entry.message, entry.file.display()));
                return None;
            };
            Some(DiagnosticRelatedInformation {
                location: Location::new(uri, range.unwrap_or_default()),
                message: entry.message.clone(),
            })
        })
        .collect();
    if !related.is_empty() {
        out.related_information = Some(related);
    }
    super::document_events::attach(ctx, out, "schema/malformed", serde_json::json!({"reason": "callable_catalog"}))
}

/// A `kind` that cannot select a definition, on the `kind` value, with each
/// definition file involved as related information.
fn selection_diagnostic(ctx: &DocumentContext, error: &SchemaError, cause: &KindSelectionCause) -> Diagnostic {
    let range = ctx
        .overlay
        .and_then(|overlay| overlay.ast.as_deref())
        .and_then(|ast| ast.entry_by_pointer("/kind"))
        .and_then(|entry| ctx.source_map.byte_range_to_lsp(entry.value_span.clone()))
        .unwrap_or_default();
    let code_value =
        darkmatter::markdown::schemas::slots::codes::slot_prohibition_code(error).unwrap_or(code::SCHEMA_PREPARE);
    let mut out = diagnostic(range, DiagnosticSeverity::ERROR, source::SCHEMA, code_value, error.to_string());
    let (files, message) = match cause {
        KindSelectionCause::Duplicate { files } => (files.clone(), "a definition claiming this kind"),
        KindSelectionCause::Reserved { file, .. } => (vec![file.clone()], "the failed definition claiming this kind"),
        KindSelectionCause::Unavailable { file, .. } => (vec![file.clone()], "a failed definition"),
        KindSelectionCause::RootUnreadable { root, .. } => (vec![root.clone()], "the unreadable schema root"),
    };
    // A compiled-in definition is named by its repository-relative path,
    // which no editor can open.
    let related: Vec<DiagnosticRelatedInformation> = files
        .iter()
        .filter(|file| file.is_absolute())
        .filter_map(|file| {
            Some(DiagnosticRelatedInformation {
                location: Location::new(file_path_to_uri(file)?, Range::default()),
                message: message.to_string(),
            })
        })
        .collect();
    if !related.is_empty() {
        out.related_information = Some(related);
    }
    super::document_events::schema(ctx, out, error)
}
