//! Highlighted source excerpts: a few source lines with one offending span.
//!
//! An excerpt is an ordinary [`NodeKind::Code`](renderable::tree::NodeKind::Code)
//! node whose value is the raw source lines, plus a [`CodeExcerptHint`] naming
//! the offending lines and byte ranges. The hint never changes the value, so a
//! Markdown fold still prints a clean fence, while
//! [`TerminalCodeRenderer`](crate::markdown::render_tree::code_renderer::TerminalCodeRenderer)
//! draws one of three forms here: a shaded terminal panel, uncolored text with
//! `^` underlines, or HTML with `<mark>`.
//!
//! Every form highlights the whole unwrapped lines first, so grammar state that
//! spans lines and byte ranges that cut tokens both survive wrapping.

use std::fmt::Write as _;
use std::ops::Range;

use biscuit_terminal::utils::block_constraint::visible_width;
use renderable::color::ColorDepth;
use renderable::output::Width;
use serde::{Deserialize, Serialize};
use syntect::easy::HighlightLines;
use syntect::highlighting::Color;

use super::code_block::mode_for_background;
use super::html::CodePanelColors;
use crate::findings::presentation::visible_char;
use crate::markdown::{
    MarkdownError, MarkdownResult,
    highlighting::{CodeHighlighter, ColorMode},
    language_grammar::LanguageGrammar,
};

/// The widest an excerpt is drawn, its padding and marker gutter included.
pub(crate) const EXCERPT_MAX_WIDTH: u32 = 120;

const TAB_STOP: usize = 4;
const GUTTER: usize = 2;
/// Below this width the panel gives up its side padding, then its gutter.
const PADDED_MIN: usize = 5;
const GUTTER_MIN: usize = 3;
/// WCAG contrast a syntax color must keep on the span background to be used.
const MIN_CONTRAST: f64 = 3.5;

/// What an excerpt marks, one entry per line of the code node's value.
///
/// Serialized into the node's extension bag. A line without an entry is
/// context.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CodeExcerptHint {
    pub lines: Vec<CodeExcerptLineHint>,
}

/// One line's marks. Offsets are bytes into that line of the node's value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CodeExcerptLineHint {
    /// Whether the line is an offending one, which draws `▶`.
    #[serde(default)]
    pub marked: bool,
    /// The offending span. A span that covers no text falls back to `caret`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Range<usize>>,
    /// The offending point: one character, or the end of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caret: Option<usize>,
}

/// The part of a line to highlight.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Span {
    Bytes(Range<usize>),
    EndOfLine,
}

impl Span {
    fn overlaps(&self, char_bytes: &Range<usize>) -> bool {
        matches!(self, Self::Bytes(span) if span.start < char_bytes.end && char_bytes.start < span.end)
    }
}

impl CodeExcerptLineHint {
    fn span(&self, line_len: usize) -> Option<Span> {
        if let Some(range) = &self.highlight
            && range.start < range.end.min(line_len)
        {
            return Some(Span::Bytes(range.start..range.end.min(line_len)));
        }
        self.caret.map(|at| if at < line_len { Span::Bytes(at..at + 1) } else { Span::EndOfLine })
    }
}

/// One source line with its syntax colors, before any wrapping.
struct SourceLine<'a> {
    text: &'a str,
    /// Colored byte runs covering `text`, in order.
    runs: Vec<(Range<usize>, Color)>,
    marked: bool,
    span: Option<Span>,
}

impl SourceLine<'_> {
    /// Each character with its byte range, color, and whether it is in the span.
    fn chars(&self) -> impl Iterator<Item = (Range<usize>, char, Color, bool)> + '_ {
        self.runs.iter().flat_map(move |(run, color)| {
            self.text[run.clone()].char_indices().map(move |(at, ch)| {
                let bytes = run.start + at..run.start + at + ch.len_utf8();
                let highlighted = self.span.as_ref().is_some_and(|span| span.overlaps(&bytes));
                (bytes, ch, *color, highlighted)
            })
        })
    }
}

/// Splits `code` as the hint counted it and highlights each whole line.
fn source_lines<'a>(
    code: &'a str,
    hint: &CodeExcerptHint,
    language: &LanguageGrammar,
    highlighter: &CodeHighlighter,
) -> MarkdownResult<Vec<SourceLine<'a>>> {
    let syntax_set = highlighter.syntax_set_for(language);
    let syntax = language.resolve(syntax_set).unwrap_or_else(|_| syntax_set.find_syntax_plain_text());
    let mut state = HighlightLines::new(syntax, highlighter.theme());

    let mut texts: Vec<&str> = code.split('\n').collect();
    // A final newline ends the last line, unless the hint says a blank row
    // follows it.
    if texts.last() == Some(&"") && texts.len() > hint.lines.len().max(1) {
        texts.pop();
    }

    let mut lines = Vec::with_capacity(texts.len());
    for (index, text) in texts.into_iter().enumerate() {
        let text = text.strip_suffix('\r').unwrap_or(text);
        // The grammars expect the newline; without it a comment never ends.
        let ended = format!("{text}\n");
        let mut runs = Vec::new();
        let mut at = 0;
        for (style, part) in
            state.highlight_line(&ended, syntax_set).map_err(|error| MarkdownError::ThemeLoad(error.to_string()))?
        {
            let end = (at + part.len()).min(text.len());
            if at < end {
                runs.push((at..end, style.foreground));
            }
            at += part.len();
        }
        let line_hint = hint.lines.get(index);
        lines.push(SourceLine {
            text,
            runs,
            marked: line_hint.is_some_and(|hint| hint.marked),
            span: line_hint.and_then(|hint| hint.span(text.len())),
        });
    }
    Ok(lines)
}

/// The smallest piece of a drawn line a wrap may not split.
#[derive(Debug, Clone)]
struct ExcerptAtom {
    text: String,
    width: usize,
    /// Whitespace a wrap may break at and drop.
    is_space: bool,
    highlighted: bool,
    color: Color,
}

/// The drawn form of `line`: tabs expanded to stops counted from the line's
/// start, controls escaped, zero-width characters kept with the character
/// before them. No atom is wider than `budget`.
fn atoms(line: &SourceLine<'_>, budget: usize) -> Vec<ExcerptAtom> {
    let mut atoms: Vec<ExcerptAtom> = Vec::with_capacity(line.text.len());
    let mut column = 0;
    for (_, ch, color, highlighted) in line.chars() {
        let own_width = visible_width(ch.encode_utf8(&mut [0; 4])) as usize;
        let (pieces, is_space) = if ch == '\t' {
            (" ".repeat(TAB_STOP - column % TAB_STOP), true)
        } else if ch.is_control() {
            (visible_char(ch), false)
        } else if own_width > budget {
            (ch.escape_unicode().to_string(), false)
        } else if own_width == 0
            && let Some(before) = atoms.last_mut()
        {
            before.text.push(ch);
            before.highlighted |= highlighted;
            continue;
        } else {
            column += own_width;
            atoms.push(ExcerptAtom { text: ch.into(), width: own_width, is_space: ch == ' ', highlighted, color });
            continue;
        };
        for piece in pieces.chars() {
            column += 1;
            atoms.push(ExcerptAtom { text: piece.into(), width: 1, is_space, highlighted, color });
        }
    }
    match line.span {
        Some(Span::EndOfLine) => {
            atoms.push(ExcerptAtom {
                text: " ".into(),
                width: 1,
                is_space: false,
                highlighted: true,
                color: Color::BLACK,
            });
        }
        // A span of nothing but whitespace must stay visible at a wrap.
        Some(Span::Bytes(_)) if atoms.iter().all(|atom| !atom.highlighted || atom.is_space) => {
            atoms.iter_mut().filter(|atom| atom.highlighted).for_each(|atom| atom.is_space = false);
        }
        _ => {}
    }
    atoms
}

/// Splits `atoms` into rows of at most `budget` cells.
///
/// A row ends at whitespace, which is dropped. A token wider than the row ends
/// after its last `/` or `#` that fits, else wherever the row is full.
fn wrap(atoms: &[ExcerptAtom], budget: usize) -> Vec<&[ExcerptAtom]> {
    let mut rows = Vec::new();
    let mut start = 0;
    loop {
        let mut width = 0;
        let Some(full) = (start..atoms.len()).find(|&at| {
            width += atoms[at].width;
            width > budget
        }) else {
            rows.push(&atoms[start..]);
            return rows;
        };
        // Whitespace that only indents the first token is no place to break.
        let token = (start..full).find(|&at| !atoms[at].is_space);
        let space = token.and_then(|token| (token..=full).rev().find(|&at| atoms[at].is_space));
        let (end, next) = if let Some(space) = space {
            let end = (start..space).rev().find(|&at| !atoms[at].is_space).map_or(space, |at| at + 1);
            let next = (space..atoms.len()).find(|&at| !atoms[at].is_space);
            (end, next.unwrap_or(atoms.len()))
        } else {
            let separator = (start..full).rev().find(|&at| matches!(atoms[at].text.as_str(), "/" | "#"));
            // Zero-width atoms can only lead a line, so `full` is past `start`.
            let end = separator.map_or(full, |at| at + 1).max(start + 1);
            (end, end)
        };
        rows.push(&atoms[start..end]);
        if next == atoms.len() {
            return rows;
        }
        start = next;
    }
}

/// The columns of one excerpt row.
struct Columns {
    pad: usize,
    gutter: usize,
    content: usize,
}

impl Columns {
    fn new(width: Width, padded: bool) -> Self {
        let width = width.capped_at(EXCERPT_MAX_WIDTH).as_columns().unwrap_or(EXCERPT_MAX_WIDTH).max(1) as usize;
        let pad = usize::from(padded && width >= PADDED_MIN);
        let gutter = if width >= GUTTER_MIN { GUTTER } else { 0 };
        Self { pad, gutter, content: width - 2 * pad - gutter }
    }

    fn total(&self) -> usize {
        2 * self.pad + self.gutter + self.content
    }
}

/// Draws the excerpt without color: `▶ ` before each marked line, and `^`
/// beneath the span on every row it reaches.
pub(crate) fn render_plain_excerpt(
    code: &str,
    language: &LanguageGrammar,
    highlighter: &CodeHighlighter,
    hint: &CodeExcerptHint,
    width: Width,
) -> MarkdownResult<String> {
    let columns = Columns::new(width, false);
    let mut rows = Vec::new();
    for line in source_lines(code, hint, language, highlighter)? {
        let atoms = atoms(&line, columns.content);
        for (index, row) in wrap(&atoms, columns.content).into_iter().enumerate() {
            let gutter = match columns.gutter {
                0 => "",
                _ if line.marked && index == 0 => "▶ ",
                _ => "  ",
            };
            let text: String = row.iter().map(|atom| atom.text.as_str()).collect();
            rows.push(format!("{gutter}{text}").trim_end().to_string());
            if row.iter().any(|atom| atom.highlighted) {
                let carets: String =
                    row.iter().map(|atom| if atom.highlighted { "^" } else { " " }.repeat(atom.width)).collect();
                rows.push(format!("{}{carets}", " ".repeat(columns.gutter)).trim_end().to_string());
            }
        }
    }
    Ok(rows.join("\n"))
}

/// Draws the excerpt as a shaded panel of uniform width with one shaded row
/// above and below it, and the span on its own background.
pub(crate) fn render_terminal_excerpt(
    code: &str,
    language: &LanguageGrammar,
    highlighter: &CodeHighlighter,
    hint: &CodeExcerptHint,
    width: Width,
    depth: ColorDepth,
) -> MarkdownResult<String> {
    let columns = Columns::new(width, true);
    let paint = SpanPaint::for_panel(highlighter, depth);
    let panel = paint.panel.sgr(true);
    let shaded_row = format!("\x1b[0m{panel}{}\x1b[0m", " ".repeat(columns.total()));

    let mut rows = vec![shaded_row.clone()];
    for line in source_lines(code, hint, language, highlighter)? {
        let atoms = atoms(&line, columns.content);
        for (index, row) in wrap(&atoms, columns.content).into_iter().enumerate() {
            let mut drawn = format!("\x1b[0m{panel}{}", " ".repeat(columns.pad));
            if columns.gutter > 0 {
                if line.marked && index == 0 {
                    let _ = write!(drawn, "{}\x1b[1m▶\x1b[22m ", paint.marker.sgr(false));
                } else {
                    drawn.push_str("  ");
                }
            }
            let mut used = 0;
            let mut open: Option<(bool, Paint)> = None;
            for atom in row {
                let color = paint.text(atom.color, atom.highlighted);
                if open.map(|(highlighted, _)| highlighted) != Some(atom.highlighted) {
                    if atom.highlighted {
                        let _ = write!(drawn, "{}\x1b[1;4m", paint.span.sgr(true));
                    } else if open.is_some() {
                        let _ = write!(drawn, "\x1b[22;24m{panel}");
                    }
                }
                if open != Some((atom.highlighted, color)) {
                    drawn.push_str(&color.sgr(false));
                    open = Some((atom.highlighted, color));
                }
                drawn.push_str(&atom.text);
                used += atom.width;
            }
            if matches!(open, Some((true, _))) {
                let _ = write!(drawn, "\x1b[22;24m{panel}");
            }
            drawn.push_str(&" ".repeat(columns.content - used + columns.pad));
            drawn.push_str("\x1b[0m");
            rows.push(drawn);
        }
    }
    rows.push(shaded_row);
    Ok(rows.join("\n"))
}

/// Draws the excerpt as an HTML code block whose span is a `<mark>` around
/// whole syntax runs, so the two never overlap.
///
/// The span's colors are inline: a fragment has no stylesheet, and a browser's
/// own yellow `<mark>` would leave dark-theme text unreadable. `inline_panel`
/// does the same for the panel around it.
pub(crate) fn render_html_excerpt(
    code: &str,
    language: &LanguageGrammar,
    highlighter: &CodeHighlighter,
    hint: &CodeExcerptHint,
    inline_panel: Option<&CodePanelColors>,
) -> MarkdownResult<String> {
    const MARK: &str = r#"<mark class="excerpt-highlight">"#;
    let paint = SpanPaint::for_panel(highlighter, ColorDepth::TrueColor);
    let panel = inline_panel.map(CodePanelColors::style_attribute).unwrap_or_default();
    let mut output = format!(r#"<div class="code-block code-block--excerpt"{panel}><pre><code"#);
    let label = language.to_string();
    if !label.is_empty() {
        let _ = write!(output, r#" class="language-{}""#, html_escape::encode_double_quoted_attribute(&label));
    }
    output.push('>');

    for (index, line) in source_lines(code, hint, language, highlighter)?.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        let mut open: Option<(bool, Paint)> = None;
        for (_, ch, color, highlighted) in line.chars() {
            let color = paint.text(color, highlighted);
            if open != Some((highlighted, color)) {
                let was_marked = matches!(open, Some((true, _)));
                if open.is_some() {
                    output.push_str("</span>");
                }
                if was_marked && !highlighted {
                    output.push_str("</mark>");
                } else if highlighted && !was_marked {
                    output.push_str(MARK);
                }
                let _ = write!(output, r#"<span style="color: {};"#, color.hex());
                if highlighted {
                    let _ = write!(
                        output,
                        " background-color: {}; font-weight: bold; text-decoration: underline;",
                        paint.span.hex()
                    );
                }
                output.push_str("\">");
                open = Some((highlighted, color));
            }
            if ch == '\t' {
                output.push(ch);
            } else {
                output.push_str(&html_escape::encode_text(&visible_char(ch)));
            }
        }
        if let Some((highlighted, _)) = open {
            output.push_str("</span>");
            if highlighted {
                output.push_str("</mark>");
            }
        }
        if line.span == Some(Span::EndOfLine) {
            let _ = write!(output, "{MARK}</mark>");
        }
    }
    output.push_str("</code></pre></div>\n");
    Ok(output)
}

/// A color as one terminal can draw it, with the RGB value it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Paint {
    rgb: (u8, u8, u8),
    code: PaintCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaintCode {
    Rgb,
    Indexed(u8),
    /// `0..=7` are the normal colors, `8..=15` the bright ones.
    Ansi(u8),
}

/// The xterm defaults for the 16 ANSI colors.
const ANSI_COLORS: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

impl Paint {
    fn new(rgb: (u8, u8, u8), depth: ColorDepth) -> Self {
        match depth {
            ColorDepth::TrueColor => Self { rgb, code: PaintCode::Rgb },
            ColorDepth::Enhanced => {
                let index = nearest(rgb, 16..=255, indexed_rgb);
                Self { rgb: indexed_rgb(index), code: PaintCode::Indexed(index) }
            }
            ColorDepth::Basic => Self::ansi(nearest(rgb, 0..=15, |index| ANSI_COLORS[usize::from(index)])),
            ColorDepth::Minimal | ColorDepth::None => {
                Self::ansi(nearest(rgb, 0..=7, |index| ANSI_COLORS[usize::from(index)]))
            }
        }
    }

    fn ansi(index: u8) -> Self {
        Self { rgb: ANSI_COLORS[usize::from(index)], code: PaintCode::Ansi(index) }
    }

    fn sgr(self, background: bool) -> String {
        let (r, g, b) = self.rgb;
        let shift = if background { 10 } else { 0 };
        match self.code {
            PaintCode::Rgb => format!("\x1b[{};2;{r};{g};{b}m", 38 + shift),
            PaintCode::Indexed(index) => format!("\x1b[{};5;{index}m", 38 + shift),
            PaintCode::Ansi(index @ 0..=7) => format!("\x1b[{}m", 30 + shift + u32::from(index)),
            PaintCode::Ansi(index) => format!("\x1b[{}m", 82 + shift + u32::from(index)),
        }
    }

    fn hex(self) -> String {
        let (r, g, b) = self.rgb;
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

/// The RGB value of an entry in the 256-color cube or gray ramp.
fn indexed_rgb(index: u8) -> (u8, u8, u8) {
    if index >= 232 {
        let gray = 8 + 10 * (index - 232);
        return (gray, gray, gray);
    }
    let level = |step: u8| if step == 0 { 0 } else { 55 + 40 * step };
    let cube = index - 16;
    (level(cube / 36), level(cube / 6 % 6), level(cube % 6))
}

fn nearest(
    rgb: (u8, u8, u8),
    palette: std::ops::RangeInclusive<u8>,
    color: impl Fn(u8) -> (u8, u8, u8),
) -> u8 {
    let square = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
    palette
        .min_by_key(|&index| {
            let (r, g, b) = color(index);
            square(r, rgb.0) + square(g, rgb.1) + square(b, rgb.2)
        })
        .unwrap_or_default()
}

/// The WCAG 2 contrast ratio of two colors.
fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let luminance = |(r, g, b): (u8, u8, u8)| {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// One panel's colors at one color depth.
struct SpanPaint {
    depth: ColorDepth,
    panel: Paint,
    marker: Paint,
    span: Paint,
    /// Text whose own color would be unreadable where it is drawn.
    fallback: Paint,
}

impl SpanPaint {
    fn for_panel(highlighter: &CodeHighlighter, depth: ColorDepth) -> Self {
        let background = highlighter.theme().settings.background.unwrap_or(Color::BLACK);
        // Judged by the panel actually drawn: some themes have one variant.
        let light = mode_for_background(background) == ColorMode::Light;
        let (span, marker, text) = if light {
            ((0xf9, 0xc6, 0xd3), (204, 36, 29), (0x1a, 0x1a, 0x1a))
        } else {
            ((0x8e, 0x24, 0x4d), (224, 108, 117), (255, 255, 255))
        };
        let span = match depth {
            // The nearest of 16 colors is a gray here, which would not stand out.
            ColorDepth::Basic | ColorDepth::Minimal | ColorDepth::None => Paint::ansi(if light { 5 } else { 1 }),
            _ => Paint::new(span, depth),
        };
        Self {
            depth,
            panel: Paint::new((background.r, background.g, background.b), depth),
            marker: Paint::new(marker, depth),
            span,
            fallback: Paint::new(text, depth),
        }
    }

    fn text(&self, color: Color, highlighted: bool) -> Paint {
        let paint = Paint::new((color.r, color.g, color.b), self.depth);
        let unreadable =
            if highlighted { contrast(paint.rgb, self.span.rgb) < MIN_CONTRAST } else { paint == self.panel };
        if unreadable { self.fallback } else { paint }
    }
}

#[cfg(test)]
mod tests;
