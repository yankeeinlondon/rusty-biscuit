//! Type definitions for the markdown module.

use std::ops::Range;
use std::path::PathBuf;

use biscuit_file::YamlParseError;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::errors::BlockError;
use biscuit_terminal::terminal::Terminal;
use indexmap::IndexMap;
use thiserror::Error;

use crate::markdown::compose::expression::ExpressionError;
use crate::markdown::errors::blocks;
use crate::markdown::errors::{NoRemedy, Remedy};
use simplified_schema::ValidationProblem;

use biscuit_terminal::errors::SourceContext;

/// Type alias for frontmatter data.
///
/// Uses `IndexMap` to preserve insertion order so that frontmatter keys
/// are serialized in the same order they appeared in the source document.
pub type FrontmatterMap = IndexMap<String, serde_json::Value>;

/// What a refused frontmatter text edit could not place, when the refusal
/// can name it ([`MarkdownError::FrontmatterTextEdit`]'s `refusal`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextEditRefusal {
    /// The edit would change the parsed value of `key`, a top-level property
    /// it does not manage: an alias there resolves to another declaration of
    /// an anchor the edit replaced.
    UnmanagedValueChanged {
        /// The top-level property whose value would change.
        key: String,
    },
    /// The managed `key` is written in a form that cannot be rewritten in
    /// place: a YAML anchor or tag, a sequence or mapping, or a block or
    /// multi-line scalar.
    UnsupportedValueForm {
        /// The managed property being rewritten.
        key: String,
    },
    /// The top-level `key` occurs more than once.
    RepeatedKey {
        /// The repeated top-level property.
        key: String,
    },
    /// The top-level keys are indented by `indent` spaces instead of
    /// starting at column 0.
    IndentedRoot {
        /// The indentation of the first top-level key, in spaces.
        indent: usize,
    },
}

/// Where an interpolation error's failing expression physically lives.
///
/// `OnDisk` carries a real [`SourceContext`] for a file, so the renderer can
/// link it and, for a frontmatter key, show a focused excerpt. `OnDiskSpan`
/// adds the expression's authored [`AuthoredSpan`]. `Effective` is the
/// late-binding fallback — DM2 event-time resolution and in-memory text have
/// no stable on-disk locus to slice, so the resolved/expression text is
/// carried instead. Modeling these separately keeps the excerpt renderer
/// total: it never fabricates a position for a region that does not exist on
/// disk.
#[derive(Debug, Clone)]
pub enum SourceRef {
    /// Compose-time: the error maps to a file, but the expression's authored
    /// position could not be proven (for example, it sits in text an authored
    /// replacement value inserted).
    OnDisk(SourceContext),
    /// Compose-time: an expression at a proven authored position in a file —
    /// in the body, or inside a frontmatter value.
    ///
    /// `context.content` is the document text as loaded, not the partially
    /// composed body, and `span` indexes that text (frontmatter included), so
    /// an excerpt at `span` shows what is on disk. Never built for an
    /// expression that a replacement value introduced.
    OnDiskSpan {
        /// The source file, with its loaded text as `content`.
        context: SourceContext,
        /// Where the `{{ … }}` sits in `context.content`.
        span: AuthoredSpan,
    },
    /// Compose-time: the failing value was supplied from outside the document
    /// — a command-line override, an agent's edit — so the document is not
    /// where it was defined and no excerpt of it is shown.
    Supplied {
        /// Who supplied the value: the operation and the names it proves.
        supplier: Box<crate::markdown::compose::SupplyFacts>,
    },
    /// Late-binding or body text: no stable on-disk locus; carry the text.
    Effective {
        /// The resolved value or raw expression to display in lieu of a slice.
        rendered: String,
        /// The frontmatter key the expression originated from, when known.
        origin_key: Option<String>,
    },
}

/// The authored position of a failing `{{ … }}` in a document's loaded text.
///
/// `range` covers the whole construct, braces included, exactly as authored:
/// inside a quoted frontmatter value it spans the escaped source bytes, not
/// the decoded string. `line` and `column` are one-based and describe
/// `range.start`; the column counts characters, not bytes.
#[derive(Clone)]
pub struct AuthoredSpan {
    // Offsets and coordinates are stored narrow so that retaining the source
    // does not grow every error that carries a span; no document reaches 4 GiB.
    start: u32,
    end: u32,
    line: u32,
    column: u32,
    /// The loaded text `range` indexes, kept by a producer that held it so a
    /// report can show the lines around the construct. Not part of the
    /// span's equality or its `Debug` form.
    source: Option<std::sync::Arc<str>>,
}

impl PartialEq for AuthoredSpan {
    fn eq(&self, other: &Self) -> bool {
        (self.start, self.end, self.line, self.column) == (other.start, other.end, other.line, other.column)
    }
}

impl Eq for AuthoredSpan {}

impl std::fmt::Debug for AuthoredSpan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthoredSpan").field("range", &self.range()).field("line", &self.line).field("column", &self.column).finish()
    }
}

impl AuthoredSpan {
    /// Locates `range` in `text`, or `None` when it is empty, out of bounds,
    /// splits a character, or ends past 4 GiB. A host proving where it supplied a value
    /// ([`Supplier::written_at`](crate::markdown::compose::Supplier::written_at))
    /// locates it in that file's text.
    pub fn locate(text: &str, range: Range<usize>) -> Option<Self> {
        if range.is_empty() || text.get(range.clone()).is_none() || u32::try_from(range.end).is_err() {
            return None;
        }
        let before = &text[..range.start];
        let line_start = before.rfind('\n').map_or(0, |index| index + 1);
        Some(Self::proven(range.clone(), before.matches('\n').count() + 1, before[line_start..].chars().count() + 1))
    }

    /// A position another locator already proved: `range` starting at
    /// one-based `line` and character `column`.
    pub(crate) fn proven(range: Range<usize>, line: usize, column: usize) -> Self {
        let narrow = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        Self { start: narrow(range.start), end: narrow(range.end), line: narrow(line), column: narrow(column), source: None }
    }

    /// This span retaining `source`, the loaded text it was located in.
    /// The text is shared, never copied.
    #[must_use]
    pub(crate) fn retaining(mut self, source: &std::sync::Arc<str>) -> Self {
        self.source = Some(std::sync::Arc::clone(source));
        self
    }

    /// The construct's line in `file`, with the retained text around it as
    /// its site; `None` when no producer retained the text.
    pub fn excerpt(&self, file: Option<std::path::PathBuf>) -> Option<crate::markdown::compose::expression::DiagnosticExcerpt> {
        crate::markdown::compose::expression::DiagnosticExcerpt::anchored(file, self.source.as_ref()?, self.range(), self.line(), self.column())
    }

    /// Byte range of the `{{ … }}` construct in the loaded document text.
    pub fn range(&self) -> Range<usize> {
        self.start as usize..self.end as usize
    }

    /// One-based line of the construct's first byte.
    pub fn line(&self) -> usize {
        self.line as usize
    }

    /// One-based character column of the construct's first byte.
    pub fn column(&self) -> usize {
        self.column as usize
    }
}

fn blocked_message(blocking: &[crate::markdown::compose::ComposeWarning]) -> String {
    let count = blocking.len();
    let first = blocking.first().map_or("", |warning| warning.message.as_str());
    let noun = if count == 1 { "diagnostic" } else { "diagnostics" };
    format!("{count} blocking {noun} under the deny policy; first: {first}")
}

/// The whole-value expression that produced a top-level frontmatter
/// property whose value failed the destination schema
/// ([`MarkdownError::SchemaValidationFailed`]'s `expression_origins`).
#[derive(Debug, Clone)]
pub struct ExpressionMetadata {
    /// Where the `{{ … }}` was authored in the document; `None` when its
    /// position is not proven.
    pub span: Option<AuthoredSpan>,
    /// The source of a value that is, unchanged, one `load_data` call's
    /// result; `None` for a value the expression derived.
    pub load: Option<std::sync::Arc<crate::markdown::compose::expression::trace::LoadOrigin>>,
    /// The property's value as validated: a problem path's segments are read
    /// against it as object keys or array indexes.
    pub value: serde_json::Value,
}

/// Where a schema failure's problems were authored
/// ([`MarkdownError::SchemaValidationFailed`]'s `expression_origins`).
#[derive(Debug, Clone, Default)]
pub struct ProblemOrigins {
    /// For each failing top-level property whose value one whole-value
    /// `{{ … }}` produced, keyed by the decoded property name: where the
    /// expression was authored and, for a direct `load_data` result, where
    /// its data came from. Shared by every problem under that property.
    pub expressions: std::collections::BTreeMap<String, ExpressionMetadata>,
    /// Suppliers of failing values, keyed by the full RFC 6901 property pointer
    /// (including a missing or unknown child key). Their typed sites distinguish
    /// setters, `with`, and parent state without parsing diagnostic prose.
    pub suppliers: std::collections::BTreeMap<String, crate::markdown::compose::Supplier>,
    /// The document's loaded text, which the problems' lines and columns
    /// (and each expression's span) were located in: the source of the
    /// authored line a terminal shows under a problem. `None` for a document
    /// not loaded from a file, whose positions name no file's text.
    pub(crate) located_in: Option<std::sync::Arc<str>>,
}

/// Errors that can occur when working with Markdown documents.
#[derive(Error, Debug)]
pub enum MarkdownError {
    /// Reported warnings a [`BlockingPolicy`](crate::markdown::compose::policy::BlockingPolicy)
    /// selects failed the document, before anything after them ran.
    #[error("{}", blocked_message(.blocking))]
    BlockedDiagnostics {
        /// The blocking warnings, in the order they were reported.
        blocking: Vec<crate::markdown::compose::ComposeWarning>,
        /// The non-blocking warnings reported before the stop.
        earlier: Vec<crate::markdown::compose::ComposeWarning>,
    },

    /// Failed to parse frontmatter YAML.
    #[error("Failed to parse frontmatter in {}: {source}", .ctx.display.display())]
    FrontmatterParse {
        ctx: SourceContext,
        #[source]
        source: YamlParseError,
        /// The loader's own refusal of YAML the parser accepted (a number it
        /// cannot hold); `None` when `source` is the YAML parser's words.
        /// Boxed to keep the variant within the error-size budget on
        /// Windows, where the two paths of `ctx` are wider.
        fault: Option<Box<simplified_schema::yaml_documents::YamlLoadFault>>,
    },

    /// The document opens with a near-miss frontmatter fence (e.g. `----`)
    /// wrapping YAML-shaped content. Frontmatter fences must be exactly `---`.
    #[error("frontmatter fence must be exactly `---`, found `{found}` on line {line} in {}", .ctx.display.display())]
    FrontmatterFenceMismatch {
        /// Boxed to keep `MarkdownError` small (a `SourceContext` is large),
        /// matching the boxing convention of the other heavy variants.
        ctx: Box<SourceContext>,
        found: String,
        line: usize,
    },

    /// Failed to merge frontmatter.
    #[error("Failed to merge frontmatter: {0}")]
    FrontmatterMerge(String),

    /// Source-preserving frontmatter editing could not locate a safe edit.
    #[error("Cannot edit frontmatter text safely: {reason}")]
    FrontmatterTextEdit {
        /// Why applying the requested textual edit would be ambiguous or unsafe.
        reason: String,
        /// The key or layout the refusal concerns, typed, when it names one.
        refusal: Option<TextEditRefusal>,
    },

    /// Failed to load file.
    #[error("Failed to load file: {0}")]
    FileLoad(#[from] std::io::Error),

    /// Failed to fetch URL.
    #[error("Failed to fetch URL: {0}")]
    UrlFetch(#[from] reqwest::Error),

    /// Syntax highlighting failed; the payload is the highlighter's own
    /// message.
    #[error("Failed to load theme: Syntax highlighting failed: {0}")]
    ThemeLoad(String),

    /// Failed to parse AST.
    #[error("Failed to parse AST: {0}")]
    AstParse(String),

    /// Invalid line range.
    #[error("Invalid line range: {0}")]
    InvalidLineRange(String),

    /// Serialization error.
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Transform pipeline error.
    #[error("Transform error: {0}")]
    Transform(String),

    /// A compose-time value reads a property reserved for event-time evaluation.
    #[error("Transform error: frontmatter key '{property}' references deferred key '{dependency}': a compose-time value must not read a deferred (event-time) key")]
    DeferredKeyRead {
        #[allow(missing_docs)]
        property: String,
        #[allow(missing_docs)]
        dependency: String,
    },

    /// A resolved local link has no lossless portable Markdown spelling.
    #[error("Transform error: link target '{reference}' resolves to '{}', which has no faithful portable Markdown destination. CommonMark consumes backslash escapes inside a link destination, so the native Windows spelling would not survive a parse, and leaving the authored target would retarget it once this document is transcluded.", resolved.display())]
    NonPortableLink {
        #[allow(missing_docs)]
        reference: String,
        #[allow(missing_docs)]
        resolved: PathBuf,
    },

    /// A directory discovered for `::file-links` vanished or became unusable.
    #[error("Transform error: failed to create FileSystem for ::file-links{at}: {source}")]
    FileLinksTree {
        /// The already-rendered authored line phrase, when proven.
        at: String,
        #[source]
        #[allow(missing_docs)]
        source: Box<biscuit_terminal::components::filesystem::FileSystemError>,
    },

    /// A frontmatter or body `{{ … }}` interpolation failed to evaluate.
    ///
    /// The typed evaluation `cause` is preserved verbatim; this wrapper adds only
    /// *scope* — which frontmatter key (`None` for body text), the expression
    /// text, and where it lives ([`SourceRef`], including its authored span
    /// when one is provable). The rendered block derives its
    /// headline and hint from `cause`, never from the mechanism word
    /// "interpolation", so the author sees the root cause (e.g. an invalid file
    /// path) rather than the layer that surfaced it.
    #[error("interpolation of `{expression}` failed: {cause}")]
    Interpolation {
        /// The frontmatter key whose whole value failed, or `None` for body text.
        key: Option<String>,
        /// The trimmed expression text inside the `{{ … }}` that failed.
        expression: String,
        /// Where the failing expression physically lives. Boxed to keep
        /// `MarkdownError` small (the `SourceContext` it can carry is large),
        /// matching the boxing convention of the other heavy variants.
        source: Box<SourceRef>,
        /// The typed evaluation cause. Boxed for the same size reason.
        #[source]
        cause: Box<ExpressionError>,
    },

    /// Transclusion pipeline error.
    #[error("Transclusion error: {0}")]
    Transclusion(#[from] Box<crate::markdown::compose::TransclusionError>),

    /// TOC linking pipeline error.
    #[error("TOC linking error: {0}")]
    TocLinking(#[from] crate::markdown::compose::TocLinkingError),

    /// File-links directive pipeline error.
    #[error("File-links error: {0}")]
    FileLinks(#[from] crate::markdown::compose::FileLinksError),

    /// The heading normalization stage failed.
    #[error("Normalization failed: {0}")]
    Normalization(#[from] crate::markdown::normalize::NormalizationError),

    /// Shell expansion pipeline error.
    #[error("Shell expansion failed: {0}")]
    ShellExpansion(#[from] Box<crate::markdown::compose::ShellExpansionError>),

    /// Page block pipeline error.
    #[error("Page block error: {0}")]
    PageBlock(#[from] Box<crate::markdown::compose::page_blocks::PageBlockError>),

    /// Collection (`::map` / `::filter`) error.
    #[error("Collection error: {0}")]
    Collection(#[from] Box<crate::markdown::compose::collection_blocks::CollectionError>),

    /// A later body stage failed at a site a `::map` / `::filter` body
    /// repeated. The message, code, and recoverability are the wrapped
    /// error's ([`Self::without_iteration`]); the wrapper adds the authored
    /// site and the original items of the copy.
    #[error("{0}")]
    InIteration(#[source] Box<crate::markdown::compose::collection_blocks::IterationFailure>),

    /// Shell block pipeline error.
    #[error("Shell block error: {0}")]
    ShellBlock(#[from] Box<crate::markdown::compose::ShellBlockError>),

    /// Reference analysis error.
    #[error("Reference error: {0}")]
    Reference(#[from] Box<crate::markdown::reference::ReferenceError>),

    /// Context merge error (invalid user ctx).
    #[error("Context error: {0}")]
    CtxMerge(#[from] crate::markdown::compose::context::merge::CtxMergeError),

    /// A document's stored `hash` property could not be parsed.
    #[error("Malformed stored hash in '{property}': {reason}")]
    MalformedStoredHash {
        /// The frontmatter property the malformed hash was read from.
        property: String,
        /// Why parsing failed, phrased for a CLI user to act on.
        reason: String,
        /// The rule broken and its operands; an event sends these, never
        /// `reason`.
        fault: Box<crate::markdown::hash::StoredHashFault>,
    },

    /// A disclosure block was malformed at render time.
    ///
    /// Raised by the block-extension processor when a `::disclosure` region
    /// violates the summary/body rules or is missing a required delimiter.
    #[error("Malformed disclosure block: {reason}")]
    MalformedDisclosure {
        /// Human-readable reason the block was rejected.
        reason: String,
        /// The layout rule the region broke, which an event sends in place
        /// of `reason`.
        failure: crate::markdown::compose::directive_failure::DirectiveFailure,
        /// Byte range of the disclosure region in the source document.
        range: Range<usize>,
    },

    /// The render-tree document renderer rejected the document.
    ///
    /// Raised when [`Markdown::as_html`](crate::markdown::Markdown::as_html) or
    /// [`Markdown::as_terminal`](crate::markdown::Markdown::as_terminal) routes
    /// through the render tree and the shared renderer returns a fatal
    /// [`RenderError`](renderable::tree::RenderError) (structural validation
    /// failure, or a strict-mode rejection). Non-fatal fold/render diagnostics
    /// are not surfaced here — they stay on the tree pipeline's diagnostic
    /// channel.
    #[error("Render-tree error: {0}")]
    RenderTree(#[from] renderable::tree::RenderError),

    /// Schema validation failed during compose.
    #[error("Schema validation failed for {path:?}: {summary}")]
    SchemaValidationFailed {
        /// Source file or "<stdin>".
        path: PathBuf,
        /// Validation problems reported by the schema subsystem.
        problems: Vec<ValidationProblem>,
        /// Short one-line summary for the top-level message.
        summary: String,
        /// Document description from frontmatter, when present. Boxed to keep
        /// the variant within the error-size budget on Windows.
        description: Option<Box<str>>,
        /// Underlying schema-preparation error, when the failure originated
        /// in schema parsing, resolution, conversion, baseline merge, or
        /// validator construction. `None` when the schema was prepared
        /// successfully but the frontmatter did not satisfy it (in which case
        /// the failure detail lives in `problems`).
        ///
        /// Boxed as `dyn Error` rather than `Box<SchemaError>` so that
        /// [`std::error::Error::source`] yields the inner
        /// [`SchemaError`](simplified_schema::SchemaError) directly:
        /// `err.source().and_then(|e| e.downcast_ref::<SchemaError>())`
        /// recovers the original. A `Box<SchemaError>` field would surface the
        /// `Box` itself as the trait object, so that downcast would miss.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync + 'static>>,
        /// Where the problems were authored: the expressions that produced
        /// failing properties and the text the problems were located in.
        /// Empty for a preparation failure. Boxed to keep the error within
        /// the workspace's `large-error-threshold`.
        expression_origins: Box<ProblemOrigins>,
    },

    /// A present caller override changed file mode after the first
    /// frontmatter expression pass had already consumed its value.
    #[error(
        "caller file parameter `{property}` changed file mode during composition"
    )]
    CallerFileClassificationChanged {
        /// Top-level caller-supplied frontmatter property whose typing drifted.
        property: String,
    },

    /// A command-line setter could not be applied. A command-line value has no
    /// authored line or column, so this names the argument instead.
    #[error("Invalid setter `{argument}` at `{path}`: {reason}")]
    Setter {
        /// The argument as written.
        argument: String,
        /// The setter's path, in canonical spelling.
        path: String,
        /// Why it failed.
        reason: String,
        /// The typed value or path verdict that refused the setter. Boxed to
        /// keep `MarkdownError` small.
        failure: Box<crate::markdown::compose::setters::SetterFailure>,
        /// The file name of the document the path could not be applied to,
        /// when the composition knows it.
        document: Option<String>,
    },

    /// A call in the document's `md` lifecycle events that the lifecycle
    /// refuses, found where the schema stage refused the frontmatter. It
    /// replaces that schema verdict, so a transcluded child or a library
    /// caller's document reports the registered code at the offending
    /// operand (or where a missing one belongs), as `md compose` reports it
    /// for its root.
    #[error("{error}")]
    LifecycleCall {
        /// The refusal: the parser's
        /// [`LifecycleError::Call`](crate::lifecycle::error::LifecycleError::Call)
        /// (call shape or operand count) or the call check's
        /// [`LifecycleError::LifecycleCallRejected`](crate::lifecycle::error::LifecycleError::LifecycleCallRejected)
        /// (an operand's type).
        #[source]
        error: Box<crate::lifecycle::error::LifecycleError>,
        /// Its classified record, located in the authored event.
        diagnostic: Box<crate::markdown::compose::expression::Diagnostic>,
    },

    /// A caller-supplied schema-typed file value could not be materialized.
    #[error("Parameter binding failed for `{property}` value `{provided}`: {reason}")]
    ParameterBinding {
        /// Top-level frontmatter property receiving the caller value.
        property: String,
        /// Raw caller input retained for diagnostics and fresh preparation.
        provided: String,
        /// Actionable reason the value could not acquire a stable path shape.
        reason: String,
    },
}

impl From<crate::markdown::compose::TransclusionError> for MarkdownError {
    fn from(err: crate::markdown::compose::TransclusionError) -> Self {
        MarkdownError::Transclusion(Box::new(err))
    }
}

impl From<crate::markdown::compose::ShellExpansionError> for MarkdownError {
    fn from(err: crate::markdown::compose::ShellExpansionError) -> Self {
        MarkdownError::ShellExpansion(Box::new(err))
    }
}

impl From<crate::markdown::compose::page_blocks::PageBlockError> for MarkdownError {
    fn from(err: crate::markdown::compose::page_blocks::PageBlockError) -> Self {
        MarkdownError::PageBlock(Box::new(err))
    }
}

impl From<crate::markdown::compose::collection_blocks::CollectionError> for MarkdownError {
    fn from(err: crate::markdown::compose::collection_blocks::CollectionError) -> Self {
        MarkdownError::Collection(Box::new(err))
    }
}

impl From<crate::markdown::compose::ShellBlockError> for MarkdownError {
    fn from(err: crate::markdown::compose::ShellBlockError) -> Self {
        MarkdownError::ShellBlock(Box::new(err))
    }
}

impl From<crate::markdown::reference::ReferenceError> for MarkdownError {
    fn from(err: crate::markdown::reference::ReferenceError) -> Self {
        match err {
            // Stays the error it was, so every host classifies it the same.
            crate::markdown::reference::ReferenceError::Compose(inner) => *inner,
            other => MarkdownError::Reference(Box::new(other)),
        }
    }
}

/// Result type for markdown operations.
pub type MarkdownResult<T> = Result<T, MarkdownError>;

impl MarkdownError {
    /// The failure itself, past every [`Self::InIteration`] context: what a
    /// recovery or fatality decision classifies.
    pub fn without_iteration(&self) -> &MarkdownError {
        let mut error = self;
        while let MarkdownError::InIteration(failure) = error {
            error = &failure.error;
        }
        error
    }

    /// How many spaces the frontmatter's top-level keys are indented, when a
    /// text edit was refused for that reason.
    pub fn frontmatter_root_indent(&self) -> Option<usize> {
        match self {
            Self::FrontmatterTextEdit { refusal: Some(TextEditRefusal::IndentedRoot { indent }), .. } => Some(*indent),
            _ => None,
        }
    }

    /// Runs `place` over each list of warnings a policy stop in this failure
    /// carries (a transcluded child's), past any iteration wrapper.
    pub(crate) fn place_carried_warnings(&mut self, place: &dyn Fn(&mut [crate::markdown::compose::ComposeWarning])) {
        match self {
            Self::BlockedDiagnostics { blocking, earlier } => {
                place(blocking);
                place(earlier);
            }
            Self::InIteration(failure) => failure.error.place_carried_warnings(place),
            _ => {}
        }
    }

    /// A request-fatal iteration exhaustion anywhere in this failure's chain.
    pub fn iteration_failure(&self) -> Option<&crate::markdown::compose::expression::iteration::IterationError> {
        use crate::markdown::compose::expression::ExpressionError;
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let expression = error.downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
            if let Some(ExpressionError::IterationLimit(limit)) = expression.map(ExpressionError::without_callbacks) {
                return Some(limit);
            }
            if let Some(limit) = error.downcast_ref::<crate::markdown::compose::expression::iteration::IterationError>() {
                return Some(limit);
            }
            current = error.source();
        }
        None
    }

    /// The class of the file-reference failure nearest the top of this
    /// error's cause chain, if a file reference failed.
    ///
    /// A transclusion keeps its reference's class whatever stage or nested
    /// child raised it, and a schema `file` value keeps the class of its
    /// first failing reference, so a caller compares failures by class
    /// rather than by message.
    pub fn resolution_failure(&self) -> Option<biscuit_file::ResolutionFailure> {
        use crate::markdown::compose::TransclusionError;
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let markdown = error
                .downcast_ref::<MarkdownError>()
                .or_else(|| error.downcast_ref::<Box<MarkdownError>>().map(AsRef::as_ref));
            if let Some(MarkdownError::SchemaValidationFailed { problems, .. }) = markdown
                && let Some(reference) = problems.iter().find_map(|problem| problem.file_reference.as_ref())
            {
                return Some(reference.resolution_failure());
            }
            let transclusion = error
                .downcast_ref::<TransclusionError>()
                .or_else(|| error.downcast_ref::<Box<TransclusionError>>().map(AsRef::as_ref));
            if let Some(failure) = transclusion.and_then(TransclusionError::resolution_failure) {
                return Some(failure);
            }
            if let Some(failure) = error
                .downcast_ref::<crate::markdown::compose::toc_linking::TocLinkingError>()
                .and_then(crate::markdown::compose::toc_linking::TocLinkingError::resolution_failure)
            {
                return Some(failure);
            }
            let reference = error
                .downcast_ref::<biscuit_file::FileReferenceError>()
                .or_else(|| error.downcast_ref::<Box<biscuit_file::FileReferenceError>>().map(AsRef::as_ref));
            if let Some(reference) = reference {
                return Some(reference.resolution_failure());
            }
            // `ExpressionError::GlobReference` shares its cause through an `Arc`.
            if let Some(glob) = error
                .downcast_ref::<biscuit_file::GlobReferenceError>()
                .or_else(|| {
                    error
                        .downcast_ref::<std::sync::Arc<biscuit_file::GlobReferenceError>>()
                        .map(AsRef::as_ref)
                })
            {
                return Some(glob.resolution_failure());
            }
            current = error.source();
        }
        None
    }

    /// The missing runtime context failure somewhere in this error's cause
    /// chain, if any.
    ///
    /// Stage wrappers (page-block and transclusion conditions, frontmatter
    /// `$()` ternaries, transcluded children) keep the typed
    /// [`ExpressionError`] as a source, so this finds
    /// [`ContextNotCaptured`](ExpressionError::ContextNotCaptured) or
    /// [`ContextProjectionInvariant`](ExpressionError::ContextProjectionInvariant)
    /// whichever stage raised it.
    pub fn missing_runtime_context(&self) -> Option<&ExpressionError> {
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            // Wrappers box their cause, and `Box<T>` is its own `dyn Error`.
            let expression = error
                .downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
            if let Some(expression) = expression
                && expression.is_missing_runtime_context()
            {
                return Some(expression);
            }
            current = error.source();
        }
        None
    }

    /// The read of a host global declared unavailable
    /// ([`BindingError::Unavailable`](crate::markdown::compose::expression::BindingError::Unavailable))
    /// somewhere in this error's cause chain, if any.
    ///
    /// The host forbade the read, so no tolerance a stage offers for ordinary
    /// failures (a transclusion replaced by a notice) may absorb it.
    pub fn unavailable_binding(
        &self,
    ) -> Option<&crate::markdown::compose::expression::UnavailableBinding> {
        use crate::markdown::compose::expression::BindingError;
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let expression = error
                .downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
            if let Some(ExpressionError::Binding(binding)) = expression
                && let BindingError::Unavailable(read) = binding.as_ref()
            {
                return Some(read);
            }
            current = error.source();
        }
        None
    }

    /// The call the design-time check rejected
    /// ([`ExpressionError::CallCheck`]) somewhere in this error's cause chain,
    /// if any.
    ///
    /// The document makes a call no runtime value can bind, so no tolerance a
    /// stage offers for ordinary failures (a transclusion replaced by a
    /// notice) may absorb it.
    pub fn rejected_call(&self) -> Option<&crate::markdown::compose::expression::CallCheck> {
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let expression = error
                .downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
            if let Some(ExpressionError::CallCheck(check)) = expression {
                return Some(check);
            }
            current = error.source();
        }
        None
    }

    /// The lifecycle call refusal ([`Self::LifecycleCall`]) this error is,
    /// or wraps (a transcluded child's), with its classified record.
    pub fn lifecycle_call_refusal(
        &self,
    ) -> Option<(&crate::lifecycle::error::LifecycleError, &crate::markdown::compose::expression::Diagnostic)> {
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let markdown = error
                .downcast_ref::<MarkdownError>()
                .or_else(|| error.downcast_ref::<Box<MarkdownError>>().map(AsRef::as_ref));
            if let Some(MarkdownError::LifecycleCall { error, diagnostic }) = markdown {
                return Some((error, diagnostic));
            }
            current = error.source();
        }
        None
    }

    /// The warnings a blocking policy made fatal, when this error, or one it
    /// wraps (a transcluded child's), is [`Self::BlockedDiagnostics`].
    pub fn blocked_diagnostics(&self) -> Option<&[crate::markdown::compose::ComposeWarning]> {
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            if let Some(MarkdownError::BlockedDiagnostics { blocking, .. }) = error.downcast_ref::<MarkdownError>() {
                return Some(blocking);
            }
            current = error.source();
        }
        None
    }

    /// The shared diagnostic of the call this error rejects the document for
    /// ([`Self::rejected_call`]): its first category 5 finding
    /// ([`CallCheck::rejection_diagnostic`](crate::markdown::compose::expression::CallCheck::rejection_diagnostic)),
    /// located at the finding's authored start when the error is anchored to
    /// the `{{ … }}` or condition that holds it. The file is the document's
    /// path as its source names it. A construct whose authored text is escaped
    /// (a quoted YAML scalar with escapes) is located at the construct's
    /// start.
    pub fn call_diagnostic(&self) -> Option<crate::markdown::compose::expression::Diagnostic> {
        use crate::markdown::compose::conditions::ConditionError;
        use crate::markdown::compose::expression::one_based_position;
        use crate::markdown::compose::page_blocks::PageBlockError;
        use crate::markdown::compose::TransclusionError;

        // A lifecycle call: already located in its authored event.
        if let Some((_, diagnostic)) = self.lifecycle_call_refusal() {
            return Some(diagnostic.clone());
        }
        let finding = self.rejected_call()?.rejection_diagnostic()?;
        // A condition: located by its text on its line.
        let condition = match self.without_iteration() {
            MarkdownError::PageBlock(inner) => match inner.as_ref() {
                PageBlockError::Condition(condition) => match condition.as_ref() {
                    ConditionError::Eval { ctx, expr, line, .. } => Some((ctx.as_ref(), expr, *line)),
                    ConditionError::Parse { .. } => None,
                },
                _ => None,
            },
            MarkdownError::Transclusion(inner) => match inner.as_ref() {
                TransclusionError::ConditionEval { ctx, expr, line, .. } => Some((ctx.as_ref(), expr, *line)),
                _ => None,
            },
            _ => None,
        };
        if let Some((ctx, expr, line)) = condition {
            let file = Some(ctx.display.clone());
            let line_start = ctx.content.split_inclusive('\n').take(line.saturating_sub(1)).map(str::len).sum::<usize>();
            let line_text = ctx.content.get(line_start..).and_then(|rest| rest.split('\n').next()).unwrap_or_default();
            return Some(match line_text.find(expr.as_str()) {
                Some(offset) => finding.locate(file, &ctx.content, line_start + offset),
                None => finding.at(file, one_based_position(&ctx.content, line_start)),
            });
        }
        // An interpolation: located inside its anchored `{{ … }}`.
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let markdown = error
                .downcast_ref::<MarkdownError>()
                .or_else(|| error.downcast_ref::<Box<MarkdownError>>().map(AsRef::as_ref));
            if let Some(MarkdownError::Interpolation { expression, source, .. }) = markdown {
                let SourceRef::OnDiskSpan { context, span } = source.as_ref() else {
                    return Some(finding.at(None, None));
                };
                let construct = span.range();
                let file = Some(context.display.clone());
                return Some(match context.content.get(construct.clone()).and_then(|text| text.find(expression.as_str())) {
                    Some(offset) => finding.locate(file, &context.content, construct.start + offset),
                    None => finding.at(file, Some((span.line(), span.column()))),
                });
            }
            current = error.source();
        }
        Some(finding.at(None, None))
    }

    /// The [`NotPreApproved`](crate::markdown::compose::ShellExpansionError::NotPreApproved)
    /// failure somewhere in this error's cause chain, if any.
    ///
    /// It means a command about to run was missing from the approval set its
    /// caller discovered: the discovery walk and execution disagreed about
    /// the command's bytes. That is a broken invariant, not a command failure,
    /// so no tolerance a stage offers for ordinary failures (a transclusion
    /// replaced by a notice, a nested composition reported as an expression
    /// failure) may absorb it.
    pub fn pre_approval_violation(&self) -> Option<&crate::markdown::compose::ShellExpansionError> {
        use crate::markdown::compose::ShellExpansionError;
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let shell = error
                .downcast_ref::<ShellExpansionError>()
                .or_else(|| error.downcast_ref::<Box<ShellExpansionError>>().map(AsRef::as_ref));
            if let Some(shell @ ShellExpansionError::NotPreApproved { .. }) = shell {
                return Some(shell);
            }
            current = error.source();
        }
        None
    }

    /// The shell authorization or input failure in this error's cause chain,
    /// if any: a missing value, a command that must run as a template and is
    /// not a valid one, a template value its type refuses, or a template
    /// program that cannot run without an interpreter.
    ///
    /// These are not command failures, so no tolerance a stage offers for
    /// ordinary failures (`when_error`, a transclusion notice, a nested
    /// composition reported as an expression failure) may absorb them.
    pub fn shell_input_violation(&self) -> Option<&crate::markdown::compose::ShellExpansionError> {
        use crate::markdown::compose::ShellExpansionError;
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            let shell = error
                .downcast_ref::<ShellExpansionError>()
                .or_else(|| error.downcast_ref::<Box<ShellExpansionError>>().map(AsRef::as_ref));
            if let Some(
                shell @ (ShellExpansionError::MissingValue { .. }
                | ShellExpansionError::TemplateGrammar { .. }
                | ShellExpansionError::TemplateValueRejected { .. }
                | ShellExpansionError::TemplateTarget { .. }),
            ) = shell
            {
                return Some(shell);
            }
            current = error.source();
        }
        None
    }

    /// Whether a shell span (`::shell`, `::shell-block`, or a frontmatter
    /// `$( … )`) failed somewhere in this error's cause chain.
    ///
    /// An unhandled command failure stops the composition wherever the span
    /// is written. A transcluded file is part of the same composition, so the
    /// lenient transclusion fallback (a notice in place of the file) must not
    /// absorb it: that would turn a fact the author declared required into a
    /// silent gap. A failure the author handled (`when_error`, a matching exit
    /// code, `--allow shell-timeout`) never reaches this error at all.
    pub fn shell_span_failure(&self) -> bool {
        use crate::markdown::compose::{ShellBlockError, ShellExpansionError};
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(error) = current {
            if error.is::<ShellExpansionError>()
                || error.is::<Box<ShellExpansionError>>()
                || error.is::<ShellBlockError>()
                || error.is::<Box<ShellBlockError>>()
            {
                return true;
            }
            current = error.source();
        }
        false
    }

    /// Anchors a [`MarkdownError::Interpolation`] to a real on-disk frontmatter
    /// region so the rendered block can show an OSC8-linked prompt file and a
    /// focused YAML excerpt.
    ///
    /// The interpolation error is built deep in the engine with a
    /// [`SourceRef::Effective`] placeholder, because the engine has only the
    /// expression text — not the document's [`SourceContext`]. This method is
    /// called at the compose-pipeline boundary, where the document *is* in
    /// scope, to upgrade that placeholder to [`SourceRef::OnDisk`]. A
    /// `SourceContext` whose `display` path is `"unknown"` (in-memory/stdin
    /// compose with no file locus) leaves the error untouched so the renderer
    /// keeps the late-binding presentation rather than linking a non-file.
    ///
    /// An [`Self::InIteration`] context passes the call to the error it
    /// wraps. Errors that are not `Interpolation`, or whose `source` is
    /// already `OnDisk`/`OnDiskSpan`/`Supplied`, pass through unchanged.
    pub(crate) fn with_on_disk_source(self, ctx: &SourceContext) -> Self {
        match self {
            MarkdownError::Interpolation {
                key,
                expression,
                source,
                cause,
            } => {
                let source = match *source {
                    SourceRef::Effective { .. }
                        if ctx.display != std::path::Path::new("unknown") =>
                    {
                        Box::new(SourceRef::OnDisk(ctx.clone()))
                    }
                    other => Box::new(other),
                };
                MarkdownError::Interpolation {
                    key,
                    expression,
                    source,
                    cause,
                }
            }
            MarkdownError::InIteration(mut failure) => {
                failure.error = Box::new(failure.error.with_on_disk_source(ctx));
                MarkdownError::InIteration(failure)
            }
            other => other,
        }
    }

    /// Attributes a [`MarkdownError::Interpolation`] to the value's supplier
    /// ([`SourceRef::Supplied`]) instead of the document.
    ///
    /// Every other variant passes through unchanged.
    pub(crate) fn with_supplier(self, supplier: crate::markdown::compose::SupplyFacts) -> Self {
        match self {
            MarkdownError::Interpolation {
                key,
                expression,
                cause,
                ..
            } => MarkdownError::Interpolation {
                key,
                expression,
                source: Box::new(SourceRef::Supplied { supplier: Box::new(supplier) }),
                cause,
            },
            other => other,
        }
    }

    /// Anchors a [`MarkdownError::Interpolation`] to its proven authored `span`
    /// in `context` ([`SourceRef::OnDiskSpan`]).
    ///
    /// Only a still-unanchored ([`SourceRef::Effective`]) interpolation error
    /// changes; an already anchored error, and every other variant, pass
    /// through unchanged.
    pub(crate) fn with_authored_span(self, context: SourceContext, span: AuthoredSpan) -> Self {
        match self {
            MarkdownError::Interpolation {
                key,
                expression,
                source,
                cause,
            } if matches!(*source, SourceRef::Effective { .. }) => MarkdownError::Interpolation {
                key,
                expression,
                source: Box::new(SourceRef::OnDiskSpan { context, span }),
                cause,
            },
            other => other,
        }
    }
}

impl MarkdownError {
    /// The one next step for this error: what its status block shows as its
    /// hint and its diagnostic carries as `hint`, so a tolerated failure's
    /// warning keeps it too. Exhaustive, so every new variant declares one;
    /// [`Remedy::None`] says why a failure has no step the author can take.
    pub fn remedy(&self) -> Remedy {
        use super::errors::blocks;
        let text = match self {
            MarkdownError::Transclusion(inner) => inner.remedy(),
            MarkdownError::PageBlock(inner) => inner.remedy(),
            MarkdownError::TocLinking(inner) => inner.remedy(),
            MarkdownError::FileLinks(inner) => inner.remedy(),
            MarkdownError::Collection(inner) => return inner.remedy(),
            MarkdownError::InIteration(inner) => return inner.error.remedy(),
            MarkdownError::ShellExpansion(inner) => return inner.remedy(),
            MarkdownError::ShellBlock(inner) => return inner.remedy(),
            MarkdownError::Normalization(inner) => return inner.remedy(),
            MarkdownError::Reference(inner) => return inner.remedy(),
            MarkdownError::CtxMerge(inner) => return inner.remedy(),
            MarkdownError::FrontmatterParse { .. } => blocks::FRONTMATTER_PARSE_REMEDY.to_string(),
            MarkdownError::FrontmatterFenceMismatch { .. } => blocks::FENCE_MISMATCH_REMEDY.to_string(),
            MarkdownError::FrontmatterMerge(_) => blocks::FRONTMATTER_MERGE_REMEDY.to_string(),
            MarkdownError::FrontmatterTextEdit { .. } => blocks::FRONTMATTER_TEXT_EDIT_REMEDY.to_string(),
            MarkdownError::FileLoad(_) => blocks::FILE_LOAD_REMEDY.to_string(),
            MarkdownError::UrlFetch(_) => blocks::URL_FETCH_REMEDY.to_string(),
            MarkdownError::ThemeLoad(_) => blocks::THEME_LOAD_REMEDY.to_string(),
            MarkdownError::AstParse(_) => blocks::AST_PARSE_REMEDY.to_string(),
            MarkdownError::InvalidLineRange(_) => blocks::INVALID_LINE_RANGE_REMEDY.to_string(),
            MarkdownError::Serialization(_) => blocks::SERIALIZATION_REMEDY.to_string(),
            MarkdownError::Transform(_) | MarkdownError::DeferredKeyRead { .. }
            | MarkdownError::NonPortableLink { .. } | MarkdownError::FileLinksTree { .. } => blocks::TRANSFORM_REMEDY.to_string(),
            MarkdownError::Interpolation { cause, .. } => blocks::interpolation_remedy(cause),
            MarkdownError::RenderTree(source) => match source {
                // Darkmatter built the tree the renderer refused.
                renderable::tree::RenderError::InvalidTree { .. } => return Remedy::None(NoRemedy::Internal),
                renderable::tree::RenderError::Unsupported { .. } | renderable::tree::RenderError::LossyRejected { .. } => {
                    blocks::STRICT_RENDER_REMEDY.to_string()
                }
                renderable::tree::RenderError::FeatureResolution(_) => blocks::PAGE_FEATURE_REMEDY.to_string(),
            },
            MarkdownError::MalformedStoredHash { .. } => blocks::MALFORMED_STORED_HASH_REMEDY.to_string(),
            MarkdownError::MalformedDisclosure { .. } => blocks::MALFORMED_DISCLOSURE_REMEDY.to_string(),
            MarkdownError::SchemaValidationFailed { problems, source, .. } => {
                blocks::schema_validation_remedy(problems, schema_preparation_hint(source.as_deref()))
            }
            MarkdownError::CallerFileClassificationChanged { .. } => blocks::CALLER_FILE_CLASSIFICATION_REMEDY.to_string(),
            MarkdownError::ParameterBinding { .. } => blocks::PARAMETER_BINDING_REMEDY.to_string(),
            MarkdownError::Setter { .. } => blocks::SETTER_REMEDY.to_string(),
            MarkdownError::BlockedDiagnostics { .. } => blocks::BLOCKED_DIAGNOSTICS_REMEDY.to_string(),
            MarkdownError::LifecycleCall { error, .. } => match error.as_ref() {
                crate::lifecycle::error::LifecycleError::LifecycleCallRejected { source, .. } => {
                    blocks::interpolation_remedy(source)
                }
                crate::lifecycle::error::LifecycleError::Call(_) => blocks::LIFECYCLE_CALL_REMEDY.to_string(),
                _ => return Remedy::None(NoRemedy::Internal),
            },
        };
        Remedy::Fix(text)
    }
}

/// The preparation error's own hint, when the schema error behind a
/// validation failure has one.
fn schema_preparation_hint(source: Option<&(dyn std::error::Error + Send + Sync + 'static)>) -> Option<&'static str> {
    source
        .and_then(|source| source.downcast_ref::<simplified_schema::SchemaError>())
        .and_then(simplified_schema::SchemaError::preparation_hint)
}

impl BlockError for MarkdownError {
    fn status_block(&self, term: &Terminal) -> StatusBlock {
        match self {
            // Delegating variants: surface the sub-error's block directly.
            MarkdownError::Transclusion(inner) => inner.status_block(term),
            MarkdownError::ShellExpansion(inner) => inner.status_block(term),
            MarkdownError::PageBlock(inner) => inner.status_block(term),
            MarkdownError::Collection(inner) => inner.status_block(term),
            MarkdownError::InIteration(inner) => inner.status_block(term),
            MarkdownError::ShellBlock(inner) => inner.status_block(term),
            MarkdownError::TocLinking(inner) => inner.status_block(term),
            MarkdownError::FileLinks(inner) => inner.status_block(term),
            MarkdownError::Normalization(inner) => inner.status_block(term),
            MarkdownError::Reference(inner) => inner.status_block(term),
            MarkdownError::CtxMerge(inner) => inner.status_block(term),

            // Leaf variants own their block shape.
            MarkdownError::FrontmatterParse { ctx, source, .. } => {
                blocks::frontmatter_parse_block(ctx.clone(), source)
            }
            MarkdownError::FrontmatterFenceMismatch { ctx, found, line } => {
                blocks::frontmatter_fence_mismatch_block(ctx.as_ref().clone(), found, *line)
            }
            MarkdownError::FrontmatterMerge(message) => blocks::frontmatter_merge_block(message),
            MarkdownError::FrontmatterTextEdit { reason, .. } => self.remedy().apply(blocks::transform_block(reason)),
            MarkdownError::FileLoad(source) => blocks::file_load_block(source),
            MarkdownError::UrlFetch(source) => blocks::url_fetch_block(source),
            MarkdownError::ThemeLoad(message) => blocks::theme_load_block(message),
            MarkdownError::AstParse(message) => blocks::ast_parse_block(message),
            MarkdownError::InvalidLineRange(message) => blocks::invalid_line_range_block(message),
            MarkdownError::Serialization(source) => blocks::serialization_block(source),
            MarkdownError::Transform(message) => self.remedy().apply(blocks::transform_block(message)),
            MarkdownError::DeferredKeyRead { .. } | MarkdownError::NonPortableLink { .. }
            | MarkdownError::FileLinksTree { .. } => self.remedy().apply(blocks::transform_block(self.to_string().trim_start_matches("Transform error: "))),
            MarkdownError::Interpolation {
                key,
                expression,
                source,
                cause,
            } => blocks::interpolation_block(key.as_deref(), expression, source, cause),
            MarkdownError::RenderTree(source) => self.remedy().apply(blocks::render_tree_block(&source.to_string())),
            MarkdownError::MalformedStoredHash { property, reason, .. } => {
                blocks::malformed_stored_hash_block(property, reason)
            }
            MarkdownError::MalformedDisclosure { reason, range, .. } => {
                blocks::malformed_disclosure_block(reason, range)
            }
            MarkdownError::SchemaValidationFailed {
                path,
                problems,
                summary,
                description,
                // The preparation source is preserved for `Error::source()`
                // programmatic recovery; the styled block renders `summary`
                // and `problems`, and reads the source only for its hint.
                source,
                expression_origins,
            } => blocks::schema_validation_failed_block(
                path,
                problems,
                summary,
                description.as_deref(),
                schema_preparation_hint(source.as_deref()),
                &expression_origins.expressions,
            ),
            MarkdownError::CallerFileClassificationChanged { property } => {
                blocks::caller_file_classification_changed_block(property)
            }
            MarkdownError::ParameterBinding {
                property,
                provided,
                reason,
            } => blocks::parameter_binding_block(property, provided, reason),
            MarkdownError::Setter { argument, path, reason, .. } => blocks::setter_block(argument, path, reason),
            MarkdownError::BlockedDiagnostics { blocking, .. } => blocks::blocked_diagnostics_block(blocking),
            MarkdownError::LifecycleCall { error, .. } => {
                self.remedy().apply(blocks::lifecycle_call_block(&error.to_string()))
            }
        }
    }

    fn block_source(&self) -> Option<&(dyn BlockError + 'static)> {
        // Delegating variants already return the inner block from
        // `status_block`, so returning `Some(inner)` here would double-render
        // the same block under a "Caused by:" caption. Only leaf variants
        // that wrap a foreign error type and have no sub-block would surface
        // a cause — none of today's leaf variants do.
        None
    }
}
