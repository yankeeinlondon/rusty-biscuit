//! The classified projection of passive expression evidence.

use std::num::NonZeroUsize;

use darkmatter::findings::{Diagnostic as Finding, DiagnosticDisplay, DiagnosticExcerpt, DiagnosticSource, Severity};
use darkmatter::user_events::EventLocation;
use darkmatter::user_events::interpolation::UndefinedValue;
use lsp_types::{Diagnostic, Range};

use crate::providers::DocumentContext;

pub(crate) fn attach(ctx: &DocumentContext, range: Range, mut diagnostic: Diagnostic, detail: UndefinedValue) -> Diagnostic {
    let location = EventLocation {
        file: biscuit_file::to_forward_slash_string(ctx.path),
        line: NonZeroUsize::new(range.start.line as usize + 1),
        column: ctx.source_map.lsp_to_byte(range.start).and_then(|offset| {
            let start = ctx.text[..offset].rfind(['\n', '\r']).map_or(0, |at| at + 1);
            NonZeroUsize::new(ctx.text[start..offset].chars().count() + 1)
        }),
        section: None,
    };
    let excerpt = ctx.source_map.lsp_to_byte(range.start).and_then(|offset| {
        DiagnosticExcerpt::at_offset(
            Some(ctx.path.to_path_buf()), ctx.text, offset,
            range.start.line as usize + 1, location.column?.get(),
        )
    });
    let key = serde_json::to_string(&(&diagnostic.code, range, &detail)).expect("typed event identity serializes");
    let capture = || detail.occurrence(Some(location.clone())).with_evidence(DiagnosticDisplay {
        excerpt: excerpt.clone(), ..Default::default()
    });
    let occurrence = ctx.user_event(key, capture);
    let record = Finding::actionable(
        match &diagnostic.code {
            Some(lsp_types::NumberOrString::String(code)) => code.as_str(),
            _ => "dm.expression.undeclared_property",
        },
        Severity::Warning,
        diagnostic.message.clone(),
        "Check the name or declare the optional value in the document schema.",
    ).with_source(DiagnosticSource::at(
        Some(ctx.path.to_path_buf()), range.start.line as usize + 1,
        location.column.map_or(1, NonZeroUsize::get),
    )).with_excerpt(excerpt).with_event_occurrence(occurrence);
    let data = diagnostic.data.get_or_insert_with(|| serde_json::json!({}));
    let event = record.user_event().expect("attached event");
    data.as_object_mut().expect("expression diagnostic data is an object")
        .insert("user_event".to_string(), serde_json::to_value(event.as_ref()).expect("admitted event"));
    diagnostic
}

/// Switch only the public envelope; internal identities still select code actions.
pub(crate) fn publish(mut diagnostic: Diagnostic) -> Diagnostic {
    if let Some(event) = diagnostic.data.as_ref().and_then(|data| data.get("user_event"))
        && let Some(code) = event.get("code").and_then(serde_json::Value::as_str)
    {
        diagnostic.code = Some(lsp_types::NumberOrString::String(code.to_string()));
    }
    diagnostic
}
