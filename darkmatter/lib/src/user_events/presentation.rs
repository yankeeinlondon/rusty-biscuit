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
use renderable::tree::{MarkdownRenderOptions, NodeKind, RenderNode, TreeRenderable, render_markdown_node};
use renderable::{OutputOptions, TerminalProfile, Width};
use serde::{Serialize, Serializer};

use super::catalog::EventOccurrence;
use super::source::CapturedSite;
use super::template::PlanBlock;
use super::{EventSeverity, UserEvent};
use crate::findings::presentation::PlacedExcerpt;
use crate::findings::{Diagnostic, DiagnosticEntry, DiagnosticRelated, DiagnosticSource, Severity};

/// A finished event and the display evidence captured by its producer.
///
/// Rendering never reads a source file or evaluates the document. Timestamp
/// display changes only the header; serialization is the existing event record.
#[derive(Debug, Clone)]
pub struct LogEntry {
    event: Arc<UserEvent>,
    body: Vec<BodyPart>,
    evidence: DiagnosticEntry,
    timestamps: bool,
    time_offset: Option<FixedOffset>,
    layout: Layout,
}

/// One step of the entry body, in the order the template wrote it.
#[derive(Debug, Clone)]
enum BodyPart {
    Prose(Vec<RenderNode>),
    Excerpt(PlacedExcerpt),
}

impl LogEntry {
    /// Reuse the occurrence's prepared message and captured authored evidence.
    ///
    /// A template's presentation plan supplies the body: its prose, and each
    /// placed excerpt cut from the occurrence's captured site. Nothing else
    /// shows source text: an entry whose template places no excerpt keeps
    /// only its location links, and a location a placement links is not
    /// linked again in the evidence below.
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
        let mut evidence = DiagnosticEntry::new(&diagnostic, launch_dir).without_excerpt();
        let body = match event.plan() {
            Some(plan) => {
                let mut linked: Vec<Arc<CapturedSite>> = Vec::new();
                let mut body = Vec::new();
                for block in &plan.blocks {
                    match block {
                        PlanBlock::Prose(nodes) => {
                            body.push(BodyPart::Prose(nodes.iter().filter(|node| !is_blank_paragraph(node)).cloned().collect()));
                        }
                        PlanBlock::Excerpt { target, context } => {
                            let Some(site) = occurrence.source_for(*target) else { continue };
                            let first = !linked.iter().any(|shown| Arc::ptr_eq(shown, &site) || **shown == *site);
                            let proving = || diagnostic.source.iter()
                                .chain(diagnostic.related.iter().map(|related| &related.source))
                                .filter(|source| site.proves(source.file.as_deref(), source.line));
                            let proven = proving().find(|source| source.column.is_some()).or_else(|| proving().next());
                            body.push(BodyPart::Excerpt(PlacedExcerpt::new(&site, *context, launch_dir, first, proven)));
                            if first { linked.push(site); }
                        }
                    }
                }
                if !linked.is_empty() {
                    let shown = |source: &DiagnosticSource| linked.iter().any(|site| site.proves(source.file.as_deref(), source.line));
                    if diagnostic.source.as_ref().is_some_and(|source| !source.inserted && shown(source)) {
                        evidence = evidence.without_location();
                    }
                    for (index, related) in diagnostic.related.iter().enumerate() {
                        if shown(&related.source) { evidence = evidence.without_related_location(index); }
                    }
                }
                body
            }
            // A fallback record's text is literal: it never passes a Markdown parser.
            None => vec![BodyPart::Prose(vec![literal_paragraph(event.message())])],
        };
        Self {
            event, body, evidence,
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
        let body_width = width.map(|columns| columns.saturating_sub(2).max(1) as usize);
        let mut body = Vec::new();
        for part in &self.body {
            match part {
                BodyPart::Prose(nodes) => body.extend(nodes.iter().cloned()),
                BodyPart::Excerpt(excerpt) => body.push(excerpt.node(body_width, portable)),
            }
        }
        body.extend(self.evidence.evidence_nodes(body_width, portable));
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

/// A paragraph left empty by a value or block that evaluated to nothing;
/// the Markdown `message` drops it, so the human views do too.
fn is_blank_paragraph(node: &RenderNode) -> bool {
    matches!(&node.kind, NodeKind::Paragraph { children } if children.iter().all(|child| match &child.kind {
        NodeKind::Text { value } => value.trim().is_empty(),
        NodeKind::SoftBreak | NodeKind::HardBreak => true,
        _ => false,
    }))
}

fn literal_paragraph(text: &str) -> RenderNode {
    let mut children = Vec::new();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 { children.push(RenderNode::hard_break()); }
        children.push(RenderNode::text(line));
    }
    RenderNode::paragraph(children)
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
