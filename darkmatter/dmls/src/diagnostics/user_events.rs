//! The classified projection of passive expression evidence.

use std::num::NonZeroUsize;

use darkmatter::findings::{Diagnostic as Finding, DiagnosticDisplay, DiagnosticSource, Severity};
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
    let excerpt = location.column.and_then(|column| ctx.excerpt_at(range, column.get()));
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
    ).with_source(DiagnosticSource {
        // A range start the source map cannot place proves no column.
        line: Some(range.start.line as usize + 1),
        column: location.column.map(NonZeroUsize::get),
        ..DiagnosticSource::file_only(Some(ctx.path.to_path_buf()))
    }).with_excerpt(excerpt).with_event_occurrence(occurrence);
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::Arc;

    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::interpolation::{UndefinedValue, ValueSite};
    use darkmatter::user_events::presentation::LogEntry;
    use darkmatter::user_events::source::ExcerptTarget;
    use lsp_types::{Diagnostic, InitializeParams, Position, Range, Uri};

    use crate::config::DmlsConfig;
    use crate::graph::WorkspaceGraph;
    use crate::capabilities::ClientProfile;
    use crate::providers::DocumentContext;
    use crate::source_map::PositionEncoding;
    use crate::workspace::documents::DocumentStore;

    /// The occurrence a passive `nmae` read captures from the open snapshot
    /// of `uri` in `store`.
    fn capture(store: &DocumentStore, uri: &Uri) -> EventOccurrence {
        let path = crate::context::test_support::abs("/w/doc.md");
        let open = store.get(uri).expect("an open document");
        let config = DmlsConfig::default();
        let resolution = crate::context::test_support::resolution_for(&path);
        let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
        let profile = ClientProfile::from_initialize(&InitializeParams::default(), PositionEncoding::Utf8);
        let ctx = DocumentContext {
            events: Some(open.events()),
            uri,
            path: &path,
            text: open.text(),
            source_map: open.source_map().as_ref(),
            graph: &graph,
            doc_id: None,
            config: &config,
            profile: &profile,
            overlay: None,
            resolution: &resolution,
            host: None,
        };
        let line = open.text().lines().position(|line| line.contains("{{ nmae }}")).expect("the read") as u32;
        let range = Range::new(Position::new(line, 9), Position::new(line, 13));
        let published = super::attach(&ctx, range, Diagnostic { range, message: "undeclared".into(), ..Default::default() }, UndefinedValue {
            name: "nmae".into(), suggestion: None, member: None, declared_type: None,
            site: ValueSite::Interpolation, consequence: None, certain: false,
        });
        ctx.occurrence_for(&published.data.expect("event data")["user_event"]).expect("the snapshot holds its occurrence")
    }

    fn document(before: &str, after: &str) -> String {
        format!("---\nname: Ada\n---\n{before} one.\n{before} two.\nHello {{{{ nmae }}}}\n{after} one.\n{after} two.\n")
    }

    #[test]
    fn a_replaced_buffer_leaves_the_old_snapshot_occurrence_its_own_text() {
        let uri: Uri = "file:///w/doc.md".parse().unwrap();
        let mut store = DocumentStore::new(PositionEncoding::Utf8);
        store.open(uri.clone(), 1, document("Before", "After"));
        let old = capture(&store, &uri);
        let site = old.source_for(ExcerptTarget::Primary).expect("an anchored snapshot site");
        assert!(
            std::ptr::eq(site.source().as_ptr(), store.get(&uri).unwrap().text().as_ptr()),
            "the site shares the snapshot's text instead of copying it"
        );
        let shown = LogEntry::new(&old, None).plain();
        assert!(shown.contains("┃   Before one.\n┃   Before two.\n┃ ▶ Hello {{ nmae }}"), "{shown}");
        assert!(shown.contains("┃   After one.\n┃   After two."), "{shown}");
        assert!(!shown.contains("name: Ada"), "a body finding shows no frontmatter:\n{shown}");

        store.change(&uri, 2, document("Fresh", "Later")).unwrap();
        assert_eq!(LogEntry::new(&old, None).plain(), shown, "the old occurrence keeps the text it captured");
        let replaced = LogEntry::new(&capture(&store, &uri), None).plain();
        assert!(replaced.contains("┃   Fresh two.\n┃ ▶ Hello {{ nmae }}") && replaced.contains("Later one."), "{replaced}");
        assert!(!replaced.contains("Before") && !replaced.contains("After"), "{replaced}");
    }

    #[test]
    fn a_context_without_a_snapshot_store_keeps_the_one_line_excerpt() {
        let path = PathBuf::from("/w/doc.md");
        let text = document("Before", "After");
        let uri: Uri = "file:///w/doc.md".parse().unwrap();
        let source_map = crate::source_map::SourceMap::new(uri.clone(), 1, PositionEncoding::Utf8, Arc::from(text.as_str()));
        let config = DmlsConfig::default();
        let resolution = crate::context::test_support::resolution_for(&path);
        let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
        let profile = ClientProfile::from_initialize(&InitializeParams::default(), PositionEncoding::Utf8);
        let ctx = DocumentContext {
            events: None, uri: &uri, path: &path, text: &text, source_map: &source_map, graph: &graph, doc_id: None,
            config: &config, profile: &profile, overlay: None, resolution: &resolution, host: None,
        };
        let range = Range::new(Position::new(5, 9), Position::new(5, 13));
        let excerpt = ctx.excerpt_at(range, 10).expect("the authored line");
        assert_eq!(excerpt.text(), "Hello {{ nmae }}");
        assert!(excerpt.site().is_none(), "borrowed text is not copied to make a site");
    }
}
