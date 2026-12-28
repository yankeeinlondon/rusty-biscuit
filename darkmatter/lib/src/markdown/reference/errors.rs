//! Error types for the reference analysis subsystem.

use biscuit_terminal::errors::SourceContext;
use thiserror::Error;

use super::provenance::{
    DependencyMismatchKind as ProvenanceDependencyMismatchKind, ReferenceGraphMismatch,
};
use crate::markdown::compose::ComposeSource;

/// Which dimension of a prebuilt reference graph diverged from a validation
/// request.
///
/// Fingerprint-free classification returned by
/// [`ReferenceGraphMismatchError::kind`] so callers can branch on the differing
/// dimension without matching on the human-readable diagnostic. A
/// [`Dependency`](Self::Dependency) mismatch also identifies the changed,
/// missing, or unreadable child source, but never exposes any content
/// fingerprint or the private provenance surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceGraphMismatchKind {
    /// The root document's represented state differs.
    Document,
    /// The document source differs (file, URL, or unknown).
    Source,
    /// The graph mode differs (a transclusion-only graph where full reference
    /// validation requires a full-mode graph).
    Mode,
    /// The graph-affecting options differ.
    Options,
    /// A visited child dependency changed, is missing, or is unreadable.
    Dependency {
        /// The child source, without its content fingerprint.
        source: ComposeSource,
        /// How the descendant failed re-verification.
        kind: DependencyMismatchKind,
    },
}

/// How a visited descendant failed prebuilt-graph re-verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyMismatchKind {
    /// The descendant still exists and is readable but its content changed.
    Changed,
    /// The descendant no longer exists.
    Missing,
    /// The descendant exists but could not be read.
    Unreadable,
}

impl From<ProvenanceDependencyMismatchKind> for DependencyMismatchKind {
    fn from(value: ProvenanceDependencyMismatchKind) -> Self {
        match value {
            ProvenanceDependencyMismatchKind::Changed => Self::Changed,
            ProvenanceDependencyMismatchKind::Missing => Self::Missing,
            ProvenanceDependencyMismatchKind::Unreadable => Self::Unreadable,
        }
    }
}

/// A prebuilt [`ReferenceGraph`] was incompatible with a validation request.
///
/// Wraps the crate-private mismatch reason so the differing dimension (root
/// document, source, mode, options, or a visited descendant) can be reported
/// without exposing the private provenance surface or any content fingerprint.
/// Constructed only inside the crate by prebuilt-graph validation.
///
/// [`ReferenceGraph`]: super::types::ReferenceGraph
#[derive(Debug, Clone)]
pub struct ReferenceGraphMismatchError {
    reason: ReferenceGraphMismatch,
}

impl ReferenceGraphMismatchError {
    /// Wraps a mismatch reason produced by prebuilt-graph verification.
    pub(crate) fn new(reason: ReferenceGraphMismatch) -> Self {
        Self { reason }
    }

    /// The dimension on which the prebuilt graph diverged from the request.
    ///
    /// Fingerprint-free classification for programmatic branching. The private
    /// mismatch reason (and any content fingerprint it carries) stays hidden;
    /// the human-readable diagnostic remains available through
    /// [`Display`](std::fmt::Display).
    ///
    /// ## Examples
    ///
    /// ```no_run
    /// use darkmatter::markdown::reference::{ReferenceError, ReferenceGraphMismatchKind};
    ///
    /// fn classify(err: &ReferenceError) {
    ///     if let ReferenceError::ReferenceGraphMismatch(mismatch) = err {
    ///         assert_eq!(mismatch.kind(), ReferenceGraphMismatchKind::Document);
    ///     }
    /// }
    /// ```
    pub fn kind(&self) -> ReferenceGraphMismatchKind {
        match &self.reason {
            ReferenceGraphMismatch::Document => ReferenceGraphMismatchKind::Document,
            ReferenceGraphMismatch::Source => ReferenceGraphMismatchKind::Source,
            ReferenceGraphMismatch::Mode { .. } => ReferenceGraphMismatchKind::Mode,
            ReferenceGraphMismatch::Options => ReferenceGraphMismatchKind::Options,
            ReferenceGraphMismatch::Dependency { source, kind } => {
                ReferenceGraphMismatchKind::Dependency {
                    source: source.clone(),
                    kind: DependencyMismatchKind::from(*kind),
                }
            }
        }
    }

    /// One-line description of which dimension differs.
    fn headline(&self) -> String {
        match &self.reason {
            ReferenceGraphMismatch::Document => {
                "the root document's represented state changed since the graph was built".to_string()
            }
            ReferenceGraphMismatch::Source => {
                "the graph was built from a different document source".to_string()
            }
            ReferenceGraphMismatch::Mode { .. } => {
                "the graph was not built for full reference validation".to_string()
            }
            ReferenceGraphMismatch::Options => {
                "the graph was built with different reference-graph options".to_string()
            }
            ReferenceGraphMismatch::Dependency { source, kind } => {
                let name = source_display(source);
                match kind {
                    ProvenanceDependencyMismatchKind::Changed => {
                        format!("a transcluded child changed on disk: {name}")
                    }
                    ProvenanceDependencyMismatchKind::Missing => {
                        format!("a transcluded child is now missing: {name}")
                    }
                    ProvenanceDependencyMismatchKind::Unreadable => {
                        format!("a transcluded child is no longer readable: {name}")
                    }
                }
            }
        }
    }
}

impl std::fmt::Display for ReferenceGraphMismatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Prebuilt reference graph does not match this validation request: {}. \
             Rebuild the graph from the same document and options before validating.",
            self.headline()
        )
    }
}

/// Renders a compose source for a diagnostic, never exposing a content hash.
fn source_display(source: &ComposeSource) -> String {
    match source {
        ComposeSource::File(p) => p.display().to_string(),
        ComposeSource::Url(u) => u.to_string(),
        ComposeSource::Unknown => "unknown".to_string(),
    }
}

/// Errors produced by reference analysis.
#[derive(Debug, Error)]
pub enum ReferenceError {
    /// Failed to parse a directive. `line` is one-based in `ctx`; `0` means
    /// unknown, and the message then names no line.
    #[error(
        "Failed to parse directive in {}{}: {message}",
        .ctx.display.display(),
        crate::markdown::compose::transclusion::at_line(*.line)
    )]
    ParseDirective {
        ctx: Box<SourceContext>,
        line: usize,
        message: String,
        /// The grammar rule the line broke, which an event sends in place
        /// of `message`.
        failure: crate::markdown::compose::directive_failure::DirectiveFailure,
        // A boxed slice keeps this variant within the size clippy admits
        // for an `Err`.
        directive_text: Box<str>,
        caret_col: Option<usize>,
        /// A body directive's opener when `ctx` is its loaded file, which
        /// makes `line` an authored line; `None` when `line` counts the body
        /// or names a frontmatter key.
        authored: Option<crate::markdown::types::AuthoredSpan>,
    },

    /// A frontmatter section is neither a string nor a list of strings.
    /// Keep the section and supplier typed while preserving the parse-family display.
    #[error("Failed to parse directive in {}{}: {}", .ctx.display.display(), crate::markdown::compose::transclusion::at_line(*.line), section_shape_message(key, supplier.as_deref()))]
    SectionShape {
        key: &'static str,
        ctx: Box<SourceContext>,
        line: usize,
        supplier: Option<Box<crate::markdown::compose::Supplier>>,
    },

    /// Reference requires source context that is not available.
    #[error("Missing source context for reference '{reference}' at line {line}")]
    MissingSourceContext { reference: String, line: usize },

    /// A validation rule was violated.
    #[error("Validation error: {0}")]
    Validation(String),

    /// A directive check whose typed cause must survive reference extraction.
    /// The display keeps the validation wording used before the cause was retained.
    #[error("Validation error: {0}")]
    DirectiveFailure(#[source] Box<crate::markdown::compose::TransclusionError>),

    /// A prebuilt reference graph did not match the validation request.
    ///
    /// Raised by [`Markdown::validate_references_with_graph`] before the graph
    /// is flattened when the graph's build provenance (document, source, mode,
    /// options) or a visited descendant no longer matches the request.
    ///
    /// [`Markdown::validate_references_with_graph`]: crate::markdown::Markdown::validate_references_with_graph
    #[error("{0}")]
    ReferenceGraphMismatch(ReferenceGraphMismatchError),

    /// An error propagated from the compose pipeline.
    #[error("{0}")]
    Compose(Box<crate::markdown::MarkdownError>),

    /// An error from file reference resolution.
    #[error(transparent)]
    FileReference(#[from] biscuit_file::FileReferenceError),

    /// An I/O error.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// A URL parsing error.
    #[error(transparent)]
    Url(#[from] url::ParseError),
}

impl ReferenceError {
    /// The file-reference failure class, when a file reference raised this
    /// error (directly or through a wrapped transclusion error).
    pub fn resolution_failure(&self) -> Option<biscuit_file::ResolutionFailure> {
        match self {
            Self::FileReference(source) => Some(source.resolution_failure()),
            Self::DirectiveFailure(source) => source.resolution_failure(),
            Self::Compose(inner) => match inner.as_ref() {
                crate::markdown::MarkdownError::Transclusion(inner) => inner.resolution_failure(),
                _ => None,
            },
            _ => None,
        }
    }
}

impl From<crate::markdown::MarkdownError> for ReferenceError {
    fn from(err: crate::markdown::MarkdownError) -> Self {
        Self::Compose(Box::new(err))
    }
}

impl biscuit_terminal::errors::BlockError for ReferenceError {
    fn status_block(
        &self,
        term: &biscuit_terminal::terminal::Terminal,
    ) -> biscuit_terminal::components::status_block::StatusBlock {
        use biscuit_terminal::components::prose::{LineBreaks, Prose};
        use biscuit_terminal::components::status::StatusState;
        use biscuit_terminal::components::status_block::StatusBlock;
        use biscuit_terminal::errors::{ErrorHeader, StatusBlockExt};

        let block = match self {
            ReferenceError::ParseDirective {
                ctx,
                line,
                message,
                directive_text,
                caret_col,
                ..
            } => {
                let mut body = vec![Prose::new(format!(
                    "Directive parsing failed in {}:",
                    ctx.linked_path_prose().content()
                ))];
                if let Some(fm) = ctx.frontmatter_prose() {
                    body.push(Prose::new("The Frontmatter of this document was:"));
                    body.push(fm);
                }
                if *line != 0 {
                    body.push(ctx.excerpt_prose(*line, 1, "md"));
                }

                if let Some(col) = caret_col {
                    body.push(Prose::new(format!(
                        "<dim>Gutter:</dim> Column {col} is near the error in: <dim>{}</dim>",
                        Prose::escape_text(directive_text)
                    )));
                }

                body.push(Prose::new(format!(
                    "<dim>Error:</dim> {}",
                    Prose::escape_text_outside_code_spans(message)
                )));

                StatusBlock::new(StatusState::Error)
                    .error_header(ErrorHeader::new("ReferenceError", "directive parse failed"))
                    .body(body)
            }

            ReferenceError::SectionShape { key, ctx, line, supplier } => {
                let legacy = ReferenceError::ParseDirective {
                    ctx: ctx.clone(), line: *line,
                    message: section_shape_message(key, supplier.as_deref()),
                    failure: crate::markdown::compose::directive_failure::DirectiveFailure::of(
                        crate::markdown::compose::directive_failure::DirectiveRule::InvalidShape),
                    directive_text: super::directive_text_at_line(&ctx.content, *line).into(),
                    caret_col: None, authored: None,
                };
                return biscuit_terminal::errors::BlockError::status_block(&legacy, term);
            }

            ReferenceError::MissingSourceContext { reference, line } => {
                StatusBlock::new(StatusState::Error)
                    .error_header(ErrorHeader::new("ReferenceError", "missing source context"))
                    .body(vec![
                        Prose::new(format!(
                            "Could not resolve <cyan>{}</cyan> at line {line}.",
                            Prose::escape_text(reference)
                        )),
                        Prose::new(
                            "<dim>Note:</dim> Relative references require a file-backed source.",
                        ),
                    ])
            }

            ReferenceError::Validation(message) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ReferenceError", "validation failed"))
                .body(Prose::escape_text_outside_code_spans(message)),

            ReferenceError::DirectiveFailure(source) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ReferenceError", "validation failed"))
                .body(Prose::escape_text_outside_code_spans(&source.to_string())),

            ReferenceError::ReferenceGraphMismatch(err) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ReferenceError", "graph out of date"))
                .body(vec![
                    Prose::new(Prose::escape_text_outside_code_spans(&err.headline())),
                    Prose::new(
                        "<dim>Note:</dim> the prebuilt graph no longer matches this document, its \
                         source, mode, options, or a transcluded child.",
                    ),
                ]),

            ReferenceError::Compose(inner) => return inner.status_block(term),

            ReferenceError::FileReference(source) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ReferenceError", "file reference failure"))
                .body(vec![
                    Prose::new(source.to_string()).with_line_breaks(LineBreaks::Hard),
                    crate::markdown::errors::resolution_failure_row(source.resolution_failure()),
                ]),

            ReferenceError::Io(source) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ReferenceError", "I/O failure"))
                // A not-found message carries its own `hint:` row.
                .body(Prose::new(source.to_string()).with_line_breaks(LineBreaks::Hard)),

            ReferenceError::Url(source) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ReferenceError", "URL parse failure"))
                .body(source.to_string()),
        };
        self.remedy().apply(block)
    }
}

impl ReferenceError {
    /// The one next step for this failure: what its status block shows as
    /// its hint and its record carries as `hint`.
    pub fn remedy(&self) -> crate::markdown::errors::Remedy {
        let text = match self {
            ReferenceError::ParseDirective { .. } | ReferenceError::SectionShape { .. } => "check the directive syntax, such as `::file path=\"...\"`",
            ReferenceError::MissingSourceContext { .. } => "try using an absolute path or `@/` repo-root reference",
            ReferenceError::Validation(_) | ReferenceError::DirectiveFailure(_) => "review the reference graph and fix any reported cycles or dangling edges",
            ReferenceError::ReferenceGraphMismatch(_) => {
                "rebuild the graph from the same document and options, or call `validate_references` to build and \
                 validate in one step"
            }
            ReferenceError::Compose(inner) => return inner.remedy(),
            ReferenceError::FileReference(_) => "check sigil usage: `@` magic, `&` repository root, `^` repository-scoped",
            ReferenceError::Io(_) => "check file existence and permissions",
            ReferenceError::Url(_) => "verify the URL scheme and format (e.g., `https://example.com`)",
        };
        crate::markdown::errors::Remedy::fix(text)
    }
}

fn section_shape_message(key: &str, supplier: Option<&crate::markdown::compose::Supplier>) -> String {
    let supplied = supplier.map(|supplier| format!(" (the value came from {})", supplier.noun())).unwrap_or_default();
    format!("Frontmatter '{key}' must be a string or array of strings{supplied}")
}
