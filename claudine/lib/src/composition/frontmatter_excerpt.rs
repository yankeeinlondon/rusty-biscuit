//! Focused frontmatter YAML for an error-attached source excerpt.
//!
//! When a composition error is rooted in a prompt file's YAML frontmatter, the
//! report is far easier to act on if it shows the lines involved. A
//! [`FrontmatterExcerpt`] holds only the focused regions of the block: each
//! located line with [`EXCERPT_CONTEXT_LINES`] of context either side, plus the
//! header lines that enclose it (a `$schema:` parent, the `- …` line opening a
//! union arm). It renders the regions in one [`CodeBlock`] with source line
//! numbers and a `⋮` row for each gap. When nothing is locatable, no
//! excerpt is captured; the whole block renders only when the focused regions
//! already cover every line of it.
//!
//! Line *selection* comes from `biscuit-terminal`'s
//! [`SourceContext::focused_line_regions`]; this module resolves Claudine's
//! property paths (sequence indexes, re-rooted task paths, `$schema`
//! declarations) to the lines it focuses.
//!
//! The excerpt is attached to an error at the render boundary (see
//! `CompositionError::enrich_frontmatter`) and appended after the primary
//! diagnostic by legacy block renderers. Their appendix is withheld in
//! non-TTY output. Shared document entries instead take each finding's
//! authored site, cut from the source text this capture retains, through
//! `report_diagnostics`, under that renderer's stream policy; they never open
//! the source again.

use std::path::PathBuf;
use std::sync::Arc;

use biscuit_terminal::discovery::detection::ColorDepth;
use biscuit_terminal::errors::SourceContext;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use darkmatter::markdown::CodeBlock;
use darkmatter::markdown::dsl::CodeBlockMeta;
use darkmatter::user_events::source::{CapturedSite, authored_path};
use simplified_schema::{PropertyPath, mapping_separator};

/// Lines of context shown above and below each focused line (ruling D2; there
/// is deliberately no configuration surface).
pub const EXCERPT_CONTEXT_LINES: usize = 3;

/// The focused regions of a frontmatter block, rendered as a YAML
/// [`CodeBlock`] appended to an error report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontmatterExcerpt {
    /// Non-adjacent runs of source lines, ascending.
    regions: Vec<ExcerptRegion>,
    /// Whether stderr was a TTY when the excerpt was captured. Gates rendering:
    /// non-TTY output omits the excerpt entirely.
    stderr_is_tty: bool,
    /// The file that owns the lines, when capture held a resolved source.
    document: Option<PathBuf>,
    primary_lines: std::collections::BTreeMap<String, usize>,
    schema_pointer_lines: std::collections::BTreeMap<String, usize>,
    /// Boxed so the error variant carrying an excerpt stays small.
    retained: Box<RetainedSites>,
}

/// The authored sites a capture hands to a template's placed excerpt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct RetainedSites {
    /// The whole document the capture was cut from, shared by every site.
    source: Option<Arc<str>>,
    /// Each located property's authored site, keyed like `primary_lines` and
    /// `schema_pointer_lines`.
    sites: std::collections::BTreeMap<String, Arc<CapturedSite>>,
    /// The site of the one property the failure is about. A capture of
    /// several findings leaves it unset; each finding then reads
    /// [`FrontmatterExcerpt::property_site`].
    captured: Option<Arc<CapturedSite>>,
}

/// One contiguous run of frontmatter source lines.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ExcerptRegion {
    /// The run's source text, with a newline for every selected line.
    text: String,
    /// 1-based source-file line of the run's first line.
    start_line: usize,
    /// 1-based source-file lines to highlight within the run.
    highlighted: Vec<usize>,
}

impl FrontmatterExcerpt {
    /// Capture the excerpt for one dotted frontmatter property
    /// (e.g. `"success.message"`, `"initialize[1].set"`).
    ///
    /// ## Returns
    ///
    /// `None` when `source_text` has no well-formed frontmatter block or the
    /// property cannot be located in it.
    pub fn capture(source_text: &str, property: &str, stderr_is_tty: bool) -> Option<Self> {
        Some(Self::capture_properties(source_text, &[property], stderr_is_tty)?.anchored_at(property))
    }

    /// Capture the union of the excerpts for several dotted frontmatter
    /// properties. Properties that cannot be located are skipped.
    ///
    /// ## Returns
    ///
    /// `None` when `source_text` has no well-formed frontmatter block or none
    /// of the properties can be located.
    pub fn capture_properties(
        source_text: &str,
        properties: &[impl AsRef<str>],
        stderr_is_tty: bool,
    ) -> Option<Self> {
        let block = capture_frontmatter_block(source_text)?;
        let located: Vec<(&str, usize)> = properties
            .iter()
            .filter_map(|property| Some((property.as_ref(), locate_property_line(&block, property.as_ref())?)))
            .collect();
        let mut excerpt = Self::focus(&block, located.iter().map(|(_, line)| *line).collect(), stderr_is_tty)?;
        let source: Arc<str> = Arc::from(source_text);
        for (property, line) in located {
            if let Some(site) = authored_path(property).and_then(|path| site_of(&source, &path, line)) {
                excerpt.retained.sites.insert(property.to_string(), site);
            }
        }
        excerpt.retained.source = Some(source);
        Some(excerpt)
    }

    /// This capture naming `property`, one of the properties it located, as
    /// the site the failure is about. A property with no authored site (not
    /// located, or displaced by a supplied value and so never captured)
    /// leaves the capture unanchored.
    #[must_use]
    pub(crate) fn anchored_at(mut self, property: &str) -> Self {
        self.retained.captured = self.retained.sites.get(property).cloned();
        self
    }

    /// Capture the excerpt for properties a schema problem names.
    ///
    /// Each property is shown where the document sets it (an exact frontmatter
    /// key, when one exists) and where `$schema` declares it: under an inline
    /// `$schema` mapping, or in every arm of a `$schema` union.
    ///
    /// ## Returns
    ///
    /// `None` when `source_text` has no well-formed frontmatter block or no
    /// property is found in either place.
    pub fn capture_schema_properties(
        source_text: &str,
        properties: &[impl AsRef<str>],
        stderr_is_tty: bool,
    ) -> Option<Self> {
        let block = capture_frontmatter_block(source_text)?;
        let located = located_paths(&block);
        let lines = properties
            .iter()
            .flat_map(|property| {
                let property = property.as_ref();
                located
                    .iter()
                    .filter(move |(path, _)| path == property || declares(path, property))
                    .map(|(_, line)| *line)
            })
            .collect();
        let mut excerpt = Self::focus(&block, lines, stderr_is_tty)?;
        let source: Arc<str> = Arc::from(source_text);
        for property in properties {
            let property = property.as_ref();
            let authored = located.iter().find(|(path, _)| path == property);
            let mut declarations = located.iter().filter(|(path, _)| declares(path, property));
            let first = declarations.next();
            let sole_declaration = declarations.next().is_none().then_some(first).flatten();
            if let Some((path, line)) = authored.or(sole_declaration) {
                excerpt.primary_lines.insert(property.to_string(), *line);
                if let Some(site) = authored_path(path).and_then(|path| site_of(&source, &path, *line)) {
                    excerpt.retained.sites.insert(property.to_string(), site);
                }
            }
        }
        excerpt.retained.source = Some(source);
        Some(excerpt)
    }

    /// Capture schema positions whose decoded pointer cannot be represented
    /// by the display path. Keep the declaration highlights for ordinary keys.
    /// Such a pointer's site is resolved by its exact segments, so a key
    /// holding a dot or bracket is one key. An undeclared or removed key is
    /// located and keyed by its own pointer (`offending_pointer`), never by
    /// the object that owns it.
    pub(crate) fn capture_validation_properties(
        source_text: &str,
        properties: &[String],
        problems: &[simplified_schema::ValidationProblem],
        supplied: &std::collections::BTreeSet<String>,
        stderr_is_tty: bool,
    ) -> Option<Self> {
        use super::error::{offending_pointer, pointer_to_dotted};

        let exact_names: std::collections::BTreeSet<_> = problems.iter().filter(|problem| {
            problem.instance_path.segments().iter().chain(&problem.offending_property).any(|segment| {
                segment.is_empty() || segment.contains(['.', '[', ']'])
                    || segment.bytes().all(|byte| byte.is_ascii_digit())
            })
        }).map(|problem| pointer_to_dotted(&offending_pointer(problem))).collect();
        if exact_names.is_empty() {
            return Self::capture_schema_properties(source_text, properties, stderr_is_tty);
        }
        let legacy_properties: Vec<_> = properties.iter().filter(|property| !exact_names.contains(*property)).collect();
        let legacy = Self::capture_schema_properties(source_text, &legacy_properties, stderr_is_tty);
        let block = capture_frontmatter_block(source_text)?;
        let yaml = biscuit_file::frontmatter::extract_frontmatter_block(&block).ok()??;
        let positions = simplified_schema::PositionMap::deferred(std::sync::Arc::from(yaml.yaml));
        let source = legacy.as_ref().and_then(|excerpt| excerpt.retained.source.clone()).unwrap_or_else(|| Arc::from(source_text));
        let mut pointer_sites = std::collections::BTreeMap::new();
        let pointer_lines: std::collections::BTreeMap<_, _> = problems.iter().filter_map(|problem| {
            let segments = problem.instance_path.segments();
            let pointer = offending_pointer(problem);
            if !exact_names.contains(&pointer_to_dotted(&pointer))
                || segments.first().is_some_and(|key| supplied.contains(key))
                || problem.default.is_some() || problem.caller_file.is_some()
            {
                return None;
            }
            let offset = positions.exact_offset(segments, problem.offending_property.as_deref())?;
            let (line, _) = biscuit_file::source_position(&block, yaml.yaml_span.start + offset)?;
            let exact = segments.iter().cloned().chain(problem.offending_property.clone());
            if let Some(site) = PropertyPath::from_segments(exact).ok().and_then(|path| site_of(&source, &path, line)) {
                pointer_sites.insert(pointer.clone(), site);
            }
            Some((pointer, line))
        }).collect();
        let mut lines: Vec<_> = legacy.iter().flat_map(|excerpt| &excerpt.regions)
            .flat_map(|region| region.highlighted.iter().copied()).collect();
        lines.extend(pointer_lines.values().copied());
        let mut excerpt = Self::focus(&block, lines, stderr_is_tty)?;
        if let Some(legacy) = legacy {
            excerpt.primary_lines = legacy.primary_lines;
            excerpt.retained.sites = legacy.retained.sites;
        }
        excerpt.retained.sites.extend(pointer_sites);
        excerpt.schema_pointer_lines = pointer_lines;
        excerpt.retained.source = Some(source);
        Some(excerpt)
    }

    /// Capture an excerpt for a schema-body parse failure, mapping a byte span
    /// within the offending property's type-and-constraint string to a source
    /// line.
    ///
    /// `property` is the dotted schema-property path (e.g. `"$schema.spec"`) the
    /// typed `SchemaError::Grammar` failure was attributed to. The byte span is
    /// an offset **into that property's type-and-constraint string** (not the
    /// document), so it is mapped to a source line by counting the line-breaks
    /// the span crosses inside the property's value region. For the usual
    /// single-line type string (`spec: file(required, match(...))`) the span
    /// crosses no line-break and the highlight lands on the property line; for a
    /// multi-line YAML block scalar it advances to the continuation line the span
    /// points into.
    ///
    /// When `property` is `None`, or the property cannot be located, the
    /// highlight falls back to the `$schema` parent line.
    ///
    /// The captured site is the located property, never a column within it:
    /// the span counts bytes of the lexed type string, which the YAML may
    /// spell differently (quoting, folding), so it proves no source byte.
    ///
    /// ## Returns
    ///
    /// `None` when `source_text` has no well-formed frontmatter block or
    /// neither the property nor `$schema` can be located.
    pub fn capture_schema_span(
        source_text: &str,
        property: Option<&str>,
        span_start: usize,
        stderr_is_tty: bool,
    ) -> Option<Self> {
        let block = capture_frontmatter_block(source_text)?;
        let located = property.and_then(|p| Some((p, locate_property_line(&block, p)?)));
        let (anchor, line) = match located {
            Some((property, line)) => (property, line + value_line_offset(&block, line, span_start)),
            None => ("$schema", locate_property_line(&block, "$schema")?),
        };
        let mut excerpt = Self::focus(&block, vec![line], stderr_is_tty)?;
        let source: Arc<str> = Arc::from(source_text);
        excerpt.retained.captured = authored_path(anchor).and_then(|path| site_of(&source, &path, line));
        excerpt.retained.source = Some(source);
        Some(excerpt)
    }

    /// Capture the excerpt around a 1-based source line.
    ///
    /// Used where the error carries a document line rather than a property: a
    /// YAML parse error with a location, or `FrontmatterFenceMismatch`, whose
    /// offending token is the delimiter itself. The block is the `---`
    /// frontmatter, or else a matched dash-only (`----`+) near-miss fence pair.
    ///
    /// ## Returns
    ///
    /// `None` when `source_text` has neither block, or `line` is outside it.
    pub fn capture_line(source_text: &str, line: usize, stderr_is_tty: bool) -> Option<Self> {
        let block = capture_frontmatter_block(source_text)
            .or_else(|| capture_near_miss_frontmatter_block(source_text))?;
        let mut excerpt = Self::focus(&block, vec![line], stderr_is_tty)?;
        excerpt.retained.source = Some(Arc::from(source_text));
        Some(excerpt)
    }

    /// Capture the token of `property` in `document`'s text: its key when
    /// `at_key`, else the start of its value (the key, for a property written
    /// with no value). The caret is that token's first byte, which the
    /// document's own text proves. A Markdown document is read in its
    /// frontmatter block; any other file is a plain data file, whole.
    ///
    /// ## Returns
    ///
    /// `None` when the property is not written in `source_text`, or is
    /// reached only through an alias.
    pub(crate) fn capture_token(
        source_text: &str,
        document: &std::path::Path,
        property: &str,
        at_key: bool,
        stderr_is_tty: bool,
    ) -> Option<Self> {
        Self::capture_token_at(source_text, document, &authored_path(property)?, at_key, stderr_is_tty)
    }

    /// [`Self::capture_token`] for a property named by its exact segments,
    /// so a key holding a dot is one key.
    pub(crate) fn capture_token_at(
        source_text: &str,
        document: &std::path::Path,
        path: &PropertyPath,
        at_key: bool,
        stderr_is_tty: bool,
    ) -> Option<Self> {
        let source: Arc<str> = Arc::from(source_text);
        let file = Some(document.to_path_buf());
        let markdown = super::sequence::data::is_markdown(document);
        let written = if markdown {
            CapturedSite::frontmatter_property(None, Arc::clone(&source), path)?
        } else {
            CapturedSite::data_property(None, Arc::clone(&source), path)?
        };
        let marked = written.marked();
        let value = written.value_text().and_then(|text| {
            let start = marked.end.checked_sub(text.len())?;
            (source.get(start..marked.end) == Some(text)).then_some(start)
        });
        let offset = if at_key { marked.start } else { value.unwrap_or(marked.start) };
        let site = if markdown {
            CapturedSite::authored_text(file, Arc::clone(&source), offset..offset)?
        } else {
            CapturedSite::data_text(file, Arc::clone(&source), offset..offset)?
        };
        let block = if markdown { capture_frontmatter_block(source_text)? } else { source_text.to_string() };
        let mut excerpt = Self::focus(&block, vec![site.line()], stderr_is_tty)?;
        excerpt.document = Some(document.to_path_buf());
        excerpt.retained.source = Some(source);
        excerpt.retained.captured = Some(Arc::new(site));
        Some(excerpt)
    }

    /// Capture the authored site of a lifecycle call `failure` in its
    /// document's text: the action's property, with the caret Darkmatter
    /// proves inside the call scalar (an operand, a token, or an insertion
    /// point). The focused line is the caret's, or the property's when no
    /// range inside the scalar is proven.
    ///
    /// ## Returns
    ///
    /// `None` when the property is not written in `source_text`.
    pub(crate) fn capture_call(
        source_text: &str,
        failure: &darkmatter::lifecycle::error::LifecycleCallFailure,
        stderr_is_tty: bool,
    ) -> Option<Self> {
        let source: Arc<str> = Arc::from(source_text);
        let markdown = super::sequence::data::is_markdown(&failure.source_path);
        let site = failure.located_site(None, Arc::clone(&source), markdown)?;
        let line = site.caret().map_or_else(|| site.line(), |caret| 1 + source[..caret].matches('\n').count());
        let block = if markdown { capture_frontmatter_block(source_text)? } else { source_text.to_string() };
        let mut excerpt = Self::focus(&block, vec![line], stderr_is_tty)?;
        excerpt.retained.source = Some(source);
        excerpt.retained.captured = Some(Arc::new(site));
        Some(excerpt)
    }

    /// Focus `block` (whose line 1 is the source file's line 1) on `lines`.
    fn focus(block: &str, lines: Vec<usize>, stderr_is_tty: bool) -> Option<Self> {
        let context = SourceContext::with_frontmatter(
            PathBuf::new(),
            PathBuf::new(),
            block,
            Some(0..block.len()),
        );
        let source_lines: Vec<&str> = block.lines().collect();
        let regions = context
            .focused_line_regions(&lines, EXCERPT_CONTEXT_LINES)?
            .into_iter()
            .map(|region| {
                let mut text = source_lines[region.start_line - 1..region.end_line].join("\n");
                text.push('\n');
                ExcerptRegion {
                    text,
                    start_line: region.start_line,
                    highlighted: region.highlighted,
                }
            })
            .collect();
        Some(Self {
            regions,
            stderr_is_tty,
            document: None,
            primary_lines: Default::default(),
            schema_pointer_lines: Default::default(),
            retained: Default::default(),
        })
    }

    pub(crate) fn in_document(mut self, path: &std::path::Path) -> Self {
        if self.document.is_none() { self.document = Some(path.to_path_buf()); }
        let document = self.document.clone().unwrap_or_else(|| path.to_path_buf());
        let named = |site: Arc<CapturedSite>| Arc::new(Arc::unwrap_or_clone(site).in_file(document.clone()));
        self.retained.captured = self.retained.captured.take().map(named);
        self.retained.sites = std::mem::take(&mut self.retained.sites).into_iter().map(|(property, site)| (property, named(site))).collect();
        self
    }

    /// The authored site of the one property the failure is about.
    pub(crate) fn captured(&self) -> Option<&Arc<CapturedSite>> {
        self.retained.captured.as_ref()
    }

    /// The authored site of the property a schema problem's `pointer` names
    /// (for an undeclared or removed key, the key's own pointer, not its
    /// owner's), resolved like [`Self::property_line`].
    pub(crate) fn property_site(&self, pointer: &str) -> Option<&Arc<CapturedSite>> {
        self.retained.sites.get(pointer).or_else(|| self.retained.sites.get(&super::error::pointer_to_dotted(pointer)))
    }

    /// The retained line `line` as a site, marked whole with no caret, for a
    /// finding whose producer proved the line and no property path the
    /// source resolves (a path re-rooted under its task, a parser's line).
    pub(crate) fn site_at_line(&self, line: usize) -> Option<Arc<CapturedSite>> {
        self.retained_line(line)?;
        CapturedSite::authored_line(self.document.clone(), Arc::clone(self.retained.source.as_ref()?), line, None).map(Arc::new)
    }

    pub(crate) fn document(&self) -> Option<&std::path::Path> {
        self.document.as_deref()
    }

    pub(crate) fn property_line(&self, pointer: &str) -> Option<usize> {
        self.schema_pointer_lines.get(pointer)
            .or_else(|| self.primary_lines.get(&super::error::pointer_to_dotted(pointer))).copied()
    }

    /// The retained authored line at `line`, independent of the legacy
    /// appendix's TTY policy. No source is opened while projecting a report.
    pub(crate) fn retained_line(&self, line: usize) -> Option<&str> {
        self.regions.iter().find_map(|region| {
            line.checked_sub(region.start_line).and_then(|offset| region.text.lines().nth(offset))
        })
    }

    /// The focus when capture proved exactly one line. A multi-property
    /// excerpt does not establish which line is a finding's primary site.
    pub(crate) fn single_focus(&self) -> Option<usize> {
        let mut lines = self.regions.iter().flat_map(|region| region.highlighted.iter().copied());
        let line = lines.next()?;
        lines.next().is_none().then_some(line)
    }

    /// Render the excerpt as a trailing appendix for an error report.
    ///
    /// Returns an empty string in non-TTY output (privacy gating). Otherwise
    /// returns a blank-line separator and one YAML [`CodeBlock`], numbered
    /// with source lines, with a `⋮` row for each gap. SGR and
    /// OSC 8 escapes are stripped when the terminal has no color depth, so
    /// redirected / `NO_COLOR` output stays plain text.
    pub fn render_appendix(&self, term: &Terminal) -> String {
        if !self.stderr_is_tty {
            return String::new();
        }
        let mut meta = CodeBlockMeta::default();
        for line in self.regions.iter().flat_map(|region| &region.highlighted) {
            meta.highlight.add_line(*line);
        }
        let regions = self.regions.iter().map(|region| (region.start_line, region.text.as_str()));
        let rendered = CodeBlock::render_terminal_excerpt("yaml", regions, meta, term);
        let rendered = rendered.trim_end_matches('\n');
        let body = if matches!(term.color_depth, ColorDepth::None) {
            strip_escape_codes(rendered)
        } else {
            rendered.to_owned()
        };
        format!("\n\n{body}")
    }
}

/// Carried opaquely by a [`DiagnosticSnapshot`](crate::diagnostics::DiagnosticSnapshot)
/// so a restored diagnostic renders the same appendix.
impl darkmatter::lifecycle::SourceAppendix for FrontmatterExcerpt {
    fn render_appendix(&self, term: &Terminal) -> String {
        FrontmatterExcerpt::render_appendix(self, term)
    }
}

#[cfg(test)]
impl FrontmatterExcerpt {
    /// Test-only accessor for the first highlighted line.
    pub fn highlight_line(&self) -> Option<usize> {
        self.highlighted_lines().first().copied()
    }

    /// Test-only accessor for every highlighted line, ascending.
    pub fn highlighted_lines(&self) -> Vec<usize> {
        self.regions
            .iter()
            .flat_map(|region| region.highlighted.iter().copied())
            .collect()
    }

    /// Test-only accessor for each region's inclusive source-line span.
    pub fn line_spans(&self) -> Vec<(usize, usize)> {
        self.regions
            .iter()
            .map(|region| (region.start_line, region.start_line + region.text.lines().count() - 1))
            .collect()
    }
}

/// The site of `path` in the document `source`, kept only when the lines it
/// marks hold `line`, the line the capture located for it.
fn site_of(source: &Arc<str>, path: &PropertyPath, line: usize) -> Option<Arc<CapturedSite>> {
    CapturedSite::frontmatter_property(None, Arc::clone(source), path)
        .filter(|site| site.proves(None, Some(line)))
        .map(Arc::new)
}

/// Whether the located `path` is a `$schema` declaration of `property`: under
/// an inline `$schema` mapping (`$schema.spec`) or in a union arm
/// (`$schema[1].spec`).
fn declares(path: &str, property: &str) -> bool {
    let Some(rest) = path.strip_prefix("$schema") else {
        return false;
    };
    let rest = match rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        Some((index, tail)) if index.parse::<usize>().is_ok() => tail,
        _ => rest,
    };
    rest.strip_prefix('.') == Some(property)
}

/// Capture the frontmatter block **including** its `---` delimiter lines.
///
/// Unlike [`capture_frontmatter_yaml`](super::mismatch::capture_frontmatter_yaml),
/// which returns only the interior, this keeps the delimiters so a rendered
/// [`CodeBlock`]'s 1-based line numbers line up with the source file (whose
/// frontmatter always opens on line 1). A single trailing line-ending after the
/// closing delimiter is stripped; all interior line-endings are preserved.
///
/// ## Returns
///
/// `None` when `text` has no well-formed frontmatter block (no leading `---`
/// line, or no closing `---` line).
pub fn capture_frontmatter_block(text: &str) -> Option<String> {
    let mut lines = text.split_inclusive('\n');

    let opening = lines.next()?;
    if opening.trim() != "---" {
        return None;
    }

    let mut end = opening.len();
    for line in lines {
        end += line.len();
        if line.trim() == "---" {
            let block = &text[..end];
            return Some(block.strip_suffix('\n').unwrap_or(block).to_string());
        }
    }

    None
}

/// Capture a near-miss frontmatter block **including** its `----`+ delimiter lines.
///
/// This is the counterpart to [`capture_frontmatter_block`] for the malformed
/// dash-only fence case. It recognizes a matched pair of four-or-more dash
/// fences (`----`/`-----`/...) and returns the full block, delimiters included,
/// so line 1 in the captured block equals line 1 in the source file.
///
/// ## Returns
///
/// `None` when `text` has no matched near-miss dash-only fence pair at the top
/// of the document.
pub fn capture_near_miss_frontmatter_block(text: &str) -> Option<String> {
    let mut lines = text.split_inclusive('\n');

    let opening = lines.next()?;
    let opening_trimmed = opening.trim();
    if !is_dash_only_fence(opening_trimmed) || opening_trimmed.len() < 4 {
        return None;
    }

    let mut end = opening.len();
    for line in lines {
        end += line.len();
        if line.trim() == opening_trimmed {
            let block = &text[..end];
            return Some(block.strip_suffix('\n').unwrap_or(block).to_string());
        }
    }

    None
}

/// Returns `true` when `text` is non-empty and contains only `-` characters.
fn is_dash_only_fence(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b == b'-')
}

/// Locate the 1-based line of a dotted frontmatter property within a captured
/// `block` (delimiters included).
///
/// Resolves nested keys and sequence indexes by indentation. A semantic path
/// whose document root differs from its authored YAML root may match a unique
/// suffix; ambiguous suffixes are refused. Blank and comment lines are skipped.
///
/// ## Examples
///
/// ```ignore
/// // block line 1 is `---`; `success.message` resolves to its file line.
/// assert_eq!(locate_property_line(block, "success.message"), Some(16));
/// ```
pub fn locate_property_line(block: &str, dotted_property: &str) -> Option<usize> {
    let located = located_paths(block);
    if let Some((_, line)) = located.iter().find(|(path, _)| path == dotted_property) {
        return Some(*line);
    }

    let mut suffix = dotted_property;
    while let Some((_, remainder)) = suffix.split_once('.') {
        suffix = remainder;
        let matches = located
            .iter()
            .filter(|(path, _)| path == suffix || path.ends_with(&format!(".{suffix}")))
            .collect::<Vec<_>>();
        if let [(_, line)] = matches.as_slice() {
            return Some(*line);
        }
    }
    None
}

/// Every key and sequence item in `block` as a dotted path (`a.b[0].c`) with
/// its 1-based line.
///
/// A `- key: …` line yields both the item (`a[0]`) and its first key
/// (`a[0].key`); the item's later keys sit at the key's column, so they are
/// its siblings (`a[0].other`), not its children.
fn located_paths(block: &str) -> Vec<(String, usize)> {
    let mut parents: Vec<(isize, String)> = Vec::new();
    let mut indexes = std::collections::HashMap::<(isize, String), usize>::new();
    let mut located = Vec::<(String, usize)>::new();

    for (idx, line) in block.lines().enumerate() {
        if is_blank_or_comment(line) || line.trim() == "---" {
            continue;
        }
        let indent = indent_of(line);
        while parents
            .last()
            .is_some_and(|(parent_indent, _)| *parent_indent >= indent)
        {
            parents.pop();
        }
        let parent = parents.last().map_or("", |(_, path)| path.as_str()).to_string();
        let trimmed = line.trim_start();

        if trimmed == "-" || trimmed.starts_with("- ") {
            let counter = indexes.entry((indent, parent.clone())).or_default();
            let item = format!("{parent}[{counter}]");
            *counter += 1;
            located.push((item.clone(), idx + 1));
            parents.push((indent, item.clone()));

            let rest = &trimmed[1..];
            let body = rest.trim_start();
            if let Some(key) = key_name(body) {
                let key_col = indent + 1 + (rest.len() - body.len()) as isize;
                let path = join_property(&item, key);
                located.push((path.clone(), idx + 1));
                parents.push((key_col, path));
            }
        } else if let Some(key) = key_name(trimmed) {
            let path = join_property(&parent, key);
            located.push((path.clone(), idx + 1));
            parents.push((indent, path));
        }
    }
    located
}

fn join_property(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_string()
    } else {
        format!("{parent}.{key}")
    }
}

/// Map a byte offset within a property's type-and-constraint string to the
/// number of source line-breaks it crosses, so a schema-grammar `span` can
/// advance the highlight onto the right continuation line of a multi-line value.
///
/// `property_line` is the 1-based source line of the `key:` entry inside `block`.
/// The property's value text is everything after the first `:` on that line plus
/// any deeper-indented continuation lines (a YAML block scalar). The returned
/// offset is `0` for the common single-line type string, since its value text
/// holds no line-break before `span_start`.
fn value_line_offset(block: &str, property_line: usize, span_start: usize) -> usize {
    let lines: Vec<&str> = block.lines().collect();
    let Some(key_idx) = property_line.checked_sub(1).filter(|&i| i < lines.len()) else {
        return 0;
    };
    let key_indent = indent_of(lines[key_idx]);

    // Reconstruct the value text exactly as the schema lexer saw it: the inline
    // remainder after `key:`, then each deeper-indented continuation line joined
    // by the `\n` the lexer's span counts against.
    let key_line = lines[key_idx];
    let inline = mapping_separator(key_line, false)
        .map_or("", |colon| key_line[colon + 1..].trim_start());
    let mut value = String::from(inline);
    for line in &lines[key_idx + 1..] {
        if is_blank_or_comment(line) {
            value.push('\n');
            continue;
        }
        if indent_of(line) <= key_indent {
            break;
        }
        value.push('\n');
        value.push_str(line.trim_start());
    }

    // Clamp to a char boundary at or below `span_start` so a span landing mid
    // UTF-8 sequence (e.g. a non-ASCII description) never panics the slice.
    let mut end = span_start.min(value.len());
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].matches('\n').count()
}

/// The byte-width of a line's leading spaces, as a signed value for comparison
/// against the synthetic `-1` root indent.
fn indent_of(line: &str) -> isize {
    (line.len() - line.trim_start().len()) as isize
}

fn is_blank_or_comment(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// Extract the mapping key from a `key: value` line, or `None` when the line is
/// not a plain mapping entry (e.g. a list item or a bare scalar). A `:` inside
/// the key (`a:b: value`, `'x: y': value`) stays part of it.
fn key_name(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.starts_with('-') {
        return None;
    }
    let key = trimmed[..mapping_separator(trimmed, false)?].trim();
    Some(key.trim_matches(|c| c == '"' || c == '\''))
}

#[cfg(test)]
mod tests;
