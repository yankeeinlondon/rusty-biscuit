//! Engine helpers for transclusion insertion and heading handling.
//!
//! [`TransclusionEngine`] owns the prepare/resolve/render transclusion logic
//! lifted off `impl Markdown`. It borrows the document being composed and
//! drives directive preparation, concurrent resolution, and content rendering;
//! the pipeline driver applies the resolved spans back onto the document.

use crate::markdown::Markdown;
use crate::markdown::compose::cache;
use crate::markdown::compose::cache::operation::CacheableOperation;
use crate::markdown::compose::context::effective_state::{self as state, EffectiveStateBuilder};
use crate::markdown::compose::context::options::SourceOpening;
use crate::markdown::compose::{
    ComposeOperation, ComposeReport, ComposeSource, ComposeWarning, EffectiveState,
};
use crate::markdown::compose::{
    file_links, indent, remote, remote_fetch, replacement, shell_expansion, toc_linking,
    transclusion,
};
use crate::markdown::normalize::HeadingLevel;
use crate::markdown::span::{line_at_offset, newline_offset_table};
use crate::markdown::types::MarkdownResult;
use crate::user_events::{Classification, classification::Transclude};
use pulldown_cmark::{Event, HeadingLevel as PulldownHeadingLevel, Parser, Tag, TagEnd};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Builds a target→resolved-target cache from a preflight graph node's
/// outgoing edges, keyed by the authored transclusion target.
///
/// [`TransclusionEngine::prepare_block_transclusions`] consults this to skip a
/// second [`resolve_target`](transclusion::resolve_target) pass for a directive
/// the preflight walk already resolved. Only the resolved path/URL is reused —
/// never the preflight span — so the replacement range is always re-anchored
/// against the current transclusion-phase content.
///
/// Keying by text is sound because every target of one document resolves
/// from the same site, and a target bound to a selected file is rewritten to
/// that file's entry (`directive_targets::bound_target_text`): equal
/// spellings bound to different files never share a key.
pub(crate) fn build_resolution_cache(
    graph: &crate::markdown::compose::preflight::PreflightGraphNode,
) -> HashMap<String, crate::markdown::compose::preflight::PreflightResolvedTarget> {
    graph
        .edges
        .iter()
        .map(|edge| {
            (
                edge.directive.raw_target.clone(),
                edge.resolved_target.clone(),
            )
        })
        .collect()
}

/// The target text of entry `index` of `document`'s `key` section value
/// (`prologue` or `epilogue`; `index` is ignored for a scalar), reading
/// `reference`.
///
/// A value bound to a selected file (`files`, the document's bindings at
/// that leaf, as a direct copy of a bound value holds them) is that file's
/// entry ([`bound_target_text`](crate::markdown::compose::directive_targets::bound_target_text)),
/// as a body directive's bound target is, so composition, its pre-flight
/// walk, and the reference graph all select it through their ordinary
/// lookup and admission checks. Any other value is `reference` itself.
///
/// ## Errors
///
/// The bound entry's boundary failure.
pub(crate) fn section_target_text<'r>(
    document: &Markdown,
    files: &crate::markdown::compose::FileValueBindings,
    key: &str,
    index: usize,
    reference: &'r str,
) -> Result<std::borrow::Cow<'r, str>, transclusion::TransclusionError> {
    use crate::markdown::compose::ValuePathSegment;
    if files.is_empty() || transclusion::frontmatter_value_is_inline(reference) {
        return Ok(std::borrow::Cow::Borrowed(reference));
    }
    let (path, held) = match document.frontmatter().as_map().get(key) {
        Some(Value::Array(items)) => (
            vec![ValuePathSegment::Key(key.to_string()), ValuePathSegment::Index(index)],
            items.get(index),
        ),
        value => (vec![ValuePathSegment::Key(key.to_string())], value),
    };
    match files.get(&path) {
        Some(file) if held.and_then(Value::as_str) == Some(reference) => {
            crate::markdown::compose::directive_targets::bound_target_text(file, reference)
                .map(std::borrow::Cow::Owned)
                .map_err(transclusion::TransclusionError::from)
        }
        _ => Ok(std::borrow::Cow::Borrowed(reference)),
    }
}

/// The leading whitespace of the line a directive at `span` occupies, when a
/// collection body repeated it; empty otherwise.
///
/// A directive written inside a list item loses that indentation when its
/// line is replaced, which would end the item at the first line of a
/// multiline child. Directives outside a collection keep their historical
/// behavior.
fn repeated_indent(content: &str, span: &std::ops::Range<usize>, repeated: bool) -> String {
    if !repeated {
        return String::new();
    }
    let line = &content[span.clone()];
    line[..line.len() - line.trim_start().len()].to_string()
}

#[derive(Debug, Clone)]
struct HeadingInfo {
    level: HeadingLevel,
    title: String,
    line: usize,
    start: usize,
    end: usize,
}

/// Finds the nearest preceding heading level before a byte offset.
pub fn find_preceding_heading_level(content: &str, offset: usize) -> Option<HeadingLevel> {
    let mut current = None;

    for (event, range) in Parser::new(content).into_offset_iter() {
        if range.start >= offset {
            break;
        }

        if let Event::Start(Tag::Heading { level, .. }) = event {
            current = Some(pulldown_to_heading_level(level));
        }
    }

    current
}

/// Re-levels markdown content and gracefully degrades H6 overflow to bold text.
pub fn relevel_with_overflow(content: &str, target: HeadingLevel) -> (String, Vec<ComposeWarning>) {
    let headings = extract_headings(content);
    if headings.is_empty() {
        return (content.to_string(), Vec::new());
    }

    let root = headings[0].level;
    let adjustment = target.as_u8() as i8 - root.as_u8() as i8;
    if adjustment == 0 {
        return (content.to_string(), Vec::new());
    }

    enum Replacement {
        Prefix {
            start: usize,
            old_level: HeadingLevel,
            new_level: HeadingLevel,
        },
        Overflow {
            start: usize,
            end: usize,
            title: String,
            line: usize,
            new_level_raw: u8,
        },
    }

    let mut replacements = Vec::new();
    let mut warnings = Vec::new();

    for heading in &headings {
        let new_level_raw = heading.level.as_u8() as i8 + adjustment;
        if (1..=6).contains(&new_level_raw) {
            if let Some(level) = HeadingLevel::new(new_level_raw as u8) {
                replacements.push(Replacement::Prefix {
                    start: heading.start,
                    old_level: heading.level,
                    new_level: level,
                });
            }
        } else {
            replacements.push(Replacement::Overflow {
                start: heading.start,
                end: heading.end,
                title: heading.title.clone(),
                line: heading.line,
                new_level_raw: new_level_raw.max(7) as u8,
            });
        }
    }

    // `extract_headings` already yields headings in ascending document order and
    // heading spans never overlap, so the output is assembled in one forward
    // pass: copy the gap before each replacement, then the replacement itself.
    // The previous code rebuilt the entire document once per heading (descending
    // order kept the offsets valid), which made re-leveling quadratic.
    let mut result = String::with_capacity(content.len());
    let mut cursor = 0usize;

    for replacement in &replacements {
        match replacement {
            Replacement::Prefix {
                start,
                old_level,
                new_level,
            } => {
                result.push_str(&content[cursor..*start]);
                for _ in 0..new_level.hash_count() {
                    result.push('#');
                }
                cursor = start + old_level.hash_count();
            }
            Replacement::Overflow {
                start,
                end,
                title,
                line,
                new_level_raw,
            } => {
                result.push_str(&content[cursor..*start]);
                result.push_str("\n\n**");
                result.push_str(title.trim());
                result.push_str("**\n\n");
                cursor = *end;
                let mut warning = ComposeWarning::new(
                    "transclusion",
                    format!("Heading overflow at line {line}: converted to bold text (would become H{new_level_raw})"),
                )
                .at_line(*line);
                warning.code =
                    Some(crate::markdown::compose::report_diagnostics::TRANSCLUSION_HEADING_OVERFLOW_CODE.to_string());
                crate::markdown::compose::report_diagnostics::document_events::defer_heading_overflow(&warning, title, *new_level_raw);
                warnings.push(warning);
            }
        }
    }
    result.push_str(&content[cursor..]);

    // The pre-existing contract emits overflow warnings in reverse document
    // order: the old replacement loop ran descending to keep byte offsets valid
    // and pushed warnings as it went. The forward pass above collects them
    // ascending, so restore the observed order rather than silently changing it.
    warnings.reverse();

    (result, warnings)
}

fn extract_headings(content: &str) -> Vec<HeadingInfo> {
    let mut headings = Vec::new();
    let mut current: Option<(HeadingLevel, String, usize)> = None;

    // Built once on the first heading so each line number is a binary search
    // rather than a fresh `content[..start]` rescan, which made extraction
    // quadratic in document size. `line_at_offset` reproduces
    // `lines().count() + 1` exactly. Deferred rather than eager so a
    // heading-free document — which returns without ever asking for a line —
    // does not pay for the table.
    let mut newline_offsets: Option<Vec<usize>> = None;

    for (event, range) in Parser::new(content).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                current = Some((pulldown_to_heading_level(level), String::new(), range.start));
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some((_, title, _)) = current.as_mut() {
                    title.push_str(&text);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, title, start)) = current.take() {
                    let offsets =
                        newline_offsets.get_or_insert_with(|| newline_offset_table(content));
                    let line = line_at_offset(offsets, content, start);
                    headings.push(HeadingInfo {
                        level,
                        title,
                        line,
                        start,
                        end: range.end,
                    });
                }
            }
            _ => {}
        }
    }

    headings
}

fn pulldown_to_heading_level(level: PulldownHeadingLevel) -> HeadingLevel {
    match level {
        PulldownHeadingLevel::H1 => HeadingLevel::H1,
        PulldownHeadingLevel::H2 => HeadingLevel::H2,
        PulldownHeadingLevel::H3 => HeadingLevel::H3,
        PulldownHeadingLevel::H4 => HeadingLevel::H4,
        PulldownHeadingLevel::H5 => HeadingLevel::H5,
        PulldownHeadingLevel::H6 => HeadingLevel::H6,
    }
}

#[derive(Clone)]
pub(crate) enum PreparedTransclusion {
    FixedReplace {
        order: usize,
        span: std::ops::Range<usize>,
        replacement: String,
        report: ComposeReport,
    },
    FixedSection {
        order: usize,
        slot: SectionSlot,
        content: Option<String>,
        report: ComposeReport,
    },
    Markdown {
        order: usize,
        target: ApplyTarget,
        path: PathBuf,
        opening: Option<SourceOpening>,
        directive_options: transclusion::BlockOptions,
        insertion_context: Option<(usize, usize)>,
        /// The authored site and original items of a directive a collection
        /// body repeated, which select the child's discovered subgraph.
        site: Option<crate::markdown::compose::preflight::ScopedSite>,
        /// The leading whitespace of a repeated directive's line, applied to
        /// every line of the child's output so it stays inside the list
        /// item the directive was written in. Empty outside a collection.
        indent: String,
        /// Where the inclusion was written, for a target that cannot be read.
        inclusion: Option<transclusion::InclusionSite>,
    },
    Code {
        order: usize,
        span: std::ops::Range<usize>,
        path: PathBuf,
        directive_options: transclusion::BlockOptions,
        line: usize,
        /// Where the directive was written, for a target that cannot be read.
        inclusion: Option<transclusion::InclusionSite>,
    },
    RemoteFile {
        order: usize,
        target: ApplyTarget,
        url: url::Url,
        directive_options: transclusion::BlockOptions,
        insertion_context: Option<(usize, usize)>,
        site: Option<crate::markdown::compose::preflight::ScopedSite>,
        indent: String,
        /// Where the inclusion was written, for a fetch that fails.
        inclusion: Option<transclusion::InclusionSite>,
    },
    RemoteCode {
        order: usize,
        span: std::ops::Range<usize>,
        url: url::Url,
        directive_options: transclusion::BlockOptions,
        language: String,
        /// Where the directive was written, for a fetch that fails.
        inclusion: Option<transclusion::InclusionSite>,
    },
    Toc {
        order: usize,
        span: std::ops::Range<usize>,
        directive: toc_linking::TocLinkingDirective,
    },
    FileLinks {
        order: usize,
        span: std::ops::Range<usize>,
        /// The parsed directive. Discovery is deferred to the concurrent
        /// resolve stage so multiple directives' filesystem walks run in
        /// parallel, and each directive's tree is built from its discovered
        /// entries rather than walked a second time for rendering.
        directive: file_links::FileLinksDirective,
    },
}

/// Where a failed resolution's notice belongs, and what it should say.
///
/// Captured before the prepared value is consumed, because a resolution error
/// carries no span of its own. Without it the apply loop can only drop the
/// result, and dropping a result is not the same as emitting nothing for its
/// span: the authored `::file …` line survives into the composed document and
/// renders as a literal paragraph of directive syntax.
pub(crate) struct FailureAnchor {
    pub(crate) order: usize,
    pub(crate) target: ApplyTarget,
    pub(crate) notice: String,
    /// Where the inclusion was written, which a tolerated failure with no
    /// site of its own (a child's frontmatter that does not parse) is
    /// reported at.
    pub(crate) inclusion: Option<transclusion::InclusionSite>,
}

impl PreparedTransclusion {
    /// The anchor and notice to substitute if resolving this item fails.
    ///
    /// The name goes in a code span deliberately. CommonMark processes
    /// backslash escapes in ordinary text, and a Windows path reaches this
    /// point often enough that an unquoted name would be silently mangled.
    pub(crate) fn failure_anchor(&self) -> FailureAnchor {
        let named = |path: &PathBuf| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned());
            format!("_Could not transclude `{name}`_")
        };

        let inclusion = match self {
            Self::Markdown { inclusion, .. }
            | Self::Code { inclusion, .. }
            | Self::RemoteFile { inclusion, .. }
            | Self::RemoteCode { inclusion, .. } => inclusion.clone(),
            _ => None,
        };
        let (order, target, notice) = match self {
            Self::FixedReplace { order, span, .. } => (
                *order,
                ApplyTarget::Replace(span.clone()),
                "_Could not transclude_".to_string(),
            ),
            Self::FixedSection { order, slot, .. } => (
                *order,
                ApplyTarget::Section(*slot),
                "_Could not transclude_".to_string(),
            ),
            Self::Markdown {
                order, target, path, ..
            } => (*order, target.clone(), named(path)),
            Self::Code {
                order, span, path, ..
            } => (*order, ApplyTarget::Replace(span.clone()), named(path)),
            Self::RemoteFile {
                order, target, url, ..
            } => (
                *order,
                target.clone(),
                format!("_Could not transclude `{url}`_"),
            ),
            Self::RemoteCode {
                order, span, url, ..
            } => (
                *order,
                ApplyTarget::Replace(span.clone()),
                format!("_Could not transclude `{url}`_"),
            ),
            Self::Toc {
                order,
                span,
                directive,
            } => {
                // `targets` is a fallback chain; the first entry is what the
                // author wrote and the one the reader can act on.
                let notice = match directive.targets.first() {
                    Some(target) => format!("_Could not link headings from `{target}`_"),
                    None => "_Could not link headings_".to_string(),
                };
                (*order, ApplyTarget::Replace(span.clone()), notice)
            }
            Self::FileLinks { order, span, .. } => (
                *order,
                ApplyTarget::Replace(span.clone()),
                "_Could not build the file listing_".to_string(),
            ),
        };

        FailureAnchor {
            order,
            target,
            notice,
            inclusion,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SectionSlot {
    Prologue(usize),
    Epilogue(usize),
}

impl SectionSlot {
    fn key(self) -> &'static str {
        match self {
            Self::Prologue(_) => "prologue",
            Self::Epilogue(_) => "epilogue",
        }
    }
}

#[derive(Clone)]
pub(crate) enum ApplyTarget {
    Replace(std::ops::Range<usize>),
    Section(SectionSlot),
}

pub(crate) struct ResolvedTransclusion {
    pub(crate) order: usize,
    pub(crate) target: ApplyTarget,
    pub(crate) content: Option<String>,
    pub(crate) report: ComposeReport,
    /// Source file for file-based transclusions (used for source map).
    pub(crate) source_file: Option<PathBuf>,
}

/// Drives transclusion preparation, resolution, and rendering for one document.
///
/// Holds a borrow of the document being composed; the prepare/resolve/render
/// methods were lifted verbatim off `impl Markdown` so behavior is unchanged.
pub(crate) struct TransclusionEngine<'a> {
    markdown: &'a Markdown,
    /// Ascending `(heading_start_offset, level)` table over the parent body,
    /// parsed once and shared across the parallel resolve stage (F15). The
    /// body is immutable for the engine's lifetime, so this replaces the
    /// per-directive full re-parse in `find_preceding_heading_level`.
    heading_starts: std::sync::OnceLock<Vec<(usize, HeadingLevel)>>,
    /// The map of the body to its loaded file, which places a tolerated
    /// directive failure on the line it was written on.
    origin: Option<&'a crate::markdown::compose::body_origin::BodyOrigin>,
    /// The body as authored, which proves a reached condition always false.
    authored: Option<&'a crate::markdown::compose::body_origin::AuthoredBody>,
}

/// `warning`, about the directive at `site`, at its authored opener when
/// that is proven.
fn placed(warning: ComposeWarning, site: &crate::markdown::compose::site_scope::DirectiveSite) -> ComposeWarning {
    match site {
        crate::markdown::compose::site_scope::DirectiveSite::Authored(context, opener) => {
            warning.at_authored(Some(context.display.clone()), opener)
        }
        _ => warning,
    }
}

impl<'a> TransclusionEngine<'a> {
    pub(crate) fn new(markdown: &'a Markdown) -> Self {
        Self {
            markdown,
            heading_starts: std::sync::OnceLock::new(),
            origin: None,
            authored: None,
        }
    }

    /// Where the directive occupying `span` of this body was written.
    fn directive_site(&self, span: &std::ops::Range<usize>) -> crate::markdown::compose::site_scope::DirectiveSite {
        crate::markdown::compose::site_scope::DirectiveSite::of_span(self.markdown, self.origin, span)
    }

    /// ` at line N` for a message about the directive at `site`, whose line
    /// in this body is `body_line`: its authored line, or nothing when that
    /// is unproven or the document counts generated lines.
    fn line_phrase(&self, site: &crate::markdown::compose::site_scope::DirectiveSite, body_line: usize) -> String {
        use crate::markdown::compose::site_scope::DirectiveSite;
        match site {
            DirectiveSite::Authored(_, opener) => format!(" at line {}", opener.line()),
            DirectiveSite::Body if self.markdown.generated_identity().is_none() => format!(" at line {body_line}"),
            DirectiveSite::Body | DirectiveSite::Unproven => String::new(),
        }
    }

    /// This engine, whose body `origin` maps to its loaded file.
    #[must_use]
    pub(crate) fn with_origin(mut self, origin: Option<&'a crate::markdown::compose::body_origin::BodyOrigin>) -> Self {
        self.origin = origin;
        self
    }

    /// This engine, whose body was `authored` before any stage rewrote it.
    #[must_use]
    pub(crate) fn with_authored(mut self, authored: Option<&'a crate::markdown::compose::body_origin::AuthoredBody>) -> Self {
        self.authored = authored;
        self
    }

    /// Nearest preceding heading level before `offset`, using the memoized
    /// heading table. Byte-identical to [`find_preceding_heading_level`]: both
    /// return the last heading whose start is strictly before `offset`.
    fn preceding_heading_level(&self, offset: usize) -> Option<HeadingLevel> {
        let table = self.heading_starts.get_or_init(|| {
            let mut table = Vec::new();
            for (event, range) in Parser::new(&self.markdown.content).into_offset_iter() {
                if let Event::Start(Tag::Heading { level, .. }) = event {
                    table.push((range.start, pulldown_to_heading_level(level)));
                }
            }
            table
        });
        let idx = table.partition_point(|(start, _)| *start < offset);
        (idx > 0).then(|| table[idx - 1].1)
    }

    /// The target pre-flight discovered for the repeated `directive` at
    /// `site`, after checking it is what this copy resolves to; `None` when
    /// pre-flight skipped the copy because its target does not resolve and
    /// composition removes it ([`skips_unresolved`]), so the caller's own
    /// resolution takes that skip.
    ///
    /// ## Errors
    ///
    /// The copy's own resolution failure when discovery found no such site
    /// and composition does not remove the copy (remote transclusion
    /// disabled, for one), as for the directive written out.
    /// [`ShellExpansionError::NotPreApproved`] when discovery found no site
    /// for a copy that resolves, found one with other explicit values, or
    /// the copy now resolves to another target. Nothing is approved late.
    fn scoped_resolution(
        &self,
        directive: &transclusion::BlockDirective,
        site: &crate::markdown::compose::preflight::ScopedSite,
        graph: &crate::markdown::compose::preflight::PreflightGraphNode,
        options: &crate::markdown::compose::ComposeRequest,
        transclusion_opts: &crate::markdown::compose::context::options::TransclusionOptions,
    ) -> MarkdownResult<Option<crate::markdown::compose::preflight::PreflightResolvedTarget>> {
        use crate::markdown::compose::preflight::{PreflightResolvedTarget, PreflightTargetKind, parameters_identity};
        let refuse = |why: &str| -> crate::markdown::types::MarkdownError {
            crate::markdown::compose::shell_expansion::types::ShellExpansionError::NotPreApproved {
                ctx: Box::new(self.markdown.source_context_for_errors()),
                command: format!("::{} {}", directive.kind.as_str(), directive.raw_target),
                origin: crate::markdown::compose::shell_expansion::types::ShellCommandOrigin::Body {
                    line: directive.line,
                },
                source_desc: format!(" ({why}; {})", site.iteration),
            }
            .into()
        };
        let resolve_now = || {
            transclusion::resolve_target(
                directive.kind,
                &directive.raw_target,
                transclusion_opts,
                &options.source,
                directive.line,
                self.markdown.source_context_for_errors(),
            )
        };
        // A remote Markdown child discovery could not read is matched as one
        // it walked; reading it is left to the copy that reaches it, which
        // reports its own network failure.
        let discovered = if directive.kind == transclusion::DirectiveKind::Code {
            graph.scoped_target(site, PreflightTargetKind::Code).map(|target| (target.resolved_target.clone(), 0))
        } else {
            graph.scoped_edge(site).map(|edge| (edge.resolved_target.clone(), edge.parameters)).or_else(|| {
                graph
                    .scoped_target(site, PreflightTargetKind::UnreadRemoteMarkdown)
                    .and_then(|target| Some((target.resolved_target.clone(), target.parameters?)))
            })
        };
        let Some((discovered, parameters)) = discovered else {
            // Pre-flight never walks a copy that does not resolve: one
            // composition removes is left to the caller's own resolution,
            // and any other fails as the same directive written out does.
            return match resolve_now() {
                Err(err) if skips_unresolved(options, self.markdown, &err) || created_before_read(options, &err).is_some() => {
                    Ok(None)
                }
                Err(err) => Err(err.into()),
                Ok(_) => Err(refuse("this repeated target was not found by pre-flight")),
            };
        };
        if directive.kind != transclusion::DirectiveKind::Code && parameters != parameters_identity(&directive.options) {
            return Err(refuse("this repeated target's explicit values differ from the ones pre-flight walked"));
        }
        let now = resolve_now()?;
        let same = match (&discovered, &now) {
            (PreflightResolvedTarget::File { path, .. }, transclusion::ResolvedTarget::File { path: now, .. }) => path == now,
            (PreflightResolvedTarget::Url(url), transclusion::ResolvedTarget::Url { url: now, .. }) => url == now,
            _ => false,
        };
        if !same {
            return Err(refuse("this repeated target resolves differently than pre-flight found it"));
        }
        Ok(Some(discovered))
    }

    /// Prepares `::file` / `::url` / `::code` transclusions from directives
    /// **parsed against the current content**.
    ///
    /// `resolved_cache` is an optional preflight resolution cache keyed by
    /// normalized target. On a hit the engine skips
    /// [`transclusion::resolve_target`] and reuses the preflight-resolved
    /// path/URL — but never the preflight span. Spans always come from
    /// `directives`, which are parsed from the live transclusion-phase
    /// content, because earlier inline-pre stages (frontmatter shell
    /// expansion, interpolation, …) can shift byte offsets after the
    /// condition-blind preflight walk. A miss (target changed since
    /// preflight, or no cache) resolves the target normally.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_block_transclusions(
        &self,
        directives: &[transclusion::BlockDirective],
        kind: transclusion::DirectiveKind,
        state: &EffectiveState,
        options: &crate::markdown::compose::ComposeRequest,
        remote_fetch: &remote_fetch::RemoteFetchRuntime,
        report: &mut ComposeReport,
        prepared: &mut Vec<PreparedTransclusion>,
        next_order: &mut usize,
        resolved_cache: Option<
            &HashMap<String, crate::markdown::compose::preflight::PreflightResolvedTarget>,
        >,
        mut watch: Option<&mut crate::markdown::compose::pipeline::ReportWatch<'_>>,
        scopes: &crate::markdown::compose::body_origin::ScopeRanges,
        origin: Option<&crate::markdown::compose::body_origin::BodyOrigin>,
        sites: &[Option<crate::markdown::compose::preflight::ScopedSite>],
        reach: &[crate::markdown::compose::directive_targets::InclusionReach],
        iteration: &crate::markdown::compose::expression::iteration::IterationBudget,
    ) -> MarkdownResult<()> {
        use crate::markdown::compose::directive_targets::{EvaluatedDirectiveTarget, InclusionReach};
        let ignore_invalid = self.resolve_ignore_invalid(options);
        let transclusion_opts = options.transclusion_options();
        let ordinary = InclusionReach::Ordinary;
        let reach_of = |index: usize| reach.get(index).unwrap_or(&ordinary);
        for ((directive, site), reach) in directives
            .iter()
            .zip(sites)
            .enumerate()
            .map(|(index, pair)| (pair, reach_of(index)))
            .filter(|((directive, _), _)| match kind {
            transclusion::DirectiveKind::Code => {
                directive.kind == transclusion::DirectiveKind::Code
            }
            _ => directive.kind != transclusion::DirectiveKind::Code,
        }) {
            // A failure of a directive a collection body repeated names the
            // directive's authored site and the copy's items.
            let in_scope = |error: crate::markdown::types::MarkdownError| {
                crate::markdown::compose::site_scope::scope_failure(
                    error,
                    self.markdown,
                    origin,
                    scopes,
                    directive.span.clone(),
                )
            };
            for unknown in &directive.options.unknown_options {
                let warning =
                    ComposeWarning::unknown_directive_option(
                        "transclusion",
                        directive.kind.as_str(),
                        unknown,
                        format!(
                            "Unknown option '{}' on ::{} directive; ignoring",
                            unknown,
                            directive.kind.as_str()
                        ),
                    )
                    .at_line(directive.line);
                let site = crate::markdown::compose::site_scope::DirectiveSite::of_span(self.markdown, origin, &directive.span);
                report.add_warning(placed(warning, &site));
            }

            for error in &directive.options.deferred_set_errors {
                match error {
                    transclusion::DeferredSetError::InvalidAssignment { raw, reason, line } => {
                        let failure = transclusion::TransclusionError::InvalidFrontmatterAssignment {
                            ctx: Box::new(self.markdown.source_context_for_errors()),
                            line: *line,
                            raw: raw.clone(),
                            reason: reason.clone(),
                        };
                        if options.allow_invalid_frontmatter_assignment {
                            let message = format!(
                                "Invalid frontmatter assignment on ::{} directive at line {}: {} (value: {})",
                                directive.kind.as_str(),
                                line,
                                reason,
                                raw
                            );
                            report.add_warning(
                                ComposeWarning::from_failure(
                                    "transclusion",
                                    crate::markdown::compose::policy::INVALID_FRONTMATTER_ASSIGNMENT_CODE,
                                    message,
                                    &failure.into(),
                                )
                                .at_line(*line),
                            );
                        } else {
                            return Err(failure.into());
                        }
                    }
                    transclusion::DeferredSetError::ReassignedProperty { name } => {
                        let failure = transclusion::TransclusionError::InvalidReassignedFrontmatterProperty {
                            ctx: Box::new(self.markdown.source_context_for_errors()),
                            line: directive.line,
                            name: name.clone(),
                        };
                        if options.allow_reassigned_frontmatter_property {
                            let message = format!(
                                "Duplicate set property '{}' on ::{} directive at line {}; rightmost assignment wins",
                                name,
                                directive.kind.as_str(),
                                directive.line
                            );
                            report.add_warning(
                                ComposeWarning::from_failure(
                                    "transclusion",
                                    crate::markdown::compose::policy::REASSIGNED_FRONTMATTER_PROPERTY_CODE,
                                    message,
                                    &failure.into(),
                                )
                                .at_line(directive.line),
                            );
                        } else {
                            return Err(failure.into());
                        }
                    }
                }
            }

            // Inside a block a dry run could not decide, the directive stays
            // as written: neither its condition nor its target is read, and
            // the block's own deferral is its only record.
            if matches!(reach, InclusionReach::Unchecked(_)) {
                let mut fixed_report = ComposeReport::new();
                fixed_report.skip_unread_transclusion();
                prepared.push(PreparedTransclusion::FixedReplace {
                    order: *next_order,
                    span: directive.span.clone(),
                    replacement: self.markdown.content()[directive.span.clone()].to_string(),
                    report: fixed_report,
                });
                *next_order += 1;
                continue;
            }

            if let Some(expr) = &directive.options.when_expr {
                let document = state::ResolvingLookup::new(
                    state,
                    options.expression_resolution_context(remote_fetch),
                );
                // A directive in a repeated body reads the frame of its copy.
                let lookup = crate::markdown::compose::site_scope::SiteLookup::new(&document, scopes, None);
                crate::markdown::compose::site_scope::SiteHook::enter(&lookup, directive.span.start);
                // A failure names the file line, not the rewritten body's.
                let site = crate::markdown::compose::conditions::ConditionSite {
                    span: &directive.span,
                    body_line: directive.line,
                    opener: &|span| crate::markdown::compose::site_scope::authored_opener(self.markdown, origin, span),
                    current: &|| self.markdown.source_context_for_errors(),
                };
                for warning in
                    crate::markdown::compose::conditions::collect_condition_context_warnings(
                        expr, &lookup, "condition",
                    )
                {
                    report.add_warning(site.locate_warning(warning));
                }
                // A blocking finding of an earlier directive, or of this
                // condition's context check, stops before this condition
                // runs: it may compose nested content.
                if let Some(watch) = watch.as_deref_mut() {
                    watch.check(report)?;
                }
                let mut observation = crate::markdown::compose::expression::absence::Observation::default();
                // A failing condition still reports what it read before
                // failing; its own error then outranks a policy stop.
                let guards = crate::markdown::compose::conditions::AuthoredGuards::new(self.markdown, origin, self.authored, options);
                let should_include = site.evaluate_gate(
                    expr,
                    &lookup,
                    &mut observation,
                    guards,
                    crate::markdown::compose::conditions::Gate::Inclusion(&directive.span),
                    report,
                );
                report.add_unknown_root_candidates("condition", std::mem::take(&mut observation.roots), |_| {
                    crate::markdown::compose::unknown_identifiers::directive_locus(
                        self.markdown,
                        directive.line,
                    )
                });
                if let Some(members) =
                    crate::markdown::compose::member_sites::BodyMembers::new(&report.member_candidates, origin, options)
                {
                    let start = crate::markdown::compose::call_precheck::condition_start(
                        self.markdown.content(),
                        directive.span.start,
                        expr,
                    );
                    report.add_warnings(members.warnings(start, expr, &mut observation));
                    // A blocking member read stops before the directive
                    // composes its target.
                    if should_include.is_ok()
                        && let Some(watch) = watch.as_deref_mut()
                    {
                        watch.check(report)?;
                    }
                }
                // A dry run that cannot decide the condition leaves the
                // directive as written, its target unread.
                if let Err(crate::markdown::compose::conditions::ConditionError::Eval { cause, .. }) = &should_include
                    && let Some(reason) = cause.unavailable_reason()
                    && let Some(session) = options.passive_session()
                {
                    let written = self.markdown.content()[directive.span.clone()].to_string();
                    session.record(crate::markdown::compose::passive::Deferral {
                        construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                        reason: reason.clone(),
                        authored: written.trim_end().to_string(),
                        key: None,
                        line: Some(site.located().1),
                    });
                    let mut fixed_report = ComposeReport::new();
                    fixed_report.skip_unread_transclusion();
                    prepared.push(PreparedTransclusion::FixedReplace {
                        order: *next_order,
                        span: directive.span.clone(),
                        replacement: written,
                        report: fixed_report,
                    });
                    *next_order += 1;
                    continue;
                }
                let should_include =
                    should_include.map_err(|error| in_scope(transclusion::TransclusionError::from(error).into()))?;
                if !should_include {
                    // It may have reported itself always false.
                    if let Some(watch) = watch.as_deref_mut() {
                        watch.check(report)?;
                    }
                    let mut fixed_report = ComposeReport::new();
                    fixed_report.transclusions_skipped = 1;
                    prepared.push(PreparedTransclusion::FixedReplace {
                        order: *next_order,
                        span: directive.span.clone(),
                        replacement: String::new(),
                        report: fixed_report,
                    });
                    *next_order += 1;
                    continue;
                }
            }

            // A target failure names the directive's opener in its file.
            let inclusion = || {
                let site = crate::markdown::compose::site_scope::DirectiveSite::of_span(self.markdown, origin, &directive.span);
                transclusion::InclusionSite::of_directive(self.markdown, &site).map(|site| site.written_by(directive.kind))
            };
            let at_directive = |error: transclusion::TransclusionError| error.at_inclusion(inclusion());

            // Every guard around a guarded target held: it is read now, at
            // the state the guards saw.
            let evaluated;
            let directive = match reach {
                InclusionReach::Late(late) => {
                    // The target's call advisories are due now that it is
                    // reached; a blocking one, or any blocking finding so
                    // far, stops before the target runs.
                    report.deliver_held_advisories(late.authored);
                    if let Some(watch) = watch.as_deref_mut() {
                        watch.check(report)?;
                    }
                    let value = crate::markdown::compose::inline::interpolation::evaluate_late_target(
                        self.markdown,
                        state,
                        options,
                        remote_fetch,
                        iteration,
                        scopes,
                        origin,
                        report,
                        late,
                        directive.line,
                    )?;
                    if let Some(watch) = watch.as_deref_mut() {
                        watch.check(report)?;
                    }
                    match value {
                        None => directive,
                        Some(EvaluatedDirectiveTarget::Concrete(value)) => {
                            evaluated = transclusion::BlockDirective { raw_target: value, ..directive.clone() };
                            &evaluated
                        }
                        // The absent-target warning is reported; the
                        // directive includes nothing.
                        Some(EvaluatedDirectiveTarget::Absent { .. }) => {
                            prepared.push(PreparedTransclusion::FixedReplace {
                                order: *next_order,
                                span: directive.span.clone(),
                                replacement: String::new(),
                                report: ComposeReport::new(),
                            });
                            *next_order += 1;
                            continue;
                        }
                        // A dry run that cannot produce the target leaves the
                        // directive as written, unread.
                        Some(EvaluatedDirectiveTarget::Deferred(reason)) => {
                            let written = self.markdown.content()[directive.span.clone()].to_string();
                            if let Some(session) = options.passive_session() {
                                session.record(crate::markdown::compose::passive::Deferral {
                                    construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                                    reason,
                                    authored: written.trim_end().to_string(),
                                    key: None,
                                    line: inclusion()
                                        .as_ref()
                                        .and_then(transclusion::InclusionSite::authored)
                                        .map(crate::markdown::types::AuthoredSpan::line),
                                });
                            }
                            let mut fixed_report = ComposeReport::new();
                            fixed_report.skip_unread_transclusion();
                            prepared.push(PreparedTransclusion::FixedReplace {
                                order: *next_order,
                                span: directive.span.clone(),
                                replacement: written,
                                report: fixed_report,
                            });
                            *next_order += 1;
                            continue;
                        }
                    }
                }
                InclusionReach::Ordinary | InclusionReach::Unchecked(_) => directive,
            };
            let target = &directive.raw_target;
            // A directive a collection body repeated is matched by its
            // authored site and original item, never by target text: copies
            // of one authored line share a target when they differ in
            // parameters, and a target no copy was discovered for was never
            // approved (an absent copy is removed, as pre-flight skipped it).
            let scoped = match (site, options.preflight_graph()) {
                (Some(site), Some(graph)) => self
                    .scoped_resolution(directive, site, graph, options, &transclusion_opts)
                    .map_err(|error| match error {
                        crate::markdown::types::MarkdownError::Transclusion(inner) => at_directive(*inner).into(),
                        other => other,
                    })
                    .map_err(in_scope)?,
                _ => None,
            };
            let cached = match &scoped {
                Some(resolved) => Some(resolved),
                None => resolved_cache.and_then(|cache| cache.get(target)),
            };
            let resolved = if let Some(cached) = cached {
                // Reuse the preflight-resolved target, skipping a second
                // `resolve_target` pass. The span still rides on `directive`
                // (parsed from current content), so the preflight span drift
                // that motivated this cache cannot corrupt the replacement
                // range. The `id` is unused at prepare time (it is discarded
                // by every match arm below), so an empty id is sound here.
                match cached {
                    crate::markdown::compose::preflight::PreflightResolvedTarget::File {
                        path,
                        resolved,
                    } => transclusion::ResolvedTarget::File {
                        path: path.clone(),
                        id: String::new(),
                        resolved: resolved.clone(),
                    },
                    crate::markdown::compose::preflight::PreflightResolvedTarget::Url(url) => {
                        transclusion::ResolvedTarget::Url {
                            url: url.clone(),
                            id: String::new(),
                        }
                    }
                }
            } else {
                match transclusion::resolve_target(
                    directive.kind,
                    target,
                    &transclusion_opts,
                    &options.source,
                    directive.line,
                    self.markdown.source_context_for_errors(),
                ) {
                    Ok(resolved) => resolved,
                    // A target the run creates before composing is left as
                    // written, unread, and not checked.
                    Err(err) if let Some(reason) = created_before_read(options, &err) => {
                        let written = self.markdown.content()[directive.span.clone()].to_string();
                        if let Some(session) = options.passive_session() {
                            session.record(crate::markdown::compose::passive::Deferral {
                                construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                                reason,
                                authored: written.trim_end().to_string(),
                                key: None,
                                line: inclusion()
                                    .as_ref()
                                    .and_then(transclusion::InclusionSite::authored)
                                    .map(crate::markdown::types::AuthoredSpan::line),
                            });
                        }
                        let mut fixed_report = ComposeReport::new();
                        fixed_report.skip_unread_transclusion();
                        prepared.push(PreparedTransclusion::FixedReplace {
                            order: *next_order,
                            span: directive.span.clone(),
                            replacement: written,
                            report: fixed_report,
                        });
                        *next_order += 1;
                        continue;
                    }
                    Err(err) if skips_unresolved(options, self.markdown, &err) => {
                        let mut fixed_report = ComposeReport::new();
                        fixed_report.skip_unread_transclusion();
                        fixed_report.add_warning(
                            skipped_transclusion_warning(self.markdown, err, inclusion()).at_line(directive.line),
                        );
                        prepared.push(PreparedTransclusion::FixedReplace {
                            order: *next_order,
                            span: directive.span.clone(),
                            replacement: String::new(),
                            report: fixed_report,
                        });
                        *next_order += 1;
                        continue;
                    }
                    Err(err) => return Err(in_scope(at_directive(err).into())),
                }
            };
            // A file the run's initializer changes holds other bytes by
            // then: left as written, unread, and not checked.
            if let transclusion::ResolvedTarget::File { path, .. } = &resolved
                && let Some(session) = options.passive_session()
                && let Some(reason) = session.initializer_changes(path)
            {
                let written = self.markdown.content()[directive.span.clone()].to_string();
                session.record(crate::markdown::compose::passive::Deferral {
                    construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                    reason,
                    authored: written.trim_end().to_string(),
                    key: None,
                    line: inclusion().as_ref().and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
                });
                let mut fixed_report = ComposeReport::new();
                fixed_report.skip_unread_transclusion();
                prepared.push(PreparedTransclusion::FixedReplace {
                    order: *next_order,
                    span: directive.span.clone(),
                    replacement: written,
                    report: fixed_report,
                });
                *next_order += 1;
                continue;
            }

            match resolved {
                transclusion::ResolvedTarget::File { path, resolved, .. } => {
                    let item = if directive.kind == transclusion::DirectiveKind::Code {
                        PreparedTransclusion::Code {
                            order: *next_order,
                            span: directive.span.clone(),
                            path,
                            directive_options: directive.options.clone(),
                            line: directive.line,
                            inclusion: inclusion(),
                        }
                    } else {
                        PreparedTransclusion::Markdown {
                            order: *next_order,
                            target: ApplyTarget::Replace(directive.span.clone()),
                            path,
                            opening: transclusion::source_opening(target, &resolved),
                            directive_options: directive.options.clone(),
                            insertion_context: Some((directive.span.start, directive.line)),
                            site: site.clone(),
                            indent: repeated_indent(self.markdown.content(), &directive.span, site.is_some()),
                            inclusion: inclusion(),
                        }
                    };
                    prepared.push(item);
                    *next_order += 1;
                }
                transclusion::ResolvedTarget::Url { url, .. }
                    if options.allow_remote_transclusion =>
                {
                    // The eager pre-scan only sees URLs present in the original
                    // content. A directive whose URL was produced by an earlier
                    // compose phase (interpolation, replacement) reaches here
                    // unregistered, so register it now to start its fetch and
                    // keep point-of-use from failing with "not registered".
                    remote_fetch.register_nested(url.clone());
                    if directive.kind == transclusion::DirectiveKind::Code {
                        let language = transclusion::infer_language(
                            std::path::Path::new(url.path()),
                            &options.code_fallback_language,
                        );
                        prepared.push(PreparedTransclusion::RemoteCode {
                            order: *next_order,
                            span: directive.span.clone(),
                            url,
                            directive_options: directive.options.clone(),
                            language,
                            inclusion: inclusion(),
                        });
                    } else {
                        prepared.push(PreparedTransclusion::RemoteFile {
                            order: *next_order,
                            target: ApplyTarget::Replace(directive.span.clone()),
                            url,
                            directive_options: directive.options.clone(),
                            insertion_context: Some((directive.span.start, directive.line)),
                            site: site.clone(),
                            indent: repeated_indent(self.markdown.content(), &directive.span, site.is_some()),
                            inclusion: inclusion(),
                        });
                    }
                    *next_order += 1;
                }
                transclusion::ResolvedTarget::Url { url, .. } if ignore_invalid => {
                    let mut fixed_report = ComposeReport::new();
                    fixed_report.skip_unread_transclusion();
                    fixed_report.add_warning(
                        skipped_transclusion_warning(
                            self.markdown,
                            transclusion::TransclusionError::UrlExecutionDisabled { url: url.to_string() },
                            inclusion(),
                        )
                        .at_line(directive.line),
                    );
                    prepared.push(PreparedTransclusion::FixedReplace {
                        order: *next_order,
                        span: directive.span.clone(),
                        replacement: String::new(),
                        report: fixed_report,
                    });
                    *next_order += 1;
                }
                transclusion::ResolvedTarget::Url { url, .. } => {
                    return Err(in_scope(
                        at_directive(transclusion::TransclusionError::UrlExecutionDisabled { url: url.to_string() })
                            .into(),
                    ));
                }
            }
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_frontmatter_transclusions(
        &self,
        refs: &transclusion::FrontmatterRefs,
        _state: &EffectiveState,
        options: &crate::markdown::compose::ComposeRequest,
        remote_fetch: &remote_fetch::RemoteFetchRuntime,
        report: &mut ComposeReport,
        prepared: &mut Vec<PreparedTransclusion>,
        next_order: &mut usize,
    ) -> MarkdownResult<()> {
        let reads_command = |key, index| report.pending_sections.iter().any(|entry| entry.key == key && entry.index == index);
        for (index, reference) in refs.prologue.iter().enumerate() {
            self.prepare_frontmatter_reference(
                reference,
                SectionSlot::Prologue(index),
                reads_command("prologue", index),
                options,
                remote_fetch,
                prepared,
                next_order,
            )?;
        }

        for (index, reference) in refs.epilogue.iter().enumerate() {
            self.prepare_frontmatter_reference(
                reference,
                SectionSlot::Epilogue(index),
                reads_command("epilogue", index),
                options,
                remote_fetch,
                prepared,
                next_order,
            )?;
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_frontmatter_reference(
        &self,
        reference: &str,
        slot: SectionSlot,
        reads_command: bool,
        options: &crate::markdown::compose::ComposeRequest,
        remote_fetch: &remote_fetch::RemoteFetchRuntime,
        prepared: &mut Vec<PreparedTransclusion>,
        next_order: &mut usize,
    ) -> MarkdownResult<()> {
        // A target failure names the key, or the list entry, that wrote it.
        let (section, index) = match slot {
            SectionSlot::Prologue(index) => (crate::findings::SectionKey::Prologue, index),
            SectionSlot::Epilogue(index) => (crate::findings::SectionKey::Epilogue, index),
        };
        let inclusion = || transclusion::InclusionSite::of_section_value(self.markdown, slot.key(), index, reference);
        let supplier = || transclusion::section_supplier(self.markdown, slot.key());
        let at_value = |error: transclusion::TransclusionError| error.in_section(section, supplier()).at_inclusion(inclusion());
        // A dry run's value it could not produce (a missing input, a command
        // it did not run) names no target: the slot contributes nothing and
        // the session records why.
        let key = slot.key();
        if let Some((session, reason)) = options
            .passive_session()
            .and_then(|session| Some((session, session.section_read_deferral(reference, reads_command)?)))
        {
            use crate::markdown::compose::passive::{Deferral, DeferredConstruct};
            session.record(Deferral {
                construct: DeferredConstruct::Transclusion,
                reason,
                authored: reference.to_string(),
                key: Some(key.to_string()),
                line: inclusion().as_ref().and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
            });
            let mut report = ComposeReport::new();
            report.skip_unread_transclusion();
            prepared.push(PreparedTransclusion::FixedSection { order: *next_order, slot, content: None, report });
            *next_order += 1;
            return Ok(());
        }
        let target = section_target_text(self.markdown, &options.file_values, key, index, reference)
            .map_err(|error| crate::markdown::types::MarkdownError::from(at_value(error)))?;
        let file_ref = match transclusion::classify_frontmatter_reference(&target) {
            transclusion::FrontmatterReference::Inline => {
                prepared.push(PreparedTransclusion::FixedSection {
                    order: *next_order,
                    slot,
                    content: Some(reference.to_string()),
                    report: ComposeReport::new(),
                });
                *next_order += 1;
                return Ok(());
            }
            transclusion::FrontmatterReference::Parsed(file_ref) => file_ref,
            transclusion::FrontmatterReference::ParseError(error) => {
                return Err(at_value(transclusion::TransclusionError::from(error)).into());
            }
        };

        let ignore_invalid = self.resolve_ignore_invalid(options);
        let transclusion_opts = options.transclusion_options();

        let resolved = match transclusion::resolve_parsed_target(
            transclusion::DirectiveKind::File,
            &file_ref,
            &transclusion_opts,
            &options.source,
            0,
            self.markdown.source_context_for_errors(),
        ) {
            Ok(resolved) => resolved,
            // A target the run creates before composing contributes nothing
            // here and is not checked.
            Err(err) if let Some(reason) = created_before_read(options, &err) => {
                if let Some(session) = options.passive_session() {
                    session.record(crate::markdown::compose::passive::Deferral {
                        construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                        reason,
                        authored: reference.to_string(),
                        key: Some(key.to_string()),
                        line: inclusion().as_ref().and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
                    });
                }
                let mut report = ComposeReport::new();
                report.skip_unread_transclusion();
                prepared.push(PreparedTransclusion::FixedSection { order: *next_order, slot, content: None, report });
                *next_order += 1;
                return Ok(());
            }
            Err(err) if skips_unresolved(options, self.markdown, &err) => {
                let mut fixed_report = ComposeReport::new();
                fixed_report.skip_unread_transclusion();
                fixed_report.add_warning(skipped_transclusion_warning(self.markdown, err.in_section(section, supplier()), inclusion()));
                prepared.push(PreparedTransclusion::FixedSection {
                    order: *next_order,
                    slot,
                    content: None,
                    report: fixed_report,
                });
                *next_order += 1;
                return Ok(());
            }
            Err(err) => return Err(at_value(err).into()),
        };
        // A file the run's initializer changes contributes nothing here
        // and is not checked.
        if let transclusion::ResolvedTarget::File { path, .. } = &resolved
            && let Some(session) = options.passive_session()
            && let Some(reason) = session.initializer_changes(path)
        {
            session.record(crate::markdown::compose::passive::Deferral {
                construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                reason,
                authored: reference.to_string(),
                key: Some(key.to_string()),
                line: inclusion().as_ref().and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
            });
            let mut report = ComposeReport::new();
            report.skip_unread_transclusion();
            prepared.push(PreparedTransclusion::FixedSection { order: *next_order, slot, content: None, report });
            *next_order += 1;
            return Ok(());
        }

        match resolved {
            transclusion::ResolvedTarget::File { path, resolved, .. } => {
                prepared.push(PreparedTransclusion::Markdown {
                    order: *next_order,
                    target: ApplyTarget::Section(slot),
                    path,
                    opening: Some(SourceOpening { reference: file_ref, resolved }),
                    directive_options: transclusion::BlockOptions::default(),
                    insertion_context: None,
                    site: None,
                    indent: String::new(),
                    inclusion: inclusion(),
                });
                *next_order += 1;
            }
            transclusion::ResolvedTarget::Url { url, .. }
                if options.allow_remote_transclusion =>
            {
                // Frontmatter `prologue`/`epilogue` URLs are not seen by the
                // eager pre-scan (it only covers directives and expression
                // arguments), so register the slot here. Without this,
                // `PreparedTransclusion::RemoteFile` fails at point-of-use with
                // "URL was not registered for fetching" — matching the
                // directive path's register-on-discovery behavior.
                remote_fetch.register_nested(url.clone());
                prepared.push(PreparedTransclusion::RemoteFile {
                    order: *next_order,
                    target: ApplyTarget::Section(slot),
                    url,
                    directive_options: transclusion::BlockOptions::default(),
                    insertion_context: None,
                    site: None,
                    indent: String::new(),
                    inclusion: inclusion(),
                });
                *next_order += 1;
            }
            transclusion::ResolvedTarget::Url { url, .. } if ignore_invalid => {
                let mut fixed_report = ComposeReport::new();
                fixed_report.skip_unread_transclusion();
                fixed_report.add_warning(skipped_transclusion_warning(
                    self.markdown,
                    transclusion::TransclusionError::UrlExecutionDisabled { url: url.to_string() },
                    inclusion(),
                ));
                prepared.push(PreparedTransclusion::FixedSection {
                    order: *next_order,
                    slot,
                    content: None,
                    report: fixed_report,
                });
                *next_order += 1;
            }
            transclusion::ResolvedTarget::Url { url, .. } => {
                return Err(at_value(transclusion::TransclusionError::UrlExecutionDisabled { url: url.to_string() }).into());
            }
        }

        Ok(())
    }

    pub(crate) fn prepare_toc_transclusions(
        &self,
        directives: &[toc_linking::TocLinkingDirective],
        _report: &mut ComposeReport,
        prepared: &mut Vec<PreparedTransclusion>,
        next_order: &mut usize,
    ) {
        for directive in directives {
            prepared.push(PreparedTransclusion::Toc {
                order: *next_order,
                span: directive.span.clone(),
                directive: directive.clone(),
            });
            *next_order += 1;
        }
    }

    pub(crate) fn prepare_file_links_transclusions(
        &self,
        directives: &[file_links::FileLinksDirective],
        prepared: &mut Vec<PreparedTransclusion>,
        next_order: &mut usize,
    ) {
        // Discovery is intentionally NOT performed here: it runs in the
        // concurrent resolve stage (see `resolve_file_links_transclusion`) so
        // multiple directives' expensive filesystem walks parallelize. This
        // loop only enqueues the parsed directive.
        for directive in directives {
            prepared.push(PreparedTransclusion::FileLinks {
                order: *next_order,
                span: directive.span.clone(),
                directive: directive.clone(),
            });
            *next_order += 1;
        }
    }

    /// In a dry run, the inclusion of `url` left as written instead of
    /// fetched when the captured `network: ask` leaves it needing an
    /// approval the dry run never asks for: a directive keeps its text, a
    /// `prologue`/`epilogue` contributes nothing, and the session records
    /// why. `None` outside a dry run or when the URL needs no approval.
    fn defer_unapproved_fetch(
        &self,
        options: &crate::markdown::compose::ComposeRequest,
        remote_fetch: &remote_fetch::RemoteFetchRuntime,
        url: &url::Url,
        order: usize,
        target: &ApplyTarget,
        inclusion: Option<&transclusion::InclusionSite>,
    ) -> Option<ResolvedTransclusion> {
        use crate::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct};
        let session = options.passive_session()?;
        if !remote_fetch.needs_approval(url) {
            return None;
        }
        let (written, key) = match target {
            ApplyTarget::Replace(span) => (self.markdown.content().get(span.clone()).map(str::to_string), None),
            ApplyTarget::Section(slot) => (None, Some(slot.key().to_string())),
        };
        session.record(Deferral {
            construct: DeferredConstruct::Transclusion,
            reason: DeferralReason::NetworkNeedsApproval { url: url.to_string() },
            authored: written.as_deref().map_or_else(|| url.to_string(), |text| text.trim_end().to_string()),
            key,
            line: inclusion.and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
        });
        let mut report = ComposeReport::new();
        report.skip_unread_transclusion();
        Some(ResolvedTransclusion { order, target: target.clone(), content: written, report, source_file: None })
    }

    pub(crate) fn resolve_prepared_transclusion(
        &self,
        item: PreparedTransclusion,
        state: &EffectiveState,
        state_identity: cache::hashing::PhaseStateIdentity,
        isolated_keys: &std::collections::BTreeSet<String>,
        options: &crate::markdown::compose::ComposeRequest,
        runtime_mutex: &std::sync::Mutex<&mut shell_expansion::types::PipelineRuntime>,
    ) -> MarkdownResult<ResolvedTransclusion> {
        match item {
            PreparedTransclusion::FixedReplace {
                order,
                span,
                replacement,
                report,
            } => Ok(ResolvedTransclusion {
                order,
                target: ApplyTarget::Replace(span),
                content: Some(replacement),
                report,
                source_file: None,
            }),
            PreparedTransclusion::FixedSection {
                order,
                slot,
                content,
                report,
            } => Ok(ResolvedTransclusion {
                order,
                target: ApplyTarget::Section(slot),
                content,
                report,
                source_file: None,
            }),
            PreparedTransclusion::Markdown {
                order,
                target,
                path,
                opening,
                directive_options,
                insertion_context,
                site,
                indent,
                inclusion,
            } => {
                let mut child_runtime = {
                    let runtime = runtime_mutex.lock().unwrap();
                    runtime.clone_for_included_child()
                };
                let mut child_report = ComposeReport::new();
                let content = self.render_markdown_transclusion(
                    &path,
                    opening.as_ref(),
                    inclusion.clone(),
                    insertion_context,
                    site.as_ref(),
                    &directive_options,
                    state,
                    state_identity,
                    isolated_keys,
                    options,
                    &mut child_runtime,
                    &mut child_report,
                );
                adopt_failed_child_warnings(runtime_mutex, &child_runtime, inclusion.as_ref());
                let content = content.map_err(|error| placed_failure(error, inclusion.as_ref()))?;
                record_recovery_inclusion(&mut child_report.warnings, inclusion.as_ref());
                let content = crate::markdown::compose::indent::indent_text(&content, &indent, None);
                child_report.transclusions_applied += 1;
                {
                    let mut runtime = runtime_mutex.lock().unwrap();
                    runtime.merge_child(&child_runtime);
                }
                Ok(ResolvedTransclusion {
                    order,
                    target,
                    content: Some(content),
                    report: child_report,
                    source_file: Some(path),
                })
            }
            PreparedTransclusion::Code {
                order,
                span,
                path,
                directive_options,
                line: _line,
                inclusion,
            } => {
                let cache_handle = {
                    let runtime = runtime_mutex.lock().unwrap();
                    runtime.cache.clone()
                };
                // Every failure here is the directive's own target's.
                let content = self
                    .render_code_transclusion(&path, &directive_options, state, options, &cache_handle)
                    .map_err(|error| transclusion::target_failure_at(error, &path, inclusion))?;
                let mut code_report = ComposeReport::new();
                code_report.transclusions_applied = 1;
                Ok(ResolvedTransclusion {
                    order,
                    target: ApplyTarget::Replace(span),
                    content: Some(content),
                    report: code_report,
                    source_file: None,
                })
            }
            PreparedTransclusion::RemoteFile {
                order,
                target,
                url,
                directive_options,
                insertion_context,
                site,
                indent,
                inclusion,
            } => {
                let remote_fetch = {
                    let runtime = runtime_mutex.lock().unwrap();
                    runtime.remote_fetch.clone()
                };
                if let Some(deferred) = self.defer_unapproved_fetch(options, &remote_fetch, &url, order, &target, inclusion.as_ref()) {
                    return Ok(deferred);
                }
                let body_text = fetched_body(&remote_fetch, &url, inclusion.clone())?;

                // Parse the fetched body as Markdown and recursively compose it.
                // A frontmatter error keeps its own code and names the URL.
                let mut child = crate::markdown::Markdown::try_from_named_content(body_text, url.as_str())?;

                // The directive's `set` values reach a remote child exactly as
                // they reach a local one: written over its authored
                // frontmatter before anything reads it.
                apply_directive_set_overlay(&mut child, &directive_options);

                let child_source = ComposeSource::Url(url.clone());

                // The fetched body is scanned for what it reaches before the
                // child's request (`remote_child_options`) exists, so the
                // directive's `interpolate=` is folded here too.
                let prose_interpolation =
                    effective_prose_interpolation(options.prose_interpolation, &directive_options);
                let prose_enabled =
                    prose_interpolation == crate::markdown::compose::context::options::ProseInterpolation::Enabled;

                // Eagerly register any remote URLs the fetched document itself
                // references, so the child pipeline's point-of-use waits land on
                // an already-in-flight slot rather than an unregistered one.
                // Mirror the root pipeline's op-scoping: directive URLs follow
                // block transclusion, expression URLs follow interpolation.
                if options.allow_remote_transclusion {
                    for nested in remote::eager_remote_urls(
                        child.content(),
                        child.source_context_for_errors(),
                        &child_source,
                        &options.inclusion_operations(),
                        options.is_enabled(ComposeOperation::BlockTransclusion),
                        options.is_enabled(ComposeOperation::Interpolation),
                        prose_enabled,
                    ) {
                        remote_fetch.register_nested(nested);
                    }
                }

                let mut child_runtime = {
                    let runtime = runtime_mutex.lock().unwrap();
                    runtime.clone_for_included_child()
                };
                let child_context = child_runtime.context_epoch.context_for_source(
                    state.context(),
                    &crate::markdown::compose::ContextRequirements::for_document_with(&child, prose_enabled),
                    options.context_authority(),
                );
                child_runtime.record_context_groups(child_context.capture_requirements());
                let mut child_options = remote_child_options(options, &directive_options, url.clone())
                    .derive(|options| options.with_request_context(child_context));
                // Recursive graph reuse for remote children: hand the child its
                // OWN preflight sub-node (whose edges point at grandchildren) so
                // its transclusion stage reuses grandchild URL/path resolution
                // too. Mirrors the local-file path; a miss falls back to None.
                child_options.preflight_graph = options.preflight_graph().and_then(|graph| {
                    site.as_ref()
                        .and_then(|site| graph.scoped_edge(site))
                        .map(|edge| std::sync::Arc::clone(&edge.child))
                        .or_else(|| graph.child_for_url(&url).cloned())
                });

                let child_report = child.run_compose_pipeline_internal(child_options, &mut child_runtime);
                adopt_failed_child_warnings(runtime_mutex, &child_runtime, inclusion.as_ref());
                let child_report = child_report.map_err(|error| placed_failure(error, inclusion.as_ref()))?;
                {
                    let mut runtime = runtime_mutex.lock().unwrap();
                    runtime.merge_child(&child_runtime);
                }

                let mut content = child.content().to_string();
                let mut merged_report = child_report;
                record_recovery_inclusion(&mut merged_report.warnings, inclusion.as_ref());
                merged_report.transclusions_applied += 1;

                if let Some((offset, line)) = insertion_context
                    && let Some(parent_level) = self.preceding_heading_level(offset)
                {
                    let target_level =
                        HeadingLevel::new((parent_level.as_u8() + 1).min(6))
                            .unwrap_or(HeadingLevel::H6);
                    let (releveled, warnings) =
                        transclusion::relevel_with_overflow(&content, target_level);
                    content = releveled;
                    for warning in warnings {
                        merged_report.add_warning(warning.at_line(line));
                    }
                }

                let result = self.apply_wrappers(content, &directive_options);
                let result = crate::markdown::compose::indent::indent_text(&result, &indent, None);
                Ok(ResolvedTransclusion {
                    order,
                    target,
                    content: Some(result),
                    report: merged_report,
                    source_file: None,
                })
            }
            PreparedTransclusion::RemoteCode {
                order,
                span,
                url,
                directive_options,
                language,
                inclusion,
            } => {
                let remote_fetch = {
                    let runtime = runtime_mutex.lock().unwrap();
                    runtime.remote_fetch.clone()
                };
                let target = ApplyTarget::Replace(span.clone());
                if let Some(deferred) = self.defer_unapproved_fetch(options, &remote_fetch, &url, order, &target, inclusion.as_ref()) {
                    return Ok(deferred);
                }
                let body_text = fetched_body(&remote_fetch, &url, inclusion)?;

                let fenced = transclusion::wrap_in_code_block(&body_text, &language);
                let spaced = transclusion::ensure_vertical_spacing(&fenced);
                let result = self.apply_wrappers(spaced, &directive_options);
                let mut code_report = ComposeReport::new();
                code_report.transclusions_applied = 1;
                Ok(ResolvedTransclusion {
                    order,
                    target: ApplyTarget::Replace(span),
                    content: Some(result),
                    report: code_report,
                    source_file: None,
                })
            }
            PreparedTransclusion::Toc {
                order,
                span,
                directive,
            } => {
                let transclusion_opts = options.transclusion_options();
                if let Some(session) = options.passive_session()
                    && let Some(reason) = toc_linking::changed_at_launch(
                        &directive,
                        &options.source,
                        &transclusion_opts,
                        self.markdown.source_context_for_errors(),
                        session,
                    )
                {
                    return Ok(self.left_unchecked(order, span, reason, session));
                }
                let replacement = if let Some((display_target, path)) =
                    toc_linking::resolve_target_chain(
                        &directive,
                        &options.source,
                        &transclusion_opts,
                        self.markdown.source_context_for_errors(),
                    )
                    .map_err(|error| error.with_document(self.markdown.error_document()))?
                {
                    let cache_handle = {
                        let runtime = runtime_mutex.lock().unwrap();
                        runtime.cache.clone()
                    };
                    let cache_key =
                        cache::TocLinkingOperation::cache_key_string(&path, &directive.options);
                    let line = directive.line;
                    let options_clone = directive.options.clone();
                    let display_clone = display_target.clone();
                    let path_clone = path.clone();
                    let document = self.markdown.error_document();
                    // A selected target that cannot be read is reported at
                    // the directive that selected it, as a child that cannot
                    // be loaded is.
                    let inclusion = || transclusion::InclusionSite::of_directive(self.markdown, &self.directive_site(&span));

                    let cached = cache_handle.get_or_compute_operation(
                        &cache_key,
                        || {
                            let headings = {
                                let runtime = runtime_mutex.lock().unwrap();
                                runtime
                                    .load_toc_headings(&path_clone)
                                    .map_err(|error| transclusion::read_failure_at(error, &path_clone, inclusion()))?
                            };
                            // Render with no indentation so the cache entry is
                            // indent-independent. Indentation is caller-local
                            // and is applied below after cache lookup.
                            let content = toc_linking::render_resolved_directive(
                                &display_clone,
                                &headings,
                                &options_clone,
                                line,
                                "",
                                None,
                            )
                            .map_err(|error| {
                                crate::markdown::types::MarkdownError::TocLinking(
                                    error.with_document(document.clone()),
                                )
                            })?;
                            Ok(cache::OperationResult { content })
                        },
                    )?;

                    toc_linking::indent_text(
                        &cached.content,
                        &directive.indent,
                        directive.inferred_indent.as_deref(),
                    )
                } else {
                    let empty_text = directive.options.empty_text.clone().unwrap_or_default();
                    toc_linking::indent_text(
                        &empty_text,
                        &directive.indent,
                        directive.inferred_indent.as_deref(),
                    )
                };

                let mut toc_report = ComposeReport::new();
                toc_report.toc_links_generated = 1;
                Ok(ResolvedTransclusion {
                    order,
                    target: ApplyTarget::Replace(span),
                    content: Some(replacement),
                    report: toc_report,
                    source_file: None,
                })
            }
            PreparedTransclusion::FileLinks {
                order,
                span,
                directive,
            } => self.resolve_file_links_transclusion(order, span, directive, options),
        }
    }

    /// A dry run's directive at `span` whose result the run's initializer
    /// changes first: recorded as a [`Transclusion`](crate::markdown::compose::passive::DeferredConstruct::Transclusion)
    /// deferral and left as written, unread and not checked, as an
    /// inclusion of a changed file is.
    fn left_unchecked(
        &self,
        order: usize,
        span: std::ops::Range<usize>,
        reason: crate::markdown::compose::passive::DeferralReason,
        session: &crate::markdown::compose::passive::PassiveSession,
    ) -> ResolvedTransclusion {
        let written = self.markdown.content()[span.clone()].to_string();
        let inclusion = transclusion::InclusionSite::of_directive(self.markdown, &self.directive_site(&span));
        session.record(crate::markdown::compose::passive::Deferral {
            construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
            reason,
            authored: written.trim_end().to_string(),
            key: None,
            line: inclusion.as_ref().and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
        });
        let mut report = ComposeReport::new();
        report.skip_unread_transclusion();
        ResolvedTransclusion { order, target: ApplyTarget::Replace(span), content: Some(written), report, source_file: None }
    }

    /// Resolves a single `::file-links` directive in the concurrent stage.
    ///
    /// Discovery runs here (not during preparation) so directives parallelize.
    /// On a match the [`FileSystem`](biscuit_terminal::components::filesystem::FileSystem)
    /// tree is built directly from the discovered entries — no second
    /// filesystem walk — and its fully-styled render subtree is embedded
    /// losslessly via [`renderable::tree::embed`]. Empty and invalid results
    /// reproduce the strict/permissive behavior the preparation stage used to
    /// apply.
    fn resolve_file_links_transclusion(
        &self,
        order: usize,
        span: std::ops::Range<usize>,
        directive: file_links::FileLinksDirective,
        options: &crate::markdown::compose::ComposeRequest,
    ) -> MarkdownResult<ResolvedTransclusion> {
        if let Some(session) = options.passive_session()
            && let Some(reason) =
                file_links::changes_at_launch(&directive, &options.source, &options.source_file_resolution_context(), session)
        {
            return Ok(self.left_unchecked(order, span, reason, session));
        }
        let skipped_replace = |replacement: String, report: ComposeReport| {
            Ok(ResolvedTransclusion {
                order,
                target: ApplyTarget::Replace(span.clone()),
                content: Some(replacement),
                report,
                source_file: None,
            })
        };

        let discovered = file_links::discover(
            &directive,
            &options.source,
            &options.source_file_resolution_context(),
        );
        // Each file symlink the glob left out is reported, whatever the result.
        let mut report = ComposeReport::new();
        if let Ok(result) = &discovered {
            for entry in &result.skipped {
                report.add_warning(ComposeWarning::skipped_symlink("file_links", entry).at_line(directive.line));
            }
        }
        let render = match discovered {
            Ok(result) => match result.render {
                Some(render) => render,
                None => {
                    // Empty result: strict mode inserts a subtle notice,
                    // permissive mode removes the directive with a warning.
                    report.transclusions_skipped = 1;
                    if options.fail_fast {
                        return skipped_replace("_No matching files_".to_string(), report);
                    }
                    let site = self.directive_site(&span);
                    let message =
                        format!("No matching files for ::file-links directive{}", self.line_phrase(&site, directive.line));
                    let reference = match &directive.mode {
                        file_links::FileLinksMode::Glob(pattern) => pattern,
                        file_links::FileLinksMode::Dir { path, .. } => path,
                    };
                    let detail = serde_json::json!({"reason": "no_matches", "directive": "file-links", "reference": reference});
                    let warning = ComposeWarning::new("file_links", message)
                        .with_event_facts(Classification::Transclude(Transclude::Missing), detail)
                        .at_line(directive.line);
                    report.add_warning(placed(warning, &site));
                    return skipped_replace(String::new(), report);
                }
            },
            Err(err) => {
                if self.resolve_ignore_invalid(options) {
                    report.skip_unread_transclusion();
                    let site = self.directive_site(&span);
                    let err = err.at_site(&site);
                    let message = match self.markdown.generated_identity() {
                        Some(_) => err.reason(),
                        None => err.to_string(),
                    };
                    let code = crate::markdown::compose::report_diagnostics::file_links_code(&err);
                    let failure = crate::markdown::MarkdownError::FileLinks(err);
                    let warning = ComposeWarning::from_failure("file_links", code, message, &failure).at_line(directive.line);
                    report.add_warning(placed(warning, &site));
                    return skipped_replace(String::new(), report);
                }
                return Err(err.with_document(self.markdown.error_document()).into());
            }
        };

        // Build the FileSystem tree directly from the discovered entries and
        // inject it, so the component renders without re-walking the directory.
        let tree = file_links::build_included_tree(&render);
        let mut fs =
            biscuit_terminal::components::filesystem::FileSystem::new(&render.component_root)
                .map_err(|e| {
                    let at = self.line_phrase(&self.directive_site(&span), directive.line);
                    crate::markdown::types::MarkdownError::FileLinksTree { at, source: Box::new(e) }
                })?;
        fs = fs
            .with_prebuilt_tree(tree)
            .with_file_links()
            .italicize_dot_files(true)
            .dim_gitignore(true)
            .show_root(true);
        if !render.dimmed_prefix.is_empty() {
            fs = fs.with_dimmed_root_prefix(&render.dimmed_prefix);
        }
        if !render.target_name.is_empty() {
            fs = fs.with_root_display_name(&render.target_name);
        }
        if render.uses_repo_icon {
            fs = fs.with_root_icon(
                biscuit_terminal::components::filesystem::RootIconKind::Repository,
            );
        }

        // Carry the fully-styled render subtree through the composed document
        // losslessly: the fold splices it back so terminal and browser
        // rendering reproduce the live component (color, dim, icons), while
        // plain-Markdown consumers see the embedded portable fallback.
        use renderable::tree::{TreeRenderable, encode_embedded_subtree};
        let node = fs.render_tree();
        let embedded = encode_embedded_subtree(&node).map_err(|e| {
            crate::markdown::types::MarkdownError::Transform(format!(
                "failed to embed ::file-links render tree at line {}: {e}",
                directive.line
            ))
        })?;
        let replacement = indent::indent_text(
            &embedded,
            &directive.indent,
            directive.inferred_indent.as_deref(),
        );

        report.transclusions_applied = 1;
        Ok(ResolvedTransclusion {
            order,
            target: ApplyTarget::Replace(span),
            content: Some(replacement),
            report,
            source_file: None,
        })
    }

    // NOTE: `::file` and `::code` directives share the same indentation
    // preservation bug as `::toc-linking` (see spec.md for 2026-05-07).
    // Unlike `::toc-linking`, the fix is not trivially co-located here:
    // `PreparedTransclusion::Markdown` and `PreparedTransclusion::Code`
    // do not capture directive indentation, and the underlying
    // `transclusion::Directive` struct lacks indent fields. Fixing this
    // would require structural changes across the transclusion pipeline.
    // Tracked as part of the same feature but deferred to a follow-up.
    #[allow(clippy::too_many_arguments)]
    fn render_markdown_transclusion(
        &self,
        path: &Path,
        opening: Option<&SourceOpening>,
        inclusion: Option<transclusion::InclusionSite>,
        insertion_context: Option<(usize, usize)>,
        site: Option<&crate::markdown::compose::preflight::ScopedSite>,
        directive_options: &transclusion::BlockOptions,
        state: &EffectiveState,
        state_identity: cache::hashing::PhaseStateIdentity,
        isolated_keys: &std::collections::BTreeSet<String>,
        options: &crate::markdown::compose::ComposeRequest,
        runtime: &mut shell_expansion::types::PipelineRuntime,
        report: &mut ComposeReport,
    ) -> MarkdownResult<String> {
        // ── Request context handoff ────────────────────────────────
        // The child's context must cover the groups it names before its first
        // expression stage and before its cache identity is taken, so the
        // (memoized) load and the per-directive set overlay — which can add
        // `ctx.*` references — happen here rather than inside the compute.
        // The overlay is applied to the child's authored frontmatter only; it
        // does NOT propagate through `child_options`, so grandchildren do not
        // inherit it.
        // A child that cannot be read is the inclusion's failure; one that
        // loads names its own failures (its frontmatter's, say).
        let mut child = runtime.load_markdown(path).map_err(|error| transclusion::target_failure_at(error, path, inclusion))?;
        apply_directive_set_overlay(&mut child, directive_options);
        let child_prose_enabled = effective_prose_interpolation(options.prose_interpolation, directive_options)
            == crate::markdown::compose::context::options::ProseInterpolation::Enabled;
        let child_context = runtime.context_epoch.context_for_source(
            state.context(),
            &crate::markdown::compose::ContextRequirements::for_document_with(&child, child_prose_enabled),
            options.context_authority(),
        );

        // ── Core compose (cacheable via single-flight) ─────────────
        // The child's request carries this directive's `replace=` inputs and
        // folded prose setting, so its fingerprint identifies the result: two
        // inclusions differing only in those inputs never share an entry. The
        // parent's fingerprint stays in the key too: it names the including
        // document, so a self-inclusion's nested copy never waits on its own
        // in-flight entry before the cycle check stops it.
        let child_request =
            markdown_child_options(options, state.data(), isolated_keys, directive_options, path, opening.cloned())
                .derive(|options| options.with_request_context(child_context.clone()));
        let overlay_hash = cache::hashing::set_overlay_hash(
            directive_options.set_object.as_ref(),
            &directive_options.set_properties,
        );
        let options_hash = cache::hashing::combine_options_overlay_hash(
            cache::hashing::combine_options_overlay_hash(
                cache::hashing::options_hash(options),
                cache::hashing::options_hash(&child_request),
            ),
            overlay_hash,
        );
        // The opening reference can give the child a different tree root, so
        // two directives reaching the same file through different anchors
        // (`~/a.md`, `./a.md`) must not share a cached result.
        let opening_hash = opening.map_or(0, |opening| {
            biscuit_hash::xx_hash(&format!(
                "{}\0{}",
                opening.reference.raw(),
                opening.resolved.to_string_lossy()
            ))
        });
        // 35.1: the state hash is phase-wide (identical for every directive),
        // captured once by the caller and threaded in here. The context hash is
        // too, unless this child named a group its parent lacks.
        let context_hash = if child_context.is_same_snapshot(state.context()) {
            state_identity.context_hash
        } else {
            cache::hashing::context_hash(&child_context)
        };
        // The overlay's origin decides whether the child scans its values, so
        // two directives with equal values but different origins compose
        // differently.
        let overlay_origin = match directive_options.values_origin {
            crate::markdown::compose::OverrideOrigin::Authored => 0,
            crate::markdown::compose::OverrideOrigin::Data => 1,
        };
        // Also covered by `options_hash`; kept as an explicit key segment.
        let prose = u8::from(!child_prose_enabled);
        let cache_key = format!(
            "compose:{:016x}:{:016x}:{:016x}:{:016x}:{:016x}:{opening_hash:016x}:{overlay_origin}:{prose}",
            cache::hashing::source_id_hash(&cache::compose_cache_key_for_path(path)),
            state_identity.state_hash,
            context_hash,
            options_hash,
            overlay_hash,
        );
        let cache_handle = runtime.cache.clone();

        let path_buf = path.to_path_buf();

        let outcome = cache_handle.get_or_compute_compose_outcome(
            &cache_key,
            || {
                let mut child_options = child_request.clone();
                // Recursive graph reuse: hand the child its OWN preflight
                // sub-node (whose edges point at grandchildren), so the child's
                // transclusion stage reuses grandchild target resolution too.
                // Never the parent graph — its edges point back at this child,
                // so its resolution cache would be keyed by the wrong
                // (parent-level) targets. A miss (no graph attached, or this
                // child was not in the preflight walk) falls back to None.
                child_options.preflight_graph = options.preflight_graph().and_then(|graph| {
                    site.and_then(|site| graph.scoped_edge(site))
                        .map(|edge| std::sync::Arc::clone(&edge.child))
                        .or_else(|| graph.child_for_source(&path_buf).cloned())
                });

                let mut compose_runtime = runtime.clone_for_child();
                // A ledger of its own records what this subtree consumes, so a
                // later reuse can reserve the same amount.
                compose_runtime.iteration = runtime.iteration.with_ledger();
                let child_report =
                    child.run_compose_pipeline_internal(child_options, &mut compose_runtime)?;
                runtime.merge_child(&compose_runtime);

                Ok(cache::ComposeResult {
                    content: child.content().to_string(),
                    report: child_report,
                    context_groups: compose_runtime
                        .context_groups()
                        .union(child_context.capture_requirements()),
                    usage: compose_runtime.iteration.ledger_usage(),
                })
            },
        )?;
        if outcome.reused {
            runtime
                .iteration
                // A replay is charged to the item whose copy holds this
                // directive, as the first composition was.
                .reserve_usage(outcome.result.usage, &site.map(|site| site.iteration.clone()).unwrap_or_default())
                .map_err(crate::markdown::compose::inline::shell_expansion::collection_budget)?;
        }
        let cached = outcome.result;
        runtime.record_context_groups(&cached.context_groups);

        let mut child_report = cached.report.clone();
        // This inclusion composes the child again, so its conditions are
        // observed again.
        if outcome.reused {
            child_report.reissue_constant_false_conditions();
        }
        report.merge(child_report);

        // ── Post-cache transforms (parent-specific, cheap) ─────────
        let mut content = cached.content.clone();

        // Apply exclude patterns to remove heading sections from the child.
        if !directive_options.exclude.is_empty() {
            let mut child_md = Markdown::new(content);
            child_md.remove_sections(&directive_options.exclude);
            content = child_md.into_parts().1;
        }

        if let Some((offset, line)) = insertion_context
            && let Some(parent_level) = self.preceding_heading_level(offset)
        {
            let target_level =
                HeadingLevel::new((parent_level.as_u8() + 1).min(6))
                    .unwrap_or(HeadingLevel::H6);
            let (releveled, warnings) = transclusion::relevel_with_overflow(&content, target_level);
            content = releveled;
            for warning in warnings {
                report.add_warning(warning.at_line(line));
            }
        }

        // For block directives (::file), ensure the final output ends with a
        // blank line so subsequent parent content is not absorbed into the last
        // block element of the child (e.g., a list item or blockquote).
        // This runs AFTER apply_wrappers because wrappers like wrap_quotation
        // use `.lines().join("\n")` which strips trailing newlines.
        // Frontmatter prologue/epilogue transclusion (insertion_context=None)
        // doesn't need this because sections are joined with "\n\n".
        let mut result = self.apply_wrappers(content, directive_options);
        if insertion_context.is_some() && !result.ends_with("\n\n") {
            if !result.ends_with('\n') {
                result.push('\n');
            }
            result.push('\n');
        }

        Ok(result)
    }

    fn render_code_transclusion(
        &self,
        path: &Path,
        directive_options: &transclusion::BlockOptions,
        state: &EffectiveState,
        options: &crate::markdown::compose::ComposeRequest,
        cache_handle: &cache::RunLocalCache,
    ) -> MarkdownResult<String> {
        // Compute variant params (needed for both cache key and core)
        let base_map = state.get_replace_map().cloned().unwrap_or_default();
        let effective_map = match &directive_options.replace {
            transclusion::ReplaceOption::InheritDefault => base_map,
            transclusion::ReplaceOption::ParentWins => base_map,
            transclusion::ReplaceOption::OneOff(one_off) => {
                state::merge_replace_maps(Some(&base_map), Some(one_off))
            }
        };
        let language = transclusion::infer_language(path, &options.code_fallback_language);
        let canonical_source = cache::compose_cache_key_for_path(path);
        let source_id = cache::hashing::source_id_hash(&canonical_source);
        let source_bytes = crate::markdown::compose::passive::read_local_source(options.passive_session(), path)?.bytes.to_vec();

        let op = cache::CodeOperation;
        let mut buckets = op.split_params(directive_options);
        buckets
            .variant
            .push(("language".to_string(), language.clone()));
        let entry_key = op.variant_cache_key(source_id, &buckets);
        let cache_key = format!("code:{}:{:016x}", canonical_source, entry_key);

        // Core computation (cacheable via single-flight)
        let context = options.context().clone();
        let path_buf = path.to_path_buf();
        let raw_text = match String::from_utf8(source_bytes) {
            Ok(text) => text,
            Err(_) => {
                return Err(transclusion::TransclusionError::NonTextCodeSource {
                    path: path_buf.clone(),
                }
                .into());
            }
        };
        let cached = cache_handle.get_or_compute_operation(
            &cache_key,
            || {
                let raw = raw_text.clone();

                let replaced = if effective_map.is_empty() {
                    raw
                } else {
                    let mut frontmatter = Map::new();
                    frontmatter.insert("replace".to_string(), Value::Object(effective_map.clone()));
                    let temp_state = EffectiveStateBuilder::new()
                        .with_frontmatter(frontmatter)
                        .with_context(context.clone())
                        .build()
                        .expect("replace-only state has no user ctx");
                    let (replaced, _) = replacement::apply_replacements(&raw, &temp_state);
                    replaced
                };

                let fenced = transclusion::wrap_in_code_block(&replaced, &language);
                let spaced = transclusion::ensure_vertical_spacing(&fenced);
                Ok(cache::OperationResult { content: spaced })
            },
        )?;

        // Post: apply wrappers (cheap, directive-specific)
        Ok(self.apply_wrappers(cached.content.clone(), directive_options))
    }

    pub(crate) fn apply_wrappers(
        &self,
        mut content: String,
        directive_options: &transclusion::BlockOptions,
    ) -> String {
        if let Some(quotation) = &directive_options.quotation {
            let attribution = if quotation.is_empty() {
                None
            } else {
                Some(quotation.as_str())
            };
            content = transclusion::wrap_quotation(&content, attribution);
        }

        if let Some(summary) = &directive_options.disclosure {
            let summary = if summary.is_empty() || summary.eq_ignore_ascii_case("true") {
                "Details"
            } else {
                summary.as_str()
            };
            let body = content.trim_end_matches('\n');
            content = format!("::disclosure\n{summary}\n::details\n{body}\n::end-disclosure");
        }

        content
    }

    fn resolve_ignore_invalid(&self, options: &crate::markdown::compose::ComposeRequest) -> bool {
        ignores_invalid(options, self.markdown)
    }
}

/// Applies a `::file` directive's `set` overlay to the child's authored
/// frontmatter.
///
/// Composition, pre-flight discovery, and reference-graph preparation call
/// this for local and remote children alike, so the child a directive composes
/// is the child its commands were approved for and its references checked
/// against. The overlay never reaches grandchildren through the child's
/// options.
pub(crate) fn apply_directive_set_overlay(
    child: &mut Markdown,
    directive_options: &transclusion::BlockOptions,
) {
    if directive_options.set_object.is_some() || !directive_options.set_properties.is_empty() {
        let base_indexmap = std::mem::take(child.frontmatter_mut().as_map_mut());
        let base_map: Map<String, Value> = base_indexmap.into_iter().collect();
        let overlaid = state::apply_set_overrides(
            &base_map,
            directive_options.set_object.as_ref(),
            &directive_options.set_properties,
        );
        *child.frontmatter_mut().as_map_mut() = overlaid.into_iter().collect();
    }
}

/// Records on each directive of `current` the files its setters hand the
/// child ([`transclusion::BlockOptions::set_files`]): each `set.NAME`, and
/// each string at any depth of the object form `set='{ … }'`.
///
/// A setter carries a file when its value is exactly the text one `{{ … }}`
/// wrote and that expression's value held a bound file: a copy of a bound
/// value, however it was selected (a computed or negative index, a function
/// call in the index, a condition, `||`, a `ctx` read, a `::map`/`::filter`
/// item), or a list or object holding one. The files are the ones that
/// evaluation tracked (`data`'s [`DataRanges::bound_at`]): nothing is
/// evaluated again. Text a setter builds anew, such as a concatenation,
/// carries none, and neither does a value that is not the evaluated one
/// (a template inside other text, or one the parser read differently). A
/// `set.NAME` wins its key over the object form, as it does for the value,
/// so it replaces the object's files under that key.
///
/// Composition, its pre-flight walk, and the reference graph each call this
/// with the data map of the body they parse, so all three hand a child the
/// same files.
///
/// [`DataRanges::bound_at`]: crate::markdown::compose::body_origin::DataRanges::bound_at
pub(crate) fn bind_setter_files(
    directives: &mut [transclusion::BlockDirective],
    current: &str,
    data: Option<&crate::markdown::compose::body_origin::DataRanges>,
) {
    use crate::markdown::compose::ValuePathSegment;
    let Some(data) = data.filter(|data| data.has_bound() && data.describes(current)) else {
        return;
    };
    for directive in directives.iter_mut() {
        if (directive.options.set_properties.is_empty() && directive.options.set_object.is_none())
            || directive.options.values_origin != crate::markdown::compose::OverrideOrigin::Data
        {
            continue;
        }
        let line = current[directive.span.clone()].trim_end_matches(['\n', '\r']);
        let Some(scanned) = crate::markdown::compose::directives_api::scan_darkmatter_directives(line).into_iter().next()
        else {
            continue;
        };
        // An option's value in `current`, without the quotes that delimit it.
        let value_range = |option: &crate::markdown::compose::directives_api::DirectiveOption| {
            let span = option.value.as_ref()?.span.clone();
            let raw = &line[span.clone()];
            let quoted = raw.len() >= 2 && (raw.starts_with('\'') || raw.starts_with('"')) && raw.ends_with(&raw[..1]);
            let inner = if quoted { span.start + 1..span.end - 1 } else { span };
            Some(directive.span.start + inner.start..directive.span.start + inner.end)
        };
        // The files the evaluation that wrote exactly `range` bound, when the
        // directive holds that evaluation's value (`held`).
        let carried_by = |range: &std::ops::Range<usize>, held: Option<&Value>| {
            data.bound_at(range).filter(|value| Some(value.value()) == held).map(|value| value.bindings().clone())
        };
        let mut carried = crate::markdown::compose::FileValueBindings::default();
        // The object form first: every `set.NAME` outranks it, wherever written.
        if let Some(object) = &directive.options.set_object
            && let Some(range) =
                scanned.options.iter().find(|option| option.key.value == "set").and_then(&value_range)
        {
            let held = Value::Object(object.clone());
            if let Some(files) = carried_by(&range, Some(&held)) {
                carried = files;
            } else {
                for (at, leaf) in object_leaves(current, &range, data) {
                    let value = at.iter().try_fold(&held, |value, step| match step {
                        ValuePathSegment::Key(key) => value.get(key),
                        ValuePathSegment::Index(index) => value.get(index),
                    });
                    if let Some(files) = carried_by(&leaf, value) {
                        carried.replace(&at, files);
                    }
                }
            }
        }
        for option in &scanned.options {
            let Some(name) = option.key.value.strip_prefix("set.") else {
                continue;
            };
            let at = [ValuePathSegment::Key(name.to_string())];
            // A later setter of the same name replaces an earlier one's file.
            carried.remove_subtree(&at);
            let held = directive.options.set_properties.iter().rev().find(|(set, _)| set == name).map(|(_, value)| value);
            if let Some(files) = value_range(option).and_then(|range| carried_by(&range, held)) {
                carried.replace(&at, files);
            }
        }
        directive.options.set_files = carried;
    }
}

/// Opens a token standing for one bound run in [`object_leaves`];
/// [`TOKEN_CLOSE`] ends it.
const TOKEN_OPEN: char = '\u{E000}';
const TOKEN_CLOSE: char = '\u{E001}';

/// Each member of the object-form setter value at `range` of `current`
/// whose whole value is one bound run of `data`, with its path in the
/// object and the run.
///
/// Each run is replaced by a token before the value is parsed: inside the
/// string literal whose quotes delimit it exactly, or quoted itself where a
/// list item or member value stands bare (`{ a: {{ [spec] }} }`). A member
/// whose parsed value is a token is that run's. A run inside other text
/// stays as written, so its member carries nothing.
fn object_leaves(
    current: &str,
    range: &std::ops::Range<usize>,
    data: &crate::markdown::compose::body_origin::DataRanges,
) -> Vec<(Vec<crate::markdown::compose::ValuePathSegment>, std::ops::Range<usize>)> {
    let text = &current[range.clone()];
    let runs: Vec<std::ops::Range<usize>> = data.bound_within(range).collect();
    if runs.is_empty() || text.contains([TOKEN_OPEN, TOKEN_CLOSE]) {
        return Vec::new();
    }
    let mut masked = String::with_capacity(text.len());
    let mut cursor = 0;
    for (index, run) in runs.iter().enumerate() {
        let (start, end) = (run.start - range.start, run.end - range.start);
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        let token = format!("{TOKEN_OPEN}{index}{TOKEN_CLOSE}");
        masked.push_str(&text[cursor..start]);
        if before.is_some_and(|quote| matches!(quote, '"' | '\'')) && before == after {
            masked.push_str(&token);
        } else if text[..start].trim_end().ends_with([':', '[', ','])
            && text[end..].trim_start().starts_with([',', ']', '}'])
        {
            masked.push_str(&format!("\"{token}\""));
        } else {
            masked.push_str(&text[start..end]);
        }
        cursor = end;
    }
    masked.push_str(&text[cursor..]);
    let Ok(parsed) = super::parser::parse_json5_value(&masked) else {
        return Vec::new();
    };
    let mut leaves = Vec::new();
    string_leaves(&parsed, &mut Vec::new(), &mut leaves);
    leaves
        .into_iter()
        .filter_map(|(at, leaf)| {
            let index = leaf.strip_prefix(TOKEN_OPEN)?.strip_suffix(TOKEN_CLOSE)?.parse::<usize>().ok()?;
            Some((at, runs.get(index)?.clone()))
        })
        .collect()
}

/// Each string below `value`, with its path from `value`.
fn string_leaves<'v>(
    value: &'v Value,
    path: &mut Vec<crate::markdown::compose::ValuePathSegment>,
    leaves: &mut Vec<(Vec<crate::markdown::compose::ValuePathSegment>, &'v str)>,
) {
    use crate::markdown::compose::ValuePathSegment;
    match value {
        Value::String(text) => leaves.push((path.clone(), text)),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                path.push(ValuePathSegment::Index(index));
                string_leaves(item, path, leaves);
                path.pop();
            }
        }
        Value::Object(members) => {
            for (key, member) in members {
                path.push(ValuePathSegment::Key(key.clone()));
                string_leaves(member, path, leaves);
                path.pop();
            }
        }
        _ => {}
    }
}

/// The options a local Markdown child composes with, given its parent's
/// options and the parent's effective state (`parent_data`).
///
/// [`inherited_child_options`] with the child's own source file.
pub(crate) fn markdown_child_options(
    parent: &crate::markdown::compose::ComposeRequest,
    parent_data: &crate::markdown::compose::SharedFrontmatter,
    isolated_keys: &std::collections::BTreeSet<String>,
    directive_options: &transclusion::BlockOptions,
    path: &Path,
    opening: Option<SourceOpening>,
) -> crate::markdown::compose::ComposeRequest {
    inherited_child_options(parent, parent_data, isolated_keys, directive_options)
        .with_accepted_source_file(path.to_path_buf(), opening)
}

/// The prose-interpolation setting a child composes under.
///
/// Disabled when the parent is disabled or the directive wrote
/// `interpolate=false`: a nested `interpolate=true` never re-enables what an
/// ancestor disabled, and the fold reaches only this inclusion's branch.
pub(crate) fn effective_prose_interpolation(
    parent: crate::markdown::compose::context::options::ProseInterpolation,
    directive: &transclusion::BlockOptions,
) -> crate::markdown::compose::context::options::ProseInterpolation {
    use crate::markdown::compose::context::options::ProseInterpolation;
    if parent == ProseInterpolation::DisabledByInclusion || !directive.interpolate {
        ProseInterpolation::DisabledByInclusion
    } else {
        ProseInterpolation::Enabled
    }
}

/// The inputs every nested child (a `::file` child or `as_markdown` content)
/// inherits from the document that nests it, before the child's source is
/// chosen.
///
/// This is the single derivation of a child's inputs. Pre-flight discovery
/// walks the graph with it, and composition executes with it, so a command a
/// child interpolates from inherited state has the same bytes in the approval
/// set as when it runs. The request's `--set` overrides and setters stay on
/// the child, and the parent's effective state reaches it as data defaults
/// ([`child_inherited_origin`]): the parent already scanned every authored
/// value once.
///
/// A key in `isolated_keys` (the parent's schema marks it `isolated`, see
/// [`PreparedSchemas::isolated_keys_for`](crate::markdown::compose::schema_validation::PreparedSchemas::isolated_keys_for))
/// is not inherited: a document-processing control such as `prologue` or
/// `ctx` belongs to the document that wrote it. The filtered state is the
/// child's `external_state`, which its cache identity already hashes.
///
/// The files bound to the inherited values go with them, less the isolated
/// keys' ([`ComposeOptions::adopt_inherited_file_values`](crate::markdown::compose::ComposeOptions::adopt_inherited_file_values)
/// binds one where the child took the value), so a child reads the file its
/// parent's value selected, not a same-named neighbor of its own.
///
/// A string the parent itself inherited from another file's context keeps
/// that source in the child ([`carried_sources`]), so the first schema to
/// read it as a file reference resolves it where it was written. The child's
/// cache identity hashes those sources with the state.
pub(crate) fn inherited_child_options(
    parent: &crate::markdown::compose::ComposeRequest,
    parent_data: &crate::markdown::compose::SharedFrontmatter,
    isolated_keys: &std::collections::BTreeSet<String>,
    directive_options: &transclusion::BlockOptions,
) -> crate::markdown::compose::ComposeRequest {
    let inherited: Map<String, Value> = parent_data
        .iter()
        .filter(|(key, _)| !isolated_keys.contains(key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let carried = carried_sources(parent, isolated_keys);

    let mut child_options = directive_child_request(parent, directive_options);
    if !carried.is_empty() {
        child_options.inherited_frontmatter = Some(crate::markdown::compose::value_origin::InheritedFrontmatter {
            values: std::sync::Arc::new(inherited.clone()),
            sources: std::sync::Arc::new(carried),
        });
    }
    child_options.external_state = Some(Value::Object(inherited));
    child_options.inherited_file_values = passed_file_values(parent, parent_data, isolated_keys);
    child_options.inherited_origin = child_inherited_origin(directive_options);
    child_options
}

/// The files bound to the state `parent` passes to a child, less its
/// isolated keys: the document's bindings, with those of each key its live
/// state rewrote (`parent_data`'s own keys) replacing them, so a plain write
/// passes no stale file.
fn passed_file_values(
    parent: &crate::markdown::compose::ComposeRequest,
    parent_data: &crate::markdown::compose::SharedFrontmatter,
    isolated_keys: &std::collections::BTreeSet<String>,
) -> crate::markdown::compose::FileValueBindings {
    use crate::markdown::compose::value_origin::ValuePathSegment;
    let mut passed = parent.file_values.clone();
    for (key, _) in parent_data.owned() {
        let at = [ValuePathSegment::Key(key.clone())];
        passed.replace(&at, parent_data.bindings().select(&at));
    }
    passed.retain(|path, _| !matches!(path.first(), Some(ValuePathSegment::Key(key)) if isolated_keys.contains(key)));
    passed
}

/// The source of each string `parent` took from a caller's live state
/// ([`ComposeOptions::with_inherited_frontmatter`](crate::markdown::compose::ComposeOptions::with_inherited_frontmatter))
/// and passes on to a local child, less its isolated keys. Empty when the
/// parent inherited nothing another file's context wrote.
fn carried_sources(
    parent: &crate::markdown::compose::ComposeRequest,
    isolated_keys: &std::collections::BTreeSet<String>,
) -> crate::markdown::compose::ValueSources {
    use crate::markdown::compose::value_origin::{SourceTier, ValuePathSegment};
    let mut carried = crate::markdown::compose::ValueSources::new();
    let Some(state) = parent.inherited_frontmatter.as_ref() else {
        return carried;
    };
    for leaf in parent.inherited_leaves.iter() {
        let isolated = matches!(leaf.path.first(), Some(ValuePathSegment::Key(key)) if isolated_keys.contains(key));
        if let (false, Some(source)) = (isolated, state.sources.source_at(&leaf.path)) {
            carried.record(leaf.path.clone(), source.clone().at_tier(SourceTier::Inherited));
        }
    }
    carried
}

/// The options a remote Markdown child (a `::file` or `::url` target fetched
/// over HTTP) composes with.
///
/// A remote child inherits none of its parent's effective state, but takes
/// the same per-inclusion inputs a local child does
/// ([`directive_child_request`]), so composition and pre-flight discovery
/// replace and interpolate its text alike.
pub(crate) fn remote_child_options(
    parent: &crate::markdown::compose::ComposeRequest,
    directive_options: &transclusion::BlockOptions,
    url: url::Url,
) -> crate::markdown::compose::ComposeRequest {
    let mut child_options = directive_child_request(parent, directive_options).with_source_url(url);
    let origin = child_inherited_origin(directive_options);
    child_options.inherited_origin.one_off_replace = origin.one_off_replace;
    // The overlay's data leaves, as a local child records them; the parent's
    // own describe the parent's frontmatter.
    child_options.inherited_origin.frontmatter_data = origin.frontmatter_data;
    child_options
}

/// `parent` with one inclusion's own inputs applied: its `replace=` option
/// (a one-off map, or parent-wins precedence; neither is inherited from the
/// inclusion of `parent`) and its folded prose setting. The parent's data
/// defaults are dropped: the child inherits the values its parent took. So
/// is the prompt launch policy
/// ([`ComposeOptions::with_prompt_launch_validation`](crate::markdown::compose::ComposeOptions::with_prompt_launch_validation)).
///
/// Every child request is derived through this, so the request a cache key or
/// discovery identity is taken from is the one the child composes with.
fn directive_child_request(
    parent: &crate::markdown::compose::ComposeRequest,
    directive_options: &transclusion::BlockOptions,
) -> crate::markdown::compose::ComposeRequest {
    let one_off = match &directive_options.replace {
        transclusion::ReplaceOption::OneOff(one_off) => Some(one_off.clone()),
        _ => None,
    };
    let prose_interpolation = effective_prose_interpolation(parent.prose_interpolation, directive_options);
    parent.clone().derive(|mut options| {
        // A child inherits the value its parent took, never the fallback.
        options.data_defaults.clear();
        options.data_default_winners.clear();
        // Likewise the state its parent inherited: the child takes it, less
        // the parent's isolated keys, from the parent's composed state.
        options.inherited_frontmatter = None;
        options.inherited_leaves = Default::default();
        // Bindings are derived per document; a local child takes the ones
        // its parent passes ([`passed_file_values`]).
        options.file_values = Default::default();
        options.inherited_file_values = Default::default();
        // A setter's files are this inclusion's alone.
        options.directive_file_values = directive_options.set_files.clone();
        // A fragment is not the prompt being launched.
        options.prompt_launch_validation = false;
        options
            .with_replace_parent_wins(matches!(
                directive_options.replace,
                transclusion::ReplaceOption::ParentWins
            ))
            .with_one_off_replace(one_off)
            .with_prose_interpolation(prose_interpolation)
    })
}

/// Origin of what a transcluded child receives from the directive that
/// transcludes it: the parent's composed state is always data, and the
/// directive's `set` and one-off `replace` values are data when the directive
/// options held inserted data ([`transclusion::BlockOptions::values_origin`]).
pub(crate) fn child_inherited_origin(
    directive_options: &transclusion::BlockOptions,
) -> crate::markdown::compose::context::options::InheritedOrigin {
    use crate::markdown::compose::OverrideOrigin;
    use crate::markdown::compose::value_origin::{DataPaths, ValuePathSegment};
    let mut frontmatter_data = DataPaths::default();
    if directive_options.values_origin == OverrideOrigin::Data {
        if let Some(object) = &directive_options.set_object {
            frontmatter_data.mark_leaves(&mut Vec::new(), &Value::Object(object.clone()));
        }
        for (name, value) in &directive_options.set_properties {
            frontmatter_data.mark_leaves(&mut vec![ValuePathSegment::Key(name.clone())], value);
        }
    }
    crate::markdown::compose::context::options::InheritedOrigin {
        external_state: OverrideOrigin::Data,
        one_off_replace: directive_options.values_origin,
        frontmatter_data,
    }
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// The fetched body of `url`, or its failure at the inclusion `site` that
/// named it.
fn fetched_body(
    remote_fetch: &remote_fetch::RemoteFetchRuntime,
    url: &url::Url,
    site: Option<transclusion::InclusionSite>,
) -> Result<String, transclusion::TransclusionError> {
    use crate::markdown::compose::expression::RemoteCause;
    let failed = |reason: String, cause, config| transclusion::TransclusionError::RemoteFetchFailed { url: url.to_string(), reason, cause, config };
    match remote_fetch.get_content_typed(url) {
        Ok(Some(body)) => Ok(body),
        Ok(None) => Err(failed("URL was not registered for fetching".to_string(), RemoteCause::NotRegistered, None).at_inclusion(site)),
        Err(_) if remote_fetch.needs_approval(url) => Err(transclusion::TransclusionError::RemoteNeedsApproval {
            url: url.to_string(),
            host: url.host_str().unwrap_or_default().to_string(),
        }
        .at_inclusion(site)),
        Err(failure) => Err(failed(failure.message, failure.cause, failure.config).at_inclusion(site)),
    }
}

/// Whether `markdown` tolerates invalid references: the request's
/// `ignore_invalid_references` when set, else the document's own
/// frontmatter `ignore_invalid`, else the context's `IGNORE_INVALID`.
pub(crate) fn ignores_invalid(options: &crate::markdown::compose::ComposeRequest, markdown: &crate::markdown::Markdown) -> bool {
    if let Some(value) = options.ignore_invalid_references {
        return value;
    }

    if let Ok(Some(value)) = markdown.fm_get::<bool>("ignore_invalid") {
        return value;
    }

    options
        .context()
        .env()
        .get("IGNORE_INVALID")
        .and_then(|raw| parse_bool(raw))
        .unwrap_or(false)
}

/// Whether composition removes, with a warning, the inclusion `markdown`
/// wrote whose target failed to resolve with `err`: every resolution failure
/// when `markdown` tolerates invalid references ([`ignores_invalid`]), else
/// only an absent target (class `NoMatch`) under the missing-transclusion
/// recovery, never a malformed, unreadable, or unsupported one. A
/// frontmatter value that does not parse as a reference fails before it is
/// resolved and is never asked about. Pre-flight asks the same question for
/// every body and frontmatter target, and the repeated-copy check for a copy
/// pre-flight did not discover, so every walk makes one decision.
pub(crate) fn skips_unresolved(
    options: &crate::markdown::compose::ComposeRequest,
    markdown: &crate::markdown::Markdown,
    err: &transclusion::TransclusionError,
) -> bool {
    ignores_invalid(options, markdown)
        || (options.allow_missing_transclusions
            && err.resolution_failure() == Some(biscuit_file::ResolutionFailure::NoMatch))
}

/// In a dry run, why the inclusion whose target failed with `err` is not
/// checked instead of missing: no candidate exists, and one it probed is a
/// file the run creates before this composition
/// ([`PassiveSession::created_among`](crate::markdown::compose::passive::PassiveSession::created_among)).
/// `None` outside a dry run and for every other failure.
pub(crate) fn created_before_read(
    options: &crate::markdown::compose::ComposeRequest,
    err: &transclusion::TransclusionError,
) -> Option<crate::markdown::compose::passive::DeferralReason> {
    let session = options.passive_session()?;
    let resolution = err.target_not_found_details()?.resolution.as_deref()?;
    session.created_among(resolution.probed_paths())
}

/// In a dry run, whether the resolved inclusion `path` holds other bytes
/// when the run reads it: the run's initializer changes its contents first
/// ([`PassiveSession::initializer_changes`](crate::markdown::compose::passive::PassiveSession::initializer_changes)).
pub(crate) fn changed_before_read(options: &crate::markdown::compose::ComposeRequest, path: &std::path::Path) -> bool {
    options.passive_session().is_some_and(|session| session.initializer_changes(path).is_some())
}

/// The warning of an inclusion `markdown` wrote that composition removed
/// because its target failed with `err`: the failure placed at the
/// inclusion `site`, projected as a tolerated child's failure is, so it keeps
/// its typed code and authored position.
fn skipped_transclusion_warning(
    markdown: &crate::markdown::Markdown,
    err: transclusion::TransclusionError,
    site: Option<transclusion::InclusionSite>,
) -> ComposeWarning {
    let error = crate::markdown::MarkdownError::from(err.at_inclusion(site));
    crate::markdown::compose::pipeline::phases::tolerated_failure_warning(&error, markdown.generated_identity(), None)
}

/// A child's failure, reached through the inclusion at `site`: the warnings a
/// policy stop carries take the same identity the kept warnings do.
fn placed_failure(
    mut error: crate::markdown::MarkdownError,
    site: Option<&transclusion::InclusionSite>,
) -> crate::markdown::MarkdownError {
    error.place_carried_warnings(&|warnings| record_recovery_inclusion(warnings, site));
    error
}

/// The warnings a failed document under `child` kept for the root, reached
/// through the inclusion at `site`: a failed composition reports them under
/// the same identity a successful one does.
fn adopt_failed_child_warnings(
    runtime: &std::sync::Mutex<&mut shell_expansion::types::PipelineRuntime>,
    child: &shell_expansion::types::PipelineRuntime,
    site: Option<&transclusion::InclusionSite>,
) {
    runtime.lock().unwrap().adopt_failed_warnings(child, |warnings| record_recovery_inclusion(warnings, site));
}

/// The enclosing edge belongs to this use of the child, so it is added
/// after the child report leaves the cache.
/// The step is the inclusion's authored opener, or, for a `prologue:` or
/// `epilogue:` value a supplier wrote or no authored position places, the
/// including document's section key: the slot the reference graph's trail
/// step names too.
fn record_recovery_inclusion(warnings: &mut [ComposeWarning], site: Option<&transclusion::InclusionSite>) {
    let step = site.and_then(|site| {
        let section_step = |document: &Path, section| crate::markdown::reference::ReferenceTrailStep {
            file: crate::markdown::compose::ComposeSource::File(document.to_path_buf()),
            line: None,
            authored_offset: None,
            section: Some(section),
        };
        if let Some((document, section)) = site.supplied_slot() {
            return Some(section_step(document, section));
        }
        match site.authored() {
            Some(span) => Some(crate::markdown::reference::ReferenceTrailStep {
                file: crate::markdown::compose::ComposeSource::File(site.file().to_path_buf()),
                line: Some(span.line()),
                authored_offset: Some(span.range().start),
                section: None,
            }),
            None => site
                .construct()
                .and_then(crate::findings::AuthoredConstruct::section_key)
                .map(|section| section_step(site.file(), section)),
        }
    });
    for warning in warnings {
        if let Some(recovery) = &mut warning.recovered_inclusion {
            match (&mut recovery.enclosing, &step) {
                (Some(enclosing), Some(step)) => enclosing.push(step.clone()),
                _ => recovery.enclosing = None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_preceding_heading_level() {
        let content = "# Root\n\nText\n\n## Child\n\n::file ./x.md\n";
        let offset = content.find("::file").unwrap();
        assert_eq!(
            find_preceding_heading_level(content, offset),
            Some(HeadingLevel::H2)
        );
    }

    #[test]
    fn overflow_headings_become_bold() {
        let content = "## Section\n\n### Deep\n";
        let (new_content, warnings) = relevel_with_overflow(content, HeadingLevel::H6);

        assert!(new_content.contains("###### Section"));
        assert!(new_content.contains("**Deep**"));
        assert_eq!(warnings.len(), 1);
    }

    mod prose_interpolation_fold {
        use super::super::{effective_prose_interpolation, inherited_child_options};
        use crate::markdown::compose::context::options::ProseInterpolation;
        use crate::markdown::compose::transclusion::{BlockOptions, parse_directives};
        use crate::markdown::compose::{ComposeOptions, SharedFrontmatter, test_request_in};

        fn directive(line: &str) -> BlockOptions {
            let ctx = biscuit_terminal::errors::SourceContext::new(
                std::path::PathBuf::from("/parent.md"),
                std::path::PathBuf::from("parent.md"),
                std::sync::Arc::from(line),
            );
            parse_directives(line, ctx).expect("directive parses").remove(0).options
        }

        #[test]
        fn disabled_iff_the_parent_is_disabled_or_the_directive_writes_false() {
            use ProseInterpolation::{DisabledByInclusion, Enabled};
            let plain = directive("::file ./a.md");
            let off = directive("::file ./a.md interpolate=false");
            let on = directive("::file ./a.md interpolate=true");
            assert_eq!(effective_prose_interpolation(Enabled, &plain), Enabled);
            assert_eq!(effective_prose_interpolation(Enabled, &on), Enabled);
            assert_eq!(effective_prose_interpolation(Enabled, &off), DisabledByInclusion);
            assert_eq!(effective_prose_interpolation(DisabledByInclusion, &plain), DisabledByInclusion);
            // A nested `interpolate=true` never re-enables what an ancestor disabled.
            assert_eq!(effective_prose_interpolation(DisabledByInclusion, &on), DisabledByInclusion);
            assert_eq!(effective_prose_interpolation(DisabledByInclusion, &off), DisabledByInclusion);
            // Prologue and epilogue children use the default options, so they inherit.
            assert_eq!(effective_prose_interpolation(DisabledByInclusion, &BlockOptions::default()), DisabledByInclusion);
            assert_eq!(effective_prose_interpolation(Enabled, &BlockOptions::default()), Enabled);
        }

        #[test]
        fn the_single_child_derivation_folds_without_touching_the_parent() {
            let root = tempfile::tempdir().expect("tempdir");
            let context = biscuit_file::FileResolutionContext::from_snapshot(
                root.path().to_path_buf(),
                None,
                std::collections::HashMap::new(),
            );
            let parent = test_request_in(ComposeOptions::new(), context);
            let data = SharedFrontmatter::default();
            let isolated = std::collections::BTreeSet::new();

            let off = inherited_child_options(&parent, &data, &isolated, &directive("::file ./a.md interpolate=false"));
            assert_eq!(off.prose_interpolation, ProseInterpolation::DisabledByInclusion);
            assert_eq!(parent.prose_interpolation, ProseInterpolation::Enabled, "never escapes to the parent");

            let sibling = inherited_child_options(&parent, &data, &isolated, &directive("::file ./b.md"));
            assert_eq!(sibling.prose_interpolation, ProseInterpolation::Enabled, "never reaches a sibling");

            let grandchild = inherited_child_options(&off, &data, &isolated, &directive("::file ./c.md interpolate=true"));
            assert_eq!(grandchild.prose_interpolation, ProseInterpolation::DisabledByInclusion);
        }
    }

    /// Finding 35.2 regression coverage.
    ///
    /// The optimization replaced a per-heading whole-document rebuild and a
    /// per-heading `content[..start]` rescan with one forward output pass and one
    /// newline-offset table. Both are pure performance changes, so the contract
    /// is exact equality with the pre-change algorithm — proven differentially
    /// against an oracle rather than by re-asserting hand-picked substrings.
    mod finding_35_2 {
        use super::*;

        /// Byte-for-byte reimplementation of the pre-optimization
        /// `relevel_with_overflow`: per-heading line numbers via
        /// `content[..start].lines().count() + 1`, replacements applied
        /// descending with a full-document rebuild per heading, and warnings
        /// pushed in that descending order.
        fn naive_relevel(content: &str, target: HeadingLevel) -> (String, Vec<ComposeWarning>) {
            #[derive(Clone)]
            enum Replacement {
                Prefix {
                    start: usize,
                    old_level: HeadingLevel,
                    new_level: HeadingLevel,
                },
                Overflow {
                    start: usize,
                    end: usize,
                    title: String,
                    line: usize,
                    new_level_raw: u8,
                },
            }

            let headings = naive_extract_headings(content);
            if headings.is_empty() {
                return (content.to_string(), Vec::new());
            }

            let root = headings[0].level;
            let adjustment = target.as_u8() as i8 - root.as_u8() as i8;
            if adjustment == 0 {
                return (content.to_string(), Vec::new());
            }

            let mut replacements = Vec::new();
            let mut warnings = Vec::new();

            for heading in &headings {
                let new_level_raw = heading.level.as_u8() as i8 + adjustment;
                if (1..=6).contains(&new_level_raw) {
                    if let Some(level) = HeadingLevel::new(new_level_raw as u8) {
                        replacements.push(Replacement::Prefix {
                            start: heading.start,
                            old_level: heading.level,
                            new_level: level,
                        });
                    }
                } else {
                    replacements.push(Replacement::Overflow {
                        start: heading.start,
                        end: heading.end,
                        title: heading.title.clone(),
                        line: heading.line,
                        new_level_raw: new_level_raw.max(7) as u8,
                    });
                }
            }

            replacements.sort_by(|left, right| {
                let left_start = match left {
                    Replacement::Prefix { start, .. } | Replacement::Overflow { start, .. } => {
                        *start
                    }
                };
                let right_start = match right {
                    Replacement::Prefix { start, .. } | Replacement::Overflow { start, .. } => {
                        *start
                    }
                };
                right_start.cmp(&left_start)
            });

            let mut result = content.to_string();

            for replacement in replacements {
                match replacement {
                    Replacement::Prefix {
                        start,
                        old_level,
                        new_level,
                    } => {
                        let prefix_end = start + old_level.hash_count();
                        let replacement = "#".repeat(new_level.hash_count());
                        result =
                            format!("{}{}{}", &result[..start], replacement, &result[prefix_end..]);
                    }
                    Replacement::Overflow {
                        start,
                        end,
                        title,
                        line,
                        new_level_raw,
                    } => {
                        let bold_block = format!("\n\n**{}**\n\n", title.trim());
                        result = format!("{}{}{}", &result[..start], bold_block, &result[end..]);
                        let warning = ComposeWarning {
                            code: Some(
                                crate::markdown::compose::report_diagnostics::TRANSCLUSION_HEADING_OVERFLOW_CODE
                                    .to_string(),
                            ),
                            ..ComposeWarning::new(
                                "transclusion",
                                format!(
                                    "Heading overflow at line {line}: converted to bold text (would become H{new_level_raw})"
                                ),
                            )
                            .at_line(line)
                        };
                        crate::markdown::compose::report_diagnostics::document_events::defer_heading_overflow(
                            &warning, &title, new_level_raw,
                        );
                        warnings.push(warning);
                    }
                }
            }

            (result, warnings)
        }

        /// Pre-optimization heading extraction: the line number is a fresh
        /// `lines().count()` over the growing prefix.
        fn naive_extract_headings(content: &str) -> Vec<HeadingInfo> {
            let mut headings = Vec::new();
            let mut current: Option<(HeadingLevel, String, usize)> = None;

            for (event, range) in Parser::new(content).into_offset_iter() {
                match event {
                    Event::Start(Tag::Heading { level, .. }) => {
                        current =
                            Some((pulldown_to_heading_level(level), String::new(), range.start));
                    }
                    Event::Text(text) | Event::Code(text) => {
                        if let Some((_, title, _)) = current.as_mut() {
                            title.push_str(&text);
                        }
                    }
                    Event::End(TagEnd::Heading(_)) => {
                        if let Some((level, title, start)) = current.take() {
                            let line = content[..start].lines().count() + 1;
                            headings.push(HeadingInfo {
                                level,
                                title,
                                line,
                                start,
                                end: range.end,
                            });
                        }
                    }
                    _ => {}
                }
            }

            headings
        }

        fn all_levels() -> [HeadingLevel; 6] {
            [
                HeadingLevel::H1,
                HeadingLevel::H2,
                HeadingLevel::H3,
                HeadingLevel::H4,
                HeadingLevel::H5,
                HeadingLevel::H6,
            ]
        }

        fn assert_matches_oracle(label: &str, content: &str) {
            for target in all_levels() {
                let (actual_text, actual_warnings) = relevel_with_overflow(content, target);
                let (expected_text, expected_warnings) = naive_relevel(content, target);

                assert_eq!(
                    actual_text, expected_text,
                    "{label}: releveled text differs from the pre-optimization output at target {target:?}"
                );
                assert_eq!(
                    actual_warnings, expected_warnings,
                    "{label}: overflow warnings (content, line, and order) differ at target {target:?}"
                );
            }
        }

        /// Content shapes that exercise line counting, offsets, and the
        /// replacement branches. Each is checked at all six target levels, so
        /// every case covers the prefix branch, the overflow branch, and the
        /// zero-adjustment fast path.
        fn cases() -> Vec<(&'static str, String)> {
            vec![
                ("single h1", "# Only\n".to_string()),
                ("no trailing newline", "# Only".to_string()),
                ("no headings", "Just prose.\n\nMore prose.\n".to_string()),
                ("empty document", String::new()),
                (
                    "descending levels",
                    "# Root\n\nText\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n"
                        .to_string(),
                ),
                (
                    "deep root forces overflow",
                    "##### Deep\n\n###### Deeper\n\ntail\n".to_string(),
                ),
                (
                    "consecutive headings",
                    "# A\n## B\n### C\n".to_string(),
                ),
                (
                    "blank line runs",
                    "# A\n\n\n\n## B\n\n\n\n### C\n".to_string(),
                ),
                (
                    "crlf newlines",
                    "# A\r\n\r\n## B\r\n\r\ntext\r\n\r\n### C\r\n".to_string(),
                ),
                (
                    "multibyte prose before headings",
                    format!("{}\n\n# Ünïcödé Rüt\n\n## Naïve — Sección\n\ntail\n", "é".repeat(200)),
                ),
                (
                    "heading with inline code",
                    "# Root\n\n## Uses `code` here\n".to_string(),
                ),
                (
                    "heading inside blockquote",
                    "# Root\n\n> ## Quoted\n\ntail\n".to_string(),
                ),
                (
                    "fenced block containing hashes",
                    "# Root\n\n```md\n# Not a heading\n```\n\n## Real\n".to_string(),
                ),
                (
                    "setext headings",
                    "Root\n====\n\nSub\n---\n\ntail\n".to_string(),
                ),
                (
                    "whitespace-padded titles",
                    "#   Padded Root   \n\n##\tTabbed\n".to_string(),
                ),
                (
                    "many headings",
                    (0..60)
                        .map(|i| format!("## Section {i}\n\nProse for section {i}.\n\n"))
                        .collect::<String>(),
                ),
            ]
        }

        #[test]
        fn relevel_output_matches_the_pre_optimization_algorithm() {
            for (label, content) in cases() {
                assert_matches_oracle(label, &content);
            }
        }

        /// The committed benchmark fixtures are the exact bytes the Phase-10
        /// measurement runs against, so they are also the passive corpus for the
        /// equivalence claim.
        #[test]
        fn relevel_output_matches_the_oracle_across_shipped_fixtures() {
            let dir = biscuit_test_harness::manifest_dir!()
                .join("../benchmarks/fixtures");

            let mut checked = 0;
            for entry in std::fs::read_dir(&dir).expect("fixture directory readable") {
                let path = entry.expect("readable dir entry").path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let content = std::fs::read_to_string(&path).expect("fixture readable");
                assert_matches_oracle(&path.display().to_string(), &content);
                checked += 1;
            }

            assert!(
                checked >= 13,
                "expected the shipped fixture corpus, found only {checked} markdown fixtures"
            );
        }

        /// Pins the observed warning order explicitly. The forward output pass
        /// collects overflow warnings ascending, so the reverse-document-order
        /// contract of the descending rebuild has to be restored deliberately —
        /// an assertion on `len()` alone would not catch losing it.
        #[test]
        fn overflow_warnings_stay_in_reverse_document_order() {
            let content = "### First\n\n#### Second\n\n##### Third\n";
            let (_, warnings) = relevel_with_overflow(content, HeadingLevel::H6);

            let lines: Vec<Option<usize>> = warnings.iter().map(|w| w.line_number).collect();
            assert_eq!(
                lines,
                vec![Some(5), Some(3)],
                "overflow warnings must stay in reverse document order"
            );
            assert!(
                warnings[0].message.contains("would become H8"),
                "unexpected first warning: {}",
                warnings[0].message
            );
            assert!(
                warnings[1].message.contains("would become H7"),
                "unexpected second warning: {}",
                warnings[1].message
            );
        }

        /// The overflow warning's line must be the heading's own source line, not
        /// a position derived from the rewritten output.
        #[test]
        fn overflow_warning_lines_track_source_lines_after_multibyte_prose() {
            let prose = "é".repeat(300);
            let content = format!("### Root\n\n{prose}\n\n#### Overflowing\n");
            let (_, warnings) = relevel_with_overflow(&content, HeadingLevel::H6);

            assert_eq!(warnings.len(), 1);
            assert_eq!(
                warnings[0].line_number,
                Some(5),
                "line must count newlines, not bytes or chars"
            );
        }

        #[test]
        fn zero_adjustment_returns_content_verbatim() {
            let content = "## Root\n\n### Child\n\ntail\n";
            let (text, warnings) = relevel_with_overflow(content, HeadingLevel::H2);

            assert_eq!(text, content);
            assert!(warnings.is_empty());
        }

        #[test]
        fn heading_free_content_returns_verbatim() {
            let content = "Just prose.\n\nNo headings at all.\n";
            let (text, warnings) = relevel_with_overflow(content, HeadingLevel::H3);

            assert_eq!(text, content);
            assert!(warnings.is_empty());
        }
    }
}
