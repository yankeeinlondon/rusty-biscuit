//! A composition's warnings and its failure as shared [`Diagnostic`]
//! records: what `md compose`'s data outputs report.
//!
//! Every record keeps the code, severity, and message its producer gave it.
//! A warning that carries a shared record (a call finding or a skipped
//! schema trigger) is reported as that record; any other warning, and every
//! failure, is classified by its
//! typed error into a code of the same `dm.<family>.<kind>` taxonomy DMLS
//! reports, with the types left `None`.
//!
//! Document and execution producers also attach a typed user-event occurrence
//! after their authored evidence has been placed. This metadata does not participate in
//! the compatibility diagnostic's equality, identity, or serialization.
//!
//! `source` says as much as the value proves: a file and an authored position,
//! a file alone with a null line and column when only the file is known (a
//! line counted in a body a stage rewrote is not authored, so it is never
//! published), and `None` for a value naming no file.
//! [`with_document_fallback`] gives a caller that knows the composed document
//! a file for those. A reference issue always has a `source`. A failure inside
//! a repeated `::map` / `::filter` copy also carries the typed `span` and
//! `iteration_path` its error holds, so every host reports the same
//! provenance. Classification uses the error and warning values. Matching
//! findings across traversals also resolves local path aliases in their keys.
//!
//! A failure caused by a read-side function's file reference keeps
//! `dm.expression.evaluation_failure` and its message, and gains the
//! reference fields (`reason`, `construct`, `reference`, `failure`). A
//! `load_data` failure takes its `dm.data.*` code; a malformed document and
//! each contract violation also carry a `data_location` inside the data, kept
//! apart from `source`, which stays the call site. A contract mismatch
//! reports one record per violating location in file order, at most
//! [`CONTRACT_RECORD_CAP`] of them, then one record counting the rest.

pub mod document_events;

use std::error::Error;
use std::path::{Path, PathBuf};

use biscuit_terminal::errors::SourceContext;

use super::ShellExpansionError;
use super::TransclusionError;
use super::conditions::ConditionError;
use super::context::report::ComposeWarning;
use super::expression::data::locate::{SourceLocator, rendered_source_path};
use super::expression::data::{DataError, DataSourceLocation, TabularSource};
use super::expression::{
    ContractViolation, DataLocation, Diagnostic, DiagnosticExcerpt, DiagnosticRelated, DiagnosticSource, ExpressionError, FileRefFailure,
    FileReferenceDiagnostic, ReferenceDetails, Severity,
};
use super::page_blocks::PageBlockError;
use super::shell_blocks::ShellBlockError;
use super::shell_expansion::ShellCommandOrigin;
use crate::markdown::errors::resolution_failure_name;
use crate::markdown::reference::ReferenceError;
use crate::markdown::reference::validate::{ReferenceIssue, ReferenceIssueCode, ReferenceSeverity};
use crate::markdown::types::{MarkdownError, SourceRef};
use crate::user_events::document_schema::{ValidationProblemSite, property_pointer, retain_validation_problems, validation_problem_with_supplier};

/// The frontmatter YAML could not be parsed, or its fence is malformed.
pub const FRONTMATTER_PARSE_CODE: &str = "dm.frontmatter.yaml_parse";
/// An expression calls a function the catalog does not have.
pub const UNKNOWN_FUNCTION_CODE: &str = "dm.expression.unknown_function";
/// The input document, or a file it needs, could not be read.
pub const INPUT_READ_CODE: &str = "dm.input.read_failure";
/// A directive could not be parsed.
pub const DIRECTIVE_PARSE_CODE: &str = "dm.directive.parse_failure";
/// A `::toc-linking` `level=` names no heading level from `h1` to `h6`.
pub const TOC_LINKING_INVALID_LEVEL_CODE: &str = "dm.toc_linking.invalid_level";
/// A `::toc-linking` `cleanup=` names an unknown cleanup service.
pub const TOC_LINKING_INVALID_CLEANUP_CODE: &str = "dm.toc_linking.invalid_cleanup";
/// A `::toc-linking` `keep=` or `filter=` pattern does not compile.
pub const TOC_LINKING_INVALID_FILTER_CODE: &str = "dm.toc_linking.invalid_filter";
/// A `::file-links` `--depth` is not a non-negative integer.
pub const FILE_LINKS_INVALID_DEPTH_CODE: &str = "dm.file_links.invalid_depth";
/// A `::file-links` directive is in a document with no source file.
pub const FILE_LINKS_MISSING_SOURCE_CODE: &str = "dm.file_links.missing_source";
/// A `::file-links --dir` target exists but is not a directory.
pub const FILE_LINKS_NOT_A_DIRECTORY_CODE: &str = "dm.file_links.not_a_directory";
/// A `::file-links` glob is invalid, leaves the file tree, or cannot be rooted.
pub const FILE_LINKS_INVALID_GLOB_CODE: &str = "dm.file_links.invalid_glob";
/// Re-leveling would push a heading past H6.
pub const NORMALIZATION_LEVEL_OVERFLOW_CODE: &str = "dm.normalization.level_overflow";
/// A heading structure rule was violated.
pub const NORMALIZATION_VALIDATION_FAILED_CODE: &str = "dm.normalization.validation_failed";
/// A transcluded heading re-leveled past H6 became bold text.
pub const TRANSCLUSION_HEADING_OVERFLOW_CODE: &str = "dm.transclusion.heading_overflow";
/// A shell command failed, timed out, or was refused.
pub const SHELL_FAILURE_CODE: &str = "dm.shell.failure";
/// A transclusion failed for a reason other than its content's own error.
pub const TRANSCLUSION_FAILURE_CODE: &str = "dm.transclusion.failure";
/// A remote transclusion was not fetched: its host needs an approval
/// (`permissions.network: ask`) the run did not give.
pub const TRANSCLUSION_REMOTE_NEEDS_APPROVAL_CODE: &str = "dm.transclusion.remote_needs_approval";

/// A section cannot supply a target before a frontmatter command runs.
pub const PENDING_SECTION_TARGET_CODE: &str = "dm.transclusion.pending_section_target";
/// A file reference failed to resolve.
pub const REFERENCE_FAILURE_CODE: &str = "dm.reference.failure";
/// A caller-supplied value did not bind to its parameter.
pub const PARAMETER_BINDING_CODE: &str = "dm.compose.parameter_binding";
/// A command-line setter could not be applied. Its `source` stays null, because
/// a command-line value has no place in any file.
pub const SETTER_INVALID_CODE: &str = "dm.setter.invalid";
/// A lifecycle event failed.
pub const LIFECYCLE_FAILURE_CODE: &str = "dm.lifecycle.failure";
/// A composition failure no narrower code classifies.
pub const COMPOSE_FAILURE_CODE: &str = "dm.compose.failure";
/// A composition warning whose producer declares no code.
pub const UNCODED_WARNING_CODE: &str = "dm.compose.warning";

/// The most contract-violation records one `load_data` failure reports; one
/// further record counts the violations past it.
pub const CONTRACT_RECORD_CAP: usize = 20;

/// The most lines of per-arm detail a union violation's message keeps.
const UNION_DETAIL_LINES: usize = 6;

/// `warning` as a shared record: its own record when it carries one,
/// otherwise its code (or [`UNCODED_WARNING_CODE`]) and message, with its
/// document and proven authored position as `source`.
///
/// A warning about an inclusion composition removed carries its identity
/// ([`recovered_inclusion_key`]); its ordinal is numbered over the report
/// ([`warning_diagnostics`]).
///
/// A warning reporting a tolerated failure ([`ComposeWarning::from_failure`])
/// keeps that failure's remedy, notes, and reference evidence, so no route
/// (allowed, denied, prospective, a lifecycle's earlier warnings, a host's
/// dry run) publishes it without its fix.
pub fn warning_diagnostic(warning: &ComposeWarning) -> Diagnostic {
    let mut record = unidentified_warning_diagnostic(warning);
    if warning.event.occurrence().is_some() { record.event = warning.event.clone(); }
    if !record.identity.is_some() {
        record.identity = recovered_inclusion_key(warning, &record.code).into();
    }
    debug_assert!(
        warning.failure.as_deref().is_none_or(|failure| {
            matches!(failure.remedy, crate::markdown::errors::Remedy::None(_))
                || record.hint.as_deref().is_some_and(|hint| !hint.is_empty())
        }),
        "a tolerated failure's warning lost its remedy: {}",
        record.message
    );
    document_events::attach_warning(warning, &mut record);
    if record.event.occurrence().is_none() {
        crate::user_events::execution::attach_warning(warning, &mut record);
    }
    record
}

fn unidentified_warning_diagnostic(warning: &ComposeWarning) -> Diagnostic {
    if let Some(diagnostic) = warning.diagnostic.as_deref() {
        return diagnostic.clone();
    }
    let mut record = unlocated(
        warning.code.as_deref().unwrap_or(UNCODED_WARNING_CODE),
        Severity::Warning,
        warning.message.clone(),
    );
    let file = warning.document.as_deref().and_then(named);
    record.span = warning.location.as_ref().and_then(|location| location.span.clone());
    record.source = file.map(|file| DiagnosticSource {
        line: warning.location.as_ref().map(|location| location.line),
        column: warning.location.as_ref().and_then(|location| location.column),
        ..DiagnosticSource::file_only(Some(file))
    });
    if let Some(trail) = warning.recovered_inclusion.as_ref().and_then(|recovery| recovery.enclosing.as_ref()) {
        record.trail = crate::findings::Trail::included(trail.iter().rev());
    }
    // A tolerated failure: its own record's fix and evidence, at the
    // warning's grade, place, and identity. The missing-target builder words
    // the message of a reference it proved missing.
    if let Some(failure) = warning.failure.as_deref().map(|failure| &failure.record) {
        if failure.reference_details.is_some() {
            record.message = failure.message.clone();
            record.reference_details = failure.reference_details.clone();
        }
        record.hint = failure.hint.clone();
        record.notes = failure.notes.clone();
    }
    record.display = warning.display.clone();
    // The failure class a terminal row used to print beside the warning.
    match warning.resolution_failure {
        Some(failure) if record.reference_details.as_ref().is_none_or(|details| details.failure.is_none()) => {
            record.with_display_note(format!("failure: {}", resolution_failure_name(failure)))
        }
        _ => record,
    }
}

/// Names `document`, the composed document, as the file of each of
/// `diagnostics` that names none. For a host that knows the document it asked
/// for: a failure's typed error may hold no file of its own. `None` changes
/// nothing, so input with no named origin keeps a null `source`, and so does a
/// [`SETTER_INVALID_CODE`] record, whose value the document never held.
pub fn with_document_fallback(diagnostics: &mut [Diagnostic], document: Option<&Path>) {
    let Some(document) = document else {
        return;
    };
    for diagnostic in diagnostics.iter_mut().filter(|diagnostic| diagnostic.source.is_none() && diagnostic.code != SETTER_INVALID_CODE) {
        diagnostic.source = Some(DiagnosticSource::file_only(Some(document.to_path_buf())));
        crate::user_events::document::refresh(diagnostic);
    }
}

/// A reported reference-validation `issue` as a shared record. A missing or
/// empty local target takes its kind's recovery code
/// ([`missing_reference_code`](super::policy::missing_reference_code)).
///
/// `source` is never `None`. A document with no authored positions (built in
/// memory or fetched) reports its name, or its URL, with a null line and
/// column.
///
/// A missing local target has a hint naming the file to create; where the
/// issue kept the resolver's evidence it also names the directory the target
/// was resolved against, the resolved path (or every searched location), and
/// nearby files, as [`missing_target`](crate::findings::reference::missing_target)
/// builds them. Listing those nearby files reads the searched directories.
pub fn reference_issue_diagnostic(issue: &ReferenceIssue) -> Diagnostic {
    let record = with_missing_target_evidence(reference_issue_unattached_diagnostic(issue), issue);
    // What a reference table row printed under the issue and the record does
    // not already say: its detail, and who supplied the value.
    let supplied = issue.supplier.as_ref().map(|supplier| format!("the value came from {}", supplier.noun));
    let shown = |text: &String| {
        record.message.contains(text.as_str()) || record.hint.as_deref().is_some_and(|hint| hint.contains(text.as_str()))
    };
    let evidence: Vec<String> = issue.detail.iter().cloned().chain(supplied).filter(|text| !shown(text)).collect();
    let mut record = evidence.into_iter().fold(record, Diagnostic::with_display_note);
    crate::user_events::document_reference::attach(issue, &mut record);
    record
}

/// `record`, of `issue`, with the resolver evidence and hint a missing local
/// target adds; any other issue's record is unchanged.
fn with_missing_target_evidence(mut record: Diagnostic, issue: &ReferenceIssue) -> Diagnostic {
    if issue.code != ReferenceIssueCode::MissingLocalTarget {
        return record;
    }
    let construct = crate::findings::AuthoredConstruct::Reference(issue.origin.syntax);
    let built = issue.resolution.as_deref().and_then(|resolution| {
        let mut memo = crate::findings::reference::ListingMemo::new();
        crate::findings::reference::missing_target(&record.code, construct, resolution, &mut memo)
    });
    match built {
        Some(built) => {
            if let (Some(details), Some(evidence)) = (record.reference_details.as_mut(), built.reference_details) {
                details.base = evidence.base;
                details.resolved = evidence.resolved;
                details.searched = evidence.searched;
                details.suggestions = evidence.suggestions;
            }
            record.hint = built.hint;
            record.notes = built.notes;
        }
        // A literal glob's fix is the resolver's glob hint, as the built
        // record's is.
        None => match issue.resolution_failure().and_then(|failure| failure.glob_hint(&issue.reference_display)) {
            Some(glob) => record.hint = Some(glob.to_string()),
            None => {
                let target = issue.reference_display.strip_prefix("./").unwrap_or(&issue.reference_display);
                record.hint = Some(format!("create {target}, or correct the {} reference", construct.edit_token()));
            }
        },
    }
    record
}

/// [`reference_issue_diagnostic`] worded as a combined report words its row
/// (``file not found in `::file` ``), naming the supplier of a section value
/// the document did not write, whose row has no position in it.
pub fn reference_issue_row(issue: &ReferenceIssue) -> Diagnostic {
    let mut record = reference_issue_diagnostic(issue);
    if let Some(details) = &record.reference_details
        && let (Some(reason), Some(construct)) = (&details.reason, &details.construct)
    {
        record.message = crate::findings::reference::reference_message(reason, construct);
        if let Some(supplier) = &issue.supplier {
            record.message = format!("{} (the value came from {})", record.message, supplier.noun);
        }
        // The reworded message no longer carries the issue's detail.
        if let Some(detail) = issue
            .detail
            .as_ref()
            .filter(|detail| !record.message.contains(detail.as_str()) && record.hint.as_ref() != Some(*detail))
        {
            record = record.with_display_note(detail.clone());
        }
    }
    record
}

/// The standalone reference adapter keeps its internal legacy fields while
/// sharing the classified occurrence and captured resolver evidence used by
/// composition. Public serialization comes from that occurrence.
pub fn reference_issue_legacy_diagnostic(issue: &ReferenceIssue) -> Diagnostic {
    let mut record = reference_issue_unattached_diagnostic(issue);
    record.event = reference_issue_diagnostic(issue).event;
    record
}

fn reference_issue_unattached_diagnostic(issue: &ReferenceIssue) -> Diagnostic {
    let code = match issue.code {
        ReferenceIssueCode::MissingLocalTarget | ReferenceIssueCode::EmptyTarget => {
            super::policy::missing_reference_code(issue.kind).unwrap_or(REFERENCE_FAILURE_CODE)
        }
        _ => REFERENCE_FAILURE_CODE,
    };
    let severity = match issue.severity {
        ReferenceSeverity::Error => Severity::Error,
        ReferenceSeverity::Warning => Severity::Warning,
        ReferenceSeverity::Info => Severity::Info,
    };
    let authored = issue.origin.authored.as_ref();
    Diagnostic {
        code: code.to_string(),
        severity,
        message: issue.message.clone(),
        source: Some(DiagnosticSource {
            file: issue.origin.source.document_path(),
            line: authored.map(|location| location.line),
            column: authored.map(|location| location.column),
            section: issue.origin.section.clone(),
            inserted: authored.is_some_and(|location| location.inserted),
        }),
        expected_type: None,
        actual_type: None,
        span: authored.map(|location| location.span.clone()),
        reference_details: Some(ReferenceDetails {
            reason: Some(issue.code.reason_phrase().to_string()),
            construct: Some(issue.origin.syntax.construct_phrase().trim_start_matches("in ").to_string()),
            reference: Some(issue.reference_display.clone()),
            failure: issue.resolution_failure().map(|failure| resolution_failure_name(failure).to_string()),
            reports_inclusion: true,
            base: None,
            resolved: None,
            searched: None,
            suggestions: None,
        }),
        data_location: None,
        grants_needed: None,
        contract_violation: None,
        detail: None,
        schema_default: None,
        related: Vec::new(),
        hint: None,
        notes: Vec::new(),
        trail: crate::findings::Trail::included(&issue.included_via),
        identity: reference_issue_key(issue, code).into(),
        display: Default::default(),
        event: Default::default(),
    }
    .with_excerpt(reference_excerpt(issue))
}

/// The authored line of `issue`'s reference, as its locator read it; `None`
/// for an inserted location, which names the construct that wrote the
/// reference.
fn reference_excerpt(issue: &ReferenceIssue) -> Option<DiagnosticExcerpt> {
    issue.origin.authored.as_ref()?.excerpt(issue.origin.source.document_path())
}

/// The identity of a reference-validation `issue` reported as `code`: the
/// reference's slot in its document (its authored position, an inserted
/// construct's, or a `prologue:`/`epilogue:` key a supplied value fills)
/// under the slots of the inclusions that reached it, and the reference it
/// names. Composition's warning about the same recovered inclusion has the
/// same key ([`recovered_inclusion_key`]).
fn reference_issue_key(issue: &ReferenceIssue, code: &str) -> crate::findings::FindingKey {
    use crate::findings::{FindingKey, Slot};
    let slot = match issue.origin.authored.as_ref() {
        Some(location) if location.inserted => Slot::Inserted(location.span.start),
        Some(location) => Slot::Authored(location.span.start),
        None => issue.origin.syntax.section_key().map_or(Slot::Unplaced, Slot::Section),
    };
    FindingKey::for_reference(
        issue.origin.source.clone(),
        slot,
        issue.included_via.iter().map(crate::markdown::reference::ReferenceTrailStep::enclosing_slot).collect(),
        code, Some(issue.reference_display.clone()),
    )
}

/// The identity of a warning about an inclusion composition removed: the
/// inclusion's slot (a supplied section's key in the document it fills,
/// else its authored opener, else its section key in the document that wrote
/// it), under the slots of the inclusions that reached that document, and the
/// target it could not find. `None` for any other warning. An enclosing
/// inclusion no slot places is one unplaced site.
fn recovered_inclusion_key(warning: &ComposeWarning, code: &str) -> Option<crate::findings::FindingKey> {
    use crate::findings::{EnclosingSlot, FindingKey, Slot};
    let recovery = warning.recovered_inclusion.as_deref()?;
    let slot = match (&recovery.supplied_slot, warning.location.as_ref()) {
        (Some((_, section)), _) => Slot::Section(*section),
        (None, Some(location)) => location.span.as_ref().map_or(Slot::Unplaced, |span| Slot::Authored(span.start)),
        (None, None) => recovery.section.map_or(Slot::Unplaced, Slot::Section),
    };
    let enclosing = match &recovery.enclosing {
        Some(steps) => steps.iter().rev().map(crate::markdown::reference::ReferenceTrailStep::enclosing_slot).collect(),
        None => vec![EnclosingSlot { file: super::ComposeSource::Unknown, slot: Slot::Unplaced }],
    };
    let document = match recovery.supplied_slot.as_ref().map(|(document, _)| document.as_path()).or(warning.document()) {
        Some(file) => super::ComposeSource::File(file.to_path_buf()),
        None => super::ComposeSource::Unknown,
    };
    Some(FindingKey::for_reference(
        document,
        slot,
        enclosing,
        code, recovery.missing_reference.clone(),
    ))
}

/// [`warning_diagnostic`] for each of one report's `warnings`, in order, with
/// their identities numbered ([`number_occurrences`](crate::findings::number_occurrences)):
/// the form a host publishes a report's warnings in.
pub fn warning_diagnostics<'w>(warnings: impl IntoIterator<Item = &'w ComposeWarning>) -> Vec<Diagnostic> {
    let mut records: Vec<Diagnostic> = warnings.into_iter().map(warning_diagnostic).collect();
    crate::findings::number_occurrences(records.iter_mut());
    records
}

/// [`reference_issue_diagnostic`] for each of one validation's `issues`, in
/// order, with their identities numbered.
pub fn reference_issue_diagnostics<'i>(issues: impl IntoIterator<Item = &'i ReferenceIssue>) -> Vec<Diagnostic> {
    let mut records: Vec<Diagnostic> = issues.into_iter().map(reference_issue_diagnostic).collect();
    crate::findings::number_occurrences(records.iter_mut());
    records
}

/// The diagnostics a failed composition reports for `error`, found anywhere
/// in its source chain.
///
/// - A policy stop reports the warnings before the stop, then the blocking
///   ones, each with its own severity.
/// - A rejected call, in the document or its lifecycle, reports its located
///   call record; a lifecycle rejection first reports the lifecycle warnings
///   found before it. (A document rejection's earlier warnings travel beside
///   the error, in [`ComposeFailure::warnings`](super::ComposeFailure).)
/// - A schema failure reports one record per problem (a `file` value's
///   problem with its `reference` and `failure` class), and a `load_data`
///   contract mismatch one per violating location (see the module docs).
/// - Any other Darkmatter error reports one record classified by its
///   innermost typed error, including a reference-analysis error carried
///   without a [`MarkdownError`] around it (a `FileTreeError`; one that
///   carries composition's own failure, such as an inclusion's target, is
///   projected as composition projects it) and the
///   `NormalizationError` `Markdown::normalize` and `relevel` return; a foreign
///   error reports [`INPUT_READ_CODE`] for an I/O error and
///   [`COMPOSE_FAILURE_CODE`] otherwise.
/// - An inclusion's target failure ([`TransclusionError::Located`]) is placed
///   at the inclusion that named the target, in the file that wrote it.
/// - Every record of a Darkmatter failure carries the iteration path of the
///   copies it happened in, and a record with no authored position their
///   authored site (see `with_iteration_context`).
///
/// A record's `source` comes only from `error`; see [`with_document_fallback`]
/// for one that names no file.
///
/// Every reference-family record (`dm.reference.*`) carries an identity: a
/// recovered inclusion's warning its own, any other its located reference
/// ([`FindingKey::of_reference`](crate::findings::FindingKey::of_reference)),
/// with local path aliases resolved as the reference check resolves them.
pub fn error_diagnostics(error: &(dyn Error + 'static)) -> Vec<Diagnostic> {
    error_diagnostics_as(error, document_events::RefusedRead::ConfigurationFinding)
}

/// [`error_diagnostics`], recording a remote read an invalid `permissions`
/// setting refused as `refused`.
pub fn error_diagnostics_as(error: &(dyn Error + 'static), refused: document_events::RefusedRead) -> Vec<Diagnostic> {
    if let Some(authored) = error.downcast_ref::<WithAuthoredSource>() {
        let mut records = error_diagnostics_as(authored.error.as_ref(), refused);
        authored.capture_properties(&mut records);
        return records;
    }
    let mut records = projected_error_diagnostics(error);
    for record in records.iter_mut().filter(|record| record.code.starts_with(REFERENCE_CODE_PREFIX) && !record.identity.is_some()) {
        // The reference check keys the same miss by its resolved path.
        record.identity = crate::findings::FindingKey::of_reference(record).with_local_aliases_resolved().into();
    }
    crate::findings::number_occurrences(records.iter_mut());
    document_events::attach_error_as(error, &mut records, refused);
    crate::user_events::execution::attach_error(error, &mut records);
    for record in &mut records { crate::user_events::document::refresh(record); }
    records
}

/// A failure about a document found before composition (a lifecycle
/// grammar refusal), carrying the document's loaded text so each record that
/// names an authored frontmatter property of `file` captures it there
/// ([`error_diagnostics`]). Its message and causes are the wrapped error's.
#[derive(Debug)]
pub struct WithAuthoredSource {
    error: Box<dyn Error + Send + Sync + 'static>,
    file: PathBuf,
    text: Option<std::sync::Arc<str>>,
}

impl WithAuthoredSource {
    /// `error`, about `markdown` as loaded from `file`. A document with no
    /// loaded text captures nothing.
    pub fn new(error: impl Into<Box<dyn Error + Send + Sync + 'static>>, file: &Path, markdown: &crate::markdown::Markdown) -> Self {
        Self { error: error.into(), file: file.to_path_buf(), text: markdown.loaded_source().map(|loaded| loaded.text.clone()) }
    }

    /// The wrapped error.
    pub fn inner(&self) -> &(dyn Error + Send + Sync + 'static) {
        self.error.as_ref()
    }

    /// Captures the property each record's event names when the record is
    /// about this file and has no capture yet; a file-only record takes the
    /// property's line, the anchor's link line. A lifecycle call failure
    /// takes its call's site instead, whose caret, when the scalar proves
    /// one, is the record's line and column.
    fn capture_properties(&self, records: &mut [Diagnostic]) {
        let Some(text) = &self.text else { return };
        let call = match self.error.downcast_ref::<crate::lifecycle::error::LifecycleError>() {
            Some(crate::lifecycle::error::LifecycleError::Call(failure)) if failure.source_path == self.file => Some(failure),
            _ => None,
        };
        for record in records {
            let Some(source) = record.source.as_ref().filter(|source| !source.inserted && source.file.as_deref() == Some(self.file.as_path())) else { continue };
            if record.display.captured.is_some() { continue; }
            let site = match call {
                Some(failure) => failure.located_site(Some(self.file.clone()), std::sync::Arc::clone(text), true),
                None => {
                    let property = record.event.occurrence().and_then(|event| event.facts().detail().get("property")?.as_str().map(str::to_string));
                    let Some(path) = property.as_deref().and_then(crate::user_events::source::authored_path) else { continue };
                    crate::user_events::source::CapturedSite::frontmatter_property(Some(self.file.clone()), std::sync::Arc::clone(text), &path)
                }
            };
            let Some(site) = site else { continue };
            let mut source = source.clone();
            if source.line.is_none() {
                let caret = site.caret().and_then(|caret| text.get(..caret)).map(|before| {
                    (before.matches('\n').count() + 1, before.rsplit('\n').next().unwrap_or_default().chars().count() + 1)
                });
                source.line = Some(caret.map_or_else(|| site.line(), |(line, _)| line));
                source.column = caret.map(|(_, column)| column);
                record.source = Some(source);
            }
            record.display.captured = Some(std::sync::Arc::new(site));
            crate::user_events::document::refresh(record);
        }
    }
}

impl std::fmt::Display for WithAuthoredSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl Error for WithAuthoredSource {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.error.source()
    }
}

/// The code family every reference record belongs to, which always carries
/// an identity.
pub const REFERENCE_CODE_PREFIX: &str = "dm.reference.";

fn projected_error_diagnostics(error: &(dyn Error + 'static)) -> Vec<Diagnostic> {
    let top = error;
    let mut current = Some(error);
    while let Some(error) = current {
        if let Some(config) = error.downcast_ref::<crate::config::load::ConfigError>() {
            return config_error_diagnostics(config);
        }
        if let Some(markdown) = as_markdown_error(error) {
            return markdown_error_diagnostics(markdown);
        }
        if let Some(shell) = as_shell_error(error) {
            return shell_error_diagnostics(shell);
        }
        if let Some(reference) = error
            .downcast_ref::<ReferenceError>()
            .or_else(|| error.downcast_ref::<Box<ReferenceError>>().map(AsRef::as_ref))
        {
            // A failure composition also raises is projected as it is
            // there, under this error's own words.
            if let ReferenceError::Compose(inner) = reference {
                let mut records = markdown_error_diagnostics(inner);
                if let [record] = records.as_mut_slice() {
                    record.message = top.to_string();
                }
                return records;
            }
            return vec![reference_diagnostic(reference, top.to_string())];
        }
        if let Some(normalization) = error.downcast_ref::<crate::markdown::normalize::NormalizationError>() {
            let record = with_remedy(
                unlocated(normalization_code(normalization), Severity::Error, top.to_string()),
                normalization.remedy(),
            );
            return crate::user_events::document_schema::normalization_records(normalization, &record);
        }
        if let Some(lifecycle) = error.downcast_ref::<crate::lifecycle::error::LifecycleError>()
            && let Some(diagnostic) = lifecycle.call_diagnostic()
        {
            return lifecycle.earlier_warnings().iter().map(warning_diagnostic).chain([diagnostic.clone()]).collect();
        }
        if let Some(expression) = error
            .downcast_ref::<ExpressionError>()
            .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref))
        {
            let record = unlocated(expression_code(expression), Severity::Error, expression.to_string());
            return with_expression_cause(record, expression_cause(error));
        }
        if let Some(list) = error.downcast_ref::<crate::markdown::lists::ListError>() {
            let load = crate::markdown::compose::expression::ListLoadError { error: list.clone(), text: None };
            return vec![list_record(unlocated(list.code().as_str(), Severity::Error, list.to_string()), &load)];
        }
        if let Some(data) = error.downcast_ref::<DataError>() {
            let record = unlocated(data.code().unwrap_or(super::context::report::ComposeWarning::EXPRESSION_EVALUATION_FAILURE_CODE), Severity::Error, data.to_string());
            return data_records(record, data);
        }
        if let Some(records) = error
            .downcast_ref::<simplified_schema::SchemaError>()
            .and_then(|schema| schema_error_diagnostics(schema, Path::new("unknown")))
        {
            return records;
        }
        current = error.source();
    }
    let mut current = Some(error);
    while let Some(cause) = current {
        if cause.downcast_ref::<std::io::Error>().is_some() {
            return vec![unlocated(INPUT_READ_CODE, Severity::Error, error.to_string())];
        }
        current = cause.source();
    }
    vec![unlocated(COMPOSE_FAILURE_CODE, Severity::Error, error.to_string())]
}

/// A configuration load failure as one error record per located problem,
/// each with its file, line, and column, under the error's code
/// (`dm.config.invalid` or `dm.config.reference`).
pub fn config_error_diagnostics(error: &crate::config::load::ConfigError) -> Vec<Diagnostic> {
    error
        .problems()
        .iter()
        .enumerate()
        .map(|(index, problem)| {
            let mut record = Diagnostic {
                source: Some(config_problem_source(problem)),
                ..unlocated(error.code(), Severity::Error, problem.to_string())
            };
            crate::user_events::execution::config_problem(&mut record, error, index);
            record
        })
        .collect()
}

/// A finding a configuration load recorded without failing (the missing
/// user file, a permissions error, an omitted registration) as warnings: one
/// per located problem, or one naming the file when it has none. The created
/// user file ([`crate::config::load::CONFIG_CREATED_CODE`]) is info.
pub fn config_notice_diagnostics(notice: &crate::config::load::ConfigDiagnostic) -> Vec<Diagnostic> {
    if notice.problems.is_empty() {
        let severity =
            if notice.code == crate::config::load::CONFIG_CREATED_CODE { Severity::Info } else { Severity::Warning };
        return vec![Diagnostic {
            source: Some(DiagnosticSource::file_only(Some(notice.file.clone()))),
            ..unlocated(notice.code, severity, notice.message.clone())
        }];
    }
    notice
        .problems
        .iter()
        .map(|problem| Diagnostic {
            source: Some(config_problem_source(problem)),
            ..unlocated(notice.code, Severity::Warning, problem.to_string())
        })
        .collect()
}

/// A refused registration at its authored position, with the other
/// declarations of a conflict attached to the same diagnostic.
pub fn registration_diagnostic(diagnostic: &crate::config::registration::RegistrationDiagnostic) -> Diagnostic {
    let source = |file: &Path, line: Option<usize>, column: Option<usize>| {
        let file = Some(file.to_path_buf());
        match (line, column) {
            (Some(line), Some(column)) => DiagnosticSource::at(file, line, column),
            _ => DiagnosticSource::file_only(file),
        }
    };
    let related = diagnostic.related.iter().map(|related| DiagnosticRelated {
        message: related.message.clone(),
        source: source(&related.file, related.line, related.column),
    }).collect();
    let mut record = Diagnostic {
        source: Some(source(&diagnostic.file, diagnostic.line, diagnostic.column)),
        related,
        event: diagnostic.event.clone(),
        ..unlocated(diagnostic.code, diagnostic.severity, diagnostic.message.clone())
    };
    // Registration classifies every refusal and ambiguity where its typed
    // reason is known; a notice (`dm.host.foreign_document`) has none.
    crate::user_events::document::refresh(&mut record);
    record
}

fn config_problem_source(problem: &crate::config::load::ConfigProblem) -> DiagnosticSource {
    match (problem.line, problem.column) {
        (Some(line), Some(column)) => DiagnosticSource::at(Some(problem.file.clone()), line, column),
        _ => DiagnosticSource::file_only(Some(problem.file.clone())),
    }
}

/// The diagnostics of a failed lifecycle event: its Darkmatter cause's
/// ([`error_diagnostics`]) when it has one, otherwise one
/// [`LIFECYCLE_FAILURE_CODE`] record carrying the failure's complete reason.
/// Its selected occurrence is shared with the handler, including for typed causes.
pub fn lifecycle_failure_diagnostics(failure: &crate::lifecycle::LifecycleErrorInfo) -> Vec<Diagnostic> {
    match &failure.cause {
        Some(cause) => {
            let mut records = error_diagnostics(cause);
            if failure.event.occurrence().is_some()
                && let Some(record) = records.iter_mut().find(|record| record.event.occurrence().is_some())
            {
                record.event = failure.event.clone();
            }
            records
        }
        None => {
            let mut record = unlocated(LIFECYCLE_FAILURE_CODE, Severity::Error, failure.msg.clone());
            record.event = failure.event.clone();
            vec![record]
        }
    }
}

fn markdown_error_diagnostics(error: &MarkdownError) -> Vec<Diagnostic> {
    if let Some((blocking, earlier)) = blocked(error) {
        return warning_diagnostics(earlier.iter().chain(blocking));
    }
    let mut diagnostics = match error.call_diagnostic() {
        // A lifecycle call rejection shows the call warnings found before it.
        Some(diagnostic) => match error.lifecycle_call_refusal() {
            Some((lifecycle, _)) => lifecycle.earlier_warnings().iter().map(warning_diagnostic).chain([diagnostic]).collect(),
            None => vec![diagnostic],
        },
        None => failure_diagnostics(innermost(error)),
    };
    with_iteration_context(error, &mut diagnostics);
    // The failure class its status block shows, when the one record does
    // not already carry it.
    if let ([record], Some(failure)) = (diagnostics.as_mut_slice(), error.resolution_failure())
        && record.reference_details.as_ref().is_none_or(|details| details.failure.is_none())
    {
        let note = format!("failure: {}", resolution_failure_name(failure));
        *record = record.clone().with_display_note(note);
    }
    for record in &mut diagnostics { crate::user_events::document::refresh(record); }
    diagnostics
}

/// Gives every record of a failure the provenance the chain of `error`
/// carries: each enclosing repeated copy's items
/// ([`IterationFailure`](super::collection_blocks::IterationFailure)),
/// outermost first, followed by the items a collection failure itself names;
/// and, for a record with no position of its own or only its directive's
/// opener, the authored site of the innermost copy that proved one. A message that does not already name the
/// path ends with `at <path>`.
fn with_iteration_context(error: &MarkdownError, diagnostics: &mut [Diagnostic]) {
    let mut path = super::expression::iteration::IterationPath::empty();
    let mut location = None;
    let mut current: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(cause) = current {
        if let Some(MarkdownError::InIteration(failure)) = as_markdown_error(cause) {
            path = path.joined(&failure.iteration_path);
            if let Some(found) = failure.location.as_deref().and_then(located) {
                location = Some(found);
            }
        }
        current = cause.source();
    }
    // A repeated gate's site names its expression, narrower than the opener.
    let gate_failure = matches!(innermost(error), MarkdownError::PageBlock(_));
    match innermost(error) {
        MarkdownError::Collection(inner) => path = path.joined(&inner.iteration_path()),
        MarkdownError::Interpolation { cause, .. } => path = path.joined(&cause.callback_path()),
        _ => {}
    }
    let rendered = path.to_string();
    for diagnostic in diagnostics {
        let positioned = diagnostic.source.as_ref().is_some_and(|source| source.line.is_some());
        if (!positioned || gate_failure)
            && let Some((source, span, excerpt)) = location.clone()
        {
            // The record keeps its excerpt only where it still proves the
            // location; otherwise it shows the site's own line.
            let moved = diagnostic.source.as_ref() != Some(&source);
            if moved {
                diagnostic.set_location(Some(source));
                diagnostic.display.excerpt = excerpt;
            }
            diagnostic.span = span;
        }
        if !path.is_empty() {
            if !diagnostic.message.contains(&rendered) {
                diagnostic.message = format!("{} at {rendered}", diagnostic.message);
            }
            diagnostic.set_iteration_path(&path);
        }
    }
}

/// The warning record of one near-miss key advice on `path`'s frontmatter,
/// located at the key as a failure's problem is. `text` is the loaded source
/// the problem's position was drawn from; a problem with no position (a
/// supplied value) captures nothing from it.
pub(crate) fn key_advice_diagnostic(
    problem: &simplified_schema::ValidationProblem,
    path: &Path,
    text: Option<&std::sync::Arc<str>>,
) -> Diagnostic {
    let captured =
        problem.line.and_then(|_| authored_property_site(named(path), text, &property_pointer(problem)));
    let source = match problem.line {
        Some(line) => Some(DiagnosticSource {
            line: Some(line as usize),
            column: problem.column.map(|column| column as usize),
            ..DiagnosticSource::file_only(named(path))
        }),
        None => file_only(named(path)),
    };
    let mut record = Diagnostic {
        source,
        hint: problem.hint.clone(),
        ..unlocated(problem.code.diagnostic_code(), Severity::Warning, problem.message.clone())
    }
    .with_captured(captured);
    crate::user_events::document_schema::validation_problem(&mut record, problem, true);
    record
}

/// `record` with the terminal-only name of the property `problem` is about
/// (its instance path, plus the missing property's name), which a nested
/// problem's message and excerpt do not show. Display notes are not
/// serialized, so the data output is unchanged.
fn with_schema_property(record: Diagnostic, problem: &simplified_schema::ValidationProblem) -> Diagnostic {
    let property: Vec<&str> =
        problem.instance_path.segments().iter().map(String::as_str).chain(problem.property.as_deref()).collect();
    if property.is_empty() {
        return record;
    }
    record.with_display_note(format!("property: {}", property.join("/")))
}

/// Adds nearby file candidates to terminal delivery of a local expression
/// reference miss. Data reports and passive consumers do not perform this
/// directory scan. Existing candidates remain authoritative.
pub fn add_terminal_file_suggestions(records: &mut [Diagnostic], error: &(dyn Error + 'static)) {
    use biscuit_file::{FileReference, FileResolutionContext, ResolutionFailure};
    use super::expression::file_suggestions::{DEFAULT_MAX_SUGGESTIONS, suggest_sibling_files};

    let Some(miss) = expression_cause(error).and_then(ExpressionError::file_reference_diagnostic)
        .filter(|diagnostic| diagnostic.kind == FileRefFailure::NotFound
            && diagnostic.resolution_failure() == ResolutionFailure::NoMatch)
    else { return; };
    let matching = |record: &&mut Diagnostic| {
        record.reference_details.as_ref().is_some_and(|details| {
            details.reference.as_deref() == Some(miss.reference.as_str()) && details.suggestions.is_none()
        })
    };
    let mut matches = records.iter_mut().filter(matching).peekable();
    if matches.peek().is_none() { return; }

    // This display-only plan uses the captured authoring directory without consulting the host.
    let context = FileResolutionContext::from_snapshot(miss.cwd.clone(), None, std::collections::HashMap::new());
    let Some(plan) = FileReference::new(&miss.reference).ok().and_then(|reference| reference.candidate_plan(&context).ok())
    else { return; };
    let Some(expected) = plan.first() else { return; };
    let suggestions = suggest_sibling_files(expected.path(), DEFAULT_MAX_SUGGESTIONS);
    if suggestions.is_empty() { return; }
    for record in matches {
        if let Some(details) = &mut record.reference_details {
            details.suggestions = Some(suggestions.clone());
        }
        crate::user_events::document::refresh(record);
    }
}

/// The records of `leaf`, the deepest Darkmatter error of a failure.
///
/// A schema problem on a property one whole-value `{{ … }}` produced is
/// placed at that expression ([`ExpressionProjector`]), and a direct load's
/// problem also names its data file position. The first problem carries the
/// ordered set for a lifecycle handler and the document description for display.
/// Each problem retains its own report row.
fn failure_diagnostics(leaf: &MarkdownError) -> Vec<Diagnostic> {
    match leaf {
        MarkdownError::SchemaValidationFailed { path, problems, expression_origins, description, .. } if !problems.is_empty() => {
            let mut projector = ExpressionProjector::new(&expression_origins.expressions);
            let mut records: Vec<_> = problems
                .iter()
                .enumerate()
                .map(|(index, problem)| {
                    let expression = projector.project(problem);
                    let authored = expression.as_ref().and_then(|expression| expression.span.as_ref());
                    let mut excerpt = None;
                    let supplier = expression_origins.suppliers.get(&property_pointer(problem));
                    // A supplied value was never written here: only a problem
                    // located in this text captures its authored property.
                    // A missing property has no token of its own, and the
                    // validator's position for it is the mapping that lacks
                    // it: at the root, the frontmatter's first line, which
                    // says nothing about the property.
                    let missing = (problem.code == simplified_schema::ValidationProblemCode::MissingRequired
                        && authored.is_none() && supplier.is_none())
                        .then(|| missing_property_site(named(path), expression_origins.located_in.as_ref(), problem));
                    let captured = match &missing {
                        Some(site) => site.clone(),
                        None => (supplier.is_none() && (authored.is_some() || problem.line.is_some()))
                            .then(|| authored_property_site(named(path), expression_origins.located_in.as_ref(), &property_pointer(problem)))
                            .flatten(),
                    };
                    let source = match (authored, problem.line) {
                        (None, _) if missing.is_some() => match &captured {
                            Some(site) => Some(DiagnosticSource { line: Some(site.line()), ..DiagnosticSource::file_only(named(path)) }),
                            None => file_only(named(path)),
                        },
                        (Some(span), _) => {
                            excerpt = expression_origins.located_in.as_ref().and_then(|text| {
                                DiagnosticExcerpt::anchored(named(path), text, span.range(), span.line(), span.column())
                            });
                            Some(DiagnosticSource::at(named(path), span.line(), span.column()))
                        }
                        (None, Some(line)) => {
                            let (line, column) = (line as usize, problem.column.map(|column| column as usize));
                            // A problem's column counts bytes of its line.
                            excerpt = expression_origins.located_in.as_ref().and_then(|text| {
                                let caret = column.map(|column| column.saturating_sub(1));
                                DiagnosticExcerpt::anchored_line(named(path), text, line, column, caret)
                            });
                            Some(DiagnosticSource { line: Some(line), column, ..DiagnosticSource::file_only(named(path)) })
                        }
                        (None, None) => file_only(named(path)),
                    };
                    let record = Diagnostic {
                        code: problem.code.diagnostic_code().to_string(),
                        severity: Severity::Error,
                        message: problem.message.clone(),
                        source,
                        expected_type: None,
                        actual_type: None,
                        span: authored.map(crate::markdown::AuthoredSpan::range),
                                        reference_details: schema_file_reference_details(problem),
                        data_location: expression.and_then(|expression| expression.data),
                        grants_needed: None,
                        contract_violation: None,
                        related: Vec::new(),
                        detail: None,
                        schema_default: problem
                            .default
                            .as_ref()
                            .map(crate::markdown::compose::expression::SchemaDefaultOrigin::from),
                        // A problem with no advice of its own keeps its line
                        // of the failure's remedy.
                        hint: Some(problem.hint.clone().unwrap_or_else(|| {
                            crate::markdown::errors::blocks::schema_problem_remedy(problem)
                        })),
                        notes: Vec::new(),
                        trail: crate::findings::Trail::default(),
                        identity: Default::default(),
                        display: Default::default(),
                        event: Default::default(),
                    }
                    .with_excerpt(excerpt)
                    .with_captured(captured);
                    let mut record = with_schema_property(record, problem);
                    if index == 0 && let Some(description) = description.as_deref().filter(|text| !text.trim().is_empty()) {
                        record.display.descriptions.push(description.to_string());
                    }
                    validation_problem_with_supplier(&mut record, problem, supplier, true);
                    record
                })
                .collect();
            if records.len() > 1 {
                let sites = problems.iter().zip(&records).map(|(problem, record)| {
                    let supplier = expression_origins.suppliers.get(&property_pointer(problem));
                    (problem, ValidationProblemSite::from_supplier(record.source.clone(), supplier))
                }).collect::<Vec<_>>();
                retain_validation_problems(&mut records[0], &sites);
            }
            records
        }
        MarkdownError::Normalization(error) => {
            crate::user_events::document_schema::normalization_records(error, &leaf_diagnostic(leaf))
        }
        MarkdownError::ShellExpansion(shell) => shell_error_diagnostics(shell),
        MarkdownError::SchemaValidationFailed { path, source: Some(source), .. }
            if let Some(records) = source.downcast_ref::<simplified_schema::SchemaError>().and_then(|schema| schema_error_diagnostics(schema, path)) =>
        {
            records
        }
        _ => with_expression_cause(leaf_diagnostic(leaf), expression_cause(leaf)),
    }
}

/// The reference fields of a schema problem about a `file`-typed value: the
/// value as written and its failure class, which a host prints as its
/// `failure:` row. `None` for every other problem.
fn schema_file_reference_details(problem: &simplified_schema::ValidationProblem) -> Option<ReferenceDetails> {
    let diagnostic = problem.file_reference.as_ref()?;
    let raw = match diagnostic {
        simplified_schema::FileReferenceDiagnostic::InvalidSyntax { raw }
        | simplified_schema::FileReferenceDiagnostic::ResolutionFailed { raw, .. }
        | simplified_schema::FileReferenceDiagnostic::NoMatch { raw, .. } => raw,
    };
    Some(ReferenceDetails {
        reference: Some(raw.clone()),
        failure: Some(resolution_failure_name(diagnostic.resolution_failure()).to_string()),
        ..ReferenceDetails::default()
    })
}

/// The coded records of a schema preparation failure: a template's
/// ([`template_diagnostics`]), or one record per typed definition problem.
/// A conflicting host trigger keeps its existing legacy code; other definition
/// failures keep the schema-preparation code.
pub fn schema_error_diagnostics(error: &simplified_schema::SchemaError, document: &Path) -> Option<Vec<Diagnostic>> {
    if let Some(records) = template_diagnostics(error, document) { return Some(records); }
    let code = if matches!(error, simplified_schema::SchemaError::HostTriggerConflict(_)) {
        crate::config::registration::merge::HOST_TRIGGER_CONFLICT_CODE
    } else { simplified_schema::SCHEMA_PREPARE_CODE };
    let file = match error {
        simplified_schema::SchemaError::HostTriggerConflict(conflict) => conflict.document.clone().or_else(|| named(document)),
        _ => named(document),
    };
    let base = Diagnostic { source: file_only(file), ..unlocated(code, Severity::Error, error.to_string()) };
    Some(crate::user_events::document_schema::schema_error_records(error, &base, true))
}

/// The records of a schema that is a template: each slot's own failure,
/// at the slot, when its resolution failed (an unapproved read's record
/// names the `grants_needed`), and `dm.schema.slot_pending` at `document`
/// when it was not resolved for this run. `None` for any other schema
/// error.
///
/// A host that validates without composing (`md schema validate`) reports a
/// template's failure through this.
pub fn template_diagnostics(error: &simplified_schema::SchemaError, document: &Path) -> Option<Vec<Diagnostic>> {
    use crate::markdown::schemas::slots::codes::SLOT_PENDING_CODE;
    match error {
        simplified_schema::SchemaError::SlotResolution(failure) => {
            Some(slot_resolution_diagnostics(&failure.error, &|slot| failure_text(failure, slot)))
        }
        simplified_schema::SchemaError::UnresolvedSlots(_) => Some(vec![Diagnostic {
            source: file_only(named(document)),
            ..unlocated(SLOT_PENDING_CODE, Severity::Error, error.to_string())
        }]),
        _ => None,
    }
}

/// The deepest expression error in `error`'s source chain, callbacks
/// unwrapped: the evaluation failure a stage's wrapper reports.
fn expression_cause<'e>(error: &'e (dyn Error + 'static)) -> Option<&'e ExpressionError> {
    let mut found = None;
    let mut current = Some(error);
    while let Some(cause) = current {
        if let Some(expression) = cause
            .downcast_ref::<ExpressionError>()
            .or_else(|| cause.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref))
        {
            found = Some(expression.without_callbacks());
        }
        current = cause.source();
    }
    found
}

/// `record`, the failure's record, with what its expression `cause` adds:
/// the reference fields of a file-reference failure, or a `load_data`
/// failure's code and data positions (several records for a contract
/// mismatch). Every record keeps `record`'s `source` and `span`.
fn with_expression_cause(record: Diagnostic, cause: Option<&ExpressionError>) -> Vec<Diagnostic> {
    if let Some(data) = cause.and_then(ExpressionError::data_failure) {
        return match crate::markdown::schemas::slots::host::contract_template_failure(data) {
            Some(failure) => contract_template_records(record, failure),
            None => data_records(record, data),
        };
    }
    match cause {
        Some(ExpressionError::List(list)) => vec![list_record(record, list)],
        Some(ExpressionError::FileReference(diagnostic)) => vec![with_file_reference(record, diagnostic)],
        Some(ExpressionError::RemoteRead { function, reference, .. }) => {
            vec![with_failed_fetch(record, function, reference)]
        }
        Some(ExpressionError::SchemaFileRead { file, .. }) => vec![with_file_reference(record, file)],
        Some(ExpressionError::SlotReadRefused {
            refusal: crate::markdown::compose::expression::read_gate::GateRefusal::ApprovalRequired { needed },
            ..
        }) => vec![Diagnostic {
            grants_needed: Some(needed.iter().map(crate::markdown::compose::expression::diagnostics::GrantNeeded::of).collect()),
            ..record
        }],
        _ => vec![record],
    }
}

/// `record`, a slot whose `load_data` contract named a template, once per
/// record of that template's failed slots: each keeps its own code and what
/// its cause adds (a `data_location`, the `grants_needed`, reference
/// fields), as it would had it failed in this slot, while `record`'s
/// `source`, `span`, and message stay primary. The diagnostic model has no
/// secondary location, so the inner slot's own position is not published.
fn contract_template_records(record: Diagnostic, failure: &simplified_schema::SlotResolutionFailure) -> Vec<Diagnostic> {
    slot_resolution_records(&failure.error, &|slot| failure_text(failure, slot))
        .into_iter()
        .map(|(_, inner)| {
            let mut inner = Diagnostic { message: record.message.clone(), source: record.source.clone(), span: record.span.clone(), ..inner }
                .with_iteration_path(&record.iteration_path());
            crate::user_events::document::refresh(&mut inner);
            inner
        })
        .collect()
}

fn with_file_reference(mut record: Diagnostic, diagnostic: &FileReferenceDiagnostic) -> Diagnostic {
    let details = record.reference_details.clone().unwrap_or_else(|| file_reference_details(diagnostic));
    if let Some(hint) = diagnostic.glob_hint() { record = record.with_note(hint); }
    Diagnostic { reference_details: Some(details), ..record }
}

/// A read-side function's failed fetch from an allowed host, in the words a
/// reference check uses for a remote that answered with an error or not at
/// all: `unreachable`, and the `io` class of a file that exists but could not
/// be read. The host was allowed, so it is never `remote check disabled`.
fn with_failed_fetch(record: Diagnostic, function: &str, reference: &str) -> Diagnostic {
    let details = record.reference_details.clone().unwrap_or_else(|| ReferenceDetails {
        reason: Some(ReferenceIssueCode::RemoteUnreachable.reason_phrase().to_string()),
        construct: Some(format!("{function}()")),
        reference: Some(reference.to_string()),
        failure: Some(resolution_failure_name(biscuit_file::ResolutionFailure::Io).to_string()),
        reports_inclusion: false,
        base: None,
        resolved: None,
        searched: None,
        suggestions: None,
    });
    Diagnostic { reference_details: Some(details), ..record }
}

/// A read-side function's failed file reference in the reference records'
/// vocabulary. `reason` is left out for a class no reference phrase names
/// (an I/O failure, a missing anchor, other invalid syntax).
fn file_reference_details(diagnostic: &FileReferenceDiagnostic) -> ReferenceDetails {
    use biscuit_file::{FileReferenceError, ResolutionFailure};
    let failure = diagnostic.resolution_failure();
    let reason = match (diagnostic.kind, failure, diagnostic.source.as_deref()) {
        (FileRefFailure::RemoteNotEnabled | FileRefFailure::RemoteDenied | FileRefFailure::RemoteNeedsApproval, ..) => {
            Some(ReferenceIssueCode::RemoteDisallowed)
        }
        (_, ResolutionFailure::NoMatch, _) => Some(ReferenceIssueCode::MissingLocalTarget),
        (_, _, Some(FileReferenceError::UnsupportedScheme { .. })) => Some(ReferenceIssueCode::UnsupportedScheme),
        (_, _, Some(FileReferenceError::InvalidUrl(_))) => Some(ReferenceIssueCode::InvalidUrl),
        _ => None,
    };
    ReferenceDetails {
        reason: reason.map(|code| code.reason_phrase().to_string()),
        construct: Some(format!("{}()", diagnostic.function)),
        reference: Some(diagnostic.reference.clone()),
        failure: Some(resolution_failure_name(failure).to_string()),
        reports_inclusion: false,
        base: None,
        resolved: None,
        searched: None,
        suggestions: None,
    }
}

/// `record`, a `load_data` call whose list did not render, with the list
/// failure's code and its authored place as the `data_location`: the list
/// source, or the schema file a list declaration names when the failure is
/// there, whose list reference is kept as a related location. A place is
/// positioned only where a position is proven: the one the failure carries,
/// or the pointer's value in the list's text the call held.
fn list_record(record: Diagnostic, list: &crate::markdown::compose::expression::ListLoadError) -> Diagnostic {
    let error = &list.error;
    // The call's text is the list's: the referring file when the failure is
    // in a file the list names, else the failure's own source.
    let list_file = error.reference().map(|(file, _)| file).or(error.source_file());
    let in_list = |file: &std::path::Path, pointer: &str| -> Option<(usize, usize)> {
        if Some(file) != list_file {
            return None;
        }
        let text = list.text.as_deref()?;
        let segments: Vec<String> = pointer.split('/').skip(1).map(|token| token.replace("~1", "/").replace("~0", "~")).collect();
        let loaded = simplified_schema::yaml_documents::load_yaml_document(text, file).ok()?;
        let range = loaded.positions.byte_range(&simplified_schema::yaml_documents::locating_problem(&segments))?;
        biscuit_file::source_position(text, range.start)
    };
    let data_location = error.source_file().map(|file| {
        let position = error.position().or_else(|| in_list(file, error.property()));
        DataLocation {
            file: biscuit_file::to_forward_slash_string(file),
            pointer: Some(error.property().to_string()),
            line: position.map(|(line, _)| line),
            column: position.map(|(_, column)| column),
            byte_offset: None,
        }
    });
    let mut related = record.related.clone();
    if let Some((file, pointer)) = error.reference() {
        let position = in_list(file, pointer);
        related.push(DiagnosticRelated {
            message: format!("the list names the schema file at `{pointer}`"),
            source: DiagnosticSource {
                file: Some(file.to_path_buf()),
                line: position.map(|(line, _)| line),
                column: position.map(|(_, column)| column),
                section: None,
                inserted: false,
            },
        });
    }
    let notes = error.row().map(|row| vec![format!("row {row} of the list")]).unwrap_or_default();
    let mut record = Diagnostic { code: error.code().as_str().to_string(), data_location, notes, related, ..record };
    crate::user_events::document_schema::list_error(&mut record, error, true);
    record
}

/// The records of a `load_data` failure reported at `record`'s site.
fn data_records(record: Diagnostic, error: &DataError) -> Vec<Diagnostic> {
    let Some(code) = error.code() else {
        return match error {
            DataError::FileReference(diagnostic) | DataError::ContractImport(diagnostic) => {
                vec![with_file_reference(record, diagnostic)]
            }
            _ => vec![record],
        };
    };
    let record = Diagnostic { code: code.to_string(), ..record };
    match error {
        DataError::Malformed { identity, location, .. } => {
            let DataSourceLocation { byte_offset, pointer, line, column } = (**location).clone();
            let data_location = DataLocation { file: identity.read_set_entry(), pointer, line, column, byte_offset };
            vec![Diagnostic { data_location: Some(data_location), ..record }]
        }
        DataError::ContractMismatch { identity, format, written, failure, text, table, wrapped, list } => {
            let mismatch = Mismatch {
                file: identity.read_set_entry(),
                written,
                text,
                table: table.as_deref(),
                wrapped: *wrapped,
                list: list.as_deref(),
            };
            contract_records(record, &mismatch, *format, failure)
        }
        _ => vec![record],
    }
}

/// What every record of one contract mismatch shares.
struct Mismatch<'a> {
    file: String,
    written: &'a str,
    text: &'a str,
    table: Option<&'a TabularSource>,
    /// The root was a scalar wrapped in a one-element array.
    wrapped: bool,
    /// The rendered list the value was, whose rows place each path.
    list: Option<&'a crate::markdown::lists::RenderedList>,
}

impl Mismatch<'_> {
    fn message(&self, detail: impl std::fmt::Display) -> String {
        format!("load_data(): `{}` does not match `{}`: {detail}", self.file, self.written)
    }
}

/// Added to an unexpected `<<` key's record: the YAML loader keeps a merge
/// key as an ordinary key, so an author expecting inheritance learns why.
const MERGE_KEY_HINT: &str = "YAML merge keys are not applied, so `<<` is read as an ordinary key.";

/// One record per violating location, in file order: by source position,
/// then (for YAML the file cannot position, and for a missing member or
/// slot) by parsed container order, the engine's declaration order breaking
/// ties. Past [`CONTRACT_RECORD_CAP`], one record at the call site counts
/// the rest.
fn contract_records(
    record: Diagnostic,
    mismatch: &Mismatch<'_>,
    format: biscuit_file::DataFormat,
    failure: &simplified_schema::coercion::ConversionError,
) -> Vec<Diagnostic> {
    use simplified_schema::coercion::{ActualKind, FailureReason, PathSegment};
    let mut locator = SourceLocator::new(format, mismatch.text, mismatch.table);
    let mut placed: Vec<_> = failure
        .located_failures()
        .into_iter()
        .map(|violation| {
            let (source, exact) = located_path(&violation.failure.path, mismatch.wrapped, mismatch.list);
            let place = locator.place(&source, exact && violation.actual == ActualKind::Missing);
            let detail = violation.failure.to_string();
            let detail = match violation.failure.reason {
                FailureReason::NoOptionAccepts { .. } => cut_union_detail(&detail),
                FailureReason::UnexpectedProperty
                    if format == biscuit_file::DataFormat::Yaml
                        && matches!(violation.failure.path.last(), Some(PathSegment::Key(key)) if key == "<<") =>
                {
                    format!("{detail}. {MERGE_KEY_HINT}")
                }
                _ => detail,
            };
            let expected = if violation.pointer.is_empty() {
                mismatch.written.to_string()
            } else {
                violation.expected.to_string()
            };
            // A wrapped scalar's pointers name the document, not the array,
            // and a rendered list's name the authored values in its source.
            let pointer = if mismatch.wrapped || mismatch.list.is_some() {
                simplified_schema::coercion::json_pointer(&source)
            } else {
                violation.pointer
            };
            let notes = match (mismatch.list, violation.failure.path.first()) {
                (Some(list), Some(PathSegment::Index(row))) => list
                    .rows()
                    .get(*row)
                    .map(|rendered| vec![format!("rendered from row {} of the list", rendered.ordinal() + 1)])
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let data_location = DataLocation {
                file: mismatch.file.clone(),
                pointer: Some(pointer),
                line: place.position.map(|(line, _)| line),
                column: place.position.map(|(_, column)| column),
                byte_offset: None,
            };
            let diagnostic = Diagnostic {
                message: mismatch.message(detail),
                expected_type: Some(expected),
                actual_type: Some(violation.actual.as_str().to_string()),
                data_location: Some(data_location),
                contract_violation: Some(ContractViolation::of(&violation.failure.reason)),
                notes,
                event: Default::default(),
                ..record.clone()
            };
            (place.order, diagnostic)
        })
        .collect();
    placed.sort_by(|left, right| left.0.cmp(&right.0));
    let omitted = placed.len().saturating_sub(CONTRACT_RECORD_CAP);
    let mut records: Vec<Diagnostic> = placed.into_iter().take(CONTRACT_RECORD_CAP).map(|(_, record)| record).collect();
    if omitted > 0 {
        let more = if omitted == 1 { "1 more violation is".to_string() } else { format!("{omitted} more violations are") };
        records.push(Diagnostic { message: mismatch.message(format_args!("{more} not listed")), event: Default::default(), ..record });
    }
    records
}

/// Where a destination schema problem's value came from, when a whole-value
/// expression produced its top-level property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProblemExpression {
    /// The expression's authored span, the problem's primary location.
    pub(crate) span: Option<crate::markdown::AuthoredSpan>,
    /// The value's position in the data file, for a direct load whose value
    /// the problem's path names; `None` for a derived value, a value a schema
    /// default supplied, and a path the loaded value does not hold.
    pub(crate) data: Option<DataLocation>,
}

/// The data-file position of each of `problems` (destination schema
/// problems of top-level properties) whose property `origins` records as a
/// direct load, in the problems' order; `None` where no position is proven.
/// The same projection composition's records use, so an editor names the
/// same place.
pub fn data_locations(
    problems: &[simplified_schema::ValidationProblem],
    origins: &std::collections::BTreeMap<String, crate::markdown::ExpressionMetadata>,
) -> Vec<Option<DataLocation>> {
    let mut projector = ExpressionProjector::new(origins);
    problems.iter().map(|problem| projector.project(problem).and_then(|projected| projected.data)).collect()
}

/// Projects the problems of one schema failure onto the expressions that
/// produced their properties, with one [`SourceLocator`] per property's
/// source. The structured records and the status block both use it, so they
/// name the same positions.
pub(crate) struct ExpressionProjector<'a> {
    origins: &'a std::collections::BTreeMap<String, crate::markdown::ExpressionMetadata>,
    locators: std::collections::HashMap<&'a str, SourceLocator<'a>>,
}

impl<'a> ExpressionProjector<'a> {
    pub(crate) fn new(origins: &'a std::collections::BTreeMap<String, crate::markdown::ExpressionMetadata>) -> Self {
        Self { origins, locators: std::collections::HashMap::new() }
    }

    /// The expression that produced `problem`'s property, or `None` when no
    /// whole-value expression did.
    ///
    /// The data position follows the loader's convention: the problem's path
    /// without its property, read as keys and indexes against the loaded
    /// value; a missing member at its parent; an unknown member at the member
    /// itself; a wrapped scalar's element at the document root.
    pub(crate) fn project(&mut self, problem: &simplified_schema::ValidationProblem) -> Option<ProblemExpression> {
        use simplified_schema::ValidationProblemKind;
        use simplified_schema::coercion::{PathSegment, json_pointer};
        let (key, rest) = problem.instance_path.segments().split_first()?;
        let (key, metadata) = self.origins.get_key_value(key.as_str())?;
        let data = metadata.load.as_deref().filter(|_| problem.default.is_none()).and_then(|load| {
            let mut segments = typed_segments(&metadata.value, rest)?;
            let missing = problem.kind == ValidationProblemKind::Missing;
            match (missing, &problem.property, &problem.offending_property) {
                (true, Some(property), _) => segments.push(PathSegment::Key(property.clone())),
                (false, _, Some(unknown)) => segments.push(PathSegment::Key(unknown.clone())),
                (true, None, _) => return None,
                (false, _, None) => {}
            }
            let (source, exact) = located_path(&segments, load.wrapped, load.list.as_deref());
            let locator = self
                .locators
                .entry(key.as_str())
                .or_insert_with(|| SourceLocator::new(load.format, &load.text, load.table.as_ref()));
            let place = locator.place(&source, exact && missing);
            Some(DataLocation {
                file: load.identity.read_set_entry(),
                pointer: Some(json_pointer(&source)),
                line: place.position.map(|(line, _)| line),
                column: place.position.map(|(_, column)| column),
                byte_offset: None,
            })
        });
        Some(ProblemExpression { span: metadata.span.clone(), data })
    }
}

/// `pointer`'s segments as the keys and indexes of `value`, or `None` when
/// `value` does not hold that path.
fn typed_segments(value: &serde_json::Value, pointer: &[String]) -> Option<Vec<simplified_schema::coercion::PathSegment>> {
    use simplified_schema::coercion::PathSegment;
    let mut node = value;
    let mut segments = Vec::with_capacity(pointer.len());
    for segment in pointer {
        match node {
            serde_json::Value::Array(items) => {
                let index: usize = segment.parse().ok()?;
                node = items.get(index)?;
                segments.push(PathSegment::Index(index));
            }
            serde_json::Value::Object(members) => {
                node = members.get(segment)?;
                segments.push(PathSegment::Key(segment.clone()));
            }
            _ => return None,
        }
    }
    Some(segments)
}

/// The path in the parsed document of the value at `path` of the loaded
/// value, and whether it names that value itself (so a missing one is
/// positioned at its parent): a rendered list's rows are placed through
/// their origins ([`rendered_source_path`]), every other value as
/// [`source_path`] places it.
fn located_path(
    path: &[simplified_schema::coercion::PathSegment],
    wrapped: bool,
    list: Option<&crate::markdown::lists::RenderedList>,
) -> (Vec<simplified_schema::coercion::PathSegment>, bool) {
    match list {
        Some(list) => rendered_source_path(list, path),
        None => (source_path(path, wrapped).to_vec(), true),
    }
}

/// The path in the parsed document of the value at `path` of the loaded
/// value: a wrapped scalar's index 0 is the document's root, and a later
/// index, which the document does not hold, is placed at the root too.
fn source_path(path: &[simplified_schema::coercion::PathSegment], wrapped: bool) -> &[simplified_schema::coercion::PathSegment] {
    match path.split_first() {
        Some((simplified_schema::coercion::PathSegment::Index(0), rest)) if wrapped => rest,
        Some((simplified_schema::coercion::PathSegment::Index(_), _)) if wrapped => &path[..0],
        _ => path,
    }
}

/// `detail`, a union violation's text, with at most [`UNION_DETAIL_LINES`]
/// lines after its first, and an ellipsis line when any were cut.
fn cut_union_detail(detail: &str) -> String {
    let mut lines = detail.lines();
    let mut kept: Vec<&str> = lines.by_ref().take(1 + UNION_DETAIL_LINES).collect();
    if lines.next().is_some() {
        kept.push("    …");
    }
    kept.join("\n")
}

/// A position [`located`] proved: where it is, the bytes it covers, and its
/// authored line.
type Located = (DiagnosticSource, Option<std::ops::Range<usize>>, Option<DiagnosticExcerpt>);

/// Where `source` is in its file, the bytes it covers, and its line: a file
/// alone, with no line, when its span was not proven.
fn located(source: &SourceRef) -> Option<Located> {
    match source {
        SourceRef::OnDiskSpan { context, span } => Some((
            DiagnosticSource::at(context_file(context), span.line(), span.column()),
            Some(span.range()),
            authored_excerpt(context, span),
        )),
        SourceRef::OnDisk(context) => context_source(context).map(|source| (source, None, None)),
        SourceRef::Supplied { .. } | SourceRef::Effective { .. } => None,
    }
}

/// The line of `ctx`'s loaded text holding `authored`, caret at its first
/// byte, for a record located at `authored` in [`context_file`]. The loaded
/// text is retained with it as the site's context.
fn authored_excerpt(ctx: &SourceContext, authored: &crate::markdown::types::AuthoredSpan) -> Option<DiagnosticExcerpt> {
    DiagnosticExcerpt::anchored(context_file(ctx), &ctx.content, authored.range(), authored.line(), authored.column())
}

/// One-based `line` of `ctx`'s loaded text, for a record located at that
/// line of [`context_file`] at `column` (the caret's byte in the line).
fn line_excerpt(ctx: &SourceContext, line: usize, column: Option<(usize, usize)>) -> Option<DiagnosticExcerpt> {
    let (column, caret) = column.unzip();
    DiagnosticExcerpt::anchored_line(context_file(ctx), &ctx.content, line, column, caret)
}

fn leaf_diagnostic(error: &MarkdownError) -> Diagnostic {
    let message = error.to_string();
    let mut span = None;
    let mut excerpt = None;
    let mut proven = |source: Option<&SourceRef>| {
        let (source, range, line) = source.and_then(located)?;
        span = range;
        excerpt = line;
        Some(source)
    };
    let (code, source) = match error {
        MarkdownError::FrontmatterParse { ctx, source, .. } => (
            FRONTMATTER_PARSE_CODE,
            match source.location() {
                Some(location) => {
                    let line = frontmatter_file_line(ctx, location.line());
                    let column = location.column().max(1);
                    excerpt = yaml_error_excerpt(ctx, line, column);
                    Some(DiagnosticSource::at(context_file(ctx), line, column))
                }
                None => context_source(ctx),
            },
        ),
        MarkdownError::FrontmatterFenceMismatch { ctx, line, .. } => {
            // A near-miss fence may be indented: its column is where its
            // dashes start, and a line this text does not hold proves none.
            let start = biscuit_file::SourcePositions::new(&*ctx.content).line(*line).map(|text| {
                let fence = text.trim_start_matches('\u{feff}');
                let indent = fence.len() - fence.trim_start().len();
                let caret = if indent == 0 { 0 } else { text.len() - fence.len() + indent };
                (fence[..indent].chars().count() + 1, caret)
            });
            excerpt = line_excerpt(ctx, *line, start);
            let source = match start {
                Some((column, _)) => DiagnosticSource::at(context_file(ctx), *line, column),
                None => DiagnosticSource { line: Some(*line), ..DiagnosticSource::file_only(context_file(ctx)) },
            };
            (FRONTMATTER_PARSE_CODE, Some(source))
        }
        MarkdownError::SchemaValidationFailed { path, .. } => (simplified_schema::SCHEMA_PREPARE_CODE, file_only(named(path))),
        MarkdownError::FileLoad(_) | MarkdownError::UrlFetch(_) => (INPUT_READ_CODE, None),
        MarkdownError::Interpolation { source, cause, expression, .. } => (
            expression_code(cause),
            match spread_operand_source(source, expression, cause) {
                Some((source, range, line)) => {
                    span = Some(range);
                    excerpt = line;
                    Some(source)
                }
                None => proven(Some(source.as_ref())),
            },
        ),
        // A target failure's code is its own; its site, when it names one,
        // is the inclusion that named the target.
        MarkdownError::Transclusion(located) => {
            let inner = located.without_site();
            (
            transclusion_code(inner),
            match inner {
                _ if let Some(site) = located.inclusion_site() => inclusion_site_source(site, &mut span, &mut excerpt),
                TransclusionError::ConditionEval { ctx, authored, .. }
                | TransclusionError::ConditionParse { ctx, authored, .. } => {
                    condition_source(ctx, authored.as_ref(), &mut span, &mut excerpt)
                }
                TransclusionError::ParseDirective { ctx, line, authored, .. } => {
                    parse_failure_source(ctx, *line, authored.as_ref(), &mut span, &mut excerpt)
                }
                // The section's key line when the document wrote the value;
                // a supplier's value names the supplier's own position, or
                // the container file alone.
                TransclusionError::SectionShape { ctx, line, supplier, .. } => match supplier.as_ref().and_then(|s| s.at()) {
                    Some((file, at)) => {
                        span = Some(at.range());
                        Some(DiagnosticSource::at(named(file), at.line(), at.column()))
                    }
                    None => parse_failure_source(ctx, *line, None, &mut span, &mut excerpt),
                },
                // The directive's line is in the current body, so only the
                // file is authored.
                TransclusionError::InvalidReference { ctx, .. }
                | TransclusionError::InvalidFrontmatterAssignment { ctx, .. }
                | TransclusionError::InvalidReassignedFrontmatterProperty { ctx, .. } => context_source(ctx),
                // The last document on the chain before the repeat wrote the
                // directive that closes the cycle. A chain's line is not
                // that directive's.
                TransclusionError::CycleDetected { chain } => {
                    file_only(chain.iter().rev().nth(1).and_then(|(path, _)| named(path)))
                }
                _ => None,
            },
            )
        }
        MarkdownError::PageBlock(inner) => match inner.as_ref() {
            PageBlockError::Condition(condition) => match condition.as_ref() {
                ConditionError::Parse { ctx, authored, .. } => (
                    ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE,
                    condition_source(ctx, authored.as_ref(), &mut span, &mut excerpt),
                ),
                ConditionError::Eval { ctx, authored, cause, .. } => {
                    (evaluation_code(cause), condition_source(ctx, authored.as_ref(), &mut span, &mut excerpt))
                }
            },
            // The parser counts lines in the current body: published only
            // where the stage placed them in the file.
            PageBlockError::ParseDirective { ctx, authored, .. }
            | PageBlockError::UnmatchedEnd { ctx, authored, .. }
            | PageBlockError::UnterminatedBlock { ctx, authored, .. } => {
                (DIRECTIVE_PARSE_CODE, condition_source(ctx, authored.as_ref(), &mut span, &mut excerpt))
            }
        },
        MarkdownError::Collection(inner) => (inner.code(), proven(inner.site().map(|site| site.source.as_ref()))),
        MarkdownError::ShellBlock(inner) => (SHELL_FAILURE_CODE, shell_block_source(inner, &mut span, &mut excerpt)),
        MarkdownError::Reference(inner) => {
            (reference_error_code(inner), reference_error_source(inner, &mut span, &mut excerpt))
        }
        MarkdownError::ParameterBinding { .. } | MarkdownError::CallerFileClassificationChanged { .. } => {
            (PARAMETER_BINDING_CODE, None)
        }
        MarkdownError::Setter { .. } => (SETTER_INVALID_CODE, None),
        // The document holding the directive, which for a transcluded child
        // is not the composed one, at the directive's opener when its line is
        // authored. A context identity is no file.
        MarkdownError::TocLinking(inner) => {
            (toc_linking_code(inner), directive_source(inner.document(), inner.authored(), &mut span, &mut excerpt))
        }
        MarkdownError::FileLinks(inner) => {
            (file_links_code(inner), directive_source(inner.document(), inner.authored(), &mut span, &mut excerpt))
        }
        MarkdownError::Normalization(inner) => (normalization_code(inner), None),
        _ => (COMPOSE_FAILURE_CODE, None),
    };
    let record = Diagnostic {
        code: code.to_string(),
        severity: Severity::Error,
        message,
        source,
        expected_type: None,
        actual_type: None,
        span,
        reference_details: match error {
            MarkdownError::Reference(inner) => reference_error_details(inner),
            // A target's file-reference failure is a reference check that
            // could not run, as the reference graph reports it.
            MarkdownError::Transclusion(inner) => inner.resolution_failure().map(|failure| ReferenceDetails {
                failure: Some(resolution_failure_name(failure).to_string()),
                ..Default::default()
            }),
            _ => None,
        },
        data_location: None,
        grants_needed: None,
        contract_violation: None,
        detail: None,
        schema_default: None,
        related: Vec::new(),
        hint: None,
        notes: Vec::new(),
        trail: crate::findings::Trail::default(),
        identity: Default::default(),
        display: Default::default(),
        event: Default::default(),
    }
    .with_excerpt(excerpt);
    // A failure's hint is its one remedy (`MarkdownError::remedy`), the
    // same its status block shows.
    match error {
        MarkdownError::Transclusion(inner) if matches!(inner.without_site(), TransclusionError::PendingSectionTarget { .. }) => {
            Diagnostic { message: inner.without_site().to_string(), hint: Some(inner.remedy()), ..record }
        }
        MarkdownError::Transclusion(inner) => with_missing_target(Diagnostic { hint: Some(inner.remedy()), ..record }, inner),
        _ => with_remedy(record, error.remedy()),
    }
}

/// `record` with `remedy`: a fix as its hint, a missing one as a note that
/// says why.
pub(crate) fn with_remedy(mut record: Diagnostic, remedy: crate::markdown::errors::Remedy) -> Diagnostic {
    match remedy {
        crate::markdown::errors::Remedy::Fix(text) => record.hint = Some(text),
        crate::markdown::errors::Remedy::None(reason) => record.notes.push(reason.reason().to_string()),
    }
    record
}

/// `record`, of an inclusion whose target `error` proved missing, worded and
/// detailed by the shared missing-target builder: the construct, the written
/// and resolved reference, the directory it was resolved against, nearby
/// files, and the file to create. Any other failure, or a missing target
/// whose construct is unknown, is unchanged.
fn with_missing_target(record: Diagnostic, error: &TransclusionError) -> Diagnostic {
    let Some(missing) = error.target_not_found_details() else {
        return record;
    };
    let (Some(construct), Some(resolution)) = (missing.construct, missing.resolution.as_deref()) else {
        return record;
    };
    // The record's hint is the failure's remedy, which this builder words.
    let mut memo = crate::findings::reference::ListingMemo::new();
    let Some(built) = crate::findings::reference::missing_target(&record.code, construct, resolution, &mut memo) else {
        return record;
    };
    // A supplied section value has no place in the document: the message
    // names who supplied it (the JSON source has no supplier field).
    let message = match error.inclusion_site().and_then(|site| site.supplier()).or(missing.supplier.as_ref()) {
        Some(supplier) => format!("{} (the value came from {})", built.message, supplier.noun()),
        None => built.message,
    };
    Diagnostic {
        message,
        reference_details: built.reference_details,
        hint: built.hint,
        notes: built.notes,
        ..record
    }
}

/// The code of a transclusion failure, past any inclusion site.
pub(crate) fn transclusion_code(error: &TransclusionError) -> &'static str {
    match error.without_site() {
        TransclusionError::ParseDirective { .. } | TransclusionError::SectionShape { .. } => DIRECTIVE_PARSE_CODE,
        TransclusionError::ConditionEval { cause, .. } => evaluation_code(cause),
        TransclusionError::ConditionParse { .. } => ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE,
        TransclusionError::InvalidReference { .. } | TransclusionError::FileReference(_) => REFERENCE_FAILURE_CODE,
        TransclusionError::Io(_) if error.resolution_failure() == Some(biscuit_file::ResolutionFailure::NoMatch) => {
            crate::markdown::compose::policy::MISSING_TRANSCLUSION_CODE
        }
        TransclusionError::Io(_) => INPUT_READ_CODE,
        TransclusionError::RemoteNeedsApproval { .. } => TRANSCLUSION_REMOTE_NEEDS_APPROVAL_CODE,
        TransclusionError::PendingSectionTarget { .. } => PENDING_SECTION_TARGET_CODE,
        _ => TRANSCLUSION_FAILURE_CODE,
    }
}

/// The code of a reference-analysis failure.
fn reference_error_code(error: &ReferenceError) -> &'static str {
    match error {
        ReferenceError::ParseDirective { .. } | ReferenceError::SectionShape { .. } => DIRECTIVE_PARSE_CODE,
        _ => REFERENCE_FAILURE_CODE,
    }
}

/// Where a reference-analysis failure is authored: a directive's opener or a
/// frontmatter key's line when proven, otherwise its file.
fn reference_error_source(
    error: &ReferenceError,
    span: &mut Option<std::ops::Range<usize>>,
    excerpt: &mut Option<DiagnosticExcerpt>,
) -> Option<DiagnosticSource> {
    match error {
        ReferenceError::ParseDirective { ctx, line, authored, .. } => {
            parse_failure_source(ctx, *line, authored.as_ref(), span, excerpt)
        }
        ReferenceError::SectionShape { ctx, line, .. } => parse_failure_source(ctx, *line, None, span, excerpt),
        _ => None,
    }
}

/// A `::toc-linking` or `::file-links` failure's `document`, at the
/// directive's `authored` opener when it is proven, with the opener's line
/// when its site retained the loaded text.
fn directive_source(
    document: Option<&Path>,
    authored: Option<&crate::markdown::types::AuthoredSpan>,
    span: &mut Option<std::ops::Range<usize>>,
    excerpt: &mut Option<DiagnosticExcerpt>,
) -> Option<DiagnosticSource> {
    let file = document.and_then(named)?;
    Some(match authored {
        Some(authored) => {
            *span = Some(authored.range());
            *excerpt = authored.excerpt(Some(file.clone()));
            DiagnosticSource::at(Some(file), authored.line(), authored.column())
        }
        None => DiagnosticSource::file_only(Some(file)),
    })
}

/// A reference-analysis failure that reached the caller without a
/// [`MarkdownError`] around it (a `FileTree` or validator boundary), with
/// `message`, its outermost error's text.
fn reference_diagnostic(error: &ReferenceError, message: String) -> Diagnostic {
    let mut span = None;
    let mut excerpt = None;
    let source = reference_error_source(error, &mut span, &mut excerpt);
    with_remedy(
        Diagnostic {
            source,
            span,
            reference_details: reference_error_details(error),
            ..unlocated(reference_error_code(error), Severity::Error, message)
        }
        .with_excerpt(excerpt),
        error.remedy(),
    )
}

/// The file that wrote a failed inclusion, at its authored position when it
/// is proven, with the line the site captured there.
fn inclusion_site_source(
    site: &crate::markdown::compose::InclusionSite,
    span: &mut Option<std::ops::Range<usize>>,
    excerpt: &mut Option<DiagnosticExcerpt>,
) -> Option<DiagnosticSource> {
    let file = named(site.file());
    match site.authored() {
        Some(authored) => {
            *span = Some(authored.range());
            *excerpt = site.excerpt().cloned();
            Some(DiagnosticSource::at(file, authored.line(), authored.column()))
        }
        None => file_only(file),
    }
}

/// A condition failure's opener when it is proven, otherwise its file.
fn condition_source(
    ctx: &SourceContext,
    authored: Option<&crate::markdown::types::AuthoredSpan>,
    span: &mut Option<std::ops::Range<usize>>,
    excerpt: &mut Option<DiagnosticExcerpt>,
) -> Option<DiagnosticSource> {
    match authored {
        Some(authored) => {
            *span = Some(authored.range());
            *excerpt = authored_excerpt(ctx, authored);
            Some(DiagnosticSource::at(context_file(ctx), authored.line(), authored.column()))
        }
        None => context_source(ctx),
    }
}

/// A shell failure's file and, where it is proven, its line: a frontmatter
/// command's key line, or the authored position composition placed a body or
/// shell-block command at ([`ShellCommandOrigin::Authored`]). An unplaced body
/// or shell-block origin counts lines in the current body, so it names only the
/// file, and a command with no file of its own keeps its enclosing block's.
fn shell_source(error: &ShellExpansionError, span: &mut Option<std::ops::Range<usize>>) -> Option<DiagnosticSource> {
    if let ShellExpansionError::PolicyIo { target, .. } = error {
        return file_only(target.file().and_then(named));
    }
    let file = context_file(error.context()?)?;
    let line = match error.origin() {
        Some(ShellCommandOrigin::Frontmatter { line, .. }) => *line,
        Some(ShellCommandOrigin::Authored { at, .. }) => {
            *span = Some(at.range());
            return Some(DiagnosticSource::at(Some(file), at.line(), at.column()));
        }
        _ => None,
    };
    Some(DiagnosticSource { line, ..DiagnosticSource::file_only(Some(file)) })
}

/// A shell-block failure's file, at its command's authored line when
/// composition placed the command ([`shell_source`]), or at the authored
/// position a parse failure was placed at, with that position's authored
/// line as `excerpt`.
fn shell_block_source(
    error: &ShellBlockError,
    span: &mut Option<std::ops::Range<usize>>,
    excerpt: &mut Option<DiagnosticExcerpt>,
) -> Option<DiagnosticSource> {
    let (file, command) = match error {
        ShellBlockError::Parse { source_file, authored: Some(at), .. }
        | ShellBlockError::Unterminated { source_file, authored: Some(at), .. } => {
            let file = source_file.as_deref().and_then(named)?;
            *span = Some(at.range());
            *excerpt = at.excerpt(Some(file.clone()));
            return Some(DiagnosticSource::at(Some(file), at.line(), at.column()));
        }
        ShellBlockError::Parse { source_file, .. } | ShellBlockError::Unterminated { source_file, .. } => (source_file, None),
        ShellBlockError::Command { source_file, source, .. } => (source_file, Some(source)),
    };
    if let Some(command) = command
        && matches!(command.origin(), Some(ShellCommandOrigin::Authored { .. }))
    {
        return shell_source(command, span);
    }
    file_only(file.as_deref().and_then(named)).or_else(|| command.and_then(|command| shell_source(command, span)))
}

/// What a reference check that could not run knows about its reference.
fn reference_error_details(error: &ReferenceError) -> Option<ReferenceDetails> {
    let failure = error.resolution_failure().map(|failure| resolution_failure_name(failure).to_string());
    let (reason, reference) = match error {
        ReferenceError::MissingSourceContext { reference, .. } => {
            (Some(ReferenceIssueCode::MissingSourceContext.reason_phrase().to_string()), Some(reference.clone()))
        }
        _ => (None, None),
    };
    (failure.is_some() || reason.is_some()).then_some(ReferenceDetails { reason, reference, failure, ..Default::default() })
}

fn shell_error_diagnostics(error: &ShellExpansionError) -> Vec<Diagnostic> {
    match error {
        ShellExpansionError::Preflight(inner) => markdown_error_diagnostics(inner),
        ShellExpansionError::ParseDirective { .. } => vec![shell_record(DIRECTIVE_PARSE_CODE, error)],
        // An invalid `permissions` block reports its own located problems.
        ShellExpansionError::Config(config) => config_error_diagnostics(config),
        _ => vec![shell_record(SHELL_FAILURE_CODE, error)],
    }
}

/// The file a slot was written in and its text, as `failure` kept them
/// ([`simplified_schema::SlotResolutionFailure::slot_text`]).
fn failure_text(
    failure: &simplified_schema::SlotResolutionFailure,
    slot: &simplified_schema::simplified::Slot,
) -> Option<SlotText> {
    failure.slot_text(slot).map(|(file, text)| (file.map(Path::to_path_buf), std::sync::Arc::clone(text)))
}

/// The file a slot's spans point into (`None`: in-memory text) and that
/// file's text.
type SlotText = (Option<PathBuf>, std::sync::Arc<str>);

/// The diagnostics of a schema-slot resolution that produced no schema, one
/// per refused or failed slot.
///
/// Each record's primary position is the slot as authored in its defining
/// file: an imported or referenced schema's own file, a trigger file for
/// its inline payload, or the document an inline `$schema` is written in.
/// `text_of` returns that file and its text as the resolution kept them;
/// a slot with no text keeps its origin as the file, and its position
/// stays `null`. A failed slot keeps its typed cause: a `load_data` failure
/// keeps its `dm.data.*` code and its `data_location`, a missing or
/// unreadable file its reference fields.
pub(crate) fn slot_resolution_diagnostics(
    error: &simplified_schema::slots::SlotResolutionError,
    text_of: &dyn Fn(&simplified_schema::simplified::Slot) -> Option<SlotText>,
) -> Vec<Diagnostic> {
    slot_resolution_records(error, text_of).into_iter().map(|(_, record)| record).collect()
}

/// The records of a template's schema error, each with the slot it belongs
/// to (`None`: a record of the whole resolution, such as a cancellation):
/// one per refused or failed slot of a failed resolution, and one
/// `dm.schema.slot_pending` per slot of a template not resolved for this
/// run. `None` for any other schema error.
///
/// Each record's `source` and `span` are the slot in its defining file,
/// when the resolution kept that file's text ([`template_slot_text`]), as
/// [`template_diagnostics`] reports them. An editor publishes a record of a
/// slot written in its own document at that span, once it has checked
/// that the text is the one it is showing.
pub fn template_slot_records(
    error: &simplified_schema::SchemaError,
) -> Option<Vec<(Option<simplified_schema::simplified::Slot>, Diagnostic)>> {
    use crate::markdown::schemas::slots::codes::SLOT_PENDING_CODE;
    match error {
        simplified_schema::SchemaError::SlotResolution(failure) => {
            Some(slot_resolution_records(&failure.error, &|slot| failure_text(failure, slot)))
        }
        simplified_schema::SchemaError::UnresolvedSlots(unresolved) => Some(
            unresolved
                .slots
                .iter()
                .map(|slot| {
                    let text_of = |slot: &simplified_schema::simplified::Slot| template_slot_text(error, slot);
                    let message = pending_slot_message(error, unresolved, slot);
                    (Some(slot.clone()), slot_record(slot, &slot.span, SLOT_PENDING_CODE, message, &text_of))
                })
                .collect(),
        ),
        _ => None,
    }
}

/// The pending report of `slot`, one of `unresolved`'s: `error`'s message,
/// naming the property that holds the slot and whether its whole type is
/// pending (a template type) or one constraint is (a template constraint),
/// when the kept template shows it.
fn pending_slot_message(
    error: &simplified_schema::SchemaError,
    unresolved: &simplified_schema::UnresolvedSlots,
    slot: &simplified_schema::simplified::Slot,
) -> String {
    match crate::markdown::schemas::slots::pending_report::pending_context(unresolved, slot) {
        Some(context) => format!("{context}: {error}"),
        None => error.to_string(),
    }
}

/// The file `slot` of the template `error` reports was written in, and the
/// text its spans are byte ranges of, as the resolution kept them: a schema
/// file it read, or the document or trigger file an inline `$schema` is
/// written in. `None` when no kept text proves where the slot is; nothing
/// is read to find out.
pub fn template_slot_text(
    error: &simplified_schema::SchemaError,
    slot: &simplified_schema::simplified::Slot,
) -> Option<(Option<PathBuf>, std::sync::Arc<str>)> {
    match error {
        simplified_schema::SchemaError::SlotResolution(failure) => failure_text(failure, slot),
        simplified_schema::SchemaError::UnresolvedSlots(unresolved) => unresolved
            .pending
            .as_ref()?
            .slot_text(slot)
            .map(|(file, text)| (file.map(Path::to_path_buf), std::sync::Arc::clone(text))),
        _ => None,
    }
}

/// One record of `slot` at `span` (a range of the slot's), positioned in
/// the text `text_of` gives when that text proves it; otherwise naming only
/// the slot's origin.
fn slot_record(
    slot: &simplified_schema::simplified::Slot,
    span: &simplified_schema::span::SourceSpan,
    code: &str,
    message: String,
    text_of: &dyn Fn(&simplified_schema::simplified::Slot) -> Option<SlotText>,
) -> Diagnostic {
    let (file, text) = match text_of(slot) {
        Some((file, text)) => (file, Some(text)),
        None => (slot.origin.clone(), None),
    };
    let span = text.as_deref().and_then(|text| proven_slot_span(text, slot, span));
    let position = span.as_ref().zip(text.as_deref()).map(|(span, text)| crate::config::load::line_column(text, span.start));
    Diagnostic {
        source: Some(DiagnosticSource {
            file,
            line: position.as_ref().map(|position| position.line),
            column: position.as_ref().map(|position| position.column),
            section: None,
            inserted: false,
        }),
        span,
        ..unlocated(code, Severity::Error, message)
    }
}

fn slot_resolution_records(
    error: &simplified_schema::slots::SlotResolutionError,
    text_of: &dyn Fn(&simplified_schema::simplified::Slot) -> Option<SlotText>,
) -> Vec<(Option<simplified_schema::simplified::Slot>, Diagnostic)> {
    use crate::markdown::schemas::slots::codes;
    use simplified_schema::slots::SlotResolutionError;
    let at = |slot: &simplified_schema::simplified::Slot, span: &simplified_schema::span::SourceSpan, code: &str, message: String| {
        slot_record(slot, span, code, message, text_of)
    };
    let mut records: Vec<(Option<simplified_schema::simplified::Slot>, Diagnostic)> = match error {
        SlotResolutionError::Refused(refused) => refused
            .iter()
            .map(|(slot, refusal)| {
                let span = refusal.span.clone().unwrap_or_else(|| slot.expression_span.clone());
                (Some(slot.clone()), at(slot, &span, refusal.code.unwrap_or(codes::SLOT_FAILED_CODE), refusal.message.clone()))
            })
            .collect(),
        SlotResolutionError::Failed(failed) => failed
            .iter()
            .flat_map(|(slot, failure)| {
                let record = at(slot, &slot.span, failure.code.unwrap_or(codes::SLOT_FAILED_CODE), failure.to_string());
                with_expression_cause(record, failure.downcast_ref::<ExpressionError>().map(ExpressionError::without_callbacks))
                    .into_iter()
                    .map(|record| (Some(slot.clone()), record))
            })
            .collect(),
        SlotResolutionError::Schema(schema) => match schema.as_ref() {
            simplified_schema::SchemaError::SlotResult { slot, kind, .. } => {
                vec![(Some(slot.as_ref().clone()), at(slot, &slot.span, codes::slot_result_code(kind), kind.to_string()))]
            }
            other => vec![(None, unlocated(codes::SLOT_FAILED_CODE, Severity::Error, other.to_string()))],
        },
        SlotResolutionError::Canceled => vec![(None, unlocated(codes::SLOT_CANCELED_CODE, Severity::Error, error.to_string()))],
        _ => vec![(None, unlocated(codes::SLOT_FAILED_CODE, Severity::Error, error.to_string()))],
    };
    for (slot, record) in &mut records {
        crate::user_events::document_schema::slot_resolution_record(record, error, slot.as_ref(), true);
    }
    records
}

/// `span`, a range of `slot`'s in `text`, when `text` proves it: the slot's
/// own bytes must be a `{{ … }}` there. A range inside the expression (a
/// refused read) is offset from the expression's start, which holds only
/// while the authored expression is the expression's text; through a YAML
/// escape or fold it is not, and the whole expression is the proven range.
fn proven_slot_span(
    text: &str,
    slot: &simplified_schema::simplified::Slot,
    span: &simplified_schema::span::SourceSpan,
) -> Option<simplified_schema::span::SourceSpan> {
    let delimited = text.get(slot.span.clone()).is_some_and(|whole| whole.starts_with("{{") && whole.ends_with("}}"));
    if !delimited {
        return None;
    }
    let inside = *span != slot.span && *span != slot.expression_span;
    if inside && text.get(slot.expression_span.clone()) != Some(slot.expression.as_str()) {
        return Some(slot.expression_span.clone());
    }
    text.get(span.clone()).map(|_| span.clone())
}

fn shell_record(code: &str, error: &ShellExpansionError) -> Diagnostic {
    let mut span = None;
    let source = shell_source(error, &mut span);
    let excerpt = error.context().and_then(|ctx| {
        let source = source.as_ref()?;
        let line = source.line?;
        let positions = biscuit_file::SourcePositions::new(&*ctx.content);
        let text = positions.line(line)?;
        let caret = source.column.and_then(|column| text.char_indices().map(|(byte, _)| byte)
            .chain([text.len()]).nth(column.saturating_sub(1)));
        DiagnosticExcerpt::anchored_line(context_file(ctx), &ctx.content, line, source.column, caret)
    });
    with_remedy(
        Diagnostic { source, span, ..unlocated(code, Severity::Error, error.to_string()) }, error.remedy(),
    ).with_excerpt(excerpt)
}

fn expression_code(cause: &ExpressionError) -> &'static str {
    match cause.without_callbacks() {
        ExpressionError::IterationLimit(error) => error.kind.code(),
        ExpressionError::Parse(_) | ExpressionError::MalformedLiteralToken(_) => {
            ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE
        }
        ExpressionError::UnknownFunction { .. } => UNKNOWN_FUNCTION_CODE,
        ExpressionError::InvalidCallback { .. } => simplified_schema::expression::parser::INVALID_CALLBACK_CODE,
        ExpressionError::InvalidSpreadOperand { .. } => super::expression::INVALID_SPREAD_OPERAND_CODE,
        // A list declaration's slot whose read the gate refused, met outside
        // any slot's own evaluation: the slot's refusal code.
        ExpressionError::SlotReadRefused { refusal, .. } => crate::markdown::schemas::slots::host::refusal_code(refusal),
        _ => evaluation_code(cause),
    }
}

/// The code of a failed evaluation: the generic evaluation failure, except a
/// `current` read naming no member, which has the code the editor reports
/// for it so an author can tell it apart.
fn evaluation_code(cause: &ExpressionError) -> &'static str {
    match cause.without_callbacks() {
        ExpressionError::ReservedRootPathUnknown { .. } => super::expression::UNKNOWN_CURRENT_MEMBER_CODE,
        _ => ComposeWarning::EXPRESSION_EVALUATION_FAILURE_CODE,
    }
}

/// The authored position and range of the spread operand an
/// [`ExpressionError::InvalidSpreadOperand`] names, inside the anchored
/// `{{ … }}` holding `expression`. `None` for any other cause, an unplaced
/// site, or a construct whose text does not hold the expression as written
/// (an escaped YAML scalar), which keeps the construct's own position.
fn spread_operand_source(
    source: &SourceRef,
    expression: &str,
    cause: &ExpressionError,
) -> Option<(DiagnosticSource, std::ops::Range<usize>, Option<DiagnosticExcerpt>)> {
    let ExpressionError::InvalidSpreadOperand { site, .. } = cause.without_callbacks() else {
        return None;
    };
    let SourceRef::OnDiskSpan { context, span } = source else {
        return None;
    };
    let construct = span.range();
    let start = construct.start + context.content.get(construct)?.find(expression)?;
    let operand = super::expression::spread_operand_span(&super::expression::parse_spanned(expression).ok()?, site.ordinal()?)?;
    let range = start + operand.start..start + operand.end;
    let (line, column) = super::expression::one_based_position(&context.content, range.start)?;
    let excerpt = DiagnosticExcerpt::anchored(context_file(context), &context.content, range.clone(), line, column);
    Some((DiagnosticSource::at(context_file(context), line, column), range, excerpt))
}

/// The policy stop in `error`'s chain: its blocking and earlier warnings.
fn blocked(error: &MarkdownError) -> Option<(&[ComposeWarning], &[ComposeWarning])> {
    let mut current: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(error) = current {
        if let Some(MarkdownError::BlockedDiagnostics { blocking, earlier }) = as_markdown_error(error) {
            return Some((blocking, earlier));
        }
        current = error.source();
    }
    None
}

/// The deepest Darkmatter error `error` wraps (a transcluded child's), or
/// `error` itself.
fn innermost(error: &MarkdownError) -> &MarkdownError {
    let mut leaf = error;
    let mut current = error.source();
    while let Some(cause) = current {
        if let Some(markdown) = as_markdown_error(cause) {
            leaf = markdown;
        }
        current = cause.source();
    }
    leaf
}

fn as_markdown_error<'e>(error: &'e (dyn Error + 'static)) -> Option<&'e MarkdownError> {
    error
        .downcast_ref::<MarkdownError>()
        .or_else(|| error.downcast_ref::<Box<MarkdownError>>().map(AsRef::as_ref))
}

fn as_shell_error<'e>(error: &'e (dyn Error + 'static)) -> Option<&'e ShellExpansionError> {
    error
        .downcast_ref::<ShellExpansionError>()
        .or_else(|| error.downcast_ref::<Box<ShellExpansionError>>().map(AsRef::as_ref))
}

/// File line `line` of `ctx`, where a YAML error is at one-based character
/// `column`: its caret is omitted when the line has fewer characters.
fn yaml_error_excerpt(ctx: &SourceContext, line: usize, column: usize) -> Option<DiagnosticExcerpt> {
    let positions = biscuit_file::SourcePositions::new(&*ctx.content);
    let text = positions.line(line)?;
    let caret = text.char_indices().map(|(byte, _)| byte).chain([text.len()]).nth(column - 1);
    DiagnosticExcerpt::anchored_line(context_file(ctx), &ctx.content, line, Some(column), caret)
}

/// The file line of YAML line `yaml_line` (one-based) in the frontmatter of
/// `ctx`.
fn frontmatter_file_line(ctx: &SourceContext, yaml_line: usize) -> usize {
    match ctx.frontmatter.as_ref() {
        Some(range) => ctx.content[..range.start].matches('\n').count() + 1 + yaml_line,
        None => yaml_line,
    }
}

/// Where a missing required property is anchored in `text`, the document's
/// loaded source: the declaration the document's own inline `$schema` gives
/// it, else the authored property whose mapping lacks it. `None` when the
/// text proves neither (a root property declared in another file or a
/// trigger), which leaves the record at its file with no line.
fn missing_property_site(
    file: Option<PathBuf>,
    text: Option<&std::sync::Arc<str>>,
    problem: &simplified_schema::ValidationProblem,
) -> Option<std::sync::Arc<crate::user_events::source::CapturedSite>> {
    authored_property_site(file.clone(), text, &format!("/$schema{}", property_pointer(problem)))
        .or_else(|| (!problem.path.is_empty()).then(|| authored_property_site(file, text, &problem.path)).flatten())
}

/// Where a report shows `problem`, a schema problem of the document whose
/// loaded source is `text`: a whole YAML document when `whole_yaml`, else a
/// Markdown document's frontmatter.
///
/// A property written on one line is marked whole. Anything longer is shown
/// as the problem's own line, at its column. A missing property is placed at
/// the declaration or parent that lacks it, never at the mapping's first
/// line, which is where the validator puts it. `None` when nothing authored
/// proves a place.
pub fn schema_problem_site(
    file: &Path,
    text: &std::sync::Arc<str>,
    problem: &simplified_schema::ValidationProblem,
    whole_yaml: bool,
) -> Option<std::sync::Arc<crate::user_events::source::CapturedSite>> {
    use crate::user_events::source::CapturedSite;
    let file = Some(file.to_path_buf());
    let property = |pointer: &str| {
        if !whole_yaml {
            return authored_property_site(file.clone(), Some(text), pointer);
        }
        let segments = simplified_schema::JsonPointer::parse(pointer).segments().to_vec();
        let path = simplified_schema::PropertyPath::from_segments(segments).ok()?;
        CapturedSite::data_property(file.clone(), std::sync::Arc::clone(text), &path).map(std::sync::Arc::new)
    };
    let one_line = |site: &std::sync::Arc<CapturedSite>| !text[site.marked()].contains('\n');
    let line_site = |line: usize, caret: Option<usize>| {
        DiagnosticExcerpt::anchored_line(file.clone(), text, line, None, caret)?.site().cloned()
    };
    if problem.kind == simplified_schema::ValidationProblemKind::Missing {
        let site = match whole_yaml {
            true => (!problem.path.is_empty()).then(|| property(&problem.path)).flatten(),
            false => missing_property_site(file.clone(), Some(text), problem),
        }?;
        return if one_line(&site) { Some(site) } else { line_site(site.line(), None) };
    }
    let line = problem.line? as usize;
    property(&property_pointer(problem))
        .filter(|site| site.line() == line && one_line(site))
        // A problem's column counts bytes of its line.
        .or_else(|| line_site(line, problem.column.map(|column| (column as usize).saturating_sub(1))))
}

/// The frontmatter property at the RFC 6901 `pointer`, cut from `text`, the
/// document's loaded source; `None` when no text was loaded or the pointer
/// names nothing authored there.
pub(crate) fn authored_property_site(
    file: Option<PathBuf>,
    text: Option<&std::sync::Arc<str>>,
    pointer: &str,
) -> Option<std::sync::Arc<crate::user_events::source::CapturedSite>> {
    let segments = simplified_schema::JsonPointer::parse(pointer).segments().to_vec();
    let path = simplified_schema::PropertyPath::from_segments(segments).ok()?;
    crate::user_events::source::CapturedSite::frontmatter_property(file, std::sync::Arc::clone(text?), &path).map(std::sync::Arc::new)
}

/// `path`, unless it is a placeholder for input with no named origin
/// (`unknown`, `<stdin>`, `<transient>`).
fn named(path: &Path) -> Option<PathBuf> {
    let placeholder = path == Path::new("unknown") || path.to_str().is_some_and(|text| text.starts_with('<'));
    (!placeholder).then(|| path.to_path_buf())
}

/// A context's document. A frontmatter value's own context is named after its
/// key, with no absolute path, and is no file.
fn context_file(ctx: &SourceContext) -> Option<PathBuf> {
    named(&ctx.display).filter(|_| ctx.absolute.is_absolute())
}

/// A parse failure's file, at the body directive's `authored` opener when
/// that is proven, or at its line when that line lies in the frontmatter
/// `ctx` holds: a `prologue` or `epilogue` field's error names its key's line
/// in the file as written (`parse_frontmatter_refs`), which no stage
/// rewrites. Any other line counts the current body and stays unpublished.
fn parse_failure_source(
    ctx: &SourceContext,
    line: usize,
    authored: Option<&crate::markdown::types::AuthoredSpan>,
    span: &mut Option<std::ops::Range<usize>>,
    excerpt: &mut Option<DiagnosticExcerpt>,
) -> Option<DiagnosticSource> {
    let file = context_file(ctx)?;
    if let Some(authored) = authored {
        *span = Some(authored.range());
        *excerpt = authored_excerpt(ctx, authored);
        return Some(DiagnosticSource::at(Some(file), authored.line(), authored.column()));
    }
    let frontmatter_lines = ctx.frontmatter.as_ref().map_or(0, |range| ctx.content[..range.end].lines().count());
    Some(if (1..=frontmatter_lines).contains(&line) {
        *excerpt = line_excerpt(ctx, line, None);
        DiagnosticSource { line: Some(line), ..DiagnosticSource::file_only(Some(file)) }
    } else {
        DiagnosticSource::file_only(Some(file))
    })
}

/// The code a tolerated `::toc-linking` or `::file-links` failure keeps as a
/// warning: the one its failure reports, so recovering never changes how an
/// author tells failures apart. `None` for any other error.
pub(crate) fn directive_failure_code(error: &MarkdownError) -> Option<&'static str> {
    match error {
        MarkdownError::TocLinking(inner) => Some(toc_linking_code(inner)),
        MarkdownError::FileLinks(inner) => Some(file_links_code(inner)),
        _ => None,
    }
}

/// The code of a `::toc-linking` failure: one per option it rejects, so an
/// author can tell a bad `level=` from a bad `cleanup=` or filter.
fn toc_linking_code(error: &super::TocLinkingError) -> &'static str {
    use super::TocLinkingError;
    match error {
        TocLinkingError::ParseDirective { .. } => DIRECTIVE_PARSE_CODE,
        TocLinkingError::InvalidLevel { .. } => TOC_LINKING_INVALID_LEVEL_CODE,
        TocLinkingError::InvalidCleanupService { .. } => TOC_LINKING_INVALID_CLEANUP_CODE,
        TocLinkingError::InvalidGlob { .. } => TOC_LINKING_INVALID_FILTER_CODE,
        TocLinkingError::Unresolved { .. } => REFERENCE_FAILURE_CODE,
        TocLinkingError::Io(_) => INPUT_READ_CODE,
    }
}

/// The code of a heading normalization failure.
pub(crate) fn normalization_code(error: &crate::markdown::normalize::NormalizationError) -> &'static str {
    use crate::markdown::normalize::NormalizationError;
    match error {
        NormalizationError::LevelOverflow { .. } => NORMALIZATION_LEVEL_OVERFLOW_CODE,
        NormalizationError::ValidationFailed(_) => NORMALIZATION_VALIDATION_FAILED_CODE,
    }
}

/// The code of a `::file-links` failure.
pub(crate) fn file_links_code(error: &super::FileLinksError) -> &'static str {
    use super::FileLinksError;
    match error {
        FileLinksError::ParseDirective { .. } => DIRECTIVE_PARSE_CODE,
        FileLinksError::InvalidDepth { .. } => FILE_LINKS_INVALID_DEPTH_CODE,
        FileLinksError::MissingSourceContext { .. } => FILE_LINKS_MISSING_SOURCE_CODE,
        FileLinksError::TargetNotFound { .. } => REFERENCE_FAILURE_CODE,
        FileLinksError::TargetNotDirectory { .. } => FILE_LINKS_NOT_A_DIRECTORY_CODE,
        FileLinksError::GlobReference { source, .. } if matches!(source.as_ref(), biscuit_file::GlobReferenceError::Io { .. }) => {
            INPUT_READ_CODE
        }
        FileLinksError::GlobReference { .. } => FILE_LINKS_INVALID_GLOB_CODE,
        FileLinksError::Unreadable { .. } | FileLinksError::Io(_) => INPUT_READ_CODE,
    }
}

fn context_source(ctx: &SourceContext) -> Option<DiagnosticSource> {
    file_only(context_file(ctx))
}

fn file_only(file: Option<PathBuf>) -> Option<DiagnosticSource> {
    file.map(|file| DiagnosticSource::file_only(Some(file)))
}

fn unlocated(code: &str, severity: Severity, message: String) -> Diagnostic {
    Diagnostic {
        code: code.to_string(),
        severity,
        message,
        source: None,
        expected_type: None,
        actual_type: None,
        span: None,
        reference_details: None,
        data_location: None,
        grants_needed: None,
        contract_violation: None,
        detail: None,
        schema_default: None,
        related: Vec::new(),
        hint: None,
        notes: Vec::new(),
        trail: crate::findings::Trail::default(),
        identity: Default::default(),
        display: Default::default(),
        event: Default::default(),
    }
}
