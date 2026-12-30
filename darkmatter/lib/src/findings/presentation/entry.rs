//! One log entry per finding: a [`StatusBlock`] with the rectangle marker,
//! whose header is the record's severity and code and whose body is the
//! record's message, evidence, location with its authored source, related
//! locations, and hint.
//!
//! Every reported document finding in a terminal report is drawn here, so a
//! record reads the same whichever command printed it. Authored text enters
//! the body as literal text nodes: it cannot style the entry, make a link,
//! or reach the terminal as a control sequence. Only the record's own message
//! may hold code spans and web links. A location names its file and never a
//! line or column; the excerpt below it shows where to look. See
//! `darkmatter/docs/errors/README.md` for the layout.

use std::any::Any;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::render_tree::{TerminalRenderOptions, render_terminal_node};
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::block_constraint::visible_width;
use biscuit_terminal::utils::layout::{Edges, Layout, WordWrap};
use biscuit_terminal::utils::word_wrap::word_wrap;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use renderable::browser::BrowserRenderable;
use renderable::browser::fragment::{BrowserFragment, Ready};
use renderable::layout::{Length, TargetValue};
use renderable::tree::render::CodeRenderer;
use renderable::tree::{MarkdownRenderOptions, RenderNode, RenderStrictness, TreeRenderable, render_markdown_node};
use renderable::{OutputOptions, TerminalProfile, Width};

use super::super::report::{launch_relative, reference_evidence};
use super::super::{Diagnostic, DiagnosticSource, Severity};
use crate::markdown::highlighting::{CodeBlockMode, ThemePair, themes::inline_code_colors};
use crate::markdown::language_grammar::LanguageGrammar;
use crate::markdown::output::code_excerpt::{CodeExcerptHint, CodeExcerptLineHint, EXCERPT_MAX_WIDTH};
use crate::markdown::render_tree::code_renderer::{CODE_HINTS, EXCERPT_HINT};
use crate::user_events::source::{CapturedSite, EventAnchor, excerpt};

/// The cells a tab takes in prose.
const TAB_CELLS: usize = 4;

/// The header's marker and the space after it.
const MARKER_CELLS: u32 = 2;

/// A finding as one terminal log entry.
///
/// Paths and link destinations are prepared when the entry is built, from the
/// launch directory its caller captured; rendering reads only the terminal it
/// is given. The entry has no outer margins: the report it sits in decides
/// its indentation.
#[derive(Debug, Clone)]
pub struct DiagnosticEntry {
    severity: Severity,
    code: String,
    message: String,
    evidence: Vec<Row>,
    descriptions: Vec<String>,
    location: Option<EntryLocation>,
    excerpt: Option<PlacedExcerpt>,
    related: Vec<RelatedRow>,
    context: Option<Row>,
    hint: Option<Vec<String>>,
    layout: Layout,
}

/// A file an entry names, and nothing about the position in it.
#[derive(Debug, Clone)]
struct EntryLocation {
    label: String,
    /// The `file://` URI, for a local file the record names by an absolute
    /// path.
    destination: Option<String>,
    /// The path as a Markdown or HTML destination, with its section.
    portable_destination: Option<String>,
}

/// One line of an entry: literal text and the files it names.
type Row = Vec<Piece>;

#[derive(Debug, Clone)]
enum Piece {
    Text(String),
    File(EntryLocation),
}

/// A related location and why it matters; `at` is left out once a placed
/// excerpt already links that site.
#[derive(Debug, Clone)]
struct RelatedRow {
    at: Option<EntryLocation>,
    message: String,
}

impl RelatedRow {
    fn rows(&self) -> Vec<Row> {
        let Some(at) = &self.at else { return literal_rows(&self.message) };
        let mut rows = literal_rows(&format!(": {}", self.message));
        rows[0].insert(0, Piece::File(at.clone()));
        rows
    }
}

/// A source excerpt under the file it was cut from, unless an earlier
/// placement of the same site already named that file.
#[derive(Debug, Clone)]
pub(crate) struct PlacedExcerpt {
    location: Option<EntryLocation>,
    language: String,
    code: String,
    hint: CodeExcerptHint,
}

/// The authored lines of one captured site, for a report that words the
/// finding itself and draws no whole [`DiagnosticEntry`]. It looks as a leaf
/// entry's excerpt does, on every target.
///
/// The text is cut when this is built, from source its producer already
/// held; rendering never reads a file.
#[derive(Debug, Clone)]
pub struct SourceExcerpt(PlacedExcerpt);

impl SourceExcerpt {
    /// The lines `site` marks, with no context around them.
    #[must_use]
    pub fn of_site(site: &CapturedSite) -> Self {
        Self(PlacedExcerpt::cut(site, 0, None))
    }

    /// The site `diagnostic` captured, or its authored line; `None` when it
    /// kept neither.
    #[must_use]
    pub fn of_diagnostic(diagnostic: &Diagnostic) -> Option<Self> {
        if let Some(line) = diagnostic.excerpt() {
            return Some(match line.site() {
                Some(site) => Self::of_site(site),
                None => Self::of_site(&CapturedSite::from_excerpt(line)),
            });
        }
        diagnostic.captured().map(|site| Self::of_site(site))
    }

    /// The code block for a Markdown or HTML document. An HTML page needs
    /// [`CommandValue::with_highlighted_code`](crate::markdown::output::command::CommandValue::with_highlighted_code)
    /// to draw its highlight.
    #[must_use]
    pub fn portable_nodes(&self) -> Vec<RenderNode> {
        self.0.nodes(true)
    }

    /// The hook that draws [`Self::portable_nodes`] on a terminal, for a
    /// component that embeds them.
    #[must_use]
    pub fn code_renderer() -> Rc<dyn CodeRenderer> {
        entry_code_renderer()
    }

    /// The excerpt drawn for `term`, with no blank line around it.
    #[must_use]
    pub fn render(&self, term: &Terminal) -> String {
        let options = TerminalRenderOptions::new(term, RenderStrictness::Warn).with_code_renderer(entry_code_renderer());
        let rendered = render_terminal_node(&RenderNode::root(self.0.nodes(false)), &options);
        rendered.map_or_else(|_| self.0.code.clone(), |rendered| rendered.output.trim_matches('\n').to_string())
    }
}

impl DiagnosticEntry {
    /// The entry of `diagnostic`, with paths under `launch_dir` shown relative
    /// to it.
    pub fn new(diagnostic: &Diagnostic, launch_dir: Option<&Path>) -> Self {
        Self::with_labels(diagnostic, launch_dir, &|path| launch_relative(path, launch_dir))
    }

    /// The entry of `diagnostic` whose location label comes from `label`, for
    /// a report that shows paths its own way.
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
        let mut evidence: Vec<Row> = evidence.iter().flat_map(|line| literal_rows(line)).collect();
        if let Some(data) = &diagnostic.data_location {
            let mut row = vec![Piece::Text("data: ".into()), Piece::File(EntryLocation::of(Path::new(&data.file), None, label))];
            if let Some(pointer) = &data.pointer {
                row.push(Piece::Text(visible_text(&format!(" ({pointer})"))));
            }
            evidence.push(row);
        }
        let primary = diagnostic.source.as_ref().and_then(|source| location(source, label));
        let excerpt = diagnostic.excerpt().map(|line| match line.site() {
            Some(site) => PlacedExcerpt::cut(site, 0, None),
            None => PlacedExcerpt::cut(&CapturedSite::from_excerpt(line), 0, None),
        });
        let related = diagnostic
            .related
            .iter()
            .map(|related| RelatedRow { at: location(&related.source, label), message: related.message.clone() })
            .collect();
        let context = inclusion_context(diagnostic, label);
        Self {
            severity: diagnostic.severity,
            code: diagnostic.code.to_string(),
            message: visible_rows(diagnostic.display.message.as_ref().unwrap_or(&diagnostic.message)).join("\n"),
            evidence,
            descriptions: diagnostic.display.descriptions.iter().flat_map(|text| visible_rows(text)).collect(),
            location: primary,
            excerpt,
            related,
            context,
            hint: diagnostic.hint.as_deref().map(|hint| visible_rows(&format!("hint: {hint}"))),
            layout: entry_layout(),
        }
    }

    /// Leaves out the inclusion context, for a report whose group heading
    /// already prints it.
    #[must_use]
    pub(crate) fn without_context(mut self) -> Self {
        self.context = None;
        self
    }

    /// Leaves out the primary location link, which a placed excerpt of the
    /// same site already shows.
    #[must_use]
    pub(crate) fn without_location(mut self) -> Self {
        self.location = None;
        self
    }

    /// Leaves out the excerpt: a classified entry shows source text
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
    pub(crate) fn evidence_nodes(&self, portable: bool) -> Vec<RenderNode> {
        let mut blocks = Vec::new();
        if !self.evidence.is_empty() {
            blocks.push(rows_block(&self.evidence, portable));
        }
        if !self.descriptions.is_empty() {
            let rows: Vec<Row> = self.descriptions.iter().map(|text| vec![Piece::Text(text.clone())]).collect();
            let mut descriptions = rows_block(&rows, portable);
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
        if let Some(location) = &self.location {
            blocks.push(RenderNode::paragraph(vec![location.node(portable)]));
        }
        if let Some(excerpt) = &self.excerpt {
            blocks.extend(excerpt.nodes(portable));
        }
        if !self.related.is_empty() {
            blocks.push(rows_block(&self.related.iter().flat_map(RelatedRow::rows).collect::<Vec<_>>(), portable));
        }
        if let Some(context) = &self.context {
            blocks.push(rows_block(std::slice::from_ref(context), portable));
        }
        if let Some(hint) = &self.hint {
            let rows: Vec<Row> = hint.iter().map(|text| vec![Piece::Text(text.clone())]).collect();
            blocks.push(rows_block(&rows, portable));
        }
        blocks
    }

    /// The excerpt's blocks for Markdown and HTML, for a report that words the
    /// rest of the record itself.
    pub(super) fn portable_excerpt(&self) -> Vec<RenderNode> {
        self.excerpt.iter().flat_map(|excerpt| excerpt.nodes(true)).collect()
    }

    /// The entry for `term`, or for Markdown and HTML without one.
    fn frame(&self, term: Option<&Terminal>) -> StatusBlock {
        let mut body = vec![RenderNode::paragraph(message_nodes(&self.message))];
        body.extend(self.evidence_nodes(term.is_none()));
        entry_frame(self.state(), severity_label(self.severity).to_string(), &self.code, body, None, &self.layout, term)
    }

    /// A Markdown view of the same entry, its excerpt as a fenced block.
    pub fn markdown(&self) -> String {
        render_markdown_node(&self.render_tree(), &MarkdownRenderOptions::default())
            .map(|rendered| rendered.output)
            .unwrap_or_else(|_| self.render(&plain_terminal()))
    }
}

/// The layout both entry kinds start from: no margin, and text that wraps at
/// spaces (in HTML, instead of staying on one line).
pub(crate) fn entry_layout() -> Layout {
    Layout { margin: Edges::default(), word_wrap: WordWrap::WrapProse(Some(8), None), ..Layout::default() }
}

/// A terminal with no width limit, color, or links.
pub(crate) fn plain_terminal() -> Terminal {
    Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain()))
}

/// The hook that draws an entry's source as highlighted code. A terminal gets
/// the reader's own light or dark mode. HTML cannot know it, so it always gets
/// the dark variant of the `CODE_THEME`/`THEME` theme, and each block carries
/// its own panel colors.
// The adapter is the only type the hook accepts today.
#[allow(deprecated)]
pub(super) fn entry_code_renderer() -> Rc<dyn CodeRenderer> {
    use crate::markdown::render_tree::code_renderer::TerminalCodeRenderer;
    Rc::new(TerminalCodeRenderer::new_with_code_block_mode(CodeBlockMode::Same))
}

/// The frame both entry kinds share: `title` in bold, `(code)` in italics,
/// and a body whose code blocks draw as highlighted source. `timestamp` ends
/// the header unstyled. `term` chooses the colors of inline code; Markdown and
/// HTML have none.
pub(crate) fn entry_frame(
    state: StatusState,
    title: String,
    code: &str,
    body: Vec<RenderNode>,
    timestamp: Option<String>,
    layout: &Layout,
    term: Option<&Terminal>,
) -> StatusBlock {
    let mut block = StatusBlock::new(state)
        .with_rectangle_marker()
        .with_code_renderer(entry_code_renderer())
        .header_nodes(header_nodes(&title, code, timestamp.as_deref(), term.and_then(Terminal::columns)))
        .body_nodes(body);
    if let Some(timestamp) = timestamp {
        block = block.header_timestamp(timestamp);
    }
    if let Some(term) = term {
        let (foreground, background) = inline_code_colors(ThemePair::OneHalf, term.color_mode());
        block = block.with_inline_code_colors(foreground, background);
    }
    *block.layout_mut() = layout.clone();
    block
}

/// The header's title and code. Within `columns` it breaks at spaces alone,
/// because a reader copies the code and the paths in a title, and later rows
/// start under the title. A `timestamp`, which the frame draws after these
/// nodes, moves to such a row when the last one has no room for it.
fn header_nodes(title: &str, code: &str, timestamp: Option<&str>, columns: Option<u32>) -> Vec<RenderNode> {
    let code = format!("({code})");
    let indent = " ".repeat(MARKER_CELLS as usize);
    let mut rows = match columns {
        Some(columns) => word_wrap(
            format!("{title} {code}"),
            WordWrap::BespokeProse(None, vec![' '], None),
            columns.saturating_sub(MARKER_CELLS).max(1),
        ),
        None => vec![format!("{title} {code}")],
    };
    // A code has no space, so it is never split across rows.
    let last = rows.pop().unwrap_or_default();
    let crowded = columns.zip(timestamp).is_some_and(|(columns, timestamp)| {
        MARKER_CELLS + visible_width(&last) + 1 + visible_width(timestamp) > columns
    });
    let last = last.strip_suffix(&code).unwrap_or_default().to_string();
    let mut nodes = Vec::new();
    for row in rows {
        nodes.push(RenderNode::strong(vec![RenderNode::text(row)]));
        nodes.push(RenderNode::hard_break());
        nodes.push(RenderNode::text(&indent));
    }
    let title = last.trim_end();
    if !title.is_empty() {
        nodes.extend([RenderNode::strong(vec![RenderNode::text(title)]), RenderNode::text(" ")]);
    }
    nodes.push(RenderNode::emphasis(vec![RenderNode::text(code)]));
    if crowded {
        // The frame writes the space before the timestamp.
        nodes.extend([RenderNode::hard_break(), RenderNode::text(&indent[1..])]);
    }
    nodes
}

/// `block` drawn for `term`, with no blank line at its end. A blank body row
/// is the bar alone, with no trailing gap.
pub(crate) fn render_frame(block: &StatusBlock, term: &Terminal) -> String {
    block.render(term).trim_end_matches('\n').lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
}

impl TreeRenderable for DiagnosticEntry {
    fn render_tree(&self) -> RenderNode {
        self.frame(None).render_tree()
    }
}

impl BrowserRenderable for DiagnosticEntry {
    fn render_html_fragment(&self) -> BrowserFragment<Ready> {
        self.frame(None).render_html_fragment()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl TerminalRenderable for DiagnosticEntry {
    fn render(&self, term: &Terminal) -> String {
        render_frame(&self.frame(Some(term)), term)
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
    /// `file`, shown as `label` gives it, with `section` kept in the portable
    /// destination only.
    fn of(file: &Path, section: Option<&str>, label: &dyn Fn(&Path) -> String) -> Self {
        let absolute = Some(file).filter(|file| file.is_absolute());
        Self {
            label: visible_text(&label(file)),
            destination: absolute.and_then(|file| url::Url::from_file_path(file).ok()).map(String::from),
            portable_destination: absolute.map(|file| {
                let path = super::PathDisplay { launch_dir: None }.portable_destination(file);
                match section {
                    Some(section) => format!("{path}#{section}"),
                    None => path,
                }
            }),
        }
    }

    fn node(&self, portable: bool) -> RenderNode {
        let text = RenderNode::text(self.label.clone());
        match if portable { &self.portable_destination } else { &self.destination } {
            Some(destination) => RenderNode::link(destination.clone(), None, vec![text]),
            None => text,
        }
    }
}

impl PlacedExcerpt {
    /// `context` lines around `site`, with paths under `launch_dir` shown
    /// relative to it; `linked` says whether to name the site's file.
    /// `proven` is a location the record proves inside the site, whose
    /// section the link keeps.
    pub(crate) fn new(
        site: &CapturedSite,
        context: usize,
        launch_dir: Option<&Path>,
        linked: bool,
        proven: Option<&DiagnosticSource>,
    ) -> Self {
        let proven = proven.filter(|source| site.proves(source.file.as_deref(), source.line));
        let location = linked
            .then(|| {
                let source = DiagnosticSource {
                    file: site.file().map(Path::to_path_buf),
                    line: Some(site.line()),
                    column: None,
                    section: proven.and_then(|source| source.section.clone()),
                    inserted: false,
                };
                location(&source, &|path| launch_relative(path, launch_dir))
            })
            .flatten();
        Self::cut(site, context, location)
    }

    /// A control character other than a tab becomes its escape here, because
    /// the Markdown view prints the code as it is.
    fn cut(site: &CapturedSite, context: usize, location: Option<EntryLocation>) -> Self {
        let escaped = |text: &str| -> String {
            text.chars().map(|ch| if ch == '\t' { ch.to_string() } else { visible_char(ch) }).collect()
        };
        let mut code = Vec::new();
        let mut lines = Vec::new();
        for line in excerpt(site, context).lines {
            let moved = |at: usize| escaped(&line.text[..at]).len();
            lines.push(CodeExcerptLineHint {
                marked: line.marked,
                highlight: line.highlight.as_ref().map(|range| moved(range.start)..moved(range.end)),
                caret: line.caret.map(moved),
            });
            code.push(escaped(&line.text));
        }
        Self { location, language: excerpt_language(site), code: code.join("\n"), hint: CodeExcerptHint { lines } }
    }

    /// The file's link, when this placement names it, then the source lines
    /// as one code node.
    pub(crate) fn nodes(&self, portable: bool) -> Vec<RenderNode> {
        let mut code = RenderNode::code(Some(self.language.clone()), None, self.code.clone());
        code.attrs.set_layout(&Layout {
            max_width: Some(TargetValue::universal(Length::ch(EXCERPT_MAX_WIDTH))),
            word_wrap: WordWrap::WrapProse(None, None),
            ..Layout::default()
        });
        let hint = serde_json::to_value(&self.hint).expect("byte offsets serialize");
        code.attrs.set_hint(CODE_HINTS, EXCERPT_HINT, hint);
        let location = self.location.as_ref().map(|location| RenderNode::paragraph(vec![location.node(portable)]));
        location.into_iter().chain([code]).collect()
    }
}

/// The language `site`'s lines are written in: its file's, except that
/// frontmatter is YAML whatever Markdown file holds it.
fn excerpt_language(site: &CapturedSite) -> String {
    let extension = site.file().and_then(Path::extension).and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase);
    let grammar = match extension.as_deref() {
        Some("json" | "json5" | "jsonl") => LanguageGrammar::json(),
        Some("toml") => LanguageGrammar::toml(),
        _ if matches!(site.anchor(), EventAnchor::Property(_)) || site.in_frontmatter() => LanguageGrammar::yaml(),
        Some(extension) => LanguageGrammar::from_extension(extension).unwrap_or_else(|_| LanguageGrammar::text()),
        None => {
            let name = site.file().and_then(Path::file_name).map(|name| name.to_string_lossy());
            name.and_then(|name| LanguageGrammar::from_filename(name).ok()).unwrap_or_else(LanguageGrammar::text)
        }
    };
    grammar.to_string()
}

fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Error",
        Severity::Warning => "Warning",
        Severity::Info => "Info",
    }
}

/// `source` as the file it names. `None` when it names neither a file nor a
/// position.
fn location(source: &DiagnosticSource, label: &dyn Fn(&Path) -> String) -> Option<EntryLocation> {
    match &source.file {
        Some(file) => Some(EntryLocation::of(file, source.section.as_deref(), label)),
        None => source.line.map(|_| EntryLocation {
            label: "(unnamed input)".to_string(),
            destination: None,
            portable_destination: None,
        }),
    }
}

/// The inclusions that reached the problem, outermost first, when the
/// record carries any: `included from a.md → b.md`.
fn inclusion_context(diagnostic: &Diagnostic, label: &dyn Fn(&Path) -> String) -> Option<Row> {
    let mut row = Row::new();
    for step in diagnostic.trail.included_steps() {
        row.push(Piece::Text(if row.is_empty() { "included from " } else { " → " }.into()));
        row.push(match &step.file {
            crate::markdown::compose::ComposeSource::File(path) => Piece::File(EntryLocation::of(path, None, label)),
            other => Piece::Text(visible_text(&other.display())),
        });
    }
    (!row.is_empty()).then_some(row)
}

/// One block of `rows`, each on its own line.
fn rows_block(rows: &[Row], portable: bool) -> RenderNode {
    let mut children = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            children.push(RenderNode::hard_break());
        }
        children.extend(row.iter().map(|piece| match piece {
            Piece::Text(text) => RenderNode::text(text.clone()),
            Piece::File(location) => location.node(portable),
        }));
    }
    RenderNode::paragraph(children)
}

/// `text`'s lines as rows of literal text.
fn literal_rows(text: &str) -> Vec<Row> {
    visible_rows(text).into_iter().map(|line| vec![Piece::Text(line)]).collect()
}

/// A record's own `message`, with its code spans and web links as nodes and
/// every other character as literal text.
fn message_nodes(message: &str) -> Vec<RenderNode> {
    let mut nodes = Vec::new();
    let mut copied = 0;
    let mut link: Option<(String, Vec<RenderNode>)> = None;
    for (event, range) in Parser::new_ext(message, Options::empty()).into_offset_iter() {
        let node = match (event, &mut link) {
            (Event::Start(Tag::Link { link_type: LinkType::Inline, dest_url, .. }), None) if is_web_url(&dest_url) => {
                link = Some((dest_url.into_string(), Vec::new()));
                continue;
            }
            (Event::End(TagEnd::Link), Some(_)) => {
                let (url, children) = link.take().expect("matched as open");
                RenderNode::link(url, None, children)
            }
            (Event::Code(code), Some((_, children))) => {
                children.push(RenderNode::inline_code(code.into_string()));
                continue;
            }
            (Event::Text(text) | Event::InlineHtml(text), Some((_, children))) => {
                children.push(RenderNode::text(text.into_string()));
                continue;
            }
            (Event::SoftBreak | Event::HardBreak, Some((_, children))) => {
                children.push(RenderNode::text(" "));
                continue;
            }
            (Event::Code(code), None) => RenderNode::inline_code(code.into_string()),
            _ => continue,
        };
        push_literal(&mut nodes, message, copied..range.start);
        nodes.push(node);
        copied = range.end;
    }
    push_literal(&mut nodes, message, copied..message.len());
    nodes
}

/// Appends `message[range]` as literal text with its line breaks kept.
fn push_literal(nodes: &mut Vec<RenderNode>, message: &str, range: Range<usize>) {
    for (index, line) in message[range].split('\n').enumerate() {
        if index > 0 {
            nodes.push(RenderNode::hard_break());
        }
        if !line.is_empty() {
            nodes.push(RenderNode::text(line));
        }
    }
}

/// Whether a link to `destination` can be followed from anywhere the message
/// is read. A relative path has no base there, and any other scheme is not one
/// a message should open.
fn is_web_url(destination: &str) -> bool {
    url::Url::parse(destination).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "mailto"))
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
            shown.push_str(&" ".repeat(TAB_CELLS));
        } else {
            shown.push_str(&visible_char(ch));
        }
    }
    shown
}

/// `ch`, or the escape that shows it when it is an ESC, C0, DEL, or C1
/// control.
pub(crate) fn visible_char(ch: char) -> String {
    match ch {
        '\u{1b}' => "\\e".to_string(),
        '\u{0}'..='\u{1f}' | '\u{7f}' => format!("\\x{:02x}", ch as u32),
        '\u{80}'..='\u{9f}' => format!("\\u{{{:x}}}", ch as u32),
        _ => ch.to_string(),
    }
}
