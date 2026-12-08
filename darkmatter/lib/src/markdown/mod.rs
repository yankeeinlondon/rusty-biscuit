//! Markdown document manipulation with frontmatter support.
//!
//! This module provides a `Markdown` struct that represents a markdown document
//! with optional YAML frontmatter. It supports:
//!
//! - Parsing frontmatter from markdown content
//! - Loading from strings, files, and URLs
//! - Typed frontmatter accessors
//! - Frontmatter merging with conflict resolution strategies
//!
//! ## Examples
//!
//! ```
//! use darkmatter::markdown::Markdown;
//!
//! let content = r#"---
//! title: Hello World
//! author: Alice
//! ---
//! # My Document
//!
//! This is the content.
//! "#;
//!
//! let md: Markdown = content.into();
//! let title: Option<String> = md.fm_get("title").unwrap();
//! assert_eq!(title, Some("Hello World".to_string()));
//! ```

pub mod block;
pub mod cleanup;
pub mod code_block;
pub mod compose;
pub mod delta;
pub mod dsl;
pub mod errors;
mod frontmatter;
pub mod fs;
pub mod hash;
pub mod highlighting;
pub mod inline;
mod inline_html;
pub mod language_grammar;
pub mod lists;
pub mod literal_token;
pub mod normalize;
pub mod output;
pub mod reference;
pub mod render_tree;
pub mod schemas;
pub mod span;
pub mod toc;
mod types;
pub mod yaml_block;

pub use delta::{
    BrokenLink, ChangeAction, CodeBlockChange, ContentChange, DeltaStatistics, DocumentChange,
    FrontmatterChange, MarkdownDelta, MovedSection, SectionId, SectionPath,
};
pub use code_block::{CodeBlock, CodeBlockError};
pub(crate) use frontmatter::parse_yaml_map_rejecting_duplicates;
pub use frontmatter::{
    Frontmatter, FrontmatterExtraction, MergeStrategy, extract_frontmatter_block,
};
pub use hash::{
    ComputedHash, DetailedValue, FmHashPair, MdHashKind, MdHashOptions, ParseMdHashKindError,
    SectionTuple,
};
pub use language_grammar::{LanguageGrammar, LanguageGrammarError};
pub use simplified_schema::MappingOrders;
pub use normalize::{
    HeadingAdjustment, HeadingLevel, NormalizationError, NormalizationReport, StructureIssue,
    StructureIssueKind, StructureValidation, ViolationCorrection,
};
pub use reference::file_tree::{FileTree, FileTreeError};
pub use reference::{
    DependencyMismatchKind, ReferenceError, ReferenceGraph, ReferenceGraphMismatchError,
    ReferenceGraphMismatchKind, ReferenceGraphOptions, ReferenceKind, ReferenceRecord,
    ReferenceSet, TransclusionRef, extract_document_references,
};
#[allow(deprecated)]
pub use render_tree::TerminalCodeRenderer;
pub use span::{SourceSpan, Spanned, line_col_of_offset, line_of_offset};
pub use toc::{
    CodeBlockInfo, HeadingRecord, InternalLinkInfo, MarkdownToc, MarkdownTocNode,
    extract_headings, generate_heading_slug,
};
pub use types::{AuthoredSpan, ExpressionMetadata, FrontmatterMap, MarkdownError, MarkdownResult, ProblemOrigins, SourceRef, TextEditRefusal};
#[allow(deprecated)]
pub use yaml_block::{YamlBlock, YamlBlockError};

use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use url::Url;

use crate::render::{ImageRef, Link};
use compose::ComposeSource;

/// A markdown document with frontmatter support.
#[derive(Debug, Clone)]
pub struct Markdown {
    frontmatter: Frontmatter,
    content: String,
    source: Option<ComposeSource>,
    /// The source text exactly as parsed, retained so a compose request's
    /// document identity (`ctx.hash`, `ctx.id`) describes the loaded revision
    /// even after this value is mutated or the file changes on disk.
    loaded: Option<std::sync::Arc<LoadedSource>>,
    /// See [`Self::with_context_identity`].
    context_identity: Option<std::path::PathBuf>,
    /// See [`Self::with_frontmatter_authored_in`].
    frontmatter_origin: Option<std::sync::Arc<AuthoredFrontmatter>>,
    /// Who supplied each top-level key the document did not author, recorded
    /// when composition prepares this copy's frontmatter. Read only through
    /// the section accessor (`compose::transclusion::section_site`).
    value_winners: Option<std::sync::Arc<compose::value_origin::ValueWinners>>,
    /// The tier, supplier, and file context of each such value, by path
    /// ([`compose::ComposeReport::value_winners`]).
    value_sources: Option<std::sync::Arc<compose::ValueSources>>,
}

/// The file text a generated document's frontmatter was read from.
#[derive(Debug)]
pub(crate) struct AuthoredFrontmatter {
    pub(crate) file: std::path::PathBuf,
    pub(crate) text: std::sync::Arc<str>,
}

/// Provenance captured once when a document is parsed from text or a file.
#[derive(Debug)]
pub(crate) struct LoadedSource {
    pub(crate) text: std::sync::Arc<str>,
    /// Canonical native path, for a document read through `TryFrom<&Path>`.
    pub(crate) canonical_path: Option<std::path::PathBuf>,
    /// Modification time read from the same handle the text was read from.
    pub(crate) modified: Option<std::time::SystemTime>,
}

/// Equality compares document state only: two documents with the same
/// frontmatter, body, and source are equal however their text was loaded.
impl PartialEq for Markdown {
    fn eq(&self, other: &Self) -> bool {
        self.frontmatter == other.frontmatter
            && self.content == other.content
            && self.source == other.source
    }
}

impl Markdown {
    /// Creates a new markdown document with empty frontmatter.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            frontmatter: Frontmatter::new(),
            content: content.into(),
            source: None,
            loaded: None,
            context_identity: None,
            frontmatter_origin: None,
            value_winners: None,
            value_sources: None,
        }
    }

    /// Creates a markdown document with frontmatter.
    pub fn with_frontmatter(frontmatter: Frontmatter, content: impl Into<String>) -> Self {
        Self {
            frontmatter,
            content: content.into(),
            source: None,
            loaded: None,
            context_identity: None,
            frontmatter_origin: None,
            value_winners: None,
            value_sources: None,
        }
    }

    /// Loads a markdown document from a URL (async).
    ///
    /// ## Examples
    ///
    /// ```no_run
    /// # use darkmatter::markdown::Markdown;
    /// # use url::Url;
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let url = Url::parse("https://example.com/doc.md")?;
    /// let md = Markdown::from_url(&url).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn from_url(url: &Url) -> MarkdownResult<Self> {
        let content = reqwest::get(url.as_str()).await?.text().await?;
        Self::try_from_content(content)
    }

    /// Gets a typed value from frontmatter.
    pub fn fm_get<T: serde::de::DeserializeOwned>(&self, key: &str) -> MarkdownResult<Option<T>> {
        self.frontmatter.get(key)
    }

    /// Inserts a value into frontmatter.
    pub fn fm_insert<T: serde::Serialize>(&mut self, key: &str, value: T) -> MarkdownResult<()> {
        self.frontmatter.insert(key, value)
    }

    /// Merges external data into frontmatter using the specified strategy.
    pub fn fm_merge_with<T: serde::Serialize>(
        &mut self,
        other: T,
        strategy: MergeStrategy,
    ) -> MarkdownResult<()> {
        self.frontmatter.merge_with(other, strategy)
    }

    /// Sets default values for missing frontmatter keys.
    pub fn fm_set_defaults<T: serde::Serialize>(&mut self, defaults: T) -> MarkdownResult<()> {
        self.frontmatter.set_defaults(defaults)
    }

    /// Returns a reference to the frontmatter.
    pub fn frontmatter(&self) -> &Frontmatter {
        &self.frontmatter
    }

    /// Returns a mutable reference to the frontmatter.
    pub fn frontmatter_mut(&mut self) -> &mut Frontmatter {
        &mut self.frontmatter
    }

    /// Returns a reference to the content (without frontmatter).
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Returns a mutable reference to the content.
    pub fn content_mut(&mut self) -> &mut String {
        &mut self.content
    }

    /// Returns the compose source, if known.
    pub fn source(&self) -> &Option<ComposeSource> {
        &self.source
    }

    /// Build a [`SourceContext`] for error rendering from the document's
    /// source and content.
    pub fn source_context_for_errors(&self) -> biscuit_terminal::errors::SourceContext {
        use std::sync::Arc;
        let content = Arc::from(self.content.as_str());
        match &self.source {
            Some(ComposeSource::File(path)) => {
                let absolute = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.clone());
                biscuit_terminal::errors::SourceContext::new(absolute, path.clone(), content)
            }
            _ => biscuit_terminal::errors::SourceContext::new(
                self.unfiled_context_absolute(),
                std::path::PathBuf::from("unknown"),
                content,
            ),
        }
    }

    /// Build a [`SourceContext`] that includes the full file content
    /// (frontmatter + body) with the frontmatter byte range set.
    ///
    /// This is the coordinate space shell-expansion errors report into:
    /// `excerpt_prose` uses file-relative lines and `frontmatter_prose`
    /// renders the composed frontmatter block.
    pub fn full_source_context_for_errors(&self) -> biscuit_terminal::errors::SourceContext {
        use std::sync::Arc;
        let (content, frontmatter) = self.reconstruct_source();
        let content = Arc::from(content.as_str());
        match &self.source {
            Some(ComposeSource::File(path)) => {
                let absolute = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.clone());
                biscuit_terminal::errors::SourceContext::with_frontmatter(
                    absolute,
                    path.clone(),
                    content,
                    frontmatter,
                )
            }
            _ => biscuit_terminal::errors::SourceContext::with_frontmatter(
                self.unfiled_context_absolute(),
                std::path::PathBuf::from("unknown"),
                content,
                frontmatter,
            ),
        }
    }

    /// Gives the error contexts of a document with no file source `identity`
    /// as their absolute path; their displayed path stays `unknown`.
    ///
    /// For a host that composes text it generated from its own file (such as
    /// a frontmatter property) and must report that text's failures against
    /// the property: every context this document builds carries `identity`,
    /// however a stage rewrote the text, while a transcluded child (a remote
    /// one is file-less too) keeps its own. Everything that decides how a
    /// context renders or whether it names a file reads the display path, so
    /// a context with an identity is presented exactly as an `unknown` one.
    /// A file-backed document ignores it.
    pub fn with_context_identity(mut self, identity: impl Into<std::path::PathBuf>) -> Self {
        self.context_identity = Some(identity.into());
        self
    }

    /// Names `file`, whose text is `text`, as where this document's
    /// frontmatter was written, for a host that composes a body it generated
    /// beneath a file's own frontmatter (an inline prompt).
    ///
    /// A `prologue:` or `epilogue:` failure is then reported against `file`,
    /// at the value it wrote when `text` proves that value's position, and
    /// named by its key, as it is for a document loaded from `file`. The
    /// body stays generated: nothing else reads `text`. A document with its
    /// own loaded text locates its frontmatter in that text instead.
    #[must_use]
    pub fn with_frontmatter_authored_in(
        mut self,
        file: impl Into<std::path::PathBuf>,
        text: impl Into<std::sync::Arc<str>>,
    ) -> Self {
        self.frontmatter_origin =
            Some(std::sync::Arc::new(AuthoredFrontmatter { file: file.into(), text: text.into() }));
        self
    }

    /// See [`Self::with_frontmatter_authored_in`].
    pub(crate) fn frontmatter_origin(&self) -> Option<&AuthoredFrontmatter> {
        self.frontmatter_origin.as_deref()
    }

    /// Who supplied top-level `key`'s current value; `None` when the
    /// document wrote it.
    pub(crate) fn value_supplier(&self, key: &str) -> Option<&compose::Supplier> {
        self.value_winners.as_deref().and_then(|winners| winners.supplier_of(key))
    }

    /// Every top-level key a supplier won.
    pub(crate) fn supplied_keys(&self) -> impl Iterator<Item = &str> {
        self.value_winners.as_deref().into_iter().flat_map(compose::value_origin::ValueWinners::keys)
    }

    /// Who supplied the current value at `path` from the frontmatter root,
    /// whether it won the whole top-level key or filled a value below it;
    /// `None` when the document wrote it.
    pub(crate) fn value_supplier_at(&self, path: &[compose::value_origin::ValuePathSegment]) -> Option<&compose::Supplier> {
        self.value_winners.as_deref().and_then(|winners| winners.supplier_at(path))
    }

    /// Whether a supplier wrote top-level `key`'s value, or any value below
    /// it, so a read there may be of text the document did not write.
    pub(crate) fn holds_supplied_value(&self, key: &str) -> bool {
        self.value_winners.as_deref().is_some_and(|winners| winners.supplier_of(key).is_some() || winners.filled_below(key))
    }

    /// Records `supplier` as the winner of the value at `path`, below a
    /// mapping the document wrote.
    pub(crate) fn record_value_supplier_at(
        &mut self, path: Vec<compose::value_origin::ValuePathSegment>, supplier: compose::Supplier,
    ) {
        let mut winners = self.value_winners.as_deref().cloned().unwrap_or_default();
        winners.supplied_at(path, supplier);
        self.value_winners = Some(std::sync::Arc::new(winners));
    }

    /// The source of every value the document did not write, as recorded
    /// where each winner was chosen.
    pub(crate) fn value_sources(&self) -> Option<&std::sync::Arc<compose::ValueSources>> {
        self.value_sources.as_ref()
    }

    /// Records `source` as the owner of the value at `path` and below.
    pub(crate) fn record_value_source(&mut self, path: Vec<compose::ValuePathSegment>, source: compose::ValueSource) {
        std::sync::Arc::make_mut(self.value_sources.get_or_insert_with(Default::default)).record(path, source);
    }

    /// Records `supplier` as the winner of top-level `key`.
    pub(crate) fn record_value_supplier(&mut self, key: &str, supplier: compose::Supplier) {
        let mut winners = self.value_winners.as_deref().cloned().unwrap_or_default();
        winners.supplied(key, supplier);
        self.value_winners = (!winners.is_empty()).then(|| std::sync::Arc::new(winners));
    }

    /// The absolute path of a context this document builds without a file.
    pub(crate) fn unfiled_context_absolute(&self) -> std::path::PathBuf {
        self.context_identity.clone().unwrap_or_else(|| std::path::PathBuf::from("unknown"))
    }

    /// The document a directive error of this body names: its file, or the
    /// identity of a file-less document; `None` with neither (a remote child).
    pub(crate) fn error_document(&self) -> Option<std::path::PathBuf> {
        match &self.source {
            Some(ComposeSource::File(path)) => Some(path.clone()),
            _ => self.context_identity.clone(),
        }
    }

    /// The identity of a file-less document that has one: its lines count
    /// text a host generated, so a warning about its own directive says what
    /// is wrong without them. `None` for any other document.
    pub(crate) fn generated_identity(&self) -> Option<&std::path::Path> {
        if matches!(self.source, Some(ComposeSource::File(_))) {
            return None;
        }
        self.context_identity.as_deref()
    }

    /// `source` with its context named by this document's identity, for a
    /// file-less document that has one; `None` otherwise.
    ///
    /// The `::map` / `::filter` stages locate a failure in the body text under
    /// a placeholder path, and only a loaded file can re-anchor it; this names
    /// such a failure the way every other context of the document is named.
    pub(crate) fn identified_unfiled(&self, source: &SourceRef) -> Option<SourceRef> {
        if matches!(self.source, Some(ComposeSource::File(_))) {
            return None;
        }
        let identity = self.context_identity.as_ref()?;
        let mut source = source.clone();
        let (SourceRef::OnDisk(context) | SourceRef::OnDiskSpan { context, .. }) = &mut source else {
            return None;
        };
        context.absolute = identity.clone();
        Some(source)
    }

    /// The text this document was loaded from, before any stage rewrote it;
    /// `None` when none was retained (a document built from parts).
    pub fn loaded_text(&self) -> Option<&str> {
        self.loaded.as_ref().map(|loaded| &*loaded.text)
    }

    /// [`Self::loaded_text`] as the shared allocation, for a producer that
    /// cuts an authored site from it without copying the document.
    pub fn shared_loaded_text(&self) -> Option<std::sync::Arc<str>> {
        self.loaded.as_ref().map(|loaded| std::sync::Arc::clone(&loaded.text))
    }

    /// A [`SourceContext`](biscuit_terminal::errors::SourceContext) over the
    /// text this document was loaded from, for a file-backed document.
    ///
    /// Unlike [`Self::full_source_context_for_errors`], whose text is rebuilt
    /// from the current (possibly already rewritten) body, this is the on-disk
    /// frame: a line number into its `content` is a line of the file. `None`
    /// when the source is not a local file or no loaded text was retained.
    pub(crate) fn loaded_source_context_for_errors(
        &self,
    ) -> Option<biscuit_terminal::errors::SourceContext> {
        let Some(ComposeSource::File(path)) = &self.source else {
            return None;
        };
        let loaded = self.loaded.as_ref()?;
        let absolute = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.clone());
        Some(biscuit_terminal::errors::SourceContext::new(
            absolute,
            path.clone(),
            loaded.text.clone(),
        ))
    }

    /// The context a frontmatter error is reported in: the file as written
    /// when it was loaded from one, so a key's line is authored, otherwise
    /// [`source_context_for_errors`](Self::source_context_for_errors).
    pub(crate) fn frontmatter_error_context(&self) -> biscuit_terminal::errors::SourceContext {
        self.loaded_source_context_for_errors().unwrap_or_else(|| self.source_context_for_errors())
    }

    /// Number of source lines occupied by the frontmatter block, including
    /// both `---` delimiters.
    ///
    /// Returns `0` when the document has no parsed frontmatter (e.g.
    /// programmatically constructed documents without a raw source snapshot).
    pub fn frontmatter_line_count(&self) -> usize {
        match self.frontmatter.raw_source() {
            Some("") => 2,
            Some(raw) => 2 + raw.lines().count(),
            None => 0,
        }
    }

    /// Reconstruct the full source text (frontmatter + body) and the byte
    /// range of the frontmatter block, when it can be recovered from the
    /// parsed snapshot.
    fn reconstruct_source(&self) -> (String, Option<std::ops::Range<usize>>) {
        match self.frontmatter.raw_source() {
            Some(raw) => {
                let prefix = if raw.is_empty() {
                    "---\n---\n".to_string()
                } else {
                    format!("---\n{raw}\n---\n")
                };
                let full = format!("{prefix}{}", self.content);
                let end = prefix.len();
                (full, Some(0..end))
            }
            None => (self.content.clone(), None),
        }
    }

    /// The source text and file provenance retained when this document was
    /// parsed, if it was parsed rather than constructed.
    pub(crate) fn loaded_source(&self) -> Option<&LoadedSource> {
        self.loaded.as_deref()
    }

    /// The warnings of this document's link titles: a malformed structured
    /// title, or a leftover `key=value` title. A host that renders without
    /// composing delivers these; composition reports them itself.
    ///
    /// Read before anything rewrites the body: a body the document's loaded
    /// text no longer describes has no authored position to report.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    ///
    /// let md: Markdown = "[Docs](./a.md \"class='x'\")\n".into();
    /// let warnings = md.link_title_warnings();
    /// assert_eq!(warnings[0].code.as_deref(), Some("dm.link.legacy_structured_title"));
    /// assert!(warnings[0].message.contains("md clean"));
    /// ```
    #[must_use]
    pub fn link_title_warnings(&self) -> Vec<compose::ComposeWarning> {
        let origin = compose::body_origin::BodyOrigin::capture(self);
        compose::link_title_warnings::link_title_warnings(self, origin.as_ref())
    }

    /// The exact text this document was parsed from, or `None` for a document
    /// constructed in memory. Later edits to the frontmatter or body do not
    /// change it, so a writer can splice its edits into the original bytes
    /// with [`hash::restore_properties_text`] instead of re-serializing.
    pub fn source_text(&self) -> Option<&str> {
        self.loaded.as_deref().map(|loaded| &*loaded.text)
    }

    fn with_loaded_text(mut self, text: String) -> Self {
        self.loaded = Some(std::sync::Arc::new(LoadedSource {
            text: text.into(),
            canonical_path: None,
            modified: None,
        }));
        self
    }

    /// Sets the compose source, returning the modified document.
    pub fn with_source(mut self, source: ComposeSource) -> Self {
        self.source = Some(source);
        self
    }

    /// Consumes the markdown document and returns `(frontmatter, content)`.
    pub fn into_parts(self) -> (Frontmatter, String) {
        (self.frontmatter, self.content)
    }

    /// Parses markdown content into a [`Markdown`], surfacing frontmatter
    /// errors instead of silently dropping them.
    ///
    /// Prefer this over the infallible [`From<String>`] / [`From<&str>`]
    /// conversions when you need to know whether the source contained
    /// malformed frontmatter (for example, in CLI loaders that should error
    /// out instead of returning a document with empty frontmatter).
    ///
    /// ## Errors
    ///
    /// Returns [`MarkdownError::FrontmatterParse`] if the YAML between the
    /// leading `---` markers fails to parse. Documents without frontmatter
    /// are still accepted and returned with an empty [`Frontmatter`].
    pub fn try_from_content(content: impl Into<String>) -> MarkdownResult<Self> {
        Self::try_from_named_content(content, "unknown")
    }

    /// [`Self::try_from_content`] for text read from somewhere that is not a
    /// file (a fetched URL) or bytes already read from a file. A frontmatter
    /// error names its source and publishes a file for an absolute path.
    pub(crate) fn try_from_named_content(content: impl Into<String>, name: impl AsRef<Path>) -> MarkdownResult<Self> {
        let content = content.into();
        let name = name.as_ref();
        let ctx = biscuit_terminal::errors::SourceContext::new(
            name.to_path_buf(),
            name.to_path_buf(),
            content.as_str(),
        );
        let (frontmatter, remaining) = frontmatter::parse_frontmatter(&content, ctx)?;
        Ok(Self::with_frontmatter(frontmatter, remaining).with_loaded_text(content))
    }

    /// Extracts typed links from document content.
    ///
    /// Link display text is preserved as visible markdown text (including inline code
    /// markers) and link metadata from markdown titles is parsed via [`Link`].
    pub fn links(&self) -> Vec<Link> {
        let parser = Parser::new_ext(&self.content, markdown_parse_options());
        let inert = reference::html::inert_ranges(&self.content);
        let is_active = |offset: usize| !inert.iter().any(|range| range.contains(&offset));

        let mut links = Vec::new();
        let mut in_link = false;
        let mut current_href = String::new();
        let mut current_title = String::new();
        let mut current_display = String::new();

        for (event, range) in parser.into_offset_iter() {
            match event {
                Event::Start(Tag::Link {
                    dest_url, title, ..
                }) if is_active(range.start) => {
                    in_link = true;
                    current_href = dest_url.to_string();
                    current_title = title.to_string();
                    current_display.clear();
                }
                Event::End(TagEnd::Link) if in_link => {
                    let display = std::mem::take(&mut current_display);
                    let href = std::mem::take(&mut current_href);
                    let title = std::mem::take(&mut current_title);

                    if let Ok(link) = Link::with_title_parsed(display, href, &title) {
                        links.push(link);
                    }

                    in_link = false;
                }
                Event::Text(text) if in_link => {
                    current_display.push_str(&text);
                }
                Event::Code(code) if in_link => {
                    current_display.push('`');
                    current_display.push_str(&code);
                    current_display.push('`');
                }
                Event::SoftBreak if in_link => {
                    current_display.push(' ');
                }
                Event::HardBreak if in_link => {
                    current_display.push('\n');
                }
                _ => {}
            }
        }

        links
    }

    /// Extracts typed image references from document content.
    ///
    /// The extraction path round-trips through markdown image parsing so `ImageRef`
    /// behaviors (such as width hints in alt text and metadata title payloads) are
    /// applied consistently with standalone `ImageRef::try_from`.
    pub fn image_references(&self) -> Vec<ImageRef> {
        let parser = Parser::new_ext(&self.content, markdown_parse_options());
        let inert = reference::html::inert_ranges(&self.content);
        let is_active = |offset: usize| !inert.iter().any(|range| range.contains(&offset));

        let mut images = Vec::new();
        let mut in_image = false;
        let mut current_src = String::new();
        let mut current_title = String::new();
        let mut current_alt = String::new();

        for (event, range) in parser.into_offset_iter() {
            match event {
                Event::Start(Tag::Image {
                    dest_url, title, ..
                }) if is_active(range.start) => {
                    in_image = true;
                    current_src = dest_url.to_string();
                    current_title = title.to_string();
                    current_alt.clear();
                }
                Event::End(TagEnd::Image) if in_image => {
                    let alt = std::mem::take(&mut current_alt);
                    let src = std::mem::take(&mut current_src);
                    let title = std::mem::take(&mut current_title);

                    if let Some(image_ref) = image_ref_from_parts(&alt, &src, &title) {
                        images.push(image_ref);
                    }

                    in_image = false;
                }
                Event::Text(text) if in_image => {
                    current_alt.push_str(&text);
                }
                Event::Code(code) if in_image => {
                    current_alt.push('`');
                    current_alt.push_str(&code);
                    current_alt.push('`');
                }
                Event::SoftBreak if in_image => {
                    current_alt.push(' ');
                }
                Event::HardBreak if in_image => {
                    current_alt.push('\n');
                }
                _ => {}
            }
        }

        images
    }

    /// Returns `true` if the document content contains any inline HTML.
    ///
    /// This is a fast, allocation-light check that can be used as a gate
    /// before the heavier extraction methods. False positives are possible,
    /// but false negatives are avoided where practical.
    pub fn has_inline_html(&self) -> bool {
        inline_html::has_inline_html(&self.content)
    }

    /// Extracts typed links from HTML `<a>` tags in the document content.
    ///
    /// Complements `links()`, which extracts Markdown-native links only.
    /// Results are returned in source order without deduplication.
    /// Malformed or unterminated anchors are silently skipped.
    pub fn inline_html_links(&self) -> Vec<Link> {
        inline_html::extract_inline_html_links(&self.content)
    }

    /// Extracts typed image references from HTML `<img>` tags in the document content.
    ///
    /// Complements `image_references()`, which extracts Markdown-native images only.
    /// Results are returned in source order without deduplication.
    /// Malformed image tags are silently skipped.
    pub fn inline_html_image_references(&self) -> Vec<ImageRef> {
        inline_html::extract_inline_html_images(&self.content)
    }

    /// Formats the body under the runtime default `style.markdown` rules.
    ///
    /// The frontmatter is untouched. Formatting is guarded: when it would
    /// change the body's meaning, or the body holds a malformed directive
    /// region, the body is left as it was. Use
    /// [`cleanup::clean_body`] for the outcome and diagnostics, or
    /// [`cleanup::clean_document`] to clean a raw document including its
    /// frontmatter and document-level rules.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    ///
    /// let mut md: Markdown = "```\nlet x = 1;\n```\n".into();
    /// md.cleanup();
    /// assert_eq!(md.content(), "```text\nlet x = 1;\n```\n");
    /// ```
    pub fn cleanup(&mut self) -> &mut Self {
        self.content = cleanup::cleanup_content(&self.content);
        self
    }

    /// Formats the body with `overrides` taking precedence over the runtime
    /// defaults; guarded like [`Self::cleanup`].
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::cleanup::rules::{Indentation, Leaf, MarkdownRuleOverrides};
    ///
    /// let mut md: Markdown = "- Parent\n  - Child\n".into();
    /// md.cleanup_with(&MarkdownRuleOverrides {
    ///     indentation: Leaf::Value(Indentation::Four),
    ///     ..MarkdownRuleOverrides::default()
    /// });
    /// assert_eq!(md.content(), "- Parent\n    - Child\n");
    /// ```
    pub fn cleanup_with(&mut self, overrides: &cleanup::rules::MarkdownRuleOverrides) -> &mut Self {
        self.content = cleanup::cleanup_content_with(&self.content, overrides);
        self
    }

    /// Collapses incidental single newlines inside prose (unguarded).
    pub fn strip_incidental_newlines(&mut self) -> &mut Self {
        self.content = cleanup::strip_incidental_newlines(&self.content);
        self
    }

    /// Removes a heading section from the document by pattern.
    ///
    /// A "section" is the heading itself plus all content until the next heading
    /// at the same or shallower level (or end of document).
    ///
    /// ## Pattern format
    ///
    /// - `"## Title"` — exact match on heading level and title
    /// - `"## Title*"` — prefix match (title starts with text before `*`)
    /// - `"!prelude"` — content before the first heading of any level
    ///
    /// ## Returns
    ///
    /// `true` if a section was removed, `false` if no match was found.
    pub fn remove_section(&mut self, pattern: &str) -> bool {
        let pattern = pattern.trim();

        // Handle !prelude: remove content before the first heading
        if pattern == "!prelude" {
            let headings = normalize::extract_headings(&self.content);
            if headings.is_empty() {
                // No headings — entire document is prelude
                self.content.clear();
                return true;
            }
            let first_start = headings[0].byte_start;
            if first_start == 0 {
                return false; // No prelude content
            }
            self.content = self.content[first_start..].to_string();
            // Trim leading blank lines from the result
            self.content = self.content.trim_start_matches('\n').to_string();
            return true;
        }

        // Parse pattern: "## Title" or "## Title*"
        let (level, title_pattern, is_prefix) = match parse_heading_pattern(pattern) {
            Some(parsed) => parsed,
            None => return false,
        };

        let headings = normalize::extract_headings(&self.content);

        // Find matching heading
        let match_idx = headings
            .iter()
            .position(|h| h.level == level && heading_matches(&h.title, &title_pattern, is_prefix));

        let Some(idx) = match_idx else {
            return false;
        };

        let section_start = headings[idx].byte_start;
        let match_level = headings[idx].level;

        // Find end: next heading at same or shallower level
        let section_end = headings[idx + 1..]
            .iter()
            .find(|h| h.level <= match_level)
            .map(|h| h.byte_start)
            .unwrap_or(self.content.len());

        self.content = format!(
            "{}{}",
            &self.content[..section_start],
            &self.content[section_end..]
        );

        // Clean up double blank lines
        while self.content.contains("\n\n\n") {
            self.content = self.content.replace("\n\n\n", "\n\n");
        }

        true
    }

    /// Removes multiple heading sections by pattern.
    ///
    /// Patterns are applied in reverse document order to preserve byte offsets.
    /// Returns the number of sections successfully removed.
    pub fn remove_sections(&mut self, patterns: &[String]) -> usize {
        let mut count = 0;
        for pattern in patterns {
            if self.remove_section(pattern) {
                count += 1;
            }
        }
        count
    }

    /// Converts the markdown document to a string representation.
    ///
    /// If the document has frontmatter, it will be serialized as YAML between
    /// `---` delimiters, nested four spaces per level. The content follows
    /// after the frontmatter block.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    ///
    /// let mut md = Markdown::new("# Hello".to_string());
    /// md.fm_insert("title", "Test").unwrap();
    ///
    /// let output = md.as_string();
    /// assert!(output.contains("title: Test"));
    /// assert!(output.contains("# Hello"));
    /// ```
    pub fn as_string(&self) -> String {
        output::as_string(self)
    }

    /// [`Self::as_string`] for a document saved to a file whose indentation
    /// preference is `indentation`; see [`output::as_string_with_indentation`].
    pub fn as_string_with_indentation(&self, indentation: biscuit_file::Indentation) -> String {
        output::as_string_with_indentation(self, indentation)
    }

    /// Converts the markdown document to an MDAST (Markdown Abstract Syntax Tree).
    ///
    /// The AST representation allows programmatic manipulation of the markdown
    /// structure. This uses the `markdown` crate's MDAST implementation with
    /// GitHub Flavored Markdown (GFM) extensions enabled.
    ///
    /// ## Returns
    ///
    /// Returns a `markdown::mdast::Node` on success, which is the root node of
    /// the AST. The node can be serialized to JSON or manipulated programmatically.
    ///
    /// ## Errors
    ///
    /// Returns `MarkdownError::AstParse` if the content cannot be parsed into an AST.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    ///
    /// let md = Markdown::new("# Hello\n\nWorld".to_string());
    /// let ast = md.as_ast().unwrap();
    ///
    /// // AST can be serialized to JSON
    /// let json = serde_json::to_string_pretty(&ast).unwrap();
    /// assert!(json.contains("heading"));
    /// ```
    pub fn as_ast(&self) -> MarkdownResult<markdown::mdast::Node> {
        output::as_ast(self)
    }

    /// Folds the markdown document into the canonical renderable [`Document`].
    ///
    /// This is the target-agnostic intermediate representation used by the
    /// terminal, HTML, and Markdown renderers. Serializing the returned
    /// document to JSON produces a lossless tree that includes darkmatter
    /// extensions such as disclosure blocks as native [`NodeKind::Disclosure`].
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    ///
    /// let md = Markdown::new("# Hello\n\nWorld".to_string());
    /// let document = md.as_document().unwrap();
    ///
    /// let json = serde_json::to_string_pretty(&document).unwrap();
    /// assert!(json.contains("heading"));
    /// ```
    ///
    /// ## Errors
    ///
    /// Returns [`MarkdownError::RenderTree`](crate::markdown::MarkdownError::RenderTree)
    /// when the render tree fold fails (for example, a malformed disclosure
    /// block).
    pub fn as_document(&self) -> MarkdownResult<renderable::tree::Document> {
        Ok(render_tree::entrypoints::to_render_document(self)?.0)
    }

    /// Converts the markdown document to HTML with syntax highlighting.
    ///
    /// Routes through the render-tree browser pipeline
    /// ([`render_tree_html`](crate::markdown::render_tree::render_tree_html)):
    /// the markdown folds to a [`Document`](renderable::tree::Document) and the
    /// browser renderer streams the final HTML string. `style:` frontmatter
    /// hyperlink / image color injection is reproduced by the entry point's
    /// inline-style decoration, and fenced code blocks are syntax-highlighted
    /// through the wired [`TerminalCodeRenderer`] hook. This is the only HTML
    /// render path; the legacy event-stream serializer has been deleted.
    ///
    /// Bare-rule defaults come from [`HtmlOptions::hr_defaults`]. Document
    /// frontmatter is honored only when callers parse `style.hr.*` and project
    /// it into those options or a [`DarkmatterPage`](crate::layout::DarkmatterPage).
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::output::HtmlOptions;
    ///
    /// let md = Markdown::new("# Hello\n\nWorld".to_string());
    /// let html = md.as_html(HtmlOptions::default()).unwrap();
    /// assert!(html.contains("<h1"));
    /// ```
    ///
    /// ## Errors
    ///
    /// Returns [`MarkdownError::RenderTree`](crate::markdown::MarkdownError::RenderTree)
    /// when the render tree fails structural validation or a strict-mode
    /// rejection occurs.
    pub fn as_html(&self, options: output::HtmlOptions) -> MarkdownResult<String> {
        Ok(render_tree::render_tree_html(self, &options)?.output)
    }

    /// Renders the markdown document as ANSI-styled terminal output.
    ///
    /// Returns a string containing ANSI escape codes for syntax highlighting,
    /// styled headings, and formatted block elements including inline images
    /// (via Kitty/iTerm2 protocols through biscuit-terminal).
    ///
    /// Bare-rule defaults come from [`TerminalOptions::hr_defaults`](output::TerminalOptions::hr_defaults).
    /// Document frontmatter is honored only when callers parse `style.hr.*` and
    /// project it into those options or a [`DarkmatterPage`](crate::layout::DarkmatterPage).
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::output::TerminalOptions;
    ///
    /// let md = Markdown::new("# Hello\n\nWorld".to_string());
    /// let rendered = md.as_terminal(TerminalOptions::default()).unwrap();
    /// assert!(rendered.contains("Hello"));
    /// assert!(rendered.contains("World"));
    /// ```
    ///
    /// ## Errors
    ///
    /// Returns [`MarkdownError::RenderTree`](crate::markdown::MarkdownError::RenderTree)
    /// when the render tree fails structural validation or a strict-mode
    /// rejection occurs.
    pub fn as_terminal(&self, options: output::TerminalOptions) -> MarkdownResult<String> {
        Ok(render_tree::render_tree_terminal(self, &options)?.output)
    }

    /// Extracts a Table of Contents from the markdown document.
    ///
    /// Returns a `MarkdownToc` struct containing:
    /// - Hierarchical heading structure with hashes
    /// - Code block information
    /// - Internal link tracking
    /// - Document metadata (title, preamble)
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::normalize::HeadingLevel;
    ///
    /// let content = "# Introduction\n\nWelcome.\n\n## Getting Started\n\nFirst steps.";
    /// let md: Markdown = content.into();
    /// let toc = md.toc();
    ///
    /// assert_eq!(toc.heading_count(), 2);
    /// assert_eq!(toc.root_level(), Some(HeadingLevel::H1));
    /// assert_eq!(toc.title, Some("Introduction".to_string()));
    /// ```
    pub fn toc(&self) -> MarkdownToc {
        MarkdownToc::from(self)
    }

    /// Compares this document with another and returns a detailed delta analysis.
    ///
    /// Returns a `MarkdownDelta` struct containing:
    /// - High-level change classification
    /// - Statistics about additions, removals, modifications
    /// - Frontmatter changes
    /// - Section movements
    /// - Broken link detection
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    ///
    /// let original: Markdown = "# Hello\n\nWorld".into();
    /// let updated: Markdown = "# Hello\n\nUniverse".into();
    ///
    /// let delta = original.delta(&updated);
    ///
    /// if delta.is_unchanged() {
    ///     println!("No changes detected");
    /// } else {
    ///     println!("{}", delta.summary());
    /// }
    /// ```
    pub fn delta(&self, other: &Markdown) -> MarkdownDelta {
        delta::compute_delta(self, other)
    }

    /// Validates the document's heading structure.
    ///
    /// A document with no headings is trivially well-formed (there is no
    /// heading structure to violate). When headings are present, the document
    /// is well-formed when all of the following hold:
    ///
    /// - **No hierarchy violations** — no heading appears shallower than the
    ///   root level (the level of the first heading). For example, if the
    ///   document starts with H3, a later H2 is a violation.
    /// - **No skipped levels** — headings descend at most one level at a time.
    ///   For example, H2 followed directly by H4 (skipping H3) is an issue.
    /// - **At most one H1** — multiple H1 headings are flagged.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::HeadingLevel;
    ///
    /// let doc: Markdown = "## Intro\n### Details\n## Conclusion".into();
    /// let validation = doc.validate_structure();
    ///
    /// assert!(validation.is_well_formed());
    /// assert_eq!(validation.root_level, Some(HeadingLevel::H2));
    /// assert_eq!(validation.heading_count, 3);
    /// ```
    pub fn validate_structure(&self) -> StructureValidation {
        normalize::validate_structure(&self.content)
    }

    /// Normalizes the document's heading levels.
    ///
    /// ## Parameters
    ///
    /// - `target`: The desired root level. If `None`, uses the current root level
    ///   (effectively just fixing hierarchy violations without changing depth).
    ///
    /// ## Behavior
    ///
    /// 1. **Level Adjustment**: All headings are shifted so the root level matches
    ///    the target. For example, normalizing an H3-rooted document to H1 promotes
    ///    all headings by 2 levels.
    ///
    /// 2. **Hierarchy Violation Correction**: If any heading appears at a level
    ///    shallower than the document's root, it is demoted to match the root level,
    ///    and its children are adjusted proportionally.
    ///
    /// ## Returns
    ///
    /// A tuple of the normalized `Markdown` document and a `NormalizationReport`
    /// describing all changes made.
    ///
    /// ## Errors
    ///
    /// Returns an error if:
    /// - The document has no headings (nothing to normalize)
    /// - Re-leveling would push headings beyond H6
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::{Markdown, HeadingLevel};
    ///
    /// // Promote an H3-rooted document to H1
    /// let doc: Markdown = "### Intro\n#### Details".into();
    /// let (normalized, report) = doc.normalize(Some(HeadingLevel::H1)).unwrap();
    ///
    /// assert!(normalized.content().starts_with("# Intro"));
    /// assert_eq!(report.level_adjustment, -2); // Promoted by 2 levels
    /// ```
    pub fn normalize(
        &self,
        target: Option<HeadingLevel>,
    ) -> Result<(Markdown, NormalizationReport), NormalizationError> {
        let (new_content, report) = normalize::normalize(&self.content, target)?;
        let new_md = Markdown::with_frontmatter(self.frontmatter.clone(), new_content);
        Ok((new_md, report))
    }

    /// Normalizes the document in place, returning only the report.
    ///
    /// This is a convenience method that modifies `self` instead of returning
    /// a new `Markdown` instance.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::{Markdown, HeadingLevel};
    ///
    /// let mut doc: Markdown = "### Intro\n#### Details".into();
    /// let report = doc.normalize_mut(Some(HeadingLevel::H1)).unwrap();
    ///
    /// assert!(doc.content().starts_with("# Intro"));
    /// assert!(report.has_changes());
    /// ```
    pub fn normalize_mut(
        &mut self,
        target: Option<HeadingLevel>,
    ) -> Result<NormalizationReport, NormalizationError> {
        let (new_content, report) = normalize::normalize(&self.content, target)?;
        self.content = new_content;
        Ok(report)
    }

    /// Re-levels the document to a specific target level.
    ///
    /// This is a simpler operation than `normalize()` - it only shifts all
    /// heading levels uniformly without correcting hierarchy violations.
    ///
    /// ## Parameters
    ///
    /// - `target`: The desired root level for the document.
    ///
    /// ## Returns
    ///
    /// A tuple of the re-leveled `Markdown` document and the level adjustment
    /// that was applied (positive = demoted, negative = promoted).
    ///
    /// ## Errors
    ///
    /// Returns an error if:
    /// - The document has no headings
    /// - Re-leveling would push headings beyond H6
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::{Markdown, HeadingLevel};
    ///
    /// // Demote an H1-rooted document to H2 (for embedding as a subsection)
    /// let doc: Markdown = "# Main\n## Sub\n### Detail".into();
    /// let (releveled, adjustment) = doc.relevel(HeadingLevel::H2).unwrap();
    ///
    /// assert!(releveled.content().starts_with("## Main"));
    /// assert_eq!(adjustment, 1); // Demoted by 1 level
    /// ```
    pub fn relevel(&self, target: HeadingLevel) -> Result<(Markdown, i8), NormalizationError> {
        let (new_content, adjustment) = normalize::relevel(&self.content, target)?;
        let new_md = Markdown::with_frontmatter(self.frontmatter.clone(), new_content);
        Ok((new_md, adjustment))
    }
}

impl From<String> for Markdown {
    fn from(content: String) -> Self {
        let ctx = biscuit_terminal::errors::SourceContext::new(
            std::path::PathBuf::from("unknown"),
            std::path::PathBuf::from("unknown"),
            content.as_str(),
        );
        let document = match frontmatter::parse_frontmatter(&content, ctx) {
            Ok((frontmatter, remaining_content)) => {
                Self::with_frontmatter(frontmatter, remaining_content)
            }
            Err(_) => Self::new(content.clone()),
        };
        document.with_loaded_text(content)
    }
}

impl From<&str> for Markdown {
    fn from(content: &str) -> Self {
        content.to_string().into()
    }
}

impl TryFrom<&Path> for Markdown {
    type Error = MarkdownError;

    /// Reads the file through the [`SharedReads`](simplified_schema::resolve::buffers::SharedReads)
    /// in force on this thread (a dry run's observation), else with one
    /// open; see [`Markdown::load_observed`].
    fn try_from(path: &Path) -> Result<Self, Self::Error> {
        Self::load_observed(path, None)
    }
}

impl Markdown {
    /// Loads the document at `path` through `reads` when given, else through
    /// the [`SharedReads`](simplified_schema::resolve::buffers::SharedReads)
    /// in force on this thread, else with one
    /// [`open_source`](simplified_schema::resolve::buffers::open_source).
    ///
    /// A dry run's passes and every occurrence of one document share its
    /// observation, so each reads the bytes the first reader read and the
    /// file is opened once for the invocation.
    ///
    /// ## Errors
    ///
    /// [`MarkdownError::FileLoad`] when the file cannot be read or is not
    /// UTF-8; the frontmatter's parse error otherwise.
    pub fn load_observed(
        path: &Path,
        reads: Option<&simplified_schema::resolve::buffers::SharedReads>,
    ) -> MarkdownResult<Self> {
        use simplified_schema::resolve::buffers;
        let source = match reads.cloned().or_else(buffers::shared_reads) {
            Some(shared) => shared.read(path)?,
            None => buffers::open_source(path)?,
        };
        Self::from_read_source(path, &source)
    }

    /// The document at `path` whose bytes and modification time `source`
    /// holds (one open read both, so the retained identity cannot pair one
    /// revision's bytes with another's modification time).
    ///
    /// ## Errors
    ///
    /// [`MarkdownError::FileLoad`] when the bytes are not UTF-8; the
    /// frontmatter's parse error otherwise.
    pub fn from_read_source(
        path: &Path,
        source: &simplified_schema::resolve::buffers::ReadSource,
    ) -> MarkdownResult<Self> {
        let content = std::str::from_utf8(&source.bytes)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "stream did not contain valid UTF-8"))?
            .to_string();
        let modified = source.modified;
        // Parse with a path-aware context so a frontmatter error names the
        // offending file. `try_from_content` would build an "unknown" context,
        // and `with_source` only runs on success — so without this the path is
        // lost on exactly the error that needs it.
        let absolute = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf());
        let ctx = biscuit_terminal::errors::SourceContext::new(
            absolute,
            path.to_path_buf(),
            content.as_str(),
        );
        let (frontmatter, remaining) = frontmatter::parse_frontmatter(&content, ctx)?;
        let md = Self::with_frontmatter(frontmatter, remaining);
        let md = Self {
            loaded: Some(std::sync::Arc::new(LoadedSource {
                text: content.into(),
                canonical_path: biscuit_file::canonicalize_simplified(path).ok(),
                modified,
            })),
            ..md
        };
        Ok(md.with_source(ComposeSource::infer_from_path(path)))
    }
}

fn markdown_parse_options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH
}

fn image_ref_from_parts(alt: &str, src: &str, title: &str) -> Option<ImageRef> {
    let markdown = build_markdown_image_literal(alt, src, title);

    if let Ok(image_ref) = ImageRef::try_from(markdown.as_str()) {
        return Some(image_ref);
    }

    let mut image_ref = ImageRef::new(src, alt).ok()?;
    if !title.trim().is_empty() {
        image_ref = image_ref.with_title(title);
    }

    Some(image_ref)
}

fn build_markdown_image_literal(alt: &str, src: &str, title: &str) -> String {
    let alt = escape_markdown_image_alt(alt);
    let src = escape_markdown_image_url(src);

    if title.trim().is_empty() {
        return format!("![{alt}]({src})");
    }

    let title = escape_markdown_title(title);
    format!("![{alt}]({src} \"{title}\")")
}

fn escape_markdown_image_alt(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}

fn escape_markdown_image_url(value: &str) -> String {
    value.replace('(', "%28").replace(')', "%29")
}

fn escape_markdown_title(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Parses a heading pattern like `"## Title"` or `"## Title*"`.
///
/// Returns `(level, title, is_prefix)`.
fn parse_heading_pattern(pattern: &str) -> Option<(normalize::HeadingLevel, String, bool)> {
    let trimmed = pattern.trim();
    if !trimmed.starts_with('#') {
        return None;
    }

    let hash_count = trimmed.chars().take_while(|&c| c == '#').count();
    let level = normalize::HeadingLevel::new(hash_count as u8)?;

    let title_part = trimmed[hash_count..].trim();
    if title_part.is_empty() {
        return None;
    }

    let is_prefix = title_part.ends_with('*');
    let title = if is_prefix {
        title_part[..title_part.len() - 1].to_string()
    } else {
        title_part.to_string()
    };

    Some((level, title, is_prefix))
}

/// Checks if a heading title matches a pattern.
fn heading_matches(title: &str, pattern: &str, is_prefix: bool) -> bool {
    if is_prefix {
        title.starts_with(pattern)
    } else {
        title == pattern
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;
    use tempfile::NamedTempFile;

    /// A file-less document's contexts carry its identity, through a body
    /// rewrite and a clone, and still display `unknown`; a file-backed one
    /// keeps its file.
    #[test]
    fn a_context_identity_survives_rewrites_and_keeps_the_unknown_display() {
        let identity = std::path::PathBuf::from("<generated>");
        let mut md = Markdown::new("::shell false\n").with_context_identity(identity.clone());
        *md.content_mut() = "Rewritten.\n::shell false\n".to_string();
        let md = md.clone();
        for ctx in [md.source_context_for_errors(), md.full_source_context_for_errors()] {
            assert_eq!(ctx.absolute, identity);
            assert_eq!(ctx.display, std::path::Path::new("unknown"));
        }
        assert_eq!(Markdown::new("x\n").source_context_for_errors().absolute, std::path::Path::new("unknown"));

        let file = std::path::PathBuf::from("/tmp/doc.md");
        let filed = Markdown::new("x\n").with_source(ComposeSource::File(file.clone())).with_context_identity(identity);
        assert_eq!(filed.source_context_for_errors().display, file);
    }

    #[test]
    fn test_markdown_from_string() {
        let content = r#"---
title: Test
---
# Hello"#;

        let md: Markdown = content.to_string().into();
        let title: Option<String> = md.fm_get("title").unwrap();
        assert_eq!(title, Some("Test".to_string()));
        assert!(md.content().contains("# Hello"));
    }

    #[test]
    fn test_markdown_from_str() {
        let content = "# Plain content";
        let md: Markdown = content.into();
        assert!(md.frontmatter().is_empty());
        assert_eq!(md.content(), "# Plain content");
    }

    /// `as_html` must surface a malformed code-block directive (an invalid
    /// highlight range) as a fatal `MarkdownError::InvalidLineRange`, matching
    /// the fatal-directive browser contract the tree cutover restored via the
    /// `validate_code_directives` preflight (review-2 finding 3). A well-formed
    /// directive must still render cleanly.
    #[test]
    fn as_html_errors_on_malformed_code_directive() {
        let bad: Markdown = "```rust highlight=1-2-3\nfn main() {}\n```\n".into();
        let err = bad
            .as_html(output::HtmlOptions::default())
            .expect_err("malformed highlight range must fail as_html");
        assert!(
            matches!(err, MarkdownError::InvalidLineRange(_)),
            "expected MarkdownError::InvalidLineRange, got {err:?}"
        );

        let good: Markdown = "```rust highlight=2\nfn main() {}\n```\n".into();
        let html = good
            .as_html(output::HtmlOptions::default())
            .expect("well-formed directive must render");
        assert!(html.contains("main"));
    }

    /// A structured link directive must lower to real HTML attributes through
    /// the tree-backed `as_html` (review-2 finding 2): `class`, `target`, and
    /// `data-*` must survive, and the raw directive must not leak as a
    /// `title="…"` attribute. No frontmatter hyperlink style is configured,
    /// proving the lowering is unconditional. Since Phase 4 the `prompt`
    /// directive is consumed into the accessible popover structure rather than
    /// emitted as a `data-prompt` transport attribute.
    #[test]
    fn as_html_preserves_structured_link_metadata() {
        let md: Markdown = r#"[Read docs](https://example.com '{ class: "btn", target: "_blank", prompt: "Read docs", "data-id": "42" }')"#.into();
        let html = md
            .as_html(output::HtmlOptions::default())
            .expect("structured link must render");

        assert!(html.contains(r#"href="https://example.com""#), "html={html}");
        assert!(html.contains(r#"class="btn""#), "class lost; html={html}");
        assert!(html.contains(r#"target="_blank""#), "target lost; html={html}");
        assert!(html.contains(r#"data-id="42""#), "data-* lost; html={html}");
        // The prompt is consumed into the popover markup, not re-emitted as the
        // internal `data-prompt` transport.
        assert!(
            !html.contains("data-prompt="),
            "internal prompt transport leaked; html={html}"
        );
        assert!(
            html.contains(r#"popover="hint""#) && html.contains("Read docs"),
            "prompt lost from popover markup; html={html}"
        );
        assert!(
            !html.contains("title="),
            "raw structured directive leaked as title; html={html}"
        );
        assert!(html.contains("Read docs"), "link text lost; html={html}");
    }

    /// A structured link carrying only a `style='…'` directive must lower to a
    /// `style="…"` attribute even with no frontmatter hyperlink style — the
    /// per-link inline CSS the tree path previously dropped when no frontmatter
    /// style was set (review-2 finding 2).
    #[test]
    fn as_html_preserves_structured_link_inline_style() {
        let md: Markdown =
            r#"[Click here](https://example.com '{ class: "btn", style: "color:red" }')"#.into();
        let html = md
            .as_html(output::HtmlOptions::default())
            .expect("structured link must render");

        assert!(html.contains(r#"class="btn""#), "class lost; html={html}");
        assert!(
            html.contains("style=") && html.contains("red"),
            "inline style lost; html={html}"
        );
    }

    #[test]
    fn test_markdown_from_path() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "---").unwrap();
        writeln!(file, "title: File Test").unwrap();
        writeln!(file, "---").unwrap();
        writeln!(file, "# Content").unwrap();

        let md = Markdown::try_from(file.path()).unwrap();
        let title: Option<String> = md.fm_get("title").unwrap();
        assert_eq!(title, Some("File Test".to_string()));
    }

    #[test]
    fn test_markdown_fm_merge() {
        let content = "---\ntitle: Original\n---\n# Test";
        let mut md: Markdown = content.into();

        let new_data = json!({"author": "Alice"});
        md.fm_merge_with(&new_data, MergeStrategy::ErrorOnConflict)
            .unwrap();

        let author: Option<String> = md.fm_get("author").unwrap();
        assert_eq!(author, Some("Alice".to_string()));
    }

    #[test]
    fn test_markdown_fm_defaults() {
        let content = "---\ntitle: Test\n---\n# Content";
        let mut md: Markdown = content.into();

        let defaults = json!({"title": "Default", "author": "Anonymous"});
        md.fm_set_defaults(&defaults).unwrap();

        let title: Option<String> = md.fm_get("title").unwrap();
        let author: Option<String> = md.fm_get("author").unwrap();
        assert_eq!(title, Some("Test".to_string()));
        assert_eq!(author, Some("Anonymous".to_string()));
    }

    #[test]
    fn test_markdown_content_access() {
        let content = "---\ntitle: Test\n---\n# Hello\nWorld";
        let mut md: Markdown = content.into();

        assert!(md.content().contains("# Hello"));

        *md.content_mut() = "New content".to_string();
        assert_eq!(md.content(), "New content");
    }

    #[test]
    fn test_markdown_frontmatter_mut() {
        let content = "# No frontmatter";
        let mut md: Markdown = content.into();

        md.frontmatter_mut()
            .insert("title", json!("Added"))
            .unwrap();
        let title: Option<String> = md.fm_get("title").unwrap();
        assert_eq!(title, Some("Added".to_string()));
    }

    #[test]
    fn test_cleanup_basic_spacing() {
        let content = "# Header\nParagraph";
        let mut md: Markdown = content.into();
        md.cleanup();

        let cleaned = md.content();
        assert!(cleaned.contains("Header"));
        assert!(cleaned.contains("Paragraph"));
    }

    #[test]
    fn test_cleanup_returns_self() {
        let content = "# Test";
        let mut md: Markdown = content.into();
        let result = md.cleanup();

        // Should return mutable reference for chaining
        result.fm_insert("title", "Test").unwrap();
        let title: Option<String> = md.fm_get("title").unwrap();
        assert_eq!(title, Some("Test".to_string()));
    }

    #[test]
    fn test_cleanup_preserves_frontmatter() {
        let content = "---\ntitle: Test\n---\n# Header\nContent";
        let mut md: Markdown = content.into();
        md.cleanup();

        let title: Option<String> = md.fm_get("title").unwrap();
        assert_eq!(title, Some("Test".to_string()));
        assert!(md.content().contains("Header"));
    }

    #[test]
    fn test_cleanup_method_chaining() {
        let content = "# Test";
        let mut md: Markdown = content.into();

        md.cleanup().fm_insert("author", "Alice").unwrap();

        let author: Option<String> = md.fm_get("author").unwrap();
        assert_eq!(author, Some("Alice".to_string()));
    }

    #[test]
    fn test_cleanup_with_indent_method() {
        let content = "- Parent\n  - Child\n    - Grandchild";
        let mut md: Markdown = content.into();

        md.cleanup_with(&cleanup::rules::MarkdownRuleOverrides {
            indentation: cleanup::rules::Leaf::Value(cleanup::rules::Indentation::Four),
            ..Default::default()
        });

        assert_eq!(md.content(), "- Parent\n    - Child\n        - Grandchild");
    }

    #[test]
    fn test_cleanup_with_fixed_width_method() {
        let content = "This paragraph is long enough to wrap at a narrow display width.";
        let mut md: Markdown = content.into();

        md.cleanup_with(&cleanup::rules::MarkdownRuleOverrides {
            fixed_width: cleanup::rules::Leaf::Value(cleanup::rules::FixedWidth::Columns(24)),
            ..Default::default()
        });

        assert_eq!(
            md.content(),
            "This paragraph is long\nenough to wrap at a\nnarrow display width."
        );
    }

    /// Wrapped top-level prose followed by a wrapped list: each paragraph is
    /// unwrapped and re-wrapped inside its own container.
    #[test]
    fn test_cleanup_with_fixed_width_method_mixes_prose_and_wrapped_list() {
        let content = concat!(
            "Wrapped prose\ncontinues here with more words.\n\n",
            "- first item that is long\n  and wrapped\n",
        );
        let mut md: Markdown = content.into();

        md.cleanup_with(&cleanup::rules::MarkdownRuleOverrides {
            fixed_width: cleanup::rules::Leaf::Value(cleanup::rules::FixedWidth::Columns(30)),
            ..Default::default()
        });

        assert_eq!(
            md.content(),
            concat!(
                "Wrapped prose continues here\nwith more words.\n\n",
                "- first item that is long and\n  wrapped\n",
            )
        );
    }

    #[test]
    fn test_markdown_into_parts() {
        let mut md = Markdown::new("# Hi");
        md.fm_insert("title", "Doc").unwrap();

        let (frontmatter, content) = md.into_parts();
        let title: Option<String> = frontmatter.get("title").unwrap();

        assert_eq!(title, Some("Doc".to_string()));
        assert_eq!(content, "# Hi");
    }

    #[test]
    fn test_markdown_links_extract_structured_metadata() {
        let md: Markdown =
            r#"[Click](https://example.com '{ class: "btn", prompt: "Read docs" }')"#.into();
        let links = md.links();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].display(), "Click");
        assert_eq!(links[0].href(), "https://example.com");
        assert_eq!(links[0].class(), Some("btn"));
        assert_eq!(links[0].prompt(), Some("Read docs"));
    }

    #[test]
    fn test_markdown_images_extract_width_hint() {
        let md: Markdown = "![Diagram|50%](./diagram.png)".into();
        let images = md.image_references();

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].alt(), "Diagram");
        assert_eq!(images[0].src(), Some("./diagram.png"));

        let html = images[0].to_html();
        assert!(
            html.contains(r#"style="width: 50%;""#),
            "expected width hint in style, got: {html}"
        );
    }

    #[test]
    fn test_markdown_images_preserve_inline_code_in_alt() {
        let md: Markdown = "![Use `cargo test` here](./diagram.png)".into();
        let images = md.image_references();

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].alt(), "Use `cargo test` here");
    }

    // ============================================
    // links() tests
    // ============================================

    #[test]
    fn links_returns_empty_for_no_links() {
        let md: Markdown = "# Heading\n\nJust plain text.".into();
        assert!(md.links().is_empty());
    }

    #[test]
    fn links_extracts_basic_link() {
        let md: Markdown = "Check [Example](https://example.com) for details.".into();
        let links = md.links();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].display(), "Example");
        assert_eq!(links[0].href(), "https://example.com");
        assert!(links[0].title().is_none());
    }

    #[test]
    fn links_extracts_multiple_links() {
        let md: Markdown =
            "[One](https://one.com) and [Two](https://two.com) and [Three](https://three.com)"
                .into();
        let links = md.links();

        assert_eq!(links.len(), 3);
        assert_eq!(links[0].display(), "One");
        assert_eq!(links[1].display(), "Two");
        assert_eq!(links[2].display(), "Three");
    }

    #[test]
    fn links_extracts_link_with_title() {
        let md: Markdown = r#"[Docs](https://docs.rs "Official documentation")"#.into();
        let links = md.links();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].title(), Some("Official documentation"));
    }

    #[test]
    fn links_preserves_inline_code_in_display() {
        let md: Markdown = "[Use `cargo build`](https://doc.rust-lang.org)".into();
        let links = md.links();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].display(), "Use `cargo build`");
    }

    #[test]
    fn links_preserves_bold_text_in_display() {
        let md: Markdown = "[**Important** link](https://example.com)".into();
        let links = md.links();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].display(), "Important link");
    }

    #[test]
    fn links_detects_file_vs_url_kind() {
        let md: Markdown = "[Local](./README.md) and [Remote](https://example.com)".into();
        let links = md.links();

        assert_eq!(links.len(), 2);
        assert!(links[0].is_file());
        assert!(links[1].is_url());
    }

    #[test]
    fn links_skips_image_references() {
        let md: Markdown = "![An image](./photo.png) and [A link](https://example.com)".into();
        let links = md.links();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].display(), "A link");
    }

    #[test]
    fn links_handles_links_across_multiple_paragraphs() {
        let md: Markdown = "Paragraph one with [link1](https://one.com).\n\nParagraph two with [link2](https://two.com).".into();
        let links = md.links();

        assert_eq!(links.len(), 2);
        assert_eq!(links[0].href(), "https://one.com");
        assert_eq!(links[1].href(), "https://two.com");
    }

    // ============================================
    // image_references() tests
    // ============================================

    #[test]
    fn image_references_returns_empty_for_no_images() {
        let md: Markdown =
            "# Heading\n\nJust plain text with [a link](https://example.com).".into();
        assert!(md.image_references().is_empty());
    }

    #[test]
    fn image_references_extracts_basic_image() {
        let md: Markdown = "![A photo](./photo.png)".into();
        let images = md.image_references();

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].alt(), "A photo");
        assert_eq!(images[0].src(), Some("./photo.png"));
    }

    #[test]
    fn image_references_extracts_multiple_images() {
        let md: Markdown = "![First](./a.png)\n\n![Second](./b.png)\n\n![Third](./c.png)".into();
        let images = md.image_references();

        assert_eq!(images.len(), 3);
        assert_eq!(images[0].alt(), "First");
        assert_eq!(images[1].alt(), "Second");
        assert_eq!(images[2].alt(), "Third");
    }

    #[test]
    fn image_references_extracts_title() {
        let md: Markdown = r#"![Photo](./photo.png "A scenic view")"#.into();
        let images = md.image_references();

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].title(), Some("A scenic view"));
    }

    #[test]
    fn image_references_skips_hyperlinks() {
        let md: Markdown =
            "[Not an image](https://example.com) and ![An image](./photo.png)".into();
        let images = md.image_references();

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].alt(), "An image");
    }

    #[test]
    fn image_references_handles_images_across_paragraphs() {
        let md: Markdown = "Text with ![img1](./a.png).\n\nMore text with ![img2](./b.png).".into();
        let images = md.image_references();

        assert_eq!(images.len(), 2);
        assert_eq!(images[0].src(), Some("./a.png"));
        assert_eq!(images[1].src(), Some("./b.png"));
    }

    #[test]
    fn image_references_handles_url_with_special_chars() {
        let md: Markdown = "![Logo](https://example.com/images/logo%20v2.png)".into();
        let images = md.image_references();

        assert_eq!(images.len(), 1);
        assert_eq!(
            images[0].src(),
            Some("https://example.com/images/logo%20v2.png")
        );
    }

    // ============================================
    // remove_section tests
    // ============================================

    #[test]
    fn remove_section_by_exact_heading() {
        let content = "## Foo\n\nFoo body.\n\n## Bar\n\nBar body.";
        let mut md: Markdown = content.into();

        assert!(md.remove_section("## Foo"));
        assert!(!md.content().contains("Foo"));
        assert!(md.content().contains("## Bar"));
        assert!(md.content().contains("Bar body."));
    }

    #[test]
    fn remove_section_by_prefix_wildcard() {
        let content = "## Foobar\n\nContent.\n\n## Other\n\nKept.";
        let mut md: Markdown = content.into();

        assert!(md.remove_section("## Foo*"));
        assert!(!md.content().contains("Foobar"));
        assert!(md.content().contains("## Other"));
    }

    #[test]
    fn remove_section_preserves_sibling() {
        let content = "## A\n\nA content.\n\n## B\n\nB content.\n\n## C\n\nC content.";
        let mut md: Markdown = content.into();

        assert!(md.remove_section("## B"));
        assert!(md.content().contains("## A"));
        assert!(md.content().contains("A content."));
        assert!(!md.content().contains("## B"));
        assert!(!md.content().contains("B content."));
        assert!(md.content().contains("## C"));
        assert!(md.content().contains("C content."));
    }

    #[test]
    fn remove_section_removes_nested_children() {
        let content = "## A\n\n### A1\n\nNested.\n\n## B\n\nKept.";
        let mut md: Markdown = content.into();

        assert!(md.remove_section("## A"));
        assert!(!md.content().contains("## A"));
        assert!(!md.content().contains("### A1"));
        assert!(!md.content().contains("Nested."));
        assert!(md.content().contains("## B"));
    }

    #[test]
    fn remove_prelude() {
        let content = "Some prelude text.\n\n## First Heading\n\nBody.";
        let mut md: Markdown = content.into();

        assert!(md.remove_section("!prelude"));
        assert!(!md.content().contains("prelude text"));
        assert!(md.content().contains("## First Heading"));
        assert!(md.content().contains("Body."));
    }

    #[test]
    fn remove_section_no_match_returns_false() {
        let content = "## Existing\n\nContent.";
        let mut md: Markdown = content.into();

        assert!(!md.remove_section("## Missing"));
        assert_eq!(md.content(), content);
    }

    #[test]
    fn remove_sections_multiple() {
        let content = "## A\n\nA body.\n\n## B\n\nB body.\n\n## C\n\nC body.";
        let mut md: Markdown = content.into();

        let count = md.remove_sections(&["## A".to_string(), "## C".to_string()]);
        assert_eq!(count, 2);
        assert!(!md.content().contains("## A"));
        assert!(md.content().contains("## B"));
        assert!(!md.content().contains("## C"));
    }

    // =========================================================================
    // Dim (⌄text⌄) integration tests
    // =========================================================================

    /// Full pipeline: Markdown source `⌄dim⌄` → terminal output contains `\x1b[2m`.
    #[test]
    fn test_dim_full_pipeline_terminal() {
        use crate::markdown::highlighting::{ColorMode, ThemePair};
        use crate::markdown::output::terminal::{ColorDepth, DimMode, TerminalOptions};

        let md: Markdown = "This is ⌄dimmed⌄ text.".into();
        let options = TerminalOptions {
            code_theme: ThemePair::OneHalf,
            prose_theme: ThemePair::OneHalf,
            color_mode: ColorMode::Dark,
            include_line_numbers: false,
            color_depth: Some(ColorDepth::TrueColor),
            image_mode: crate::markdown::output::terminal::TerminalImageMode::Never,
            base_path: None,
            italic_mode: crate::markdown::output::terminal::ItalicMode::Always,
            dim_mode: DimMode::Always,
            width: Some(renderable::output::Width::Columns(80)),
            mermaid_mode: crate::markdown::output::terminal::MermaidMode::Off,
            mermaid_fallback_policy: Default::default(),
            hyperlink_mode: crate::markdown::output::terminal::HyperlinkMode::Always,
            verbosity: 0,
            output_profile: None,
            hr_defaults: None,
            code_block_mode: crate::markdown::highlighting::CodeBlockMode::default(),
        };
        let output = md.as_terminal(options).unwrap();

        assert!(
            output.contains("\x1b[2m"),
            "Terminal output should contain dim ANSI code \\x1b[2m, got: {:?}",
            output
        );

        // Delimiters should be stripped by the inline processor
        assert!(
            !output.contains("⌄"),
            "Terminal output should not contain ⌄ delimiters"
        );
    }

    /// Full pipeline: Markdown source `⌄dim⌄` → HTML lowers the dim span to a
    /// styled `<span>` carrying the dimmed text (the `⌄` delimiters are
    /// consumed, not echoed). This is the tree path's deliberate fidelity
    /// improvement over the legacy literal-delimiter passthrough.
    #[test]
    fn test_dim_full_pipeline_html() {
        use crate::markdown::output::HtmlOptions;

        let md: Markdown = "This is ⌄dimmed⌄ text.".into();
        let html = md.as_html(HtmlOptions::default()).unwrap();

        assert!(
            html.contains("dimmed"),
            "HTML output should preserve the dimmed text, got: {}",
            html
        );
        assert!(
            !html.contains('⌄'),
            "HTML output should consume the ⌄ delimiters, got: {}",
            html
        );
        assert!(
            !html.contains("<dim>"),
            "HTML output should not contain a <dim> tag"
        );
    }

    /// Cross-format consistency: terminal-rendered `⌄text⌄` and HTML `⌄text⌄`
    /// both preserve the visible text content.
    #[test]
    fn test_dim_cross_format_consistency() {
        use crate::markdown::highlighting::{ColorMode, ThemePair};
        use crate::markdown::output::terminal::{ColorDepth, DimMode, TerminalOptions};
        use crate::markdown::output::HtmlOptions;
        use crate::testing::strip_ansi_codes;

        let md: Markdown = "The ⌄dimmed text⌄ here.".into();

        // Terminal output
        let terminal_options = TerminalOptions {
            code_theme: ThemePair::OneHalf,
            prose_theme: ThemePair::OneHalf,
            color_mode: ColorMode::Dark,
            include_line_numbers: false,
            color_depth: Some(ColorDepth::TrueColor),
            image_mode: crate::markdown::output::terminal::TerminalImageMode::Never,
            base_path: None,
            italic_mode: crate::markdown::output::terminal::ItalicMode::Always,
            dim_mode: DimMode::Always,
            width: Some(renderable::output::Width::Columns(80)),
            mermaid_mode: crate::markdown::output::terminal::MermaidMode::Off,
            mermaid_fallback_policy: Default::default(),
            hyperlink_mode: crate::markdown::output::terminal::HyperlinkMode::Always,
            verbosity: 0,
            output_profile: None,
            hr_defaults: None,
            code_block_mode: crate::markdown::highlighting::CodeBlockMode::default(),
        };
        let terminal_output = md.as_terminal(terminal_options).unwrap();
        let terminal_plain = strip_ansi_codes(&terminal_output);

        // HTML output
        let html = md.as_html(HtmlOptions::default()).unwrap();

        // Both should contain the visible text "dimmed text"
        assert!(
            terminal_plain.contains("dimmed text"),
            "Terminal plain text should contain 'dimmed text', got: {:?}",
            terminal_plain
        );
        assert!(
            html.contains("dimmed text"),
            "HTML should contain 'dimmed text', got: {}",
            html
        );
    }

    // =========================================================================
    // Frontmatter fence mismatch cross-package validation (Phase 3)
    // =========================================================================

    /// Acceptance criterion #4: a correctly `---`-fenced document round-trips
    /// end-to-end through [`Markdown::try_from_content`] with frontmatter parsed
    /// and the body starting after the closing delimiter.
    #[test]
    fn try_from_content_three_dash_fence_round_trips() {
        let content = "---\ntitle: Test\n---\n# Hello\n";
        let md = Markdown::try_from_content(content).expect("valid --- fence must parse");

        let title: Option<String> = md.fm_get("title").unwrap();
        assert_eq!(title, Some("Test".to_string()));
        assert!(md.content().starts_with("# Hello"));
        // The delimiter and YAML must not leak into the body.
        assert!(!md.content().contains("---"));
        assert!(!md.content().contains("title:"));
    }

    /// Acceptance criterion #6: a `----`-fenced YAML map loaded via
    /// [`Markdown::try_from_content`] surfaces the typed mismatch error.
    #[test]
    fn try_from_content_four_dash_fence_returns_typed_error() {
        let content = "----\nname: cross-platform\ndescription: near-miss\n----\n# Body\n";
        let err = Markdown::try_from_content(content).expect_err("---- fence must fail");

        match err {
            MarkdownError::FrontmatterFenceMismatch { found, line, .. } => {
                assert_eq!(found, "----");
                assert_eq!(line, 1);
            }
            other => panic!("expected FrontmatterFenceMismatch, got {other:?}"),
        }
    }

    /// Acceptance criterion #6: a `----`-fenced YAML map loaded from disk via
    /// [`Markdown::try_from`] also surfaces the typed mismatch error, preserving
    /// the source path in the error context.
    #[test]
    fn try_from_path_four_dash_fence_returns_typed_error() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "----").unwrap();
        writeln!(file, "name: cross-platform").unwrap();
        writeln!(file, "description: near-miss").unwrap();
        writeln!(file, "----").unwrap();
        writeln!(file, "# Body").unwrap();

        let err = Markdown::try_from(file.path()).expect_err("---- fence must fail");
        match err {
            MarkdownError::FrontmatterFenceMismatch { found, line, .. } => {
                assert_eq!(found, "----");
                assert_eq!(line, 1);
            }
            other => panic!("expected FrontmatterFenceMismatch, got {other:?}"),
        }
    }

    /// The infallible [`From<String>`] conversion intentionally swallows
    /// frontmatter errors and returns a document whose entire source is treated
    /// as body text. Claudine's prompt-loading path uses [`Markdown::try_from`],
    /// not this conversion, so a malformed fence is still rejected there. This
    /// test documents the asymmetry so it is not mistaken for a bug.
    #[test]
    fn from_string_swallows_frontmatter_fence_mismatch_by_design() {
        let content = "----\nname: cross-platform\n----\n# Body\n".to_string();
        let md: Markdown = content.into();

        // The conversion succeeds with empty frontmatter; the raw text becomes body.
        assert!(md.frontmatter().is_empty());
        assert!(md.content().contains("name: cross-platform"));
        assert!(md.content().contains("----"));
    }
}
