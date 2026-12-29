//! One classified occurrence projected to human, editor, and machine views.

use std::any::Any;
use std::path::Path;
use std::sync::Arc;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::layout::Layout;
use biscuit_terminal::utils::color::{Color, Tailwind};
use chrono::{FixedOffset, Local};
use renderable::browser::BrowserRenderable;
use renderable::browser::fragment::{BrowserFragment, Ready};
use renderable::tree::{MarkdownRenderOptions, NodeKind, RenderNode, TreeRenderable, render_markdown_node};
use serde::{Serialize, Serializer};

use super::catalog::EventOccurrence;
use super::source::CapturedSite;
use super::template::PlanBlock;
use super::{EventSeverity, UserEvent};
use crate::findings::presentation::{PlacedExcerpt, entry_frame, entry_layout, plain_terminal, render_frame};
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
                            let proven = diagnostic.source.iter()
                                .chain(diagnostic.related.iter().map(|related| &related.source))
                                .find(|source| site.proves(source.file.as_deref(), source.line));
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
            layout: entry_layout(),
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

    /// The entry for `term`, or for Markdown and HTML without one.
    fn frame(&self, term: Option<&Terminal>) -> StatusBlock {
        let portable = term.is_none();
        let (state, severity) = match self.event.severity() {
            EventSeverity::Error => (StatusState::Error, "Error"),
            EventSeverity::Warn => (StatusState::Warning, "Warning"),
            EventSeverity::Info => (StatusState::Info, "Info"),
            EventSeverity::Debug => (StatusState::Info, "Debug"),
        };
        let mut body = Vec::new();
        for part in &self.body {
            match part {
                BodyPart::Prose(nodes) => body.extend(nodes.iter().cloned()),
                BodyPart::Excerpt(excerpt) => body.extend(excerpt.nodes(portable)),
            }
        }
        body.extend(self.evidence.evidence_nodes(portable));
        let title = format!("{severity}: {}", self.event.title());
        let timestamp = self.timestamps.then(|| {
            let at = self.event.facts().at;
            match self.time_offset {
                Some(offset) => at.with_timezone(&offset).format("%H:%M:%S %:z").to_string(),
                None => at.with_timezone(&Local).format("%H:%M:%S %:z").to_string(),
            }
        });
        let block = entry_frame(state, title, self.event.facts().classification.as_str(), body, timestamp, &self.layout, term);
        match self.event.severity() {
            EventSeverity::Debug => block.border_color(Color::Tailwind(Tailwind::Gray500)),
            _ => block,
        }
    }

    /// A plain editor view, with no terminal control sequences or active markup.
    pub fn plain(&self) -> String {
        self.render(&plain_terminal())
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
    fn render_tree(&self) -> RenderNode { self.frame(None).render_tree() }
}

impl TerminalRenderable for LogEntry {
    fn render(&self, term: &Terminal) -> String {
        render_frame(&self.frame(Some(term)), term)
    }
    fn layout(&self) -> &Layout { &self.layout }
    fn layout_mut(&mut self) -> &mut Layout { &mut self.layout }
    fn is_block_level(&self) -> bool { true }
    fn as_any(&self) -> &dyn Any { self }
    fn render_tree_node(&self) -> Option<RenderNode> { Some(self.render_tree()) }
}

impl BrowserRenderable for LogEntry {
    fn render_html_fragment(&self) -> BrowserFragment<Ready> { self.frame(None).render_html_fragment() }
    fn as_any(&self) -> &dyn Any { self }
}
