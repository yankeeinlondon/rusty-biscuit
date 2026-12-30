//! Findings collected across a document tree without stopping at the first.
//!
//! A *finding* is the shared [`Diagnostic`] record that `md --output json`,
//! DMLS, and Claudine already exchange. This module adds what a passive check
//! needs on top of it:
//!
//! - [`Trail`]: how a problem was reached, outermost first. A host (Claudine)
//!   pushes its own constructs as [`TrailFrame::Host`] frames, beside the
//!   transclusion and `::map` / `::filter` frames Darkmatter records.
//! - [`FindingSink`]: an ordered collector grouped by *subject* (a document
//!   for `md`, a task occurrence for Claudine), deduplicating equivalent
//!   findings and recording every check that could not run
//!   ([`NOT_CHECKED_CODE`]) instead of staying silent.
//! - [`FindingReport`]: the finished, ordered report, with severity counts,
//!   the data form, and the human rendering.
//! - [`presentation`]: the render-tree presentations of a report, the
//!   reference report's among them.
//! - [`reference`]: the builder of a confirmed missing-document finding over
//!   biscuit-file's detailed resolution.
//!
//! Severity belongs to the finding; a caller's blocking or exit policy reads
//! it and never changes it. See `darkmatter/docs/errors/message-standard.md`
//! for the four-part message standard every new finding follows.

mod construct;
mod identity;
mod positions;
pub mod presentation;
pub mod reference;
mod report;
mod sink;
mod trail;

pub use crate::markdown::compose::expression::diagnostics::{
    Diagnostic, DiagnosticDisplay, DiagnosticExcerpt, DiagnosticRelated, DiagnosticSource, ReferenceDetails, Severity,
};
pub use construct::{AuthoredConstruct, HostConstruct};
pub use identity::{
    Cause, EnclosingSlot, FindingIdentity, FindingKey, Occurrence, SectionKey, Slot, number_occurrences, number_rendered,
};
pub use positions::without_positions;
pub use presentation::{portable_file_destination, terminal_file_uri};
pub use presentation::{DiagnosticEntry, FindingPresentation, ReferencePresentation, ReferenceRecords, ReferenceReportVisibility, SourceExcerpt};
pub use report::{FindingCounts, FindingReport, HumanLayout, ReportEntry, launch_relative};
pub(crate) use report::finding_details;
pub use sink::{FindingId, FindingSink, Subject, SubjectId};
pub use trail::{Trail, TrailFrame};

/// A check that could not run for a subject, and why. Always `info`.
pub const NOT_CHECKED_CODE: &str = "dm.check.not_checked";

/// A document-valued host reference (a Claudine `prompt:`, `task:`,
/// `group:`, or `sequence:`) whose resolution confirmed no match.
pub const MISSING_DOCUMENT_CODE: &str = "dm.reference.missing_document";

/// A composed body that is proven empty.
pub const EMPTY_BODY_CODE: &str = "dm.compose.empty_body";

/// The codes this module's builders produce that only a host emits, with
/// what each reports. The others, which `md compose` emits too
/// ([`NOT_CHECKED_CODE`], [`EMPTY_BODY_CODE`]), are listed once, in
/// [`COMPOSE_DIAGNOSTIC_CODES`](crate::markdown::compose::policy::COMPOSE_DIAGNOSTIC_CODES).
pub const FINDING_CODES: &[(&str, &str)] =
    &[(MISSING_DOCUMENT_CODE, "a document reference whose target does not exist")];

/// The codes whose finding rows the report contract pins: each has a fixture
/// pair (a document producing the finding and a control producing none) and
/// its plain and JSON report snapshots, which `tests/l1/findings.rs` requires
/// of every entry. A new or changed report code is added here.
pub const REPORTED_FINDING_CODES: &[&str] = &[
    MISSING_DOCUMENT_CODE,
    simplified_schema::SCHEMA_UNKNOWN_KEY_CODE,
    simplified_schema::SCHEMA_REMOVED_KEY_CODE,
    simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE,
    EMPTY_BODY_CODE,
    NOT_CHECKED_CODE,
    crate::markdown::compose::report_diagnostics::UNCODED_WARNING_CODE,
    crate::markdown::schemas::slots::codes::SLOT_NETWORK_DENIED_CODE,
    crate::markdown::compose::report_diagnostics::TRANSCLUSION_FAILURE_CODE,
    crate::markdown::compose::report_diagnostics::TRANSCLUSION_REMOTE_NEEDS_APPROVAL_CODE,
    crate::markdown::compose::report_diagnostics::PENDING_SECTION_TARGET_CODE,
];

/// Why a composed body is empty, as far as the producer has proven.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EmptyBodyCause {
    /// The document has no body at all (a YAML sequence file, or Markdown
    /// with nothing after its frontmatter).
    AuthoredEmpty,
    /// The authored body holds only whitespace.
    Whitespace,
    /// Every block of the body was excluded by a condition that evaluated
    /// false, and nothing outside those blocks had content.
    ExcludedBlocks {
        /// The excluded blocks, in document order.
        blocks: Vec<ExcludedBlock>,
    },
    /// Composition produced no visible text, with no narrower cause proven.
    /// An authored section can contribute even when the authored body is empty.
    EmptyRendered,
}

/// A `::block` whose `when=` condition evaluated false.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ExcludedBlock {
    /// The one-based line of the `::block` directive: in the document's file
    /// when the body's map proves it, otherwise in the composed body.
    pub line: usize,
    /// The directive's character column when the loaded file proves both
    /// coordinates. A body-relative line has no authored column.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authored_column: Option<usize>,
    /// The condition as written.
    pub condition: String,
    /// The directive's authored line with its loaded file retained around
    /// it, when the body's map proved [`Self::authored_column`]. Never
    /// serialized.
    #[serde(skip)]
    pub excerpt: Option<DiagnosticExcerpt>,
}

impl EmptyBodyCause {
    /// The `body/empty` user-event detail: the cause as a token and, for
    /// excluded blocks, each block's line and condition.
    pub fn event_detail(&self) -> serde_json::Value {
        match self {
            Self::AuthoredEmpty => serde_json::json!({"reason": "authored_empty"}),
            Self::Whitespace => serde_json::json!({"reason": "whitespace"}),
            Self::ExcludedBlocks { blocks } => serde_json::json!({"reason": "excluded_blocks", "blocks": blocks}),
            Self::EmptyRendered => serde_json::json!({"reason": "empty_rendered"}),
        }
    }

    /// The cause of an empty `rendered` body composed from `authored`, or
    /// `None` when `rendered` has visible content.
    ///
    /// Visible content is judged after embedded render metadata is
    /// stripped, the same predicate Claudine's launch uses.
    pub fn classify(authored: &str, rendered: &str) -> Option<Self> {
        Self::classify_result(authored, rendered, false, &[])
    }

    /// [`Self::classify`] using the report from the composition of `rendered`.
    /// Use [`Self::ExcludedBlocks`] only when the exclusions account for the
    /// entire body, including any prologue or epilogue contributions.
    pub fn classify_composed(authored: &str, rendered: &str, report: &crate::markdown::compose::ComposeReport) -> Option<Self> {
        let excluded = if report.all_body_blocks_excluded { report.excluded_blocks.as_slice() } else { &[] };
        Self::classify_result(authored, rendered, report.has_body_sections, excluded)
    }

    fn classify_result(authored: &str, rendered: &str, has_body_sections: bool, excluded: &[ExcludedBlock]) -> Option<Self> {
        if !crate::markdown::render_tree::embedded::without_embedded_metadata(rendered).trim().is_empty() {
            return None;
        }
        Some(if has_body_sections {
            Self::EmptyRendered
        } else if authored.is_empty() {
            Self::AuthoredEmpty
        } else if authored.trim().is_empty() {
            Self::Whitespace
        } else if !excluded.is_empty() {
            Self::ExcludedBlocks { blocks: excluded.to_vec() }
        } else {
            Self::EmptyRendered
        })
    }

    /// The authored line at [`Self::authored_position`], captured from the
    /// text that proved it.
    pub fn authored_excerpt(&self) -> Option<&DiagnosticExcerpt> {
        let Self::ExcludedBlocks { blocks } = self else {
            return None;
        };
        blocks.first().filter(|first| first.authored_column.is_some())?.excerpt.as_ref()
    }

    /// The first excluded block's file coordinates when they are proven.
    pub fn authored_position(&self) -> Option<(usize, usize)> {
        let Self::ExcludedBlocks { blocks } = self else {
            return None;
        };
        let first = blocks.first()?;
        Some((first.line, first.authored_column?))
    }

    /// The cause in the author's terms, completing "the body …".
    pub fn phrase(&self) -> String {
        match self {
            Self::AuthoredEmpty => "has no body".to_string(),
            Self::Whitespace => "contains only whitespace".to_string(),
            Self::ExcludedBlocks { blocks } => {
                let conditions: Vec<String> = blocks.iter().map(|block| format!("`{}`", block.condition)).collect();
                format!("rendered to nothing: every block was left out because its condition was false: {}", conditions.join(", "))
            }
            Self::EmptyRendered => "rendered to nothing".to_string(),
        }
    }

    /// The next step for this cause, in the `construct` whose body composed
    /// empty: [`AuthoredConstruct::Body`] for a document `md` composes, a
    /// host's field (Claudine's prompt file) for a document a host composes
    /// for it. A host that composes inline text words its own remedy.
    pub fn hint(&self, construct: AuthoredConstruct) -> String {
        match (self, construct) {
            (Self::AuthoredEmpty | Self::Whitespace, AuthoredConstruct::Host(host)) => {
                format!("add text after the frontmatter of the {}", host.noun)
            }
            (Self::AuthoredEmpty | Self::Whitespace, _) => "add text after the frontmatter".to_string(),
            (Self::ExcludedBlocks { .. }, _) => {
                "pass the values those conditions read, or add body content outside the conditional blocks".to_string()
            }
            (Self::EmptyRendered, _) => "add text to the body, `prologue:`, or `epilogue:`".to_string(),
        }
    }
}
