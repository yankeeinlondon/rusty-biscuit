//! One classified occurrence projected to human, editor, and machine views.

use std::any::Any;
use std::path::Path;
use std::sync::Arc;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::layout::{Edges, Layout};
use biscuit_terminal::utils::color::{Color, Tailwind};
use chrono::{FixedOffset, Local};
use renderable::browser::BrowserRenderable;
use renderable::browser::fragment::{BrowserFragment, Ready};
use renderable::tree::{MarkdownRenderOptions, RenderNode, TreeRenderable, render_markdown_node};
use renderable::{OutputOptions, TerminalProfile, Width};
use serde::{Serialize, Serializer};

use super::catalog::EventOccurrence;
use super::{EventSeverity, UserEvent};
use crate::findings::{Diagnostic, DiagnosticEntry, DiagnosticRelated, DiagnosticSource, Severity};
use crate::markdown::Markdown;

/// A finished event and the display evidence captured by its producer.
///
/// Rendering never reads a source file or evaluates the document. Timestamp
/// display changes only the header; serialization is the existing event record.
#[derive(Debug, Clone)]
pub struct LogEntry {
    event: Arc<UserEvent>,
    body: Vec<RenderNode>,
    evidence: DiagnosticEntry,
    timestamps: bool,
    time_offset: Option<FixedOffset>,
    layout: Layout,
}

impl LogEntry {
    /// Reuse the occurrence's prepared message and captured authored evidence.
    pub fn new(occurrence: &EventOccurrence, launch_dir: Option<&Path>) -> Self {
        let event = occurrence.finished();
        let facts = event.facts();
        let mut diagnostic = Diagnostic::projected(facts.classification.as_str(), Severity::Info, "", None);
        diagnostic.source = facts.location.as_ref().map(source).or_else(|| occurrence.evidence().source.clone());
        diagnostic.related = facts.related.iter().map(|related| DiagnosticRelated {
            source: source(&related.location), message: related.note.clone(),
        }).collect();
        diagnostic.display = occurrence.evidence().clone();
        diagnostic.reference_details = occurrence.evidence().reference_details.clone();
        diagnostic.data_location = occurrence.evidence().data_location.clone();
        diagnostic.trail = occurrence.evidence().trail.clone();
        let iteration = diagnostic.iteration_path();
        if !iteration.is_empty() { diagnostic.notes.push(format!("at {iteration}")); }
        if let Some(source) = diagnostic.source.as_mut() { source.inserted = occurrence.evidence().inserted; }
        // The Markdown writer escaped substituted values as literal text. Parse
        // that finished body, never compose it or run its expressions again.
        let body = crate::markdown::render_tree::to_render_document(&Markdown::from(event.message()))
            .map(|(document, _)| document.root.children().to_vec())
            .unwrap_or_else(|_| vec![RenderNode::paragraph(vec![RenderNode::text(event.message())])]);
        Self {
            event, body, evidence: DiagnosticEntry::new(&diagnostic, launch_dir),
            timestamps: false, time_offset: None,
            layout: Layout { margin: Edges::default(), ..Layout::default() },
        }
    }

    /// Grouped reports already show the inclusion context in their heading.
    pub(crate) fn without_context(mut self) -> Self {
        self.evidence = self.evidence.without_context();
        self
    }

    /// Display the occurrence time in the header without changing its UTC facts.
    #[must_use]
    pub fn with_timestamps(mut self, enabled: bool) -> Self { self.timestamps = enabled; self }

    /// Pin the display offset for deterministic rendering; otherwise use local time.
    #[must_use]
    pub fn with_time_offset(mut self, offset: FixedOffset) -> Self { self.time_offset = Some(offset); self }

    #[allow(missing_docs)]
    pub fn event(&self) -> &Arc<UserEvent> { &self.event }

    fn frame(&self, width: Option<u32>, portable: bool) -> StatusBlock {
        let (state, severity) = match self.event.severity() {
            EventSeverity::Error => (StatusState::Error, "Error"),
            EventSeverity::Warn => (StatusState::Warning, "Warning"),
            EventSeverity::Info => (StatusState::Info, "Info"),
            EventSeverity::Debug => (StatusState::Info, "Debug"),
        };
        let mut body = self.body.clone();
        body.extend(self.evidence.evidence_nodes(width.map(|columns| columns.saturating_sub(2).max(1) as usize), portable));
        let title = format!("{severity}: {} ({})", self.event.title(), self.event.facts().classification);
        let rows = match width {
            Some(width) => biscuit_terminal::utils::word_wrap::word_wrap(title, biscuit_terminal::utils::wrap_policy::WordWrap::BespokeProse(None, vec![' '], None), width.saturating_sub(2).max(1)),
            None => vec![title],
        };
        let mut header = Vec::new();
        for (index, row) in rows.into_iter().enumerate() {
            if index != 0 { header.push(RenderNode::hard_break()); header.push(RenderNode::text("  ")); }
            header.push(RenderNode::text(row));
        }
        let mut block = StatusBlock::new(state).with_rectangle_marker()
            .header_nodes(header)
            .body_nodes(body);
        if self.event.severity() == EventSeverity::Debug {
            block = block.border_color(Color::Tailwind(Tailwind::Gray500));
        }
        if self.timestamps {
            let at = self.event.facts().at;
            let timestamp = match self.time_offset {
                Some(offset) => at.with_timezone(&offset).format("%H:%M:%S %:z").to_string(),
                None => at.with_timezone(&Local).format("%H:%M:%S %:z").to_string(),
            };
            block = block.header_timestamp(timestamp);
        }
        *block.layout_mut() = self.layout.clone();
        block
    }

    /// A plain editor view, with no terminal control sequences or active markup.
    pub fn plain(&self) -> String {
        self.render(&Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain())))
    }

    /// A Markdown editor view of the same structured entry.
    pub fn markdown(&self) -> String {
        render_markdown_node(&self.render_tree(), &MarkdownRenderOptions::default())
            .map(|rendered| rendered.output).unwrap_or_else(|_| self.plain())
    }
}

fn source(location: &super::EventLocation) -> DiagnosticSource {
    DiagnosticSource {
        file: Some(location.file.clone().into()), line: location.line.map(usize::from),
        column: location.column.map(usize::from), section: location.section.clone(), inserted: false,
    }
}

impl Serialize for LogEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> { self.event.serialize(serializer) }
}

impl TreeRenderable for LogEntry {
    fn render_tree(&self) -> RenderNode { self.frame(None, true).render_tree() }
}

impl TerminalRenderable for LogEntry {
    fn render(&self, term: &Terminal) -> String {
        self.frame(term.columns(), false).render(term).trim_end_matches('\n')
            .lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
    }
    fn layout(&self) -> &Layout { &self.layout }
    fn layout_mut(&mut self) -> &mut Layout { &mut self.layout }
    fn is_block_level(&self) -> bool { true }
    fn as_any(&self) -> &dyn Any { self }
    fn render_tree_node(&self) -> Option<RenderNode> { Some(self.render_tree()) }
}

impl BrowserRenderable for LogEntry {
    fn render_html_fragment(&self) -> BrowserFragment<Ready> { self.frame(None, true).render_html_fragment() }
    fn as_any(&self) -> &dyn Any { self }
}
