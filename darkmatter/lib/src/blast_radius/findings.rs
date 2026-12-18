//! The registered `blast-radius/*` events: authored findings about a
//! document's `blast-radius` entries, and the fatal call errors.
//!
//! Producers send typed facts only; each code's template under
//! `darkmatter/user-events/blast-radius/` writes the message.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{BlastRadiusError, SourceRange, SymbolQueryError};
use crate::findings::{Diagnostic, DiagnosticSource, Severity};
use crate::markdown::compose::expression::diagnostics::one_based_position;
use crate::user_events::document::attach_facts;
use crate::user_events::source::CapturedSite;

/// Which side of the comparison a finding judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntrySide {
    /// The working tree.
    Current,
    /// The pinned base commit.
    Base,
}

/// One declaration an ambiguous entry could mean.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SymbolCandidate {
    pub qualified_name: String,
    pub kind: String,
    /// Repository-relative, with `/` separators.
    pub path: String,
    pub span: SourceRange,
}

/// What is wrong with one authored entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryFinding {
    Malformed { reason: MalformedReason },
    /// A well-formed name matches no declaration on either covered side.
    MissingSymbol,
    /// The name matches more than one declaration on `side`; candidates in
    /// report order.
    AmbiguousSymbol { side: EntrySide, candidates: Vec<SymbolCandidate> },
    /// A well-formed path or glob matches no file on either side.
    MissingPath,
    /// The entry matches only at the base: its target was removed or moved.
    Outdated,
    /// The entry could not be judged.
    Uncheckable { reason: UncheckableReason },
}

/// Why an entry (or the whole field) is not a well-formed entry. The
/// `blast-radius/malformed-entry` template words each token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MalformedReason {
    /// The `blast-radius` value is neither a list nor null; located at the field.
    NotAList,
    /// A list item is not a string.
    NotAString,
    /// A list item is the empty (or all-whitespace) string.
    Empty,
    /// `#Name` with nothing before the `#`.
    EmptyPath,
    /// `path#` with nothing after the `#`.
    EmptyName,
    /// A glob followed by a `#` fragment; `path#Name` needs one literal file.
    FragmentOnGlob,
    /// Glob syntax that does not parse.
    InvalidGlob,
    /// A path that is not a valid file reference.
    InvalidPath,
}

impl MalformedReason {
    /// Every token, in declaration order (the template's enum order).
    pub const ALL: &[Self] = &[
        Self::NotAList,
        Self::NotAString,
        Self::Empty,
        Self::EmptyPath,
        Self::EmptyName,
        Self::FragmentOnGlob,
        Self::InvalidGlob,
        Self::InvalidPath,
    ];

    /// The snake_case token, as serialized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAList => "not_a_list",
            Self::NotAString => "not_a_string",
            Self::Empty => "empty",
            Self::EmptyPath => "empty_path",
            Self::EmptyName => "empty_name",
            Self::FragmentOnGlob => "fragment_on_glob",
            Self::InvalidGlob => "invalid_glob",
            Self::InvalidPath => "invalid_path",
        }
    }
}

/// Why an entry could not be judged. The `blast-radius/uncheckable-entry`
/// template words each token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UncheckableReason {
    /// The read policy refused a file the entry needs.
    ReadDenied,
    /// A file the entry needs could not be read.
    ReadFailed,
    /// The file's language has no grammar in this build.
    GrammarUnavailable,
    /// The scope the name resolves in has no usable symbol coverage.
    ScopeUnavailable,
    /// The entry resolves outside the checkout.
    OutsideCheckout,
}

impl UncheckableReason {
    /// Every token, in declaration order (the template's enum order).
    pub const ALL: &[Self] =
        &[Self::ReadDenied, Self::ReadFailed, Self::GrammarUnavailable, Self::ScopeUnavailable, Self::OutsideCheckout];

    /// The snake_case token, as serialized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadDenied => "read_denied",
            Self::ReadFailed => "read_failed",
            Self::GrammarUnavailable => "grammar_unavailable",
            Self::ScopeUnavailable => "scope_unavailable",
            Self::OutsideCheckout => "outside_checkout",
        }
    }
}

impl EntryFinding {
    /// The registered event code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Malformed { .. } => "blast-radius/malformed-entry",
            Self::MissingSymbol => "blast-radius/missing-symbol",
            Self::AmbiguousSymbol { .. } => "blast-radius/ambiguous-symbol",
            Self::MissingPath => "blast-radius/missing-path",
            Self::Outdated => "blast-radius/outdated-entry",
            Self::Uncheckable { .. } => "blast-radius/uncheckable-entry",
        }
    }

    /// An entry that names nothing, or names it badly, is the author's
    /// error; an outdated or uncheckable one asks for review only.
    fn severity(&self) -> Severity {
        match self {
            Self::Outdated | Self::Uncheckable { .. } => Severity::Warning,
            _ => Severity::Error,
        }
    }

    fn detail(self, entry: &str, path: Option<&str>) -> Value {
        let mut detail = Map::new();
        detail.insert("entry".into(), entry.into());
        if let Some(path) = path {
            detail.insert("path".into(), path.into());
        }
        match self {
            Self::Malformed { reason } => {
                detail.insert("reason".into(), reason.as_str().into());
            }
            Self::Uncheckable { reason } => {
                detail.insert("reason".into(), reason.as_str().into());
            }
            Self::AmbiguousSymbol { side, candidates } => {
                detail.insert("side".into(), json!(side));
                detail.insert("candidates".into(), json!(candidates));
            }
            Self::Outdated => {
                detail.insert("side".into(), json!(EntrySide::Base));
            }
            Self::MissingSymbol | Self::MissingPath => {}
        }
        Value::Object(detail)
    }
}

/// Where the finding is authored: the document (absolute file identity, used
/// for the diagnostic's source file), its full text, and the byte range of
/// the YAML list item (or container) in that text.
#[derive(Debug, Clone)]
pub struct EntrySite<'a> {
    pub document: &'a Path,
    pub text: &'a str,
    pub span: Range<usize>,
}

/// The located, classified finding about `entry` (as written, or a rendering
/// of a non-string value) at `site`. `path` is the repository-relative file
/// the entry names, when it names one.
pub fn entry_diagnostic(site: &EntrySite<'_>, entry: &str, path: Option<&str>, finding: EntryFinding) -> Diagnostic {
    let code = finding.code();
    let mut record = Diagnostic::projected(code, finding.severity(), String::new(), None);
    let file = site.document.to_path_buf();
    // A span the text cannot place leaves the finding at its file alone.
    record.source = Some(match one_based_position(site.text, site.span.start) {
        Some((line, column)) => DiagnosticSource::at(Some(file.clone()), line, column),
        None => DiagnosticSource::file_only(Some(file.clone())),
    });
    record.span = Some(site.span.clone());
    let captured = CapturedSite::authored_text(Some(file), Arc::from(site.text), site.span.clone()).map(Arc::new);
    record.display.captured = captured;
    let detail = finding.detail(entry, path);
    finish(record, code, detail)
}

/// The fatal call error as a classified, unlocated diagnostic whose detail is
/// the error's typed fields.
pub fn error_diagnostic(error: &BlastRadiusError) -> Diagnostic {
    let code = error.code();
    finish(Diagnostic::projected(code, Severity::Error, String::new(), None), code, error_detail(error))
}

/// The typed facts the fatal call error's event sends as its detail: the
/// same detail an expression failure of `blast_radius()` carries.
pub(crate) fn error_detail(error: &BlastRadiusError) -> Value {
    match error {
        BlastRadiusError::NoCheckout { path } => json!({ "path": biscuit_file::to_forward_slash_string(path) }),
        BlastRadiusError::InvalidBase { requested, reason } => json!({ "requested": requested, "reason": reason.as_str() }),
        BlastRadiusError::GitObservationFailed { reason } => json!({ "reason": reason.as_str() }),
        BlastRadiusError::InvalidDocumentRoot { root, reason } => json!({ "root": root, "reason": reason.as_str() }),
    }
}

/// A failed symbol call (`blast-radius/invalid-symbol-query`,
/// `blast-radius/symbol-index-unavailable`) as a classified, unlocated
/// diagnostic whose detail is the error's typed fields.
pub fn symbol_error_diagnostic(error: &SymbolQueryError) -> Diagnostic {
    let code = error.code();
    finish(Diagnostic::projected(code, Severity::Error, String::new(), None), code, symbol_error_detail(error))
}

/// The typed facts a failed symbol call's event sends as its detail.
pub(crate) fn symbol_error_detail(error: &SymbolQueryError) -> Value {
    match error {
        SymbolQueryError::InvalidQuery { query, reason } => json!({ "query": query, "reason": reason.as_str() }),
        SymbolQueryError::IndexUnavailable { reason } => json!({ "reason": reason.as_str() }),
    }
}

/// `blast-radius/listing-invalid`: the structured test listing a host decoded
/// could not be used. `reason` is the decoder's snake_case token (such as
/// `duplicate_key` or `missing_field`); `location` is where in the listing
/// it failed, as a JSON pointer, when known.
pub fn listing_invalid_diagnostic(launch_directory: Option<&str>, reason: &str, location: Option<&str>) -> Diagnostic {
    const CODE: &str = "blast-radius/listing-invalid";
    let mut detail = Map::new();
    if let Some(directory) = launch_directory {
        detail.insert("launch_directory".into(), directory.into());
    }
    detail.insert("reason".into(), reason.into());
    if let Some(location) = location {
        detail.insert("location".into(), location.into());
    }
    finish(Diagnostic::projected(CODE, Severity::Error, String::new(), None), CODE, Value::Object(detail))
}

/// `record` classified as `code`, its message the template's.
fn finish(mut record: Diagnostic, code: &str, detail: Value) -> Diagnostic {
    attach_facts(&mut record, code, detail, None, None);
    if let Some(event) = record.user_event() {
        record.message = event.message().to_owned();
    }
    record
}
