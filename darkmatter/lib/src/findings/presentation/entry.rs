//! One terminal log entry per finding: a [`StatusBlock`] with the rectangle
//! marker, whose title is the record's severity and code and whose body is
//! the record's message, evidence, location with its authored line, related
//! locations, and hint.
//!
//! Every reported document finding in a terminal report is drawn here, so a
//! record reads the same whichever command printed it. Authored text enters
//! the body as literal text nodes: it cannot style the entry, make a link,
//! or reach the terminal as a control sequence. Only the location the
//! application proved becomes a link. See
//! `darkmatter/docs/errors/README.md` for the layout.

use std::any::Any;
use std::path::Path;

use biscuit_terminal::components::prose::InlineProse;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::block_constraint::visible_width;
use biscuit_terminal::utils::layout::{Edges, Layout};
use renderable::output::link_metadata::{LinkMetadata, QueryParams};
use renderable::tree::RenderNode;

use super::super::report::{launch_relative, reference_evidence};
use super::super::{Diagnostic, DiagnosticSource, Severity};
use crate::user_events::source::{CapturedSite, excerpt};

/// The cells a tab advances to, measured from the start of the shown line.
const TAB_STOP: usize = 4;
/// The cells the body bar and its gap take from the entry's width.
const BAR_CELLS: u32 = 2;
/// The fewest cells a clipped excerpt keeps for its text.
const MIN_EXCERPT_CELLS: usize = 8;

/// A finding as one terminal log entry.
///
/// Paths and link destinations are prepared when the entry is built, from the
/// launch directory its caller captured; rendering reads only the terminal it
/// is given. The entry has no outer margins: the report it sits in decides
/// its indentation.
#[derive(Debug, Clone)]
pub struct DiagnosticEntry {
    severity: Severity,
    title: String,
    message: Vec<String>,
    evidence: Vec<String>,
    descriptions: Vec<String>,
    location: Option<EntryLocation>,
    excerpt: Option<PreparedExcerpt>,
    related: Vec<RelatedRow>,
    context: Vec<String>,
    hint: Option<Vec<String>>,
    layout: Layout,
}

#[derive(Debug, Clone)]
struct EntryLocation {
    label: String,
    /// The `file://` URI and its `line`/`column` parameters, for a local
    /// file the record names by an absolute path.
    destination: Option<(String, QueryParams)>,
    portable_destination: Option<(String, QueryParams)>,
}

/// A related location and why it matters; `at` is left out once a placed
/// excerpt already links that site.
#[derive(Debug, Clone)]
struct RelatedRow {
    at: Option<String>,
    message: String,
}

impl RelatedRow {
    fn rows(&self) -> Vec<String> {
        match &self.at {
            Some(at) => visible_rows(&format!("{at}: {}", self.message)),
            None => visible_rows(&self.message),
        }
    }
}

/// An excerpt a user-event template placed: no line-number gutter, every
/// marked line flagged, and the site's location link above it unless an
/// earlier placement of the same site already showed it.
#[derive(Debug, Clone)]
pub(crate) struct PlacedExcerpt {
    location: Option<EntryLocation>,
    lines: Vec<(bool, PreparedExcerpt)>,
}

/// The flag on a marked line of a placed excerpt; other lines keep its width.
const MARKED: &str = "▶ ";
const UNMARKED: &str = "  ";

/// An authored line ready to draw: each shown character's cells, with the
/// caret's cell when the column is proven.
#[derive(Debug, Clone)]
struct PreparedExcerpt {
    line: usize,
    units: Vec<String>,
    caret: Option<usize>,
}

impl DiagnosticEntry {
    /// The entry of `diagnostic`, with paths under `launch_dir` shown relative
    /// to it.
    pub fn new(diagnostic: &Diagnostic, launch_dir: Option<&Path>) -> Self {
        Self::with_labels(diagnostic, launch_dir, &|path| launch_relative(path, launch_dir))
    }

    /// The entry of `diagnostic` whose location label comes from `label`, for
    /// a report that shows paths its own way; `context_shown` says that the
    /// report's heading already names how the problem was reached.
    pub(crate) fn with_labels(
        diagnostic: &Diagnostic,
        launch_dir: Option<&Path>,
        label: &dyn Fn(&Path) -> String,
    ) -> Self {
        let mut evidence = diagnostic.notes.clone();
        evidence.extend(diagnostic.display.notes.iter().cloned());
        evidence.extend(reference_evidence(launch_dir, diagnostic));
        if let Some(failure) = diagnostic.reference_details.as_ref().and_then(|details| details.failure.as_deref()) {
            evidence.push(format!("failure: {failure}"));
        }
        if let Some(data) = &diagnostic.data_location {
            let mut at = label(Path::new(&data.file));
            for coordinate in [data.line, data.column].into_iter().flatten() {
                at.push_str(&format!(":{coordinate}"));
            }
            if let Some(pointer) = &data.pointer {
                at.push_str(&format!(" ({pointer})"));
            }
            evidence.push(format!("data: {at}"));
        }
        let primary = diagnostic.source.as_ref().and_then(|source| location(source, label));
        let excerpt = diagnostic.excerpt().map(|excerpt| PreparedExcerpt::new(excerpt.line(), excerpt.text(), excerpt.caret()));
        let related = diagnostic
            .related
            .iter()
            .map(|related| RelatedRow {
                at: location(&related.source, label).map(|at| at.label),
                message: related.message.clone(),
            })
            .collect();
        let context = inclusion_context(diagnostic, label);
        Self {
            severity: diagnostic.severity,
            title: format!("{} ({})", severity_label(diagnostic.severity), diagnostic.code),
            message: visible_rows(&diagnostic.message),
            evidence: evidence.iter().flat_map(|line| visible_rows(line)).collect(),
            descriptions: diagnostic.display.descriptions.iter().flat_map(|text| visible_rows(text)).collect(),
            location: primary,
            excerpt,
            related,
            context,
            hint: diagnostic.hint.as_deref().map(|hint| visible_rows(&format!("hint: {hint}"))),
            layout: Layout { margin: Edges::default(), ..Layout::default() },
        }
    }

    /// Leaves out the inclusion context, for a report whose group heading
    /// already prints it.
    #[must_use]
    pub(crate) fn without_context(mut self) -> Self {
        self.context.clear();
        self
    }

    /// Leaves out the primary location link, which a placed excerpt of the
    /// same site already shows.
    #[must_use]
    pub(crate) fn without_location(mut self) -> Self {
        self.location = None;
        self
    }

    /// Leaves out the one-line excerpt: a classified entry shows source text
    /// only where its template places it.
    #[must_use]
    pub(crate) fn without_excerpt(mut self) -> Self {
        self.excerpt = None;
        self
    }

    /// Shows related row `index` as its note alone, once a placed excerpt
    /// links its site.
    #[must_use]
    pub(crate) fn without_related_location(mut self, index: usize) -> Self {
        if let Some(row) = self.related.get_mut(index) {
            row.at = None;
        }
        self
    }

    fn state(&self) -> StatusState {
        match self.severity {
            Severity::Error => StatusState::Error,
            Severity::Warning => StatusState::Warning,
            Severity::Info => StatusState::Info,
        }
    }

    /// Evidence shared with classified event entries, excluding the legacy message.
    pub(crate) fn evidence_nodes(&self, width: Option<usize>, portable: bool) -> Vec<RenderNode> {
        self.body_for_target(width, portable).into_iter().skip(1).collect()
    }

    /// The body blocks for a body `width` cells wide (`None`: unlimited).
    fn body(&self, width: Option<usize>) -> Vec<RenderNode> {
        self.body_for_target(width, false)
    }

    fn body_for_target(&self, width: Option<usize>, portable: bool) -> Vec<RenderNode> {
        let mut blocks = vec![rows_block(&self.message)];
        if !self.evidence.is_empty() {
            blocks.push(rows_block(&self.evidence));
        }
        if !self.descriptions.is_empty() {
            let mut descriptions = rows_block(&self.descriptions);
            descriptions.attrs.set_style(&renderable::style::Style {
                emphasis: renderable::style::TextEmphasis {
                    dim: true,
                    italic: true,
                    ..Default::default()
                },
                ..Default::default()
            });
            blocks.push(descriptions);
        }
        if self.location.is_some() || self.excerpt.is_some() {
            let mut children = Vec::new();
            if let Some(location) = &self.location {
                children.push(location.node(portable));
            }
            if let Some(excerpt) = &self.excerpt {
                for row in excerpt.rows(width) {
                    if !children.is_empty() {
                        children.push(RenderNode::hard_break());
                    }
                    let (number, text) = row.split_once('│').expect("excerpt row has a numbered or blank gutter");
                    let mut gutter = RenderNode::span(Vec::new(), vec![RenderNode::text(format!("{number}│"))]);
                    gutter.attrs.set_style(&renderable::style::Style {
                        emphasis: renderable::style::TextEmphasis { dim: true, ..Default::default() },
                        ..Default::default()
                    });
                    children.push(gutter);
                    children.push(RenderNode::text(text));
                }
            }
            blocks.push(RenderNode::paragraph(children));
        }
        if !self.related.is_empty() {
            blocks.push(rows_block(&self.related.iter().flat_map(RelatedRow::rows).collect::<Vec<_>>()));
        }
        if !self.context.is_empty() {
            blocks.push(rows_block(&self.context));
        }
        if let Some(hint) = &self.hint {
            blocks.push(rows_block(hint));
        }
        blocks
    }
}

impl TerminalRenderable for DiagnosticEntry {
    fn render(&self, term: &Terminal) -> String {
        let width = term.columns().map(|columns| columns.saturating_sub(BAR_CELLS).max(1) as usize);
        let mut block = StatusBlock::new(self.state())
            .with_rectangle_marker()
            .header(InlineProse::escape_text(&self.title))
            .body_nodes(self.body(width));
        *block.layout_mut() = self.layout.clone();
        // A blank body row is the bar alone, with no trailing gap.
        block.render(term).trim_end_matches('\n').lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
    }

    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }

    fn is_block_level(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl EntryLocation {
    fn node(&self, portable: bool) -> RenderNode {
        let text = RenderNode::text(self.label.clone());
        let destination = if portable { &self.portable_destination } else { &self.destination };
        match destination {
            Some((uri, query)) => {
                let mut link = RenderNode::link(uri.clone(), None, vec![text]);
                link.attrs.set_link_metadata(LinkMetadata { query: query.clone() });
                link
            }
            None => text,
        }
    }
}

impl PreparedExcerpt {
    /// `text` as drawn: a tab advances to the next four-cell stop from the
    /// line's start, and a control character shows as its escape.
    fn new(line: usize, text: &str, caret: Option<usize>) -> Self {
        let mut units = Vec::new();
        let mut cells = 0usize;
        let mut caret_unit = None;
        for (byte, ch) in text.char_indices() {
            if caret == Some(byte) {
                caret_unit = Some(units.len());
            }
            let unit = if ch == '\t' {
                " ".repeat(TAB_STOP - cells % TAB_STOP)
            } else {
                visible_char(ch)
            };
            cells += visible_width(&unit) as usize;
            units.push(unit);
        }
        if caret == Some(text.len()) {
            caret_unit = Some(units.len());
        }
        Self { line, units, caret: caret_unit }
    }

    /// The numbered source row and, when the column is proven, the caret row
    /// under it, cut to one slice that holds the caret when the line is wider
    /// than `width`.
    fn rows(&self, width: Option<usize>) -> Vec<String> {
        let number = self.line.to_string();
        self.framed_rows(width, &format!("{number} │ "), &format!("{} │ ", " ".repeat(number.len())))
    }

    /// The rows of [`Self::rows`] behind `gutter`, with `blank` before the
    /// caret row.
    fn framed_rows(&self, width: Option<usize>, gutter: &str, blank: &str) -> Vec<String> {
        let cells: Vec<usize> = self.units.iter().map(|unit| visible_width(unit) as usize).collect();
        let total: usize = cells.iter().sum();
        let budget = width.map(|width| width.saturating_sub(visible_width(gutter) as usize).max(MIN_EXCERPT_CELLS));
        let (start, end) = match budget {
            Some(budget) if total > budget => self.window(&cells, budget),
            _ => (0, self.units.len()),
        };
        let mut shown = String::new();
        let mut caret_cells = 0usize;
        if start > 0 {
            shown.push('…');
            caret_cells += 1;
        }
        for (index, unit) in self.units[start..end].iter().enumerate() {
            if self.caret.is_some_and(|caret| caret > start + index) {
                caret_cells += cells[start + index];
            }
            shown.push_str(unit);
        }
        if end < self.units.len() {
            shown.push('…');
        }
        let mut rows = vec![format!("{gutter}{shown}").trim_end().to_string()];
        if self.caret.is_some() {
            rows.push(format!("{blank}{}^", " ".repeat(caret_cells)));
        }
        rows
    }

    /// The units `[start, end)` that fit `budget` cells with an ellipsis at
    /// each clipped edge, keeping the caret's unit; a line with no caret keeps
    /// its left edge.
    fn window(&self, cells: &[usize], budget: usize) -> (usize, usize) {
        let caret = self.caret.unwrap_or(0).min(self.units.len());
        let fits = |start: usize, end: usize| {
            let ellipses = usize::from(start > 0) + usize::from(end < cells.len());
            cells[start..end].iter().sum::<usize>() + ellipses <= budget
        };
        let mut start = if self.caret.is_some() { caret.saturating_sub(budget / 3) } else { 0 };
        while start > 0 && !fits(start, (caret + 1).min(cells.len())) {
            start += 1;
            if start > caret {
                start = caret;
                break;
            }
        }
        while start < caret && !fits(start, (caret + 1).min(cells.len())) {
            start += 1;
        }
        let mut end = (caret + 1).min(cells.len()).max(start);
        while end < cells.len() && fits(start, end + 1) {
            end += 1;
        }
        (start, end)
    }
}

impl PlacedExcerpt {
    /// `context` lines around `site`, with paths under `launch_dir` shown
    /// relative to it; `linked` says whether to show the site's location.
    /// `proven` is a location the record proves inside the site: the link
    /// keeps its section and, when it has a column, names its line and
    /// column, since only the excerpt drops numbers.
    pub(crate) fn new(
        site: &CapturedSite,
        context: usize,
        launch_dir: Option<&Path>,
        linked: bool,
        proven: Option<&DiagnosticSource>,
    ) -> Self {
        let cut = excerpt(site, context);
        let location = linked
            .then(|| {
                let proven = proven.filter(|source| site.proves(source.file.as_deref(), source.line));
                let positioned = proven.filter(|source| source.column.is_some());
                let source = DiagnosticSource {
                    file: site.file().map(Path::to_path_buf),
                    line: Some(positioned.and_then(|source| source.line).unwrap_or(cut.link_line)),
                    column: positioned.and_then(|source| source.column),
                    section: proven.and_then(|source| source.section.clone()),
                    inserted: false,
                };
                location(&source, &|path| launch_relative(path, launch_dir))
            })
            .flatten();
        let lines = cut
            .lines
            .iter()
            .map(|line| (line.marked, PreparedExcerpt::new(0, &line.text, line.caret)))
            .collect();
        Self { location, lines }
    }

    /// One block: the location link, then each line behind its flag, clipped
    /// to a body `width` cells wide.
    pub(crate) fn node(&self, width: Option<usize>, portable: bool) -> RenderNode {
        let mut children = Vec::new();
        if let Some(location) = &self.location {
            children.push(location.node(portable));
        }
        for (marked, line) in &self.lines {
            let gutter = if *marked { MARKED } else { UNMARKED };
            for row in line.framed_rows(width, gutter, UNMARKED) {
                if !children.is_empty() {
                    children.push(RenderNode::hard_break());
                }
                children.push(RenderNode::text(row));
            }
        }
        RenderNode::paragraph(children)
    }
}

fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Error",
        Severity::Warning => "Warning",
        Severity::Info => "Info",
    }
}

/// `source` as a location line: the shown path with the line and column it
/// proves, linked to the file when it is a local absolute path.
fn location(source: &DiagnosticSource, label: &dyn Fn(&Path) -> String) -> Option<EntryLocation> {
    let shown = match &source.file {
        Some(file) => visible_text(&label(file)),
        None if source.line.is_some() => "(unnamed input)".to_string(),
        None => return None,
    };
    let mut query = QueryParams::new();
    let label = match (source.line, source.column) {
        (Some(line), Some(column)) => {
            query.insert("line", line as u64);
            query.insert("column", column as u64);
            format!("{shown}:{line}:{column}")
        }
        (Some(line), None) => {
            query.insert("line", line as u64);
            format!("{shown}:{line}")
        }
        _ => shown,
    };
    if let Some(section) = &source.section {
        query.insert("heading", section.as_str());
    }
    let portable_destination = source.file.as_ref().filter(|file| file.is_absolute()).map(|file| {
        let mut destination = super::PathDisplay { launch_dir: None }.portable_destination(file);
        if let Some(section) = &source.section { destination.push('#'); destination.push_str(section); }
        let mut portable_query = QueryParams::new();
        if let Some(line) = source.line { portable_query.insert("line", line as u64); }
        if let Some(column) = source.column { portable_query.insert("column", column as u64); }
        (destination, portable_query)
    });
    let destination = source
        .file
        .as_ref()
        .filter(|file| file.is_absolute())
        .and_then(|file| url::Url::from_file_path(file).ok())
        .map(|uri| (String::from(uri), query));
    Some(EntryLocation { label, destination, portable_destination })
}

/// The inclusions that reached the problem, outermost first, when the
/// record carries any: `included from a.md:3 → b.md:7`.
fn inclusion_context(diagnostic: &Diagnostic, label: &dyn Fn(&Path) -> String) -> Vec<String> {
    let steps = diagnostic.trail.included_steps();
    if steps.is_empty() {
        return Vec::new();
    }
    let shown: Vec<String> = steps
        .iter()
        .map(|step| {
            let name = match &step.file {
                crate::markdown::compose::ComposeSource::File(path) => label(path),
                other => other.display().into_owned(),
            };
            match step.line {
                Some(line) => format!("{name}:{line}"),
                None => name,
            }
        })
        .collect();
    visible_rows(&format!("included from {}", shown.join(" → ")))
}

/// One literal block of `rows`, each on its own line.
fn rows_block(rows: &[String]) -> RenderNode {
    let mut children = Vec::with_capacity(rows.len() * 2);
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            children.push(RenderNode::hard_break());
        }
        children.push(RenderNode::text(row.clone()));
    }
    RenderNode::paragraph(children)
}

/// `text`'s lines, each with its controls made visible.
fn visible_rows(text: &str) -> Vec<String> {
    text.split('\n').map(|line| visible_text(line.strip_suffix('\r').unwrap_or(line))).collect()
}

/// `text` with every control character shown as its escape and a tab as
/// spaces, so nothing authored reaches the terminal as a control sequence.
pub(crate) fn visible_text(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '\t' {
            shown.push_str(&" ".repeat(TAB_STOP));
        } else {
            shown.push_str(&visible_char(ch));
        }
    }
    shown
}

/// `ch`, or the escape that shows it when it is an ESC, C0, DEL, or C1
/// control.
fn visible_char(ch: char) -> String {
    match ch {
        '\u{1b}' => "\\e".to_string(),
        '\u{0}'..='\u{1f}' | '\u{7f}' => format!("\\x{:02x}", ch as u32),
        '\u{80}'..='\u{9f}' => format!("\\u{{{:x}}}", ch as u32),
        _ => ch.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str, caret: Option<usize>, width: Option<usize>) -> Vec<String> {
        PreparedExcerpt::new(4, text, caret).rows(width)
    }

    #[test]
    fn a_caret_marks_the_proven_byte() {
        assert_eq!(rows("Hello {{ x }}.", Some(6), None), vec!["4 │ Hello {{ x }}.", "  │       ^"]);
    }

    #[test]
    fn a_line_only_excerpt_has_no_caret_row() {
        assert_eq!(rows("Hello", None, None), vec!["4 │ Hello"]);
    }

    #[test]
    fn tabs_expand_to_four_cell_stops_from_the_line_start() {
        assert_eq!(rows("a\tb", Some(2), None), vec!["4 │ a   b", "  │     ^"]);
        assert_eq!(rows("\tx", Some(1), None), vec!["4 │     x", "  │     ^"]);
    }

    #[test]
    fn wide_characters_move_the_caret_by_their_cells() {
        assert_eq!(rows("日本 x", Some("日本 ".len()), None), vec!["4 │ 日本 x", "  │      ^"]);
    }

    #[test]
    fn controls_show_as_escapes_and_count_their_cells() {
        assert_eq!(rows("\u{1b}[31mX", Some(5), None), vec!["4 │ \\e[31mX", "  │       ^"]);
    }

    #[test]
    fn a_narrow_width_keeps_one_slice_holding_the_caret() {
        let text = format!("{}TARGET{}", "a".repeat(40), "b".repeat(40));
        let shown = rows(&text, Some(40), Some(24));
        assert_eq!(shown.len(), 2);
        let source = &shown[0];
        let caret = &shown[1];
        assert!(source.contains('…'), "{source}");
        assert!(visible_width(source) as usize <= 24, "{source}");
        let caret_cell = visible_width(caret) as usize - 1;
        let marked: String = source.chars().skip(caret_cell).take(6).collect();
        assert_eq!(marked, "TARGET", "{shown:?}");
    }

    #[test]
    fn a_narrow_line_only_excerpt_keeps_its_left_edge() {
        let shown = rows(&"x".repeat(60), None, Some(20));
        assert_eq!(shown, vec![format!("4 │ {}…", "x".repeat(15))]);
    }
}
