//! Reference validation engine.
//!
//! Validates references found in markdown documents:
//! - Local path existence
//! - URL syntax
//! - Remote URL reachability (opt-in)
//! - Fragment target resolution (opt-in)

use std::time::Duration;

use serde::Serialize;
use tracing::{debug, info, instrument, trace};

use std::collections::HashMap;
use std::path::PathBuf;

use super::errors::{ReferenceError, ReferenceGraphMismatchError};
use super::provenance::{
    DependencyMismatchKind, ReferenceDocumentIdentity, ReferenceGraphMismatch, ReferenceGraphMode,
};
use super::snapshot::heading_slug_key;
use super::types::{
    ReferenceGraph, ReferenceGraphOptions, ReferenceKind, ReferenceOrigin, ReferenceRecord,
    ReferenceReportDocument, ReferenceTarget, ReferenceTrailStep,
};
use crate::markdown::Markdown;
use crate::markdown::compose::{ComposeSource, ReferenceGraphOptionsIdentity};
use crate::user_events::{EventDisposition, EventFacts, EventOrigin, EventSeverity};

pub use super::report::{ReferenceReportVisibility, ValidationReportData, ValidationReportView};

/// Per-run memoization of prepared heading slugs, keyed by canonical target
/// path (Finding 18).
///
/// Fragment validation prepares (InlinePre-composes) and extracts headings from
/// the same document once per `path#fragment` reference and once per graph node.
/// Graph descendants are seeded from the graph's build-time heading snapshot;
/// every other entry is produced from a fresh on-disk `Markdown::try_from`, so
/// for those, keying by canonical path is byte-identical to recomputing. The
/// document root is deliberately never inserted here — it is composed from the
/// in-memory `Markdown` (which may carry `--set`/`--state` overrides a fresh
/// disk load would not), so a self-referential `path#fragment` still recomputes
/// from disk exactly as before.
type HeadingSlugCache = HashMap<PathBuf, Vec<String>>;

/// Options for reference validation.
#[derive(Clone)]
pub struct ReferenceValidationOptions {
    /// Graph options for reference extraction.
    pub graph: ReferenceGraphOptions,
    /// Whether to validate remote URLs via HTTP.
    pub validate_remote: bool,
    /// Timeout for remote URL validation.
    pub remote_timeout: Duration,
    /// Whether to validate fragment targets (`#section`).
    pub validate_fragments: bool,
    /// Stop on first error-severity issue.
    pub fail_fast: bool,
}

impl ReferenceValidationOptions {
    /// Creates validation options over the given graph options.
    pub fn with_graph(graph: ReferenceGraphOptions) -> Self {
        Self {
            graph,
            validate_remote: false,
            remote_timeout: Duration::from_secs(10),
            validate_fragments: false,
            fail_fast: false,
        }
    }
}

/// Report from reference validation.
#[derive(Debug, Clone, Default)]
pub struct ReferenceValidationReport {
    /// Total references scanned.
    pub references_scanned: usize,
    /// References that passed validation.
    pub references_valid: usize,
    /// Issues found.
    pub issues: Vec<ReferenceIssue>,
    /// Non-blocking warnings.
    pub warnings: Vec<String>,
    /// Every inclusion of every document the graph traversal visited, issues
    /// or not, depth-first in insertion order, root first. Not serialized.
    pub documents: Vec<ReferenceReportDocument>,
    /// Every reference the traversal reached, in composed order. Not
    /// serialized unless a report view asks for the listing.
    pub references: Vec<ReferenceRecord>,
    /// The schema triggers the validated documents' preparation skipped as
    /// invalid (`dm.schema.invalid_trigger`), once per trigger, in discovery
    /// order. Each transcluded child prepares in its own context, so a
    /// trigger only a child's schema roots hold is here too. Not serialized:
    /// a host delivers them as compose warnings.
    pub trigger_warnings: Vec<crate::markdown::compose::ComposeWarning>,
    /// The warnings the documents' preparation reported (an uncertain call,
    /// say), which composition reports again when it runs: for a host that
    /// refuses the document on this report and never composes it. Not
    /// serialized.
    pub earlier_warnings: Vec<crate::markdown::compose::ComposeWarning>,
}

impl Serialize for ReferenceValidationReport {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("ReferenceValidationReport", 5)?;
        state.serialize_field("valid", &self.is_valid())?;
        state.serialize_field("references_scanned", &self.references_scanned)?;
        state.serialize_field("references_valid", &self.references_valid)?;
        state.serialize_field("issues", &self.issues)?;
        state.serialize_field("warnings", &self.warnings)?;
        state.end()
    }
}

impl ReferenceValidationReport {
    /// Returns `true` if no error-severity issues were found.
    pub fn is_valid(&self) -> bool {
        !self
            .issues
            .iter()
            .any(|i| i.severity == ReferenceSeverity::Error)
    }

    /// Returns the count of error-severity issues.
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == ReferenceSeverity::Error)
            .count()
    }

    /// The number of distinct documents the traversal visited, whatever the
    /// number of times each was included.
    pub fn document_count(&self) -> usize {
        let mut seen: Vec<&ComposeSource> = Vec::new();
        for document in &self.documents {
            if !seen.contains(&&document.source) {
                seen.push(&document.source);
            }
        }
        seen.len()
    }
}

/// A single validation issue.
#[derive(Debug, Clone)]
pub struct ReferenceIssue {
    /// Issue classification code.
    pub code: ReferenceIssueCode,
    /// Human-readable message.
    pub message: String,
    /// Severity level.
    pub severity: ReferenceSeverity,
    /// Semantic kind of the reference (hyperlink, image, transclusion, etc.).
    pub kind: ReferenceKind,
    /// The raw reference target string for display (e.g., `"./foo.md"`, `"https://example.com"`).
    pub reference_display: String,
    /// ID of the reference that triggered this issue.
    pub reference_id: String,
    /// Where the reference was found.
    pub origin: ReferenceOrigin,
    /// The inclusion path from the validated root to this reference's
    /// document, outermost first.
    pub included_via: Vec<ReferenceTrailStep>,
    /// What the reason phrase does not already say: a URL parser's error, or a
    /// remote status or timeout.
    pub detail: Option<String>,
    /// The file-reference failure class of a target that failed to resolve,
    /// when the issue reports one; see [`resolution_failure`](Self::resolution_failure).
    pub failure: Option<biscuit_file::ResolutionFailure>,
    /// The resolver's evidence for a [`ReferenceIssueCode::MissingLocalTarget`]
    /// (the directory it resolved against, every candidate it probed), from
    /// which its record names the resolved path and the file to create.
    /// `None` for every other issue. Not serialized.
    pub resolution: Option<std::sync::Arc<biscuit_file::DetailedResolution>>,
    /// Who supplied the `prologue:`/`epilogue:` value the issue is about,
    /// when the document did not write it (a phrase completing "the value
    /// came from …"); the issue then has no position in the document.
    /// `None` for every other issue. Not serialized.
    pub supplier: Option<String>,
    /// Shared classified occurrence; excluded from the legacy wire record.
    pub event: crate::user_events::catalog::EventAttachment,
    /// The typed failure loading a fragment target, retained without parsing its text.
    pub target_error: Option<std::sync::Arc<crate::markdown::MarkdownError>>,
}

impl ReferenceIssue {
    /// The file-reference failure class behind this issue, when it has one.
    ///
    /// A [`ReferenceIssueCode::MissingLocalTarget`] is a local path that
    /// resolved through its file reference to no file, so it is
    /// [`ResolutionFailure::NoMatch`](biscuit_file::ResolutionFailure::NoMatch).
    /// A link or image target whose resolution failed carries its class in
    /// [`failure`](Self::failure); an inclusion's resolution error is not an
    /// issue: validation returns it as a
    /// [`ReferenceError`](super::ReferenceError), which carries its own class.
    pub fn resolution_failure(&self) -> Option<biscuit_file::ResolutionFailure> {
        self.failure.or(match self.code {
            ReferenceIssueCode::MissingLocalTarget => Some(biscuit_file::ResolutionFailure::NoMatch),
            _ => None,
        })
    }

    /// Whether this issue was raised for `record` in the inclusion `trail`.
    ///
    /// A reference id and trail do not identify one reference: the copies a
    /// `::map` or `::filter` repeats from one directive line share both, and
    /// differ only in their targets. The target comparison follows how
    /// validation spells `reference_display`: the raw target, or only its path
    /// when the path itself is missing.
    /// An [`ReferenceIssueCode::EmptyTarget`] spells the whole construct
    /// instead, because its target says nothing.
    pub(crate) fn describes(&self, record: &ReferenceRecord, trail: &[ReferenceTrailStep]) -> bool {
        self.reference_id == record.id
            && self.included_via == trail
            && record.target.raw().is_none_or(|raw| {
                self.reference_display == raw
                    || self.reference_display == split_path_fragment(raw).0
                    || (self.code == ReferenceIssueCode::EmptyTarget && raw.trim().is_empty())
            })
    }

    /// Whether this issue is a well-formed target that names no file, the only
    /// failure a missing-target recovery (`missing-hyperlinks`,
    /// `missing-image-refs`, `missing-transclusions`) may cover.
    ///
    /// Decided by the failure class alone, never by reference kind or code: an
    /// invalid reference (`[x](@)`), an unreadable candidate (`failure: io`),
    /// a malformed URL, or an empty target is not a missing target.
    pub fn is_missing_target(&self) -> bool {
        self.resolution_failure() == Some(biscuit_file::ResolutionFailure::NoMatch)
    }

    /// Whether this is a warning a composition reports: a target that is
    /// missing or empty but does not fail the document unless denied.
    pub fn is_reported_warning(&self) -> bool {
        self.severity == ReferenceSeverity::Warning
            && matches!(self.code, ReferenceIssueCode::MissingLocalTarget | ReferenceIssueCode::EmptyTarget)
    }
}

impl Serialize for ReferenceIssue {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let authored = self.origin.authored.as_ref();
        let mut state = serializer.serialize_struct("ReferenceIssue", 11)?;
        state.serialize_field("code", &self.code)?;
        state.serialize_field("message", &self.message)?;
        state.serialize_field("severity", &self.severity)?;
        state.serialize_field("kind", &self.kind)?;
        state.serialize_field("reference", &self.reference_display)?;
        state.serialize_field("line", &authored.map(|location| location.line))?;
        state.serialize_field("column", &authored.map(|location| location.column))?;
        state.serialize_field("section", &self.origin.section)?;
        state.serialize_field("inserted", &authored.map(|location| location.inserted))?;
        state.serialize_field("source", &self.origin.source)?;
        state.serialize_field("included_via", &self.included_via)?;
        state.end()
    }
}

/// Classification codes for validation issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum ReferenceIssueCode {
    /// Local file target does not exist.
    MissingLocalTarget,
    /// The target is empty, as in `[text]()`.
    EmptyTarget,
    /// URL is syntactically invalid.
    InvalidUrl,
    /// Remote URL returned an error or timed out.
    RemoteUnreachable,
    /// Remote validation was not performed (disabled).
    ///
    /// Emitted when `validate_remote` is false and a remote reference
    /// cannot be verified.
    RemoteDisallowed,
    /// Source context needed but not available.
    MissingSourceContext,
    /// Non-HTTP/HTTPS scheme.
    UnsupportedScheme,
    /// A link or image target is not a file reference that can resolve: its
    /// syntax is invalid (`[x](@)`) or a context anchor it needs is absent.
    InvalidReference,
    /// Fragment target not found in document headings.
    MissingFragmentTarget,
    /// The target exists but cannot be read as Markdown (unreadable, or its
    /// frontmatter does not parse), so a fragment naming it cannot be checked.
    UnreadableTarget,
    /// HTML tag is malformed (e.g., missing required attributes).
    ///
    /// Reserved for future use with structured HTML validation.
    MalformedHtmlTag,
    /// CSS `@import` is malformed.
    ///
    /// Reserved for future use when CSS parsing is upgraded to `cssparser`.
    MalformedCssImport,
    /// Meta tag is malformed.
    ///
    /// Reserved for future use with structured meta tag validation.
    MalformedMetaTag,
}

impl ReferenceIssueCode {
    /// The variant as the snake_case token a user-event `reason` carries.
    pub fn token(self) -> &'static str {
        match self {
            Self::MissingLocalTarget => "missing_local_target",
            Self::EmptyTarget => "empty_target",
            Self::InvalidUrl => "invalid_url",
            Self::RemoteUnreachable => "remote_unreachable",
            Self::RemoteDisallowed => "remote_disallowed",
            Self::MissingSourceContext => "missing_source_context",
            Self::UnsupportedScheme => "unsupported_scheme",
            Self::InvalidReference => "invalid_reference",
            Self::MissingFragmentTarget => "missing_fragment_target",
            Self::UnreadableTarget => "unreadable_target",
            Self::MalformedHtmlTag => "malformed_html_tag",
            Self::MalformedCssImport => "malformed_css_import",
            Self::MalformedMetaTag => "malformed_meta_tag",
        }
    }

    /// The issue in words, one plain phrase per code.
    pub fn reason_phrase(self) -> &'static str {
        match self {
            Self::MissingLocalTarget => "file not found",
            Self::EmptyTarget => "no target",
            Self::MissingFragmentTarget => "no matching heading",
            Self::UnreadableTarget => "unreadable target",
            Self::InvalidReference => "invalid file reference",
            Self::InvalidUrl => "malformed URL",
            Self::RemoteUnreachable => "unreachable",
            Self::UnsupportedScheme => "unsupported scheme",
            Self::MissingSourceContext => "no document context",
            Self::RemoteDisallowed => "remote check disabled",
            Self::MalformedHtmlTag => "malformed HTML tag",
            Self::MalformedCssImport => "malformed CSS import",
            Self::MalformedMetaTag => "malformed meta tag",
        }
    }
}

/// Severity levels for validation issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceSeverity {
    /// Must be fixed.
    Error,
    /// Should be addressed.
    Warning,
    /// Informational.
    Info,
}

/// Run validation on a markdown document's references.
///
/// Builds the reference graph once and validates that fresh snapshot directly:
/// the graph is constructed from this `Markdown` and these options in this
/// same operation, so no compatibility check runs before validation.
#[instrument(skip_all)]
pub(crate) fn validate(
    md: &Markdown,
    options: &ReferenceValidationOptions,
) -> Result<ReferenceValidationReport, ReferenceError> {
    // Keep the build and the fresh-seam call visibly adjacent: any
    // caller-controlled handoff inserted between them would break the
    // freshness invariant `validate_fresh_graph` relies on.
    // One admitted root for the build and the validation, so the fresh
    // graph's provenance and root context are the ones validated.
    let admitted = options.graph.compose.admitted_document(md);
    let md = admitted.as_ref();
    // A dry run's validation reads its fragment targets and headings through
    // the observation its graph and composition share.
    let _shared_reads = options.graph.compose.options().passive_session().map(|session| {
        simplified_schema::resolve::buffers::enter_shared_reads(session.observations().local_reads().clone())
    });
    let graph = super::graph::build_reference_graph(md, &options.graph).map_err(|error| {
        match error {
            crate::markdown::MarkdownError::Reference(source) => *source,
            other => ReferenceError::Compose(Box::new(other)),
        }
    })?;
    validate_fresh_graph(md, options, &graph).inspect_err(|_| {
        options.graph.compose.options().preflight_failure_warnings.record(graph.earlier_warnings().to_vec());
    })
}

/// Run validation against a caller-supplied, already-built reference graph
/// (Finding 18).
///
/// Checked prebuilt seam: callers that already hold a `ReferenceGraph` (e.g.
/// `md graph --validate`, which builds one to render the tree) pass it
/// straight through instead of paying a second `build_reference_graph`. The
/// graph's provenance is verified against this call's inputs before
/// flattening, so a stale or mispaired prebuilt graph is rejected rather than
/// producing a misleading report. Graphs built by the current operation
/// itself skip that check via [`validate_fresh_graph`].
#[instrument(skip_all)]
pub(crate) fn validate_with_graph(
    md: &Markdown,
    options: &ReferenceValidationOptions,
    graph: &ReferenceGraph,
) -> Result<ReferenceValidationReport, ReferenceError> {
    info!("validate: starting reference validation");

    // A caller-supplied graph must still match the document, graph options,
    // and every local descendant before any report data is produced. The
    // document is admitted as the graph build admitted it.
    let admitted = options.graph.compose.admitted_document(md);
    let md = admitted.as_ref();
    verify_graph_compatibility(md, options, graph)?;

    validate_graph_contents(md, options, graph)
}

/// `options` with their request rooted at `md`'s own source, as the graph
/// build roots it, so the root's checkout and the validators' root context
/// are the ones the graph was built with.
fn rooted(md: &Markdown, options: &ReferenceValidationOptions) -> ReferenceValidationOptions {
    let mut rooted = options.clone();
    rooted.graph.compose = rooted.graph.compose.with_root_source(&md.source().clone().unwrap_or(ComposeSource::Unknown));
    rooted
}

/// Validate a graph the current operation just built, skipping the
/// compatibility check.
///
/// Fresh seam for internally built graphs. The freshness precondition is that
/// all of the following hold:
///
/// - `graph` was returned by [`super::graph::build_reference_graph`] (or
///   `Markdown::reference_graph`) in this operation;
/// - the same `Markdown` value is passed here;
/// - `options.graph` is the same [`ReferenceGraphOptions`] used for the build,
///   or a clone-stable clone of it; and
/// - no caller-controlled work occurred between building and validating.
///
/// Any path that accepts a graph from its caller, stores it for later, or
/// otherwise cannot prove every condition MUST use [`validate_with_graph`]
/// and pay the full compatibility check.
#[instrument(skip_all)]
pub(super) fn validate_fresh_graph(
    md: &Markdown,
    options: &ReferenceValidationOptions,
    graph: &ReferenceGraph,
) -> Result<ReferenceValidationReport, ReferenceError> {
    info!("validate: starting reference validation");
    validate_graph_contents(md, options, graph)
}

/// Shared validation engine after the caller has established graph freshness.
fn validate_graph_contents(
    md: &Markdown,
    options: &ReferenceValidationOptions,
    graph: &ReferenceGraph,
) -> Result<ReferenceValidationReport, ReferenceError> {
    // Every caller's root is admitted here, as the graph build admitted it:
    // a source-less buffer whose path is only on the request would otherwise
    // prepare its root headings (schema roots, bare `$schema`) without a file.
    let admitted = options.graph.compose.admitted_document(md);
    let md = admitted.as_ref();
    let options = &rooted(md, options);
    let root_source = graph.root().source.clone();
    let occurrences = super::graph::flatten_occurrences(graph);

    let mut report = ReferenceValidationReport {
        references_scanned: occurrences.records.len(),
        documents: occurrences.documents.clone(),
        references: occurrences.records.iter().map(|(record, _)| record.clone()).collect(),
        trigger_warnings: graph.trigger_warnings().to_vec(),
        earlier_warnings: graph.earlier_warnings().to_vec(),
        ..Default::default()
    };

    debug!(
        ref_count = report.references_scanned,
        "validate: references collected"
    );

    // Prepared-heading slugs are memoized per canonical target path for the
    // whole run so fragment validation composes each referenced document once.
    let mut heading_cache: HeadingSlugCache = HashMap::new();

    // Collect headings for fragment validation from the composed document.
    // Reuses the already-built graph (no second build) and shares the slug
    // cache with per-reference cross-doc fragment validation below.
    let headings = if options.validate_fragments {
        Some(collect_composed_heading_slugs(
            md,
            &options.graph,
            graph,
            &mut heading_cache,
        ))
    } else {
        None
    };

    let first_local_issue = report.issues.len();
    for (record, occurrence) in &occurrences.records {
        let trail = occurrences.documents[*occurrence].included_via.as_slice();
        // Use the reference's own origin source for validation (rec #5),
        // not the root document source. This ensures child references
        // are validated relative to their own file location.
        let ref_source = &record.origin.source;

        if names_no_target(record) {
            report.references_valid += 1;
            continue;
        }
        match admit_url_inclusion(record) {
            Ok(()) => {}
            // A reference check running ahead of composition leaves the
            // refusal to it, as the graph leaves a refused Markdown child.
            Err(_) if options.graph.compose.defer_inclusion_parse_failures => {
                report.references_valid += 1;
                continue;
            }
            Err(error) => return Err(error),
        }
        // Composition's selector refused every alternative of a required
        // `::toc-linking` chain: that verdict stands, whether the first
        // alternative looks like a URL, a fragment, or a path.
        if matches!(ref_source, ComposeSource::File(_))
            && record.attributes.contains_key(super::graph::TOC_UNRESOLVED_ATTRIBUTE)
        {
            report.issues.push(missing_local_target(record.target.raw().unwrap_or_default(), record, trail, None));
            if options.fail_fast && report.error_count() > 0 {
                return Ok(report);
            }
            continue;
        }

        match &record.target {
            ReferenceTarget::LocalPath { raw } => {
                let raw_str = raw.to_string_lossy();
                if raw_str.trim().is_empty() {
                    report.issues.push(empty_target(record, trail));
                    continue;
                }

                // A link's `#…` names a heading of its file (`./other.md#section`);
                // an inclusion's is part of the one filename it opens.
                let (path_part, fragment) = if record.kind == ReferenceKind::Transclusion {
                    (raw_str.to_string(), None)
                } else {
                    split_path_fragment(&raw_str)
                };
                let resolved_path = validate_local_path(
                    &path_part,
                    ref_source,
                    record,
                    trail,
                    &mut report,
                    &options.graph,
                    &root_source,
                )?;
                if let Some(path) = &resolved_path {
                    match admit_code_inclusion(record, path, &options.graph) {
                        Ok(()) => {}
                        Err(_) if options.graph.compose.defer_inclusion_parse_failures => {}
                        Err(error) => return Err(error),
                    }
                }

                // Validate fragment if enabled and path exists
                if options.validate_fragments
                    && let Some(ref frag) = fragment
                {
                    if resolved_path.is_some()
                        && let Some(raw_slugs) = graph.prepared_headings().toc_slugs_for(record)
                    {
                        // A generated `::toc-linking` anchor names a raw
                        // heading of its target, as composition linked it.
                        if !raw_slugs.contains(&frag.to_lowercase()) {
                            report.issues.push(missing_cross_doc_fragment(&path_part, frag, record, trail));
                        }
                    } else {
                        validate_cross_doc_fragment(
                            resolved_path.as_deref(),
                            &path_part,
                            frag,
                            ref_source,
                            record,
                            trail,
                            &mut report,
                            &options.graph,
                            &mut heading_cache,
                        );
                    }
                }

                if options.fail_fast && report.error_count() > 0 {
                    return Ok(report);
                }
            }
            ReferenceTarget::RemoteUrl { raw } => {
                let normalized = normalize_remote_url(raw, &record.origin.source);
                if let Err(e) = url::Url::parse(&normalized) {
                    report.issues.push(ReferenceIssue {
                        code: ReferenceIssueCode::InvalidUrl,
                        message: format!("Invalid URL: {e}"),
                        severity: ReferenceSeverity::Error,
                        kind: record.kind,
                        reference_display: raw.clone(),
                        reference_id: record.id.clone(),
                        origin: record.origin.clone(),
                        included_via: trail.to_vec(),
                        detail: Some(e.to_string()),
                        failure: None,
                        supplier: None,
                        resolution: None,
                        event: Default::default(),
                        target_error: None,
                    });
                } else if options.validate_remote {
                    // Remote validation will be done in a batch below
                    report.references_valid += 1;
                } else {
                    report.references_valid += 1;
                    report
                        .warnings
                        .push(format!("Remote URL not verified: {raw}"));
                }
                if options.fail_fast && report.error_count() > 0 {
                    return Ok(report);
                }
            }
            ReferenceTarget::Fragment { raw } => {
                if options.validate_fragments {
                    if let Some(ref heading_set) = headings {
                        let slug = &raw[1..]; // Strip leading '#'
                        if !heading_set.contains(&slug.to_lowercase()) {
                            report.issues.push(ReferenceIssue {
                                code: ReferenceIssueCode::MissingFragmentTarget,
                                message: format!("Fragment target not found: {raw}"),
                                severity: ReferenceSeverity::Error,
                                kind: record.kind,
                                reference_display: raw.clone(),
                                reference_id: record.id.clone(),
                                origin: record.origin.clone(),
                                included_via: trail.to_vec(),
                detail: None,
                failure: None,
                supplier: None,
                resolution: None,
                event: Default::default(),
                target_error: None,
                            });
                        } else {
                            report.references_valid += 1;
                        }
                    } else {
                        report.references_valid += 1;
                    }
                } else {
                    report.references_valid += 1;
                }
                if options.fail_fast && report.error_count() > 0 {
                    return Ok(report);
                }
            }
            ReferenceTarget::DataUri { .. } => {
                report.references_valid += 1;
            }
            ReferenceTarget::OtherScheme { scheme, raw } => {
                report.issues.push(ReferenceIssue {
                    code: ReferenceIssueCode::UnsupportedScheme,
                    message: format!("Unsupported scheme: {scheme}"),
                    severity: ReferenceSeverity::Info,
                    kind: record.kind,
                    reference_display: raw.clone(),
                    reference_id: record.id.clone(),
                    origin: record.origin.clone(),
                    included_via: trail.to_vec(),
                detail: None,
                failure: None,
                supplier: None,
                resolution: None,
                event: Default::default(),
                target_error: None,
                });
                report.references_valid += 1;
            }
            ReferenceTarget::Inline => {
                report.references_valid += 1;
            }
        }
    }
    name_suppliers(&mut report.issues[first_local_issue..], &occurrences.records);

    // Remote URL validation (batch, async)
    if options.validate_remote {
        let (remote_refs, remote_trails): (Vec<_>, Vec<_>) = occurrences
            .records
            .iter()
            .filter(|(record, _)| {
                // A `::url` target its directive refuses is never requested,
                // even when the check leaves the refusal to composition.
                matches!(&record.target, ReferenceTarget::RemoteUrl { .. })
                    && !names_no_target(record)
                    && admit_url_inclusion(record).is_ok()
            })
            .map(|(record, occurrence)| (record, &occurrences.documents[*occurrence].included_via))
            .unzip();

        if !remote_refs.is_empty() {
            let results = validate_remote_urls(&remote_refs, options.remote_timeout);
            for ((record, trail), result) in remote_refs.iter().zip(remote_trails).zip(results) {
                match result {
                    RemoteResult::Ok => {}
                    RemoteResult::Error { message, detail, facts } => {
                        let raw = match &record.target {
                            ReferenceTarget::RemoteUrl { raw } => raw.clone(),
                            _ => String::new(),
                        };
                        // Undo the valid count added above
                        report.references_valid = report.references_valid.saturating_sub(1);
                        let event = crate::user_events::catalog::EventAttachment::default();
                        event.defer(*facts);
                        report.issues.push(ReferenceIssue {
                            code: ReferenceIssueCode::RemoteUnreachable,
                            message,
                            severity: ReferenceSeverity::Error,
                            kind: record.kind,
                            reference_display: raw,
                            reference_id: record.id.clone(),
                            origin: record.origin.clone(),
                            included_via: trail.clone(),
                            detail: Some(detail),
                            failure: None,
                            supplier: None,
                            resolution: None,
                            event,
                            target_error: None,
                        });
                    }
                }
            }
        }
    }

    Ok(report)
}

/// Whether `record` names nothing validation checks, whatever its target
/// looks like: a `::file-links` glob or `--dir` listing (composition's
/// discovery judges it), or a `::toc-linking` chain that ends in `false` and
/// found no file (composition omits it). Decided before any target-kind
/// check and before the remote request batch, so no such record is reported
/// or requested.
fn names_no_target(record: &ReferenceRecord) -> bool {
    record.origin.syntax == super::types::ReferenceSyntax::DirectiveFileLinks
        || record.attributes.contains_key(super::graph::TOC_SUPPRESSED_ATTRIBUTE)
}

/// Composition's admission of a `::url` record's target: its file reference
/// must parse and it must be an absolute URL
/// ([`admit_url_target`](crate::markdown::compose::transclusion::admit_url_target)).
/// A refused target is composition's typed error at the directive, decided
/// before the hyperlink branches and the remote request batch, so a relative
/// path, fragment, or scheme-relative address is never resolved as a file or
/// requested. Any other record is admitted.
fn admit_url_inclusion(record: &ReferenceRecord) -> Result<(), ReferenceError> {
    if record.origin.syntax != super::types::ReferenceSyntax::DirectiveUrl {
        return Ok(());
    }
    let raw = record.target.raw().unwrap_or_default();
    biscuit_file::FileReference::new(raw)
        .map_err(crate::markdown::compose::TransclusionError::from)
        .and_then(|_| crate::markdown::compose::transclusion::admit_url_target(raw))
        .map(drop)
        .map_err(|error| ReferenceError::Compose(Box::new(error.at_inclusion(inclusion_site(record)).into())))
}

/// Composition's admission of `path`, the existing file a `::code` record
/// resolved to ([`admit_local_target`](crate::markdown::compose::transclusion::admit_local_target)):
/// refused, at the directive, when the request disallows local code sources.
/// Nothing is read or decoded. Any other record is admitted; a `::file`,
/// `prologue`, or `epilogue` child was admitted where the graph followed it.
fn admit_code_inclusion(
    record: &ReferenceRecord,
    path: &std::path::Path,
    graph_options: &ReferenceGraphOptions,
) -> Result<(), ReferenceError> {
    if record.origin.syntax != super::types::ReferenceSyntax::DirectiveCode {
        return Ok(());
    }
    let canonical = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf());
    crate::markdown::compose::transclusion::admit_local_target(
        crate::markdown::compose::transclusion::DirectiveKind::Code,
        &canonical,
        &graph_options.compose.transclusion_options(),
    )
    .map_err(|error| ReferenceError::Compose(Box::new(error.at_inclusion(inclusion_site(record)).into())))
}

/// Verifies a prebuilt graph is compatible with a validation request.
///
/// Runs before flattening. First compares the four build dimensions
/// (document → source → mode → options) recorded in the graph's provenance
/// against the live request, then re-reads every visited local descendant from
/// the authoritative filesystem to confirm none changed, went missing, or
/// became unreadable since the graph was built.
///
/// ## Errors
///
/// Returns [`ReferenceError::ReferenceGraphMismatch`] on the first differing
/// dimension or descendant.
fn verify_graph_compatibility(
    md: &Markdown,
    options: &ReferenceValidationOptions,
    graph: &ReferenceGraph,
) -> Result<(), ReferenceError> {
    // Request-side identity comes entirely from this call's own inputs: `md`
    // supplies live document + source identity, and the compared options are the
    // `ReferenceGraphOptions` nested in the validation request — the other
    // `ReferenceValidationOptions` fields do not participate in graph identity.
    let request_document = ReferenceDocumentIdentity::capture(md);
    let request_source = md.source().clone();
    let effective_source = request_source.clone().unwrap_or(ComposeSource::Unknown);
    let request_compose = options.graph.compose.clone().with_root_source(&effective_source);
    let request_options = ReferenceGraphOptionsIdentity::capture(&request_compose);

    graph
        .provenance()
        .check(
            &request_document,
            &request_source,
            ReferenceGraphMode::Full,
            &request_options,
        )
        .map_err(|reason| {
            ReferenceError::ReferenceGraphMismatch(ReferenceGraphMismatchError::new(reason))
        })?;

    verify_descendants(graph)
}

/// Re-verifies every recorded local descendant against the filesystem.
///
/// The dependency manifest already holds one entry per unique visited local
/// child, so each child is read and hashed at most once. Each read goes
/// straight to disk (one fresh open), bypassing the graph-building
/// runtime and its run-local cache, so stale cached
/// content cannot mask an on-disk edit. Content identity (not mtime/size/inode)
/// is authoritative.
///
/// ## Errors
///
/// Returns [`ReferenceError::ReferenceGraphMismatch`] for the first descendant
/// that changed, is missing, or is unreadable.
fn verify_descendants(graph: &ReferenceGraph) -> Result<(), ReferenceError> {
    for entry in graph.provenance().dependencies().documents() {
        // Only local file children enter the manifest; skip anything else
        // defensively rather than treating it as a mismatch.
        let ComposeSource::File(path) = &entry.source else {
            continue;
        };

        // Opened afresh, never through a shared observation of local files.
        let current = simplified_schema::resolve::buffers::open_source(path)
            .map_err(crate::markdown::MarkdownError::from)
            .and_then(|source| Markdown::from_read_source(path, &source));
        match current {
            Ok(current_md) => {
                let current = ReferenceDocumentIdentity::capture(&current_md);
                if current != entry.document {
                    return Err(dependency_mismatch(
                        entry.source.clone(),
                        DependencyMismatchKind::Changed,
                    ));
                }
            }
            Err(_) => {
                // Distinguish a vanished child from one that exists but cannot
                // be read (e.g. replaced by a directory, or permission-denied),
                // using only cross-platform-deterministic signals.
                let kind = if path.exists() {
                    DependencyMismatchKind::Unreadable
                } else {
                    DependencyMismatchKind::Missing
                };
                return Err(dependency_mismatch(entry.source.clone(), kind));
            }
        }
    }
    Ok(())
}

/// Builds a dependency-mismatch reference error for a descendant.
fn dependency_mismatch(source: ComposeSource, kind: DependencyMismatchKind) -> ReferenceError {
    ReferenceError::ReferenceGraphMismatch(ReferenceGraphMismatchError::new(
        ReferenceGraphMismatch::Dependency { source, kind },
    ))
}

/// Validate a local file path reference.
///
/// Uses `biscuit_file::FileReference` for path resolution (rec #6),
/// supporting repo-root `@` paths and consistent semantics with compose.
fn validate_local_path(
    raw: &str,
    source: &ComposeSource,
    record: &ReferenceRecord,
    trail: &[ReferenceTrailStep],
    report: &mut ReferenceValidationReport,
    graph_options: &ReferenceGraphOptions,
    root_source: &ComposeSource,
) -> Result<Option<std::path::PathBuf>, ReferenceError> {
    trace!(raw = %raw, "validate: checking local path");
    match source {
        ComposeSource::File(_) => {
            let compose_options = match source {
                ComposeSource::File(path) if source != root_source => graph_options
                    .compose
                    .clone()
                    .with_accepted_source_file(path, None),
                ComposeSource::File(path) => graph_options.compose.clone().with_source_file(path),
                _ => unreachable!("file source matched above"),
            };
            let lookup = match super::lookup_local_target(raw, source, &compose_options) {
                Ok(lookup) => lookup,
                // A link or image target that is no usable file reference is
                // that one reference's issue, at its authored position.
                Err(ReferenceError::FileReference(error)) if record.kind != ReferenceKind::Transclusion => {
                    report.issues.push(invalid_local_target(raw, &error, record, trail));
                    return Ok(None);
                }
                Err(error) => return Err(super::at_inclusion(error, inclusion_site(record))),
            };
            match lookup {
                super::TargetLookup::Found(resolved) => {
                    report.references_valid += 1;
                    Ok(Some(resolved))
                }
                // A dry run's file the run creates before this point is not
                // read now; composition leaves what reads it unchecked.
                super::TargetLookup::Missing(Some(resolution))
                    if graph_options
                        .compose
                        .passive_session()
                        .is_some_and(|session| session.created_among(resolution.probed_paths()).is_some()) =>
                {
                    Ok(None)
                }
                super::TargetLookup::Missing(resolution) => {
                    report.issues.push(missing_local_target(raw, record, trail, resolution));
                    Ok(None)
                }
            }
        }
        ComposeSource::Unknown => {
            report.issues.push(ReferenceIssue {
                code: ReferenceIssueCode::MissingSourceContext,
                message: format!("Cannot validate local path without source context: {raw}"),
                severity: ReferenceSeverity::Warning,
                kind: record.kind,
                reference_display: raw.to_string(),
                reference_id: record.id.clone(),
                origin: record.origin.clone(),
                included_via: trail.to_vec(),
                detail: None,
                failure: None,
                supplier: None,
                resolution: None,
                event: Default::default(),
                target_error: None,
            });
            Ok(None)
        }
        ComposeSource::Url(_) => {
            report
                .warnings
                .push(format!("Local path in URL-sourced document: {raw}"));
            report.references_valid += 1;
            Ok(None)
        }
    }
}

/// Each issue about a section value a supplier wrote, which has no position
/// in the document, with its supplier named.
fn name_suppliers(issues: &mut [ReferenceIssue], records: &[(ReferenceRecord, usize)]) {
    for issue in issues {
        let supplier = records
            .iter()
            .find(|(record, _)| record.id == issue.reference_id && record.origin.source == issue.origin.source)
            .and_then(|(record, _)| record.attributes.get(super::graph::SUPPLIED_BY_ATTRIBUTE))
            .and_then(serde_json::Value::as_str);
        if let Some(supplier) = supplier {
            issue.message = format!("{} (the value came from {supplier})", issue.message);
            issue.supplier = Some(supplier.to_string());
        }
    }
}

/// Where the inclusion `record` was written, for its target's failure: its
/// file at its authored position. `None` for any other reference kind, whose
/// failure is not an inclusion's, and for a document with no file.
fn inclusion_site(record: &ReferenceRecord) -> Option<crate::markdown::compose::InclusionSite> {
    let ComposeSource::File(file) = &record.origin.source else {
        return None;
    };
    (record.kind == ReferenceKind::Transclusion).then(|| {
        let location = record.origin.authored.as_ref();
        let authored = location.map(|location| {
            crate::markdown::types::AuthoredSpan::proven(location.span.clone(), location.line, location.column)
        });
        // An inserted location names the construct that wrote the
        // reference, whose line is not the reference's own.
        let excerpt = location.filter(|location| !location.inserted).and_then(|location| {
            let (text, caret) = location.line_text.get()?;
            Some(crate::markdown::compose::expression::DiagnosticExcerpt::of_line(
                Some(file.clone()),
                text,
                location.line,
                Some(location.column),
                Some(caret),
            ))
        });
        crate::markdown::compose::InclusionSite::new(file.clone(), authored).with_excerpt(excerpt)
    })
}

/// The issue for `record`, whose local target `raw` names no file.
fn missing_local_target(
    raw: &str,
    record: &ReferenceRecord,
    trail: &[ReferenceTrailStep],
    resolution: Option<Box<biscuit_file::DetailedResolution>>,
) -> ReferenceIssue {
    // A link inside data (text an expression inserted) is content, not
    // authored structure: a missing target warns rather than failing.
    let in_data = record
        .attributes
        .get(super::graph::DATA_ORIGIN_ATTRIBUTE)
        .is_some_and(|origin| origin == "data");
    ReferenceIssue {
        code: ReferenceIssueCode::MissingLocalTarget,
        message: crate::markdown::errors::with_glob_hint(
            format!("Missing local target: {raw}"),
            biscuit_file::ResolutionFailure::NoMatch,
            raw,
        ),
        severity: if in_data { ReferenceSeverity::Warning } else { ReferenceSeverity::Error },
        kind: record.kind,
        reference_display: raw.to_string(),
        reference_id: record.id.clone(),
        origin: record.origin.clone(),
        included_via: trail.to_vec(),
        detail: None,
        failure: None,
        supplier: None,
        resolution: resolution.map(std::sync::Arc::from),
        event: Default::default(),
        target_error: None,
    }
}

/// The issue for `record`, a link or image whose local target `raw` failed
/// to resolve as a file reference with `error`: an unreadable candidate is
/// [`ReferenceIssueCode::UnreadableTarget`], and invalid syntax or a missing
/// context anchor [`ReferenceIssueCode::InvalidReference`]. The class is kept
/// in [`ReferenceIssue::failure`].
fn invalid_local_target(
    raw: &str,
    error: &biscuit_file::FileReferenceError,
    record: &ReferenceRecord,
    trail: &[ReferenceTrailStep],
) -> ReferenceIssue {
    let failure = error.resolution_failure();
    let code = match failure {
        biscuit_file::ResolutionFailure::Io => ReferenceIssueCode::UnreadableTarget,
        _ => ReferenceIssueCode::InvalidReference,
    };
    ReferenceIssue {
        code,
        message: format!("Cannot resolve local target {raw}: {error}"),
        severity: ReferenceSeverity::Error,
        kind: record.kind,
        reference_display: raw.to_string(),
        reference_id: record.id.clone(),
        origin: record.origin.clone(),
        included_via: trail.to_vec(),
        detail: Some(error.to_string()),
        failure: Some(failure),
        supplier: None,
        resolution: None,
        event: Default::default(),
        target_error: None,
    }
}

/// The issue for `record`, whose target is empty.
///
/// A hyperlink or image with no target still renders its text, so it only
/// warns (a caller's policy may deny it); any other construct has nothing to
/// load and is an error. The message quotes the construct, because its empty
/// target cannot identify it.
fn empty_target(record: &ReferenceRecord, trail: &[ReferenceTrailStep]) -> ReferenceIssue {
    use super::types::ReferenceSyntax;
    let text = |key: &str| record.attributes.get(key).and_then(|value| value.as_str()).unwrap_or_default();
    let construct = match record.origin.syntax {
        ReferenceSyntax::MarkdownLink => format!("[{}]()", text("display")),
        ReferenceSyntax::MarkdownImage => format!("![{}]()", text("alt")),
        ReferenceSyntax::HtmlAnchor => format!("<a href=\"\">{}</a>", text("display")),
        syntax => syntax.construct_phrase().trim_start_matches("in ").to_string(),
    };
    let (message, severity) = match record.kind {
        ReferenceKind::Hyperlink | ReferenceKind::Image => (
            format!(
                "{} `{construct}` has no target",
                record.origin.syntax.construct_phrase().trim_start_matches("in ")
            ),
            ReferenceSeverity::Warning,
        ),
        _ => (format!("`{construct}` has no target"), ReferenceSeverity::Error),
    };
    ReferenceIssue {
        code: ReferenceIssueCode::EmptyTarget,
        message,
        severity,
        kind: record.kind,
        reference_display: construct,
        reference_id: record.id.clone(),
        origin: record.origin.clone(),
        included_via: trail.to_vec(),
        detail: None,
        failure: None,
        supplier: None,
        resolution: None,
        event: Default::default(),
        target_error: None,
    }
}

// ── Fragment validation ─────────────────────────────────────────────

/// Collects heading slugs from prepared document content.
///
/// Runs InlinePre preparation (interpolation, page blocks, etc.) before
/// extracting headings, so fragment validation matches the actual headings
/// a reader would see after composition.
fn collect_prepared_heading_slugs(
    md: &Markdown,
    source: &ComposeSource,
    graph_options: &super::types::ReferenceGraphOptions,
) -> Vec<String> {
    // Prepare content with InlinePre to resolve interpolation, page blocks, etc.
    let content = match super::graph::prepare_content_for_validation(md, source, graph_options) {
        Ok(c) => c,
        Err(_) => md.content().to_string(),
    };

    // Parse headings from the prepared content
    let prepared_md = Markdown::new(&content);
    let toc = prepared_md.toc();
    toc.all_headings()
        .into_iter()
        .map(|h| h.slug.to_lowercase())
        .collect()
}

/// Collects heading slugs from the composed document (all graph nodes).
///
/// This provides the effective heading set after transclusion, so fragment
/// validation checks against the actual composed heading list. Each node's
/// headings come from prepared content (after InlinePre): the root from the
/// in-memory document, descendants from the graph's private build-time
/// heading snapshot rather than a disk reread — so a post-build heading edit
/// cannot leak into a fresh one-step report.
///
/// Takes the already-built `graph` (Finding 18 — no second
/// `build_reference_graph`) and shares `cache` with per-reference cross-doc
/// fragment validation so any document referenced both as a graph node and as
/// a `path#fragment` target composes only once per run.
fn collect_composed_heading_slugs(
    md: &Markdown,
    graph_options: &super::types::ReferenceGraphOptions,
    graph: &ReferenceGraph,
    cache: &mut HeadingSlugCache,
) -> Vec<String> {
    // The root as the graph admitted it, which `graph_options` are rooted at.
    let source = graph.root().source.clone();

    let mut all_slugs = Vec::new();

    // Collect headings from the root document (prepared). The root composes
    // from the in-memory `md`, which may carry overrides, so it is never
    // cached under its path key (see `HeadingSlugCache`).
    all_slugs.extend(collect_prepared_heading_slugs(md, &source, graph_options));

    // Collect headings from all child nodes from the build-time snapshot and
    // seed the run cache with them, so a `path#fragment` target naming a
    // graph descendant resolves to the same snapshot entry. The checked path
    // reaches this only after descendant verification has proven disk
    // content identical to the snapshot, so seeding is coherent for both
    // seams. Synthetic graphs built without a snapshot keep the disk-loading
    // fallback.
    for node in graph.nodes() {
        let ComposeSource::File(path) = &node.source else {
            continue;
        };
        if let Some(slugs) = graph.prepared_headings().slugs_for(path) {
            cache.insert(heading_slug_key(path), slugs.to_vec());
            all_slugs.extend(slugs.iter().cloned());
        } else if let Ok(child_md) = Markdown::try_from(path.as_path()) {
            all_slugs.extend(cached_prepared_heading_slugs(
                cache,
                &child_md,
                &node.source,
                path,
                graph_options,
            ));
        }
    }

    all_slugs
}

/// Returns prepared heading slugs for a disk-loaded document, memoized by
/// canonical path for the run (Finding 18). Shares its keying with the
/// graph-owned heading snapshot via [`heading_slug_key`].
fn cached_prepared_heading_slugs(
    cache: &mut HeadingSlugCache,
    md: &Markdown,
    source: &ComposeSource,
    path: &std::path::Path,
    graph_options: &super::types::ReferenceGraphOptions,
) -> Vec<String> {
    let key = heading_slug_key(path);
    if let Some(hit) = cache.get(&key) {
        return hit.clone();
    }
    let slugs = collect_prepared_heading_slugs(md, source, graph_options);
    cache.insert(key, slugs.clone());
    slugs
}

/// Validates a fragment reference against a cross-document target.
///
/// Resolves the target path using `biscuit_file::FileReference` (rec #6)
/// relative to the reference's own origin source (rec #5). Validates
/// against prepared headings (after InlinePre) rather than raw headings;
/// a reference generated by `::toc-linking` never reaches this, since its
/// anchors name raw headings (see `PreparedHeadingSnapshot::toc_slugs_for`).
#[allow(clippy::too_many_arguments)]
fn validate_cross_doc_fragment(
    target_path: Option<&std::path::Path>,
    path: &str,
    fragment: &str,
    source: &ComposeSource,
    record: &ReferenceRecord,
    trail: &[ReferenceTrailStep],
    report: &mut ReferenceValidationReport,
    graph_options: &super::types::ReferenceGraphOptions,
    cache: &mut HeadingSlugCache,
) {
    let ComposeSource::File(_) = source else {
        return;
    };
    let Some(target_path) = target_path else {
        return; // Missing file is already reported by validate_local_path
    };

    // Only validate fragments in markdown files
    let ext = target_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if !["md", "markdown", "mdx"].contains(&ext) {
        return;
    }

    // A dry run's file the run's initializer changes has other headings
    // by then: the fragment is not judged now.
    if graph_options.compose.passive_session().is_some_and(|session| session.initializer_changes(target_path).is_some()) {
        return;
    }
    // A target that resolved but cannot be loaded has no headings to check
    // the fragment against: reported, never passed. One that vanished since
    // it resolved is already reported missing.
    let target_md = match Markdown::try_from(target_path) {
        Ok(target_md) => target_md,
        Err(crate::markdown::MarkdownError::FileLoad(error)) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            report.issues.push(ReferenceIssue {
                code: ReferenceIssueCode::UnreadableTarget,
                message: format!("Cannot check '#{fragment}': {path} cannot be read: {error}"),
                severity: ReferenceSeverity::Error,
                kind: record.kind,
                reference_display: format!("{path}#{fragment}"),
                reference_id: record.id.clone(),
                origin: record.origin.clone(),
                included_via: trail.to_vec(),
                detail: None,
                failure: None,
                supplier: None,
                resolution: None,
                event: Default::default(),
                target_error: Some(std::sync::Arc::new(error)),
            });
            return;
        }
    };
    let target_source = ComposeSource::File(target_path.to_path_buf());
    let headings = cached_prepared_heading_slugs(cache, &target_md, &target_source, target_path, graph_options);
    let frag_lower = fragment.to_lowercase();
    if !headings.contains(&frag_lower) {
        report.issues.push(missing_cross_doc_fragment(path, fragment, record, trail));
    }
}

fn missing_cross_doc_fragment(
    path: &str,
    fragment: &str,
    record: &ReferenceRecord,
    trail: &[ReferenceTrailStep],
) -> ReferenceIssue {
    ReferenceIssue {
        code: ReferenceIssueCode::MissingFragmentTarget,
        message: format!("Fragment '#{fragment}' not found in {path}"),
        severity: ReferenceSeverity::Error,
        kind: record.kind,
        reference_display: format!("{path}#{fragment}"),
        reference_id: record.id.clone(),
        origin: record.origin.clone(),
        included_via: trail.to_vec(),
        detail: None,
        failure: None,
        supplier: None,
        resolution: None,
        event: Default::default(),
        target_error: None,
    }
}

/// Splits a path into (path, optional_fragment).
fn split_path_fragment(raw: &str) -> (String, Option<String>) {
    if let Some(idx) = raw.find('#') {
        let path = raw[..idx].to_string();
        let fragment = raw[idx + 1..].to_string();
        if path.is_empty() {
            (raw.to_string(), None) // Pure fragment, not a cross-doc ref
        } else {
            (path, Some(fragment))
        }
    } else {
        (raw.to_string(), None)
    }
}

/// Simple heading slug generation (matches common markdown anchor behavior).
#[cfg(test)]
fn slugify(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else if c == ' ' {
                '-'
            } else {
                ' ' // will be stripped
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("")
}

// ── Remote validation ───────────────────────────────────────────────

enum RemoteResult {
    Ok,
    Error {
        message: String,
        /// The status or timeout, as the report's detail line words it.
        detail: String,
        facts: Box<EventFacts>,
    },
}

/// Validates remote URLs via HTTP HEAD (falling back to GET on 405).
fn validate_remote_urls(records: &[&ReferenceRecord], timeout: Duration) -> Vec<RemoteResult> {
    use tokio::runtime::Handle;

    // Try to use the existing tokio runtime, or create a temporary one
    if let Ok(handle) = Handle::try_current() {
        // We're inside a tokio runtime, use block_in_place
        tokio::task::block_in_place(|| {
            handle.block_on(validate_remote_urls_async(records, timeout))
        })
    } else {
        // No runtime, create a temporary one
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(validate_remote_urls_async(records, timeout))
    }
}

async fn validate_remote_urls_async(
    records: &[&ReferenceRecord],
    timeout: Duration,
) -> Vec<RemoteResult> {
    debug!(
        url_count = records.len(),
        "validate: starting remote URL checks"
    );
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent("darkmatter-reference-validator/0.1")
        .build()
        .unwrap_or_default();

    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(10));

    let mut handles = Vec::new();
    for record in records {
        let url = match &record.target {
            ReferenceTarget::RemoteUrl { raw } => normalize_remote_url(raw, &record.origin.source),
            _ => continue,
        };

        let client = client.clone();
        let sem = semaphore.clone();

        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire().await.unwrap();
            validate_single_url(&client, &url, timeout).await
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        match handle.await {
            Ok(result) => results.push(result),
            Err(e) => results.push(RemoteResult::Error {
                message: format!("Task error: {e}"),
                detail: format!("check failed: {e}"),
                facts: remote_facts("internal/bug", serde_json::json!({ "invariant": "remote_check_task_failed", "operation": "remote_check" }), EventDisposition::Unrecoverable),
            }),
        }
    }

    results
}

async fn validate_single_url(client: &reqwest::Client, url: &str, timeout: Duration) -> RemoteResult {
    // Try HEAD first
    match client.head(url).send().await {
        Ok(resp) => {
            let status = resp.status();
            if status.is_success() || status.is_redirection() {
                return RemoteResult::Ok;
            }
            if status.as_u16() == 405 {
                // Method Not Allowed, fall back to GET
                return validate_with_get(client, url, timeout).await;
            }
            http_error(status, url)
        }
        Err(e) => {
            if e.is_timeout() {
                timeout_error(url, timeout)
            } else {
                // Fall back to GET on any HEAD error
                validate_with_get(client, url, timeout).await
            }
        }
    }
}

fn http_error(status: reqwest::StatusCode, url: &str) -> RemoteResult {
    RemoteResult::Error {
        message: format!("HTTP {status}: {url}"),
        detail: format!("server returned {}", status.as_u16()),
        facts: remote_facts("system/network/error-response", serde_json::json!({
            "reason": "http_status", "url": url, "status_code": status.as_u16(), "operation": "check",
        }), EventDisposition::Correctable),
    }
}

fn timeout_error(url: &str, timeout: Duration) -> RemoteResult {
    RemoteResult::Error {
        message: format!("Timeout: {url}"),
        detail: format!("timed out after {}s", timeout.as_secs()),
        facts: remote_facts("system/network/slow", serde_json::json!({
            "reason": "timeout", "url": url, "operation": "check",
            "timeout_ms": u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX),
        }), EventDisposition::Transient),
    }
}

async fn validate_with_get(client: &reqwest::Client, url: &str, timeout: Duration) -> RemoteResult {
    match client.get(url).send().await {
        Ok(resp) => {
            let status = resp.status();
            if status.is_success() || status.is_redirection() {
                RemoteResult::Ok
            } else {
                http_error(status, url)
            }
        }
        Err(e) => {
            if e.is_timeout() {
                timeout_error(url, timeout)
            } else {
                RemoteResult::Error {
                    message: format!("Request failed: {e}"),
                    detail: format!("request failed: {e}"),
                    facts: remote_facts(if e.is_connect() { "system/network/unreachable" } else { "system/network/failed" }, serde_json::json!({
                        "reason": if e.is_connect() { "connect_failed" } else { "request_failed" }, "url": url, "operation": "check",
                    }), if e.is_connect() { EventDisposition::Transient } else { EventDisposition::Correctable }),
                }
            }
        }
    }
}

fn remote_facts(code: &str, detail: serde_json::Value, disposition: EventDisposition) -> Box<EventFacts> {
    let mut facts = EventFacts::new(code.parse().expect("registered remote verdict"), detail, EventSeverity::Error, chrono::Utc::now())
        .expect("remote verdict detail serializes");
    facts.origin = Some(if code.starts_with("internal/") { EventOrigin::Internal } else { EventOrigin::Environment });
    facts.disposition = Some(disposition);
    Box::new(facts)
}

fn normalize_remote_url(raw: &str, source: &ComposeSource) -> String {
    if raw.starts_with("//") {
        let scheme = match source {
            ComposeSource::Url(url) if url.scheme() == "http" || url.scheme() == "https" => {
                url.scheme()
            }
            _ => "https",
        };
        format!("{scheme}:{raw}")
    } else {
        raw.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Markdown;
    use crate::markdown::reference::ReferenceSyntax;
    use serial_test::serial;

    fn validation_options() -> ReferenceValidationOptions {
        ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
            &crate::markdown::compose::test_request(crate::markdown::compose::ComposeOptions::new()),
        ))
    }

    /// Validation options whose request is anchored at the fixture directory
    /// the documents live in; a graph refuses a document outside its
    /// request's repository.
    fn validation_options_at(dir: &std::path::Path) -> ReferenceValidationOptions {
        ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
            &crate::markdown::compose::test_request_in(
                crate::markdown::compose::ComposeOptions::new(),
                biscuit_file::FileResolutionContext::new(dir),
            ),
        ))
    }

    #[test]
    fn validate_valid_url_syntax() {
        let md = Markdown::new("[link](https://example.com)");
        let options = validation_options();
        let report = validate(&md, &options).unwrap();
        assert_eq!(report.references_scanned, 1);
        assert_eq!(report.references_valid, 1);
        assert!(report.is_valid());
    }

    #[test]
    fn validate_protocol_relative_url_syntax() {
        let md = Markdown::new("[cdn](//cdn.example.com/app.js)");
        let options = validation_options();
        let report = validate(&md, &options).unwrap();
        assert_eq!(report.references_scanned, 1);
        assert_eq!(report.references_valid, 1);
        assert!(
            !report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingLocalTarget)
        );
    }

    #[test]
    fn validate_fragment_not_validated_by_default() {
        let md = Markdown::new("[link](#section)");
        let options = validation_options();
        let report = validate(&md, &options).unwrap();
        assert_eq!(report.references_valid, 1);
    }

    #[test]
    fn validate_fragment_existing_heading() {
        let md = Markdown::new("# My Heading\n\n[link](#my-heading)");
        let options = ReferenceValidationOptions {
            validate_fragments: true,
            ..validation_options()
        };
        let report = validate(&md, &options).unwrap();
        assert!(report.is_valid());
    }

    #[test]
    fn validate_fragment_missing_heading() {
        let md = Markdown::new("# My Heading\n\n[link](#nonexistent)");
        let options = ReferenceValidationOptions {
            validate_fragments: true,
            ..validation_options()
        };
        let report = validate(&md, &options).unwrap();
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingFragmentTarget)
        );
    }

    #[test]
    fn validate_missing_source_context_for_local() {
        let md = Markdown::new("[link](./file.md)");
        let options = validation_options();
        let report = validate(&md, &options).unwrap();
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingSourceContext)
        );
    }

    #[test]
    fn validate_other_scheme_is_info() {
        let md = Markdown::new("[email](mailto:test@example.com)");
        let options = validation_options();
        let report = validate(&md, &options).unwrap();
        let scheme_issues: Vec<_> = report
            .issues
            .iter()
            .filter(|i| i.code == ReferenceIssueCode::UnsupportedScheme)
            .collect();
        assert_eq!(scheme_issues.len(), 1);
        assert_eq!(scheme_issues[0].severity, ReferenceSeverity::Info);
        assert!(report.is_valid());
    }

    #[test]
    fn validate_fail_fast() {
        let dir = tempfile::TempDir::new().unwrap();
        let md = Markdown::new("[a](./missing1.md)\n[b](./missing2.md)")
            .with_source(ComposeSource::File(dir.path().join("test.md")));

        let options = ReferenceValidationOptions {
            fail_fast: true,
            ..validation_options_at(dir.path())
        };
        let report = validate(&md, &options).unwrap();
        assert_eq!(report.error_count(), 1);
    }

    #[test]
    fn report_counts_correct() {
        let md =
            Markdown::new("[a](https://example.com)\n[b](#section)\n[c](data:text/plain,hello)");
        let options = validation_options();
        let report = validate(&md, &options).unwrap();
        assert_eq!(report.references_scanned, 3);
        assert_eq!(report.references_valid, 3);
    }

    #[test]
    fn validate_local_file_exists() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = dir.path().join("exists.md");
        std::fs::write(&target, "# Exists").unwrap();

        let source_path = dir.path().join("source.md");
        std::fs::write(&source_path, "").unwrap();

        let md = Markdown::new("[link](./exists.md)").with_source(ComposeSource::File(source_path));

        let options = validation_options_at(dir.path());
        let report = validate(&md, &options).unwrap();
        assert!(report.is_valid());
        assert_eq!(report.references_valid, 1);
    }

    #[test]
    fn validate_local_file_missing() {
        let dir = tempfile::TempDir::new().unwrap();
        let source_path = dir.path().join("source.md");
        std::fs::write(&source_path, "").unwrap();

        let md =
            Markdown::new("[link](./missing.md)").with_source(ComposeSource::File(source_path));

        let options = validation_options_at(dir.path());
        let report = validate(&md, &options).unwrap();
        assert!(!report.is_valid());
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingLocalTarget)
        );
    }

    #[test]
    fn empty_link_and_image_targets_warn_and_quote_the_construct() {
        let dir = tempfile::TempDir::new().unwrap();
        let source_path = dir.path().join("source.md");
        std::fs::write(&source_path, "").unwrap();

        let md = Markdown::new("[Expression Engine]()\n\n![a pic]()\n")
            .with_source(ComposeSource::File(source_path));
        let report = validate(&md, &validation_options_at(dir.path())).unwrap();

        let displays: Vec<_> = report
            .issues
            .iter()
            .map(|issue| (issue.code, issue.severity, issue.reference_display.as_str()))
            .collect();
        assert_eq!(
            displays,
            [
                (ReferenceIssueCode::EmptyTarget, ReferenceSeverity::Warning, "[Expression Engine]()"),
                (ReferenceIssueCode::EmptyTarget, ReferenceSeverity::Warning, "![a pic]()"),
            ]
        );
        assert!(report.issues.iter().all(ReferenceIssue::is_reported_warning));
    }

    #[test]
    fn validate_cross_doc_fragment() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = dir.path().join("other.md");
        std::fs::write(&target, "# Getting Started\n\nContent.").unwrap();

        let source_path = dir.path().join("source.md");
        std::fs::write(&source_path, "").unwrap();

        let md = Markdown::new("[link](./other.md#getting-started)")
            .with_source(ComposeSource::File(source_path));

        let options = ReferenceValidationOptions {
            validate_fragments: true,
            ..validation_options_at(dir.path())
        };
        let report = validate(&md, &options).unwrap();
        assert!(report.is_valid());
    }

    #[test]
    fn validate_cross_doc_fragment_missing() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = dir.path().join("other.md");
        std::fs::write(&target, "# Getting Started\n\nContent.").unwrap();

        let source_path = dir.path().join("source.md");
        std::fs::write(&source_path, "").unwrap();

        let md = Markdown::new("[link](./other.md#nonexistent)")
            .with_source(ComposeSource::File(source_path));

        let options = ReferenceValidationOptions {
            validate_fragments: true,
            ..validation_options_at(dir.path())
        };
        let report = validate(&md, &options).unwrap();
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingFragmentTarget)
        );
    }

    #[test]
    fn split_path_fragment_works() {
        let (path, frag) = split_path_fragment("./other.md#section");
        assert_eq!(path, "./other.md");
        assert_eq!(frag, Some("section".to_string()));

        let (path, frag) = split_path_fragment("./file.md");
        assert_eq!(path, "./file.md");
        assert_eq!(frag, None);

        let (path, frag) = split_path_fragment("#only-fragment");
        assert_eq!(path, "#only-fragment");
        assert_eq!(frag, None); // Pure fragment, not cross-doc
    }

    #[test]
    fn slugify_works() {
        assert_eq!(slugify("Getting Started"), "getting-started");
        assert_eq!(slugify("My API (v2)"), "my-api-v2");
        assert_eq!(slugify("Hello World!"), "hello-world");
    }

    /// Regression test: magic-path (`@`) references must validate correctly
    /// regardless of CWD. The request-scoped context must anchor resolution to
    /// the document instead of ambient process state.
    #[test]
    #[serial]
    fn validate_magic_path_independent_of_cwd() {
        use biscuit_file::PathPosition;

        // Build a temp directory tree that mimics a repo with a magic path:
        //   <tmp>/
        //     darkmatter/docs/inline/text-replacement.md   (target)
        //     example-docs/composition/source.md           (source with @-link)
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();

        let target_dir = root.join("darkmatter/docs/inline");
        std::fs::create_dir_all(&target_dir).unwrap();
        std::fs::write(target_dir.join("text-replacement.md"), "# Text Replacement").unwrap();

        let source_dir = root.join("example-docs/composition");
        std::fs::create_dir_all(&source_dir).unwrap();
        let source_path = source_dir.join("source.md");
        std::fs::write(&source_path, "").unwrap();

        // The markdown references the target via a magic path
        let md = Markdown::new("[Text Replacement](@darkmatter/docs/inline/text-replacement.md)")
            .with_source(ComposeSource::File(source_path));

        // Configure the magic path through the request snapshot:
        // @darkmatter → <tmp>/darkmatter
        let snapshot = crate::markdown::compose::RequestSnapshot::new(&source_dir)
            .with_magic_root(root, PathPosition::Start);
        let request = crate::markdown::compose::ComposeRequest::prepare(
            crate::markdown::compose::ComposeOptions::new(),
            &snapshot,
        )
        .unwrap();
        let options = ReferenceValidationOptions::with_graph(
            crate::markdown::reference::ReferenceGraphOptions::with_compose(&request),
        );

        // CWD is whatever the test runner uses — NOT source_dir.
        // This is the exact scenario that was broken before the fix.
        let report = validate(&md, &options).unwrap();
        assert!(
            report.is_valid(),
            "Magic-path reference should be valid regardless of CWD, got issues: {:?}",
            report.issues
        );
        assert_eq!(report.references_valid, 1);
    }

    #[test]
    fn validation_report_serializes_graph_shape() {
        let issue = ReferenceIssue {
            code: ReferenceIssueCode::MissingLocalTarget,
            message: "Missing local target: ./missing.md".to_string(),
            severity: ReferenceSeverity::Error,
            kind: ReferenceKind::Hyperlink,
            reference_display: "./missing.md".to_string(),
            reference_id: "abc:3:10".to_string(),
            origin: ReferenceOrigin {
                source: ComposeSource::File("/tmp/source.md".into()),
                line: 3,
                span: 0..10,
                syntax: ReferenceSyntax::MarkdownLink,
                authored: Some(crate::markdown::reference::AuthoredReferenceLocation {
                    line: 7,
                    column: 5,
                    span: 40..50,
                    inserted: false,
                    line_text: Default::default(),
                }),
                section: Some("setup".to_string()),
            },
            included_via: vec![ReferenceTrailStep {
                file: ComposeSource::File("/tmp/root.md".into()),
                line: Some(2),
                authored_offset: None,
                section: None,
            }],
            detail: None,
            failure: None,
            supplier: None,
            resolution: None,
            event: Default::default(),
            target_error: None,
        };
        let report = ReferenceValidationReport {
            references_scanned: 1,
            references_valid: 0,
            issues: vec![issue],
            warnings: Vec::new(),
            documents: Vec::new(),
            references: Vec::new(),
            trigger_warnings: Vec::new(),
            earlier_warnings: Vec::new(),
        };

        let value = serde_json::to_value(&report).unwrap();
        let obj = value.as_object().unwrap();
        assert_eq!(obj.get("valid").unwrap(), false);
        assert_eq!(obj.get("references_scanned").unwrap(), 1);
        assert_eq!(obj.get("references_valid").unwrap(), 0);
        assert_eq!(obj.get("warnings").unwrap(), &serde_json::json!([]));

        let issues = obj.get("issues").unwrap().as_array().unwrap();
        assert_eq!(issues.len(), 1);
        let issue_obj = issues[0].as_object().unwrap();
        assert_eq!(issue_obj.get("code").unwrap(), "MissingLocalTarget");
        assert_eq!(issue_obj.get("severity").unwrap(), "error");
        assert_eq!(issue_obj.get("kind").unwrap(), "hyperlink");
        assert_eq!(issue_obj.get("reference").unwrap(), "./missing.md");
        assert_eq!(issue_obj.get("line").unwrap(), 7, "the authored line, not the prepared 3");
        assert_eq!(issue_obj.get("column").unwrap(), 5);
        assert_eq!(issue_obj.get("section").unwrap(), "setup");
        assert_eq!(issue_obj.get("inserted").unwrap(), false);
        assert_eq!(
            issue_obj.get("included_via").unwrap(),
            &serde_json::json!([{ "file": "/tmp/root.md", "line": 2 }])
        );
        assert_eq!(
            issue_obj.get("source").unwrap(),
            "/tmp/source.md"
        );
    }

    #[test]
    fn an_in_memory_issue_serializes_null_positions() {
        let md = Markdown::new("[link](./file.md)");
        let report = validate(&md, &validation_options()).unwrap();
        let value = serde_json::to_value(&report).unwrap();
        let issue = &value["issues"][0];
        for field in ["line", "column", "section", "inserted", "source"] {
            assert!(issue[field].is_null(), "{field}: {issue}");
        }
        assert_eq!(issue["included_via"], serde_json::json!([]));
    }

    #[test]
    fn validation_report_view_renders_groups_not_kind_headings() {
        let issue = ReferenceIssue {
            code: ReferenceIssueCode::MissingLocalTarget,
            message: "Missing local target: ./missing.md".to_string(),
            severity: ReferenceSeverity::Error,
            kind: ReferenceKind::Hyperlink,
            reference_display: "./missing.md".to_string(),
            reference_id: "abc:3:10".to_string(),
            origin: ReferenceOrigin {
                source: ComposeSource::File("/tmp/source.md".into()),
                line: 3,
                span: 0..10,
                syntax: ReferenceSyntax::MarkdownLink,
                authored: None,
                section: None,
            },
            included_via: Vec::new(),
            detail: None,
            failure: None,
            supplier: None,
            resolution: None,
            event: Default::default(),
            target_error: None,
        };
        let report = ReferenceValidationReport {
            references_scanned: 1,
            references_valid: 0,
            issues: vec![issue],
            warnings: Vec::new(),
            documents: Vec::new(),
            references: Vec::new(),
            trigger_warnings: Vec::new(),
            earlier_warnings: Vec::new(),
        };

        use biscuit_terminal::components::renderable::TerminalRenderable as _;
        let rendered = ValidationReportView::new(report)
            .render(&biscuit_terminal::terminal::Terminal::new_forced());

        assert!(!rendered.contains("Invalid Hyperlink(s)"));
        assert!(!rendered.contains("is not valid"));
        assert!(rendered.contains("No file exists at the hyperlink destination"), "{rendered:?}");
        assert!(rendered.contains("missing.md"));
    }

    #[test]
    fn validation_report_view_empty_report_renders_its_summary() {
        let report = ReferenceValidationReport {
            references_scanned: 1,
            references_valid: 1,
            issues: Vec::new(),
            warnings: Vec::new(),
            documents: Vec::new(),
            references: Vec::new(),
            trigger_warnings: Vec::new(),
            earlier_warnings: Vec::new(),
        };

        use biscuit_terminal::components::renderable::TerminalRenderable as _;
        let rendered = ValidationReportView::new(report)
            .render(&biscuit_terminal::terminal::Terminal::new_forced());

        assert!(rendered.contains("Checked 1 reference across"), "{rendered:?}");
        assert!(rendered.contains("all ok"), "{rendered:?}");
    }

    /// Finding 18: validating against a pre-built graph must be byte-identical
    /// to the graph-building entry point, including cross-doc fragment checks
    /// (which route through the per-run heading-slug cache).
    #[test]
    fn validate_with_graph_matches_validate_with_fragments() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = dir.path().join("other.md");
        std::fs::write(&target, "# Getting Started\n\nContent.").unwrap();

        let source_path = dir.path().join("source.md");
        std::fs::write(&source_path, "").unwrap();

        // One present fragment, one missing fragment, and a repeated reference
        // to the same target so the heading-slug cache is exercised.
        let md = Markdown::new(
            "[a](./other.md#getting-started)\n\
             [b](./other.md#missing)\n\
             [c](./other.md#getting-started)",
        )
        .with_source(ComposeSource::File(source_path));

        let options = ReferenceValidationOptions {
            validate_fragments: true,
            ..validation_options_at(dir.path())
        };

        let via_build = validate(&md, &options).unwrap();

        let graph = super::super::graph::build_reference_graph(&md, &options.graph).unwrap();
        let via_graph = validate_with_graph(&md, &options, &graph).unwrap();

        assert_eq!(via_build.references_scanned, via_graph.references_scanned);
        assert_eq!(via_build.references_valid, via_graph.references_valid);
        assert_eq!(via_build.error_count(), via_graph.error_count());
        assert_eq!(via_build.issues.len(), via_graph.issues.len());
        // The single missing fragment is reported once by both entry points.
        assert_eq!(via_graph.error_count(), 1);
        assert!(
            via_graph
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingFragmentTarget)
        );
    }

    /// The fresh seam validates the build-time snapshot of a just-built graph,
    /// while the checked seam rejects that same graph once a visited child
    /// changes on disk — the two trust paths differ only at the freshness gate.
    #[test]
    fn fresh_seam_uses_snapshot_while_checked_path_rejects_stale_graph() {
        use crate::markdown::reference::errors::{
            DependencyMismatchKind, ReferenceGraphMismatchKind,
        };

        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("root.md"), "# Root\n\n::file child.md\n").unwrap();
        std::fs::write(dir.path().join("child.md"), "# Child\n").unwrap();
        let md = Markdown::try_from(dir.path().join("root.md").as_path()).unwrap();

        // One options value feeds the build and both seams, so the checked
        // path can only reject for the edited child — never for an options
        // mismatch. Remote validation stays off: no network I/O.
        let opts = validation_options_at(dir.path());
        let graph = super::super::graph::build_reference_graph(&md, &opts.graph).unwrap();

        // Edit the visited child after construction, adding a broken local
        // reference that the build-time snapshot does not contain.
        std::fs::write(
            dir.path().join("child.md"),
            "# Child\n\n[broken](./nope.md)\n",
        )
        .unwrap();

        let fresh_result = validate_fresh_graph(&md, &opts, &graph);
        assert!(
            !matches!(fresh_result, Err(ReferenceError::ReferenceGraphMismatch(_))),
            "fresh seam must not run the compatibility check"
        );
        let fresh_report = fresh_result.unwrap();
        assert!(
            !fresh_report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingLocalTarget),
            "post-edit broken reference must be absent from the snapshot report: {:?}",
            fresh_report.issues
        );
        assert!(fresh_report.is_valid());

        let err = validate_with_graph(&md, &opts, &graph).unwrap_err();
        match err {
            ReferenceError::ReferenceGraphMismatch(mismatch) => match mismatch.kind() {
                ReferenceGraphMismatchKind::Dependency { source, kind } => {
                    assert_eq!(kind, DependencyMismatchKind::Changed);
                    match source {
                        ComposeSource::File(path) => assert!(
                            path.ends_with("child.md"),
                            "mismatch should name the edited child, got: {path:?}"
                        ),
                        other => panic!("expected a file child source, got: {other:?}"),
                    }
                }
                other => panic!("expected a dependency-dimension mismatch, got: {other:?}"),
            },
            other => panic!("expected ReferenceGraphMismatch, got: {other}"),
        }
    }

    /// Fragment-validation variant of the snapshot/checked pair above: with
    /// `validate_fragments` enabled, the fresh seam checks same-document
    /// fragment targets against the transcluded child's build-time headings,
    /// while the checked seam rejects the same graph once the child's
    /// heading changes on disk.
    #[test]
    fn fresh_seam_uses_heading_snapshot_while_checked_path_rejects_stale_headings() {
        use crate::markdown::reference::errors::{
            DependencyMismatchKind, ReferenceGraphMismatchKind,
        };

        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(
            dir.path().join("root.md"),
            "# Root\n\n::file child.md\n\n[link](#child-heading)\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("child.md"), "# Child Heading\n").unwrap();
        let md = Markdown::try_from(dir.path().join("root.md").as_path()).unwrap();

        // One options value feeds the build and both seams, so the checked
        // path can only reject for the edited child — never for an options
        // mismatch. Remote validation stays off: no network I/O.
        let opts = ReferenceValidationOptions {
            validate_fragments: true,
            ..validation_options_at(dir.path())
        };
        let graph = super::super::graph::build_reference_graph(&md, &opts.graph).unwrap();

        // Rename the child's heading after construction. The build-time
        // snapshot still holds `#child-heading`; disk now has
        // `#renamed-heading`.
        std::fs::write(dir.path().join("child.md"), "# Renamed Heading\n").unwrap();

        let fresh_result = validate_fresh_graph(&md, &opts, &graph);
        assert!(
            !matches!(fresh_result, Err(ReferenceError::ReferenceGraphMismatch(_))),
            "fresh seam must not run the compatibility check"
        );
        let fresh_report = fresh_result.unwrap();
        assert!(
            !fresh_report
                .issues
                .iter()
                .any(|i| i.code == ReferenceIssueCode::MissingFragmentTarget),
            "fragment link to the child's build-time heading must stay valid under the snapshot: {:?}",
            fresh_report.issues
        );
        assert!(fresh_report.is_valid());

        let err = validate_with_graph(&md, &opts, &graph).unwrap_err();
        match err {
            ReferenceError::ReferenceGraphMismatch(mismatch) => match mismatch.kind() {
                ReferenceGraphMismatchKind::Dependency { source, kind } => {
                    assert_eq!(kind, DependencyMismatchKind::Changed);
                    match source {
                        ComposeSource::File(path) => assert!(
                            path.ends_with("child.md"),
                            "mismatch should name the edited child, got: {path:?}"
                        ),
                        other => panic!("expected a file child source, got: {other:?}"),
                    }
                }
                other => panic!("expected a dependency-dimension mismatch, got: {other:?}"),
            },
            other => panic!("expected ReferenceGraphMismatch, got: {other}"),
        }
    }
}
