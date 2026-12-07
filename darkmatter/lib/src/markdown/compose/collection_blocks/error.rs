//! Typed collection failures.

use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::errors::{BlockError, ErrorHeader, StatusBlockExt};
use biscuit_terminal::terminal::Terminal;

use super::diagnostics;
use super::types::CollectionKind;
use crate::markdown::compose::expression::ExpressionError;
use crate::markdown::compose::expression::iteration::{IterationError, IterationLimitKind, IterationPath};
use crate::markdown::errors::Remedy;
use crate::markdown::types::{MarkdownError, SourceRef};

/// Where a collection failure happened: the authored location and, for a
/// runtime failure, the original positions of the items being processed.
#[derive(Debug, Clone)]
pub struct CollectionSite {
    /// The authored source, boxed to keep `MarkdownError` small.
    pub source: Box<SourceRef>,
    /// Original indices or keys, outermost first; empty for a static finding.
    pub iteration_path: IterationPath,
}

/// A collection region failed to parse, type-check, or run.
///
/// Every variant is request-fatal in the pipeline: no partial collection
/// What a field pattern could not bind, and where in the region it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternFailure {
    /// Whether the value is no object or lacks one named field.
    pub rule: PatternRule,
    /// The expression whose pattern failed, as the author names it
    /// (`callback`, `filter`, `sort`, …), or `body` for the pattern the
    /// mapped result must satisfy.
    pub role: &'static str,
    /// The field the pattern names and the value lacks.
    pub field: Option<String>,
    /// The item's declared type, or the kind of the value reached.
    pub entry_type: Option<String>,
}

/// The two ways a field pattern fails to bind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternRule {
    /// A field pattern over something that is not an object.
    NotAnObject,
    /// A field pattern naming a field the object does not have.
    MissingField,
}

impl PatternFailure {
    /// The typed form of a declared-type mismatch.
    pub fn declared(role: &'static str, mismatch: &crate::markdown::compose::expression::PatternMismatch) -> Self {
        use crate::markdown::compose::expression::PatternMismatch;
        match mismatch {
            PatternMismatch::NotAnObject { entry } => {
                Self { rule: PatternRule::NotAnObject, role, field: None, entry_type: Some(entry.clone()) }
            }
            PatternMismatch::MissingField { field, entry } => {
                Self { rule: PatternRule::MissingField, role, field: Some(field.clone()), entry_type: Some(entry.clone()) }
            }
        }
    }

    /// The rule's event token.
    pub fn token(&self) -> &'static str {
        match self.rule {
            PatternRule::NotAnObject => "not_an_object",
            PatternRule::MissingField => "missing_field",
        }
    }
}

/// result is returned after an unhandled failure.
#[derive(Debug, Clone, thiserror::Error)]
pub enum CollectionError {
    /// Invalid region, header, or options.
    #[error("{message}{}", super::super::block_pairs::note_suffix(note))]
    Malformed {
        /// Where.
        site: CollectionSite,
        /// What is wrong, without a line.
        message: String,
        /// The grammar rule the header or pairing broke, which an event
        /// sends in place of `message`.
        failure: crate::markdown::compose::directive_failure::DirectiveFailure,
        /// Another line a pairing reason refers to (such as where a region
        /// a closer misses was opened), counted in the scanned body; the
        /// compose stage moves it to the loaded file's line, or drops it
        /// when that line is not proven.
        note: Option<String>,
    },

    /// The source has no iterable declaration.
    #[error("`{reference}` has no declared iterable type")]
    UntypedSource {
        /// Where.
        site: CollectionSite,
        /// Which directive.
        kind: CollectionKind,
        /// The source reference as authored.
        reference: String,
    },

    /// The source is known to be unsuitable, or was a scalar when reached.
    #[error("{message}")]
    InvalidSource {
        /// Where.
        site: CollectionSite,
        /// Which directive.
        kind: CollectionKind,
        /// The source reference as authored.
        reference: String,
        /// Why it is unsuitable.
        message: String,
        /// The type that cannot be iterated: the declared alternatives
        /// joined with ` | `, or the kind of the value reached at runtime.
        actual_type: String,
        /// Whether the declaration proves it, rather than the value reached.
        declared: bool,
    },

    /// Callback grammar, or a parameter that collides with a protected name.
    #[error("{message}")]
    InvalidCallback {
        /// Where.
        site: CollectionSite,
        /// What is wrong.
        message: String,
        /// The rule that refused the callback, which an event sends in
        /// place of `message`.
        rule: crate::markdown::compose::expression::CallbackRule,
    },

    /// Input or result destructuring is incompatible with the item type.
    #[error("{message}")]
    PatternMismatch {
        /// Where.
        site: CollectionSite,
        /// What is incompatible.
        message: String,
        /// The typed form of `message`, which an event sends in its place.
        mismatch: PatternFailure,
    },

    /// A sort key is null, missing, a boolean, a container, or mixed.
    #[error("{message}")]
    InvalidSortKey {
        /// Where.
        site: CollectionSite,
        /// What is wrong with the key.
        message: String,
        /// The key's type: a JSON type reached at run time, or the declared
        /// type a static check proved.
        found: String,
        /// The type of the earlier keys, when this key's type differs from
        /// theirs.
        earlier: Option<&'static str>,
    },

    /// A reached callback failed and nothing handled it.
    #[error("callback failed: {cause}")]
    CallbackFailed {
        /// Where.
        site: CollectionSite,
        /// The underlying typed cause.
        #[source]
        cause: Box<ExpressionError>,
    },

    /// A request allowance ran out.
    ///
    /// The counters that detect exhaustion know only the iteration path; the
    /// stage that charged them locates the failure at the authored site whose
    /// work was being paid for (see [`Self::with_source`]).
    #[error("{error}")]
    Budget {
        /// The authored site whose work exhausted the allowance, once the
        /// charging stage located it; its path is `error.path`.
        site: Option<CollectionSite>,
        /// The typed exhaustion, with the original items being processed.
        error: Box<IterationError>,
    },
}

impl CollectionError {
    /// A pairing failure whose note's line, counted in `markdown`'s scanned
    /// body (over `data`, its inserted bytes), is moved to the loaded file's
    /// line where `origin` proves it and dropped where it does not; a
    /// document with no file keeps the body's count. The same body and data
    /// fail the same way, so the note is rescanned.
    #[must_use]
    pub(crate) fn with_file_note(
        self,
        markdown: &crate::markdown::Markdown,
        origin: Option<&super::super::body_origin::BodyOrigin>,
        data: Option<&super::super::body_origin::DataRanges>,
    ) -> Self {
        let Self::Malformed { site, message, failure, note: Some(note) } = self else { return self };
        if !matches!(markdown.source(), Some(super::super::ComposeSource::File(_))) {
            return Self::Malformed { site, message, failure, note: Some(note) };
        }
        let data = data.filter(|data| data.describes(markdown.content()));
        let note = match super::super::block_pairs::scan_block_pairs_in(markdown.content(), data) {
            Err(scan) if scan.to_string() == message => {
                scan.note_with(|line| super::super::site_scope::DirectiveSite::file_line(markdown, origin, line))
            }
            _ => None,
        };
        Self::Malformed { site, message, failure, note }
    }
}

impl CollectionError {
    /// The registered diagnostic code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Malformed { .. } => diagnostics::MALFORMED_CODE,
            Self::UntypedSource { kind: CollectionKind::Map, .. } => diagnostics::UNTYPED_MAP_SOURCE_CODE,
            Self::UntypedSource { kind: CollectionKind::Filter, .. } => diagnostics::UNTYPED_FILTER_SOURCE_CODE,
            Self::InvalidSource { .. } => diagnostics::INVALID_SOURCE_CODE,
            Self::InvalidCallback { .. } => diagnostics::INVALID_CALLBACK_CODE,
            Self::PatternMismatch { .. } => diagnostics::PATTERN_MISMATCH_CODE,
            Self::InvalidSortKey { .. } => diagnostics::INVALID_SORT_KEY_CODE,
            // A cause with its own registered identity keeps it; the
            // collection entry stays in the failure's iteration trail.
            Self::CallbackFailed { cause, .. } => match cause.without_callbacks() {
                ExpressionError::IterationLimit(error) => error.kind.code(),
                ExpressionError::ReservedRootPathUnknown { .. } => {
                    crate::markdown::compose::expression::UNKNOWN_CURRENT_MEMBER_CODE
                }
                _ => diagnostics::CALLBACK_FAILED_CODE,
            },
            Self::Budget { error, .. } => error.kind.code(),
        }
    }

    /// An exhaustion not yet located at an authored site.
    pub fn budget(error: IterationError) -> Self {
        Self::Budget { site: None, error: Box::new(error) }
    }

    /// Whether this is an exhaustion no stage has located yet.
    pub fn is_unlocated_budget(&self) -> bool {
        matches!(self, Self::Budget { site: None, .. })
    }

    /// This failure located at `source` instead: the same finding re-anchored
    /// to a richer authored context. An unlocated budget failure gains a site
    /// whose path is the exhaustion's.
    #[must_use]
    pub fn with_source(mut self, source: SourceRef) -> Self {
        match &mut self {
            Self::Malformed { site, .. }
            | Self::UntypedSource { site, .. }
            | Self::InvalidSource { site, .. }
            | Self::InvalidCallback { site, .. }
            | Self::PatternMismatch { site, .. }
            | Self::InvalidSortKey { site, .. }
            | Self::CallbackFailed { site, .. }
            | Self::Budget { site: Some(site), .. } => *site.source = source,
            Self::Budget { site, error } => {
                *site = Some(CollectionSite { source: Box::new(source), iteration_path: error.path.clone() });
            }
        }
        self
    }

    /// The failure's location, when it has one.
    pub fn site(&self) -> Option<&CollectionSite> {
        match self {
            Self::Malformed { site, .. }
            | Self::UntypedSource { site, .. }
            | Self::InvalidSource { site, .. }
            | Self::InvalidCallback { site, .. }
            | Self::PatternMismatch { site, .. }
            | Self::InvalidSortKey { site, .. }
            | Self::CallbackFailed { site, .. } => Some(site),
            Self::Budget { site, .. } => site.as_ref(),
        }
    }

    /// The original item positions of a runtime failure.
    pub fn iteration_path(&self) -> IterationPath {
        match self {
            Self::Budget { error, .. } => error.path.clone(),
            Self::CallbackFailed { site, cause } => site.iteration_path.joined(&cause.callback_path()),
            other => other.site().map(|site| site.iteration_path.clone()).unwrap_or_default(),
        }
    }
}

impl CollectionError {
    /// The one next step for this failure: what its status block shows as
    /// its hint and its record carries as `hint`.
    pub fn remedy(&self) -> Remedy {
        let text = match self {
            Self::Malformed { .. } => "correct the opener or closer the message names: each `::map` closes with \
                 `::end-map` and each `::filter` with `::end-filter`, and options follow the optional quoted function"
                .to_string(),
            Self::UntypedSource { reference, .. } => format!(
                "declare `{reference}` in the document's `$schema` as an array, tuple, or object type"
            ),
            Self::InvalidSource { kind, .. } => {
                format!("give `::{}` a source that is an array, tuple, or object", kind.opener())
            }
            Self::InvalidCallback { .. } => "write the function as one quoted `\"<pattern> => <expression>\"` whose \
                 parameters do not reuse a protected name"
                .to_string(),
            Self::PatternMismatch { .. } => "destructure only the fields the item type declares, or bind the whole \
                 item to one name such as `i`"
                .to_string(),
            Self::InvalidSortKey { .. } => "sort by a key every item holds as a string or a number".to_string(),
            Self::CallbackFailed { cause, .. } => match cause.without_callbacks() {
                ExpressionError::IterationLimit(error) => budget_remedy(error).to_string(),
                _ => crate::markdown::errors::blocks::interpolation_remedy(cause),
            },
            Self::Budget { error, .. } => budget_remedy(error).to_string(),
        };
        Remedy::Fix(text)
    }
}

/// The remedy of an exhausted request allowance.
fn budget_remedy(error: &IterationError) -> &'static str {
    match error.kind {
        IterationLimitKind::Visits => "visit fewer items, or raise the allowance with `--max-iteration-visits`",
        IterationLimitKind::ExpansionBytes => "expand less content, or raise the allowance with `--max-expansion-bytes`",
    }
}

impl BlockError for CollectionError {
    fn status_block(&self, _term: &Terminal) -> StatusBlock {
        let path = self.iteration_path();
        let body = if path.is_empty() {
            self.to_string()
        } else {
            format!("{self}\nat {path}")
        };
        self.remedy().apply(
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CollectionError", self.code()))
                .body(body),
        )
    }
}

/// A later body stage's failure at a site a `::map` / `::filter` body
/// repeated: the underlying error, unchanged, with the authored site and the
/// original items of the copy the site ran in.
///
/// Wrapping never changes what the failure is. Its message, diagnostic code,
/// and recoverability are `error`'s: recovery decisions read
/// [`MarkdownError::without_iteration`], and the error chain continues into
/// `error`. A failure inside a transcluded child that a repeated `::file`
/// included is wrapped once per enclosing document, outermost first.
#[derive(Debug)]
pub struct IterationFailure {
    /// The authored site in the loaded file, when the stage proved one.
    pub location: Option<Box<SourceRef>>,
    /// The original items of the copy, outermost first; never empty.
    pub iteration_path: IterationPath,
    /// The failure itself.
    pub error: Box<MarkdownError>,
}

impl std::fmt::Display for IterationFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for IterationFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error.as_ref())
    }
}

impl BlockError for IterationFailure {
    // The failure's own block keeps its remedy; the copy it ran in is context.
    fn status_block(&self, term: &Terminal) -> StatusBlock {
        use biscuit_terminal::components::prose::Prose;
        self.error.status_block(term).append_body_line(Prose::new(format!(
            "<dim>Iteration path:</dim> {}",
            Prose::escape_text(&self.iteration_path.to_string())
        )))
    }
}
