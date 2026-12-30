//! The terminal and data-output report of a failed `::map` /
//! `::filter` collection.
//!
//! The library's own block names the code and the iteration path but not the
//! authored location. [`CollectionFailure`] adds the file and the authored
//! line to the terminal block; its report records are the library's
//! ([`error_diagnostics`]), whose captured source the block shows, so the
//! terminal and the report name one place.

use biscuit_terminal::components::prose::{InlineProse, Prose};
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::errors::{BlockError, ErrorHeader, StatusBlockExt};
use biscuit_terminal::terminal::Terminal;
use darkmatter::markdown::compose::collection_blocks::CollectionError;
use darkmatter::markdown::compose::expression::Diagnostic;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::findings::SourceExcerpt;
use darkmatter::markdown::{MarkdownError, SourceRef};
use renderable::tree::RenderNode;

/// A collection failure with everything its sinks print.
#[derive(Debug)]
pub struct CollectionFailure {
    error: CollectionError,
    diagnostics: Vec<Diagnostic>,
}

impl CollectionFailure {
    /// Wraps `error`, deriving its diagnostic record.
    pub fn new(error: CollectionError) -> Self {
        let diagnostics = error_diagnostics(&MarkdownError::Collection(Box::new(error.clone())));
        Self { error, diagnostics }
    }

    /// The data-output records.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}

impl std::fmt::Display for CollectionFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Collection error: {}", self.error)
    }
}

impl std::error::Error for CollectionFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl BlockError for CollectionFailure {
    fn status_block(&self, _term: &Terminal) -> StatusBlock {
        let paragraph = |markup: &str| RenderNode::paragraph(InlineProse::new(markup).to_render_nodes());
        let mut body = vec![paragraph(&Prose::escape_text_outside_code_spans(&self.error.to_string()))];
        if let Some(site) = self.error.site()
            && let SourceRef::OnDiskSpan { context, .. } | SourceRef::OnDisk(context) = site.source.as_ref()
            && context.display != std::path::Path::new("unknown")
        {
            body.push(paragraph("Defined in:"));
            body.push(paragraph(context.linked_path_prose().content()));
            if let Some(excerpt) = self.diagnostics.first().and_then(SourceExcerpt::of_diagnostic) {
                body.extend(excerpt.portable_nodes());
            }
        }
        let path = self.error.iteration_path();
        if !path.is_empty() {
            body.push(paragraph(&format!("Iteration path: {}", Prose::escape_text_outside_code_spans(&path.to_string()))));
        }
        StatusBlock::new(StatusState::Error)
            .error_header(ErrorHeader::new("CollectionError", self.error.code()))
            .with_code_renderer(SourceExcerpt::code_renderer())
            .body_nodes(body)
    }
}

#[cfg(test)]
mod tests {
    use darkmatter::markdown::Markdown;
    use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};
    use renderable::browser::BrowserRenderable;

    use super::*;

    /// The block's HTML is a fragment with no stylesheet, so its excerpt has
    /// to bring the panel its syntax colors need.
    #[test]
    fn the_html_block_draws_its_excerpt_on_a_panel() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, "---\nitems: 3\n---\n\n::map items as item\n{{ item }}\n::end-map\n").unwrap();
        let options = ComposeOptions::default().with_source_file(path.clone());
        let request = ComposeRequest::prepare(options, &RequestSnapshot::new(dir.path())).unwrap();
        let error = match Markdown::try_from(path.as_path()).unwrap().compose_with(&request) {
            Err(MarkdownError::Collection(error)) => *error,
            other => panic!("a collection failure, not {other:?}"),
        };
        let html = CollectionFailure::new(error).status_block(&Terminal::new_optimistic(80)).render_html_fragment().render();
        assert!(html.contains("<div class=\"code-block code-block--excerpt\" style=\"background-color: #"), "{html}");
    }
}
