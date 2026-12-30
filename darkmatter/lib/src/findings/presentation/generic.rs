//! The generic presentation of a [`FindingReport`]: each subject's heading,
//! then classified log entries or routine rows, then its
//! skipped checks grouped by reason.

use std::path::PathBuf;

use biscuit_terminal::terminal::Terminal;
use renderable::output::{CommandOutput, OutputOptions};
use renderable::tree::{Document, RenderNode, TreeRenderable};

use super::super::report::{FindingReport, HumanLayout, finding_details, not_checked_text};
use super::super::{Diagnostic, Severity};
use super::{DiagnosticEntry, LinkStyle, dim, glyph_markup, highlighted_page, indented, markup};

/// How far a finding's row sits under its subject heading.
const ROW_INDENT: u32 = 2;
/// How far a finding's details and hint sit under its subject heading.
const DETAIL_INDENT: u32 = 6;

/// A [`FindingReport`] as a render tree, from
/// [`FindingReport::presentation`].
#[derive(Debug, Clone)]
pub struct FindingPresentation<'a> {
    report: &'a FindingReport,
    launch_dir: Option<PathBuf>,
    summary: Option<String>,
    timestamps: bool,
}

impl FindingReport {
    /// The report's generic presentation, with paths as recorded until
    /// [`FindingPresentation::with_launch_dir`] gives them a base.
    pub fn presentation(&self) -> FindingPresentation<'_> {
        FindingPresentation { report: self, launch_dir: None, summary: None, timestamps: false }
    }
}

impl FindingPresentation<'_> {
    /// Paths under `launch_dir`, captured by the caller, are shown relative to
    /// it, as [`FindingReport::render_human`] shows them.
    #[must_use]
    pub fn with_launch_dir(mut self, launch_dir: impl Into<PathBuf>) -> Self {
        self.launch_dir = Some(launch_dir.into());
        self
    }

    /// Ends the presentation with `summary`, a closing tally the caller words
    /// (`Checked notes.md: 1 error, 1 warning`), one blank line after the
    /// last subject.
    #[must_use]
    pub fn with_summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Show observation times on classified terminal entries when enabled.
    #[must_use]
    pub fn with_timestamps(mut self, enabled: bool) -> Self {
        self.timestamps = enabled;
        self
    }

    /// The Markdown and browser document.
    pub fn as_prose(&self) -> Document {
        self.document(LinkStyle::Portable)
    }

    /// The `terminal` and `plain` output for `options`: the report's
    /// [`render_human`](FindingReport::render_human) form, each finding a log
    /// entry, then the summary one blank line after the last subject.
    pub fn render_terminal(&self, options: &OutputOptions) -> Option<String> {
        let term = Terminal::from_output_options(options);
        let layout = HumanLayout { width: options.width.as_columns(), launch_dir: self.launch_dir.clone() };
        let mut rendered = self.report.render_human_with_timestamps(&term, &layout, self.timestamps);
        if let Some(summary) = &self.summary {
            if !rendered.is_empty() {
                rendered.push_str("\n\n");
            }
            rendered.push_str(summary);
        }
        Some(rendered)
    }

    fn document(&self, links: LinkStyle) -> Document {
        let mut sections: Vec<Vec<RenderNode>> = self
            .report
            .subject_findings()
            .into_iter()
            .map(|group| {
                let mut blocks = vec![RenderNode::paragraph(vec![RenderNode::strong(vec![RenderNode::text(
                    group.subject.heading(),
                )])])];
                for diagnostic in group.findings {
                    blocks.extend(self.finding_blocks(diagnostic, links));
                }
                for (reason, checks) in &group.not_checked {
                    blocks.push(row(Severity::Info, &not_checked_text(reason, checks), links));
                }
                blocks
            })
            .collect();
        if let Some(summary) = &self.summary {
            sections.push(vec![RenderNode::paragraph(vec![RenderNode::text(summary.clone())])]);
        }
        Document::new(links.root(sections))
    }

    fn finding_blocks(&self, diagnostic: &Diagnostic, links: LinkStyle) -> Vec<RenderNode> {
        if let Some(occurrence) = diagnostic.event.occurrence() {
            return crate::user_events::presentation::LogEntry::new(occurrence, self.launch_dir.as_deref())
                .render_tree().children().to_vec();
        }
        let mut blocks = vec![row(diagnostic.severity, diagnostic.display.message.as_ref().unwrap_or(&diagnostic.message), links)];
        for detail in finding_details(self.launch_dir.as_deref(), diagnostic) {
            blocks.push(detail_block(vec![RenderNode::text(detail)], links));
        }
        blocks.extend(DiagnosticEntry::new(diagnostic, self.launch_dir.as_deref()).portable_excerpt());
        if let Some(hint) = &diagnostic.hint {
            let mut children = dim("hint:");
            children.push(RenderNode::text(format!(" {hint}")));
            blocks.push(detail_block(children, links));
        }
        blocks
    }
}

impl CommandOutput for FindingPresentation<'_> {
    /// The data form is the report's records, in report order.
    type Data = Vec<Diagnostic>;

    fn as_prose(&self) -> Document {
        FindingPresentation::as_prose(self)
    }

    fn as_data(&self) -> Vec<Diagnostic> {
        self.report.diagnostics().into_iter().cloned().collect()
    }

    fn render_terminal(&self, options: &OutputOptions) -> Option<String> {
        FindingPresentation::render_terminal(self, options)
    }

    fn render_html(&self, options: &OutputOptions) -> Option<String> {
        highlighted_page(&self.as_prose(), options)
    }
}

/// A finding's glyph and its literal `text`.
fn row(severity: Severity, text: &str, links: LinkStyle) -> RenderNode {
    let mut children = markup(glyph_markup(severity));
    children.push(RenderNode::text(format!(" {text}")));
    let mut row = RenderNode::paragraph(children);
    if links == LinkStyle::Terminal {
        row.attrs.set_layout(&indented(ROW_INDENT));
    }
    row
}

fn detail_block(children: Vec<RenderNode>, links: LinkStyle) -> RenderNode {
    let mut block = RenderNode::paragraph(children);
    if links == LinkStyle::Terminal {
        block.attrs.set_layout(&indented(DETAIL_INDENT));
    }
    block
}
