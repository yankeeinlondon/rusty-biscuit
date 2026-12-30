//! Authored source captured with an occurrence, for excerpts and quotations.
//!
//! A site is identified by an anchor (a frontmatter property path, or the
//! offending text as written), never by a line number. The source text is
//! shared (`Arc<str>`) across every occurrence captured from one loaded
//! document, and nothing here ever reads a file: an excerpt is cut from the
//! text the producer already held when it proved the site.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use simplified_schema::PropertyPath;
use simplified_schema::positions::build_position_map;

use crate::findings::DiagnosticExcerpt;

/// What a captured site identifies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventAnchor {
    /// A frontmatter or YAML property, by its path in the authoring file.
    Property(PropertyPath),
    /// Body text as written; `span` disambiguates repeated identical text
    /// within the capture.
    Text {
        /// The offending text as authored.
        written: String,
        /// Its byte range in the captured source.
        span: Range<usize>,
    },
}

/// One proven authored site and the text it was cut from.
///
/// Invariants: `region` and `marked` are character-boundary ranges of
/// `source`, `marked` lies within `region`, and `caret` (when present) is a
/// byte offset inside `marked`. A constructor that cannot prove these returns
/// `None`, so a site never carries unproven context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedSite {
    file: Option<PathBuf>,
    source: Arc<str>,
    anchor: EventAnchor,
    region: Range<usize>,
    marked: Range<usize>,
    value: Option<Range<usize>>,
    caret: Option<usize>,
    /// Whether the producer proved only the line `marked` covers, so a caret
    /// says more about the problem than the mark does.
    line_only: bool,
    /// The line number of `source`'s first byte: 1, except for a legacy
    /// one-line capture, whose source is that line alone.
    first_line: usize,
}

#[allow(missing_docs)]
impl CapturedSite {
    /// A site over `marked` within the authored `region` (a frontmatter block
    /// including both fences, a body, or a whole data file).
    pub fn new(file: Option<PathBuf>, source: Arc<str>, anchor: EventAnchor, region: Range<usize>, marked: Range<usize>) -> Option<Self> {
        let boundary = |offset: usize| source.is_char_boundary(offset);
        if region.start > region.end
            || marked.start > marked.end
            || region.end > source.len()
            || marked.start < region.start
            || marked.end > region.end
            || ![region.start, region.end, marked.start, marked.end].into_iter().all(boundary)
        {
            return None;
        }
        Some(Self { file, source, anchor, region, marked, value: None, caret: None, line_only: false, first_line: 1 })
    }

    /// The property at `path` of the Markdown document `source`: its key
    /// through the end of its value is marked, and the excerpt may show the
    /// whole frontmatter block, both `---` fences included. `None` when the
    /// document has no frontmatter or the path names no authored key or
    /// value (missing, or reached only through an alias).
    pub fn frontmatter_property(file: Option<PathBuf>, source: Arc<str>, path: &PropertyPath) -> Option<Self> {
        let block = biscuit_file::frontmatter::extract_frontmatter_block(&source).ok()??;
        let (yaml, region) = (block.yaml_span.clone(), without_bom(&source, block.block_span.clone()));
        Self::property_in(file, Arc::clone(&source), yaml, region, path)
    }

    /// The property at `path` of a plain YAML (or JSON) data file `source`:
    /// the whole capture is its region, with no fence boundary.
    pub fn data_property(file: Option<PathBuf>, source: Arc<str>, path: &PropertyPath) -> Option<Self> {
        let region = without_bom(&source, 0..source.len());
        Self::property_in(file, Arc::clone(&source), region.clone(), region, path)
    }

    /// The body text at `span` of the Markdown document `source`, with its
    /// caret at the span's start. The region starts after the frontmatter, so
    /// neither the anchor nor its context can reach into it.
    pub fn body_text(file: Option<PathBuf>, source: Arc<str>, span: Range<usize>) -> Option<Self> {
        let region = match biscuit_file::frontmatter::extract_frontmatter_block(&source) {
            Ok(Some(block)) => block.body_span,
            Ok(None) | Err(_) => without_bom(&source, 0..source.len()),
        };
        let written = source.get(span.clone())?.to_string();
        let caret = span.start;
        Self::new(file, Arc::clone(&source), EventAnchor::Text { written, span: span.clone() }, region, span)
            .map(|site| site.with_caret(caret))
    }

    /// The authored text at `span` of the Markdown document `source`,
    /// wherever it was written, with its caret at the span's start. A span
    /// inside the frontmatter block takes that block, both fences included, as
    /// its region; any other takes the body, so neither reaches into the
    /// other. `None` for a span that straddles the closing fence.
    pub fn authored_text(file: Option<PathBuf>, source: Arc<str>, span: Range<usize>) -> Option<Self> {
        let region = match biscuit_file::frontmatter::extract_frontmatter_block(&source) {
            Ok(Some(block)) if span.end <= block.block_span.end => without_bom(&source, block.block_span),
            Ok(Some(block)) => block.body_span,
            Ok(None) | Err(_) => without_bom(&source, 0..source.len()),
        };
        let written = source.get(span.clone())?.to_string();
        let caret = span.start;
        Self::new(file, Arc::clone(&source), EventAnchor::Text { written, span: span.clone() }, region, span)
            .map(|site| site.with_caret(caret))
    }

    /// The text at `span` of a plain data file `source` (YAML, JSON, or any
    /// file that is not Markdown), with its caret at the span's start: the
    /// whole capture is its region, with no fence boundary.
    pub fn data_text(file: Option<PathBuf>, source: Arc<str>, span: Range<usize>) -> Option<Self> {
        let region = without_bom(&source, 0..source.len());
        let written = source.get(span.clone())?.to_string();
        let caret = span.start;
        Self::new(file, Arc::clone(&source), EventAnchor::Text { written, span: span.clone() }, region, span)
            .map(|site| site.with_caret(caret))
    }

    /// One-based `line` of the Markdown document `source`, marked whole, for
    /// a producer that proved a line and no span within it. `caret` is a byte
    /// within the line, kept only when it is one.
    pub fn authored_line(file: Option<PathBuf>, source: Arc<str>, line: usize, caret: Option<usize>) -> Option<Self> {
        let mut start = 0;
        for _ in 1..line {
            start += source[start..].find('\n')? + 1;
        }
        let end = line_end(&source, source.len(), start);
        let end = start + without_cr(&source[start..end]).len();
        let mut site = Self::authored_text(file, source, start..end)?;
        site.caret = None;
        site.line_only = true;
        Some(match caret {
            Some(caret) => site.with_caret(start + caret),
            None => site,
        })
    }

    /// A legacy one-line capture as a site with no neighbors: the line is the
    /// whole region and is marked, and its caret is kept.
    pub fn from_excerpt(excerpt: &DiagnosticExcerpt) -> Self {
        let text = excerpt.text();
        let source: Arc<str> = Arc::from(text);
        let span = 0..text.len();
        let anchor = EventAnchor::Text { written: text.to_string(), span: span.clone() };
        let site = Self {
            file: excerpt.file().map(Path::to_path_buf),
            source,
            anchor,
            region: span.clone(),
            marked: span,
            value: None,
            caret: None,
            line_only: true,
            first_line: excerpt.line().max(1),
        };
        match excerpt.caret() {
            Some(caret) => site.with_caret(caret),
            None => site,
        }
    }

    fn property_in(file: Option<PathBuf>, source: Arc<str>, yaml: Range<usize>, region: Range<usize>, path: &PropertyPath) -> Option<Self> {
        let map = build_position_map(source.get(yaml.clone())?);
        let segments = path.segments();
        let (last, parent) = segments.split_last()?;
        let shift = |range: Range<usize>| range.start + yaml.start..range.end + yaml.start;
        let key = map.exact_range(parent, Some(last)).map(shift);
        let value = map.exact_range(segments, None).map(shift).map(|range| trim_end(&source, range)).filter(|range| !range.is_empty());
        let marked = match (&key, &value) {
            (Some(key), Some(value)) if value.start >= key.end => key.start..value.end,
            (Some(key), _) => key.clone(),
            (None, Some(value)) => value.clone(),
            (None, None) => return None,
        };
        let site = Self::new(file, source, EventAnchor::Property(path.clone()), region, marked)?;
        Some(match value {
            Some(value) => site.with_value(value),
            None => site,
        })
    }

    /// This site naming `file` as its authoring file, when the producer that
    /// cut it learned the file only afterwards. A named file is kept.
    #[must_use]
    pub fn in_file(mut self, file: PathBuf) -> Self {
        self.file.get_or_insert(file);
        self
    }

    /// The lexical value `template_value` quotes; it must lie within `marked`.
    #[must_use]
    pub fn with_value(mut self, value: Range<usize>) -> Self {
        if value.start <= value.end
            && value.start >= self.marked.start
            && value.end <= self.marked.end
            && self.source.is_char_boundary(value.start)
            && self.source.is_char_boundary(value.end)
        {
            self.value = Some(value);
        }
        self
    }

    /// A caret only at a byte proven inside the marked range.
    #[must_use]
    pub fn with_caret(mut self, caret: usize) -> Self {
        if caret >= self.marked.start && caret <= self.marked.end && self.source.is_char_boundary(caret) {
            self.caret = Some(caret);
        }
        self
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }
    pub fn source(&self) -> &Arc<str> {
        &self.source
    }
    pub fn anchor(&self) -> &EventAnchor {
        &self.anchor
    }
    pub fn region(&self) -> Range<usize> {
        self.region.clone()
    }
    pub fn marked(&self) -> Range<usize> {
        self.marked.clone()
    }
    pub fn caret(&self) -> Option<usize> {
        self.caret
    }

    /// The caret, when it names the problem more exactly than the marked
    /// range: the range is a whole line, or the caret lies past its start (an
    /// operand inside the property that holds it).
    fn point(&self) -> Option<usize> {
        self.caret.filter(|caret| self.line_only || *caret > self.marked.start)
    }

    /// Whether the region is the frontmatter block of a Markdown document.
    pub(crate) fn in_frontmatter(&self) -> bool {
        biscuit_file::frontmatter::extract_frontmatter_block(&self.source).is_ok_and(|block| {
            block.is_some_and(|block| self.region == without_bom(&self.source, block.block_span))
        })
    }

    /// The authored, unevaluated lexical text of the anchored value.
    pub fn value_text(&self) -> Option<&str> {
        self.value.clone().and_then(|range| self.source.get(range))
    }

    /// One-based line of the marked start.
    pub fn line(&self) -> usize {
        self.first_line + self.source[..self.marked.start].matches('\n').count()
    }

    /// Whether this site is still the one a location at `file` and one-based
    /// `line` names: the line is one the marked range spans (a type problem
    /// is located at a value below its key). A finding moved anywhere else
    /// must not show it.
    pub fn proves(&self, file: Option<&Path>, line: Option<usize>) -> bool {
        let last = self.first_line + self.source[..self.marked.end].matches('\n').count();
        self.file.as_deref() == file && line.is_some_and(|line| (self.line()..=last).contains(&line))
    }
}

/// The property path of an authored path as diagnostics display it:
/// dotted keys with bracketed list indexes and bracket-quoted keys
/// (`initialize[0].shell`, `with["a.b"]`). `None` for text that is not one.
pub fn authored_path(display: &str) -> Option<PropertyPath> {
    let mut segments = Vec::new();
    let mut rest = display;
    let mut key = String::new();
    while let Some(ch) = rest.chars().next() {
        match ch {
            '.' => {
                segments.push(std::mem::take(&mut key));
                rest = &rest[1..];
            }
            '[' => {
                if !key.is_empty() {
                    segments.push(std::mem::take(&mut key));
                }
                let close = rest.find(']')?;
                let inner = &rest[1..close];
                let segment = match inner.strip_prefix('"').and_then(|quoted| quoted.strip_suffix('"')) {
                    Some(quoted) => serde_json::from_str::<String>(&format!("\"{quoted}\"")).ok()?,
                    None => inner.parse::<usize>().ok()?.to_string(),
                };
                segments.push(segment);
                rest = &rest[close + 1..];
                if let Some(after) = rest.strip_prefix('.') {
                    rest = after;
                } else if !rest.is_empty() && !rest.starts_with('[') {
                    return None;
                }
            }
            _ => {
                key.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    if !key.is_empty() || segments.is_empty() {
        segments.push(key);
    }
    PropertyPath::from_segments(segments).ok()
}

/// `range` past a leading byte-order mark, which is never shown.
fn without_bom(source: &str, range: Range<usize>) -> Range<usize> {
    let bom = '\u{feff}'.len_utf8();
    if source.get(range.clone()).is_some_and(|text| text.starts_with('\u{feff}')) { range.start + bom..range.end } else { range }
}

/// `range` without trailing whitespace, so a block value ends on its last
/// written character.
fn trim_end(source: &str, range: Range<usize>) -> Range<usize> {
    let text = &source[range.clone()];
    range.start..range.start + text.trim_end().len()
}

/// Which captured site an excerpt placement names, compiled from its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExcerptTarget {
    /// `err.location`
    Primary,
    /// `err.related[N]`
    Related(usize),
    /// `err.cause.location`
    Cause,
}

/// Source inputs frozen with an occurrence before its message is prepared.
/// `related` pairs positionally with the occurrence's `related` facts.
#[derive(Debug, Clone, Default)]
pub struct CapturedSources {
    #[allow(missing_docs)]
    pub primary: Option<Arc<CapturedSite>>,
    #[allow(missing_docs)]
    pub related: Vec<Option<Arc<CapturedSite>>>,
}

/// The lines a placed excerpt shows, cut from one captured site.
///
/// Lines carry no number, and no human view shows [`Self::link_line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedExcerpt {
    /// The one-based line of the anchor.
    pub link_line: usize,
    /// The shown lines, top to bottom.
    pub lines: Vec<ExcerptLine>,
}

/// One shown line of a [`CapturedExcerpt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcerptLine {
    /// The line as authored, without its line ending. Tabs and control
    /// characters are left for the renderer's display-column rules.
    pub text: String,
    /// Whether the line holds part of the anchored site.
    pub marked: bool,
    /// The bytes of [`Self::text`] that are the problem. `None` on a context
    /// line, and on a marked one whose problem is a point the caret names or
    /// that holds no text.
    pub highlight: Option<Range<usize>>,
    /// The byte in [`Self::text`] the caret marks, only when the site proved
    /// one in this line.
    pub caret: Option<usize>,
}

/// Up to `context` lines above and below the whole marked range of `site`,
/// within its authored region.
///
/// Every line the marked range touches is marked, a blank one included.
/// Blank context lines at the outer edges are dropped, so the block never
/// starts or ends on a blank unmarked line. Work is bounded by the region,
/// whatever `context` asks for.
pub fn excerpt(site: &CapturedSite, context: usize) -> CapturedExcerpt {
    let source = &*site.source;
    let region = site.region.clone();
    let marked = site.marked.clone();
    let last = if marked.end > marked.start { source.floor_char_boundary(marked.end - 1) } else { marked.start };
    let first_start = line_start(source, region.start, marked.start);
    let last_end = line_end(source, region.end, last.max(first_start));

    let mut above = Vec::new();
    let mut start = first_start;
    while above.len() < context && start > region.start {
        let end = start - 1;
        start = line_start(source, region.start, end);
        above.push(start..end);
    }
    above.reverse();

    let mut below = Vec::new();
    let mut end = last_end;
    while below.len() < context && end < region.end {
        let next = end + 1;
        if next >= region.end {
            break;
        }
        end = line_end(source, region.end, next);
        below.push(next..end);
    }

    let blank = |range: &Range<usize>| without_cr(&source[range.clone()]).trim().is_empty();
    let leading = above.iter().take_while(|range| blank(range)).count();
    let trailing = below.iter().rev().take_while(|range| blank(range)).count();
    below.truncate(below.len() - trailing);

    let context_line = |range: Range<usize>| ExcerptLine { text: without_cr(&source[range]).to_string(), marked: false, highlight: None, caret: None };
    let mut lines: Vec<ExcerptLine> = above.into_iter().skip(leading).map(context_line).collect();
    let mut offset = first_start;
    for text in source[first_start..last_end].split('\n') {
        let shown = without_cr(text);
        let caret = site.caret.filter(|caret| *caret >= offset && *caret - offset <= shown.len()).map(|caret| caret - offset);
        let highlight = marked.start.max(offset) - offset..marked.end.clamp(offset, offset + shown.len()) - offset;
        let highlight = Some(highlight).filter(|range| site.point().is_none() && range.start < range.end);
        lines.push(ExcerptLine { text: shown.to_string(), marked: true, highlight, caret });
        offset += text.len() + 1;
    }
    lines.extend(below.into_iter().map(context_line));
    CapturedExcerpt { link_line: site.line(), lines }
}

/// The start of the line holding byte `at`, no earlier than `floor`.
fn line_start(source: &str, floor: usize, at: usize) -> usize {
    source[floor..at].rfind('\n').map_or(floor, |index| floor + index + 1)
}

/// The end (before its `\n`) of the line holding byte `at`, no later than
/// `ceiling`.
fn line_end(source: &str, ceiling: usize, at: usize) -> usize {
    source[at..ceiling].find('\n').map_or(ceiling, |index| at + index)
}

fn without_cr(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}
