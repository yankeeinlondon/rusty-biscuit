//! Preserve the editor's diagnostic envelope while attaching the typed
//! document occurrence at the outcome that produced it.

use darkmatter::findings::{Diagnostic as Finding, DiagnosticRelated, DiagnosticSource, Severity};
use lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString};
use serde_json::Value;

use crate::providers::DocumentContext;

pub(crate) fn attach(ctx: &DocumentContext, diagnostic: Diagnostic, code: &str, detail: Value) -> Diagnostic {
    project(ctx, diagnostic, |finding| darkmatter::user_events::document::attach(finding, code, detail, false))
}

/// A call to a name the function catalog does not declare, with the
/// library's own typed facts.
pub(crate) fn unknown_function(ctx: &DocumentContext, diagnostic: Diagnostic, name: &str) -> Diagnostic {
    let error = darkmatter::markdown::compose::expression::ExpressionError::UnknownFunction { name: name.to_string() };
    project(ctx, diagnostic, |finding| darkmatter::markdown::compose::report_diagnostics::document_events::expression(finding, &error, false))
}

/// A read of a global the selected host declares unavailable here, with the
/// library's own typed facts.
pub(crate) fn unavailable_global(
    ctx: &DocumentContext,
    diagnostic: Diagnostic,
    read: darkmatter::markdown::compose::expression::binding::UnavailableBinding,
) -> Diagnostic {
    use darkmatter::markdown::compose::expression::{ExpressionError, binding::BindingError};
    let error = ExpressionError::Binding(Box::new(BindingError::Unavailable(Box::new(read))));
    project(ctx, diagnostic, |finding| darkmatter::markdown::compose::report_diagnostics::document_events::expression(finding, &error, false))
}

/// A lifecycle grammar refusal, with the library's own typed facts.
pub(crate) fn lifecycle(
    ctx: &DocumentContext,
    diagnostic: Diagnostic,
    error: &darkmatter::lifecycle::error::LifecycleError,
) -> Diagnostic {
    project(ctx, diagnostic, |finding| darkmatter::user_events::execution::lifecycle_error(finding, error))
}

pub(crate) fn problem(
    ctx: &DocumentContext,
    diagnostic: Diagnostic,
    problem: &simplified_schema::ValidationProblem,
    certain: bool,
) -> Diagnostic {
    project(ctx, diagnostic, |finding| darkmatter::user_events::document_schema::validation_problem(finding, problem, certain))
}

pub(crate) fn schema(ctx: &DocumentContext, diagnostic: Diagnostic, error: &simplified_schema::SchemaError) -> Diagnostic {
    project(ctx, diagnostic, |finding| darkmatter::user_events::document_schema::schema_error(finding, error, false))
}

pub(crate) fn project(ctx: &DocumentContext, mut diagnostic: Diagnostic, project: impl FnOnce(&mut Finding)) -> Diagnostic {
    let range = diagnostic.range;
    let code = match &diagnostic.code {
        Some(NumberOrString::String(code)) => code.as_str(),
        _ => return diagnostic,
    };
    let column = ctx.source_map.lsp_to_byte(range.start).map(|offset| {
        let start = ctx.text[..offset].rfind(['\n', '\r']).map_or(0, |at| at + 1);
        ctx.text[start..offset].chars().count() + 1
    });
    let severity = match diagnostic.severity {
        Some(DiagnosticSeverity::ERROR) => Severity::Error,
        Some(DiagnosticSeverity::WARNING) => Severity::Warning,
        _ => Severity::Info,
    };
    // A range start the source map cannot place proves a line and no column.
    let line = range.start.line as usize + 1;
    let source = match column {
        Some(column) => DiagnosticSource::at(Some(ctx.path.to_path_buf()), line, column),
        None => DiagnosticSource { line: Some(line), ..DiagnosticSource::file_only(Some(ctx.path.to_path_buf())) },
    };
    let mut finding = Finding::projected(code, severity, diagnostic.message.clone(), None).with_source(source);
    finding.display.excerpt = column.and_then(|column| ctx.excerpt_at(range, column));
    finding.related = diagnostic.related_information.iter().flatten().filter_map(|related| {
        let file = crate::workspace::uri_to_file_path(&related.location.uri)?;
        let at = related.location.range.start;
        // Other-file positions may use UTF-8 or UTF-16 units. Without that
        // source's text only the proven line belongs in the event record.
        let local = biscuit_file::PathIdentity::new(&file) == biscuit_file::PathIdentity::new(ctx.path);
        let related_column = if local {
            ctx.source_map.lsp_to_byte(at).map(|offset| {
                let start = ctx.text[..offset].rfind(['\n', '\r']).map_or(0, |at| at + 1);
                ctx.text[start..offset].chars().count() + 1
            })
        } else { None };
        Some(DiagnosticRelated {
            message: related.message.clone(),
            source: DiagnosticSource {
                file: Some(file),
                line: (local || related.location.range != lsp_types::Range::default()).then_some(at.line as usize + 1),
                column: related_column,
                section: None, inserted: false,
            },
        })
    }).collect();
    if let Some(data) = &diagnostic.data {
        finding.expected_type = data.get("expected_type").and_then(Value::as_str).map(str::to_string);
        finding.actual_type = data.get("actual_type").and_then(Value::as_str).map(str::to_string);
    }
    project(&mut finding);
    let Some(occurrence) = finding.event.occurrence() else { return diagnostic; };
    let key = serde_json::to_string(&(&diagnostic.code, range, occurrence.facts().detail(), &finding.related))
        .expect("typed document event identity serializes");
    let occurrence = ctx.user_event(key, || occurrence.clone());
    let data = diagnostic.data.get_or_insert_with(|| serde_json::json!({}));
    if let Some(data) = data.as_object_mut() {
        data.insert("user_event".to_string(), serde_json::to_value(occurrence.finished().as_ref()).expect("admitted document event"));
    }
    diagnostic
}

/// `diagnostic` carrying `record`'s finished event, attributed to `dmls`.
pub(crate) fn record(mut diagnostic: Diagnostic, record: &Finding) -> Diagnostic {
    if let Some(event) = record.event.occurrence().map(|occurrence| occurrence.with_app(darkmatter::user_events::EventApp::Dmls).finished()) {
        let data = diagnostic.data.get_or_insert_with(|| serde_json::json!({}));
        if let Some(data) = data.as_object_mut() {
            data.insert("user_event".to_string(), serde_json::to_value(event.as_ref()).expect("admitted document event"));
        }
    }
    diagnostic
}
