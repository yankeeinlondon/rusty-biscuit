//! Shared shape validators for captured Cargo documents.
//!
//! Every validator distinguishes an absent field from a present one and a
//! valid shape from an invalid one, and reports each invalid shape as one
//! located diagnostic. A collection keeps its valid elements beside a bad
//! one and records that it was not wholly valid, so a caller can treat the
//! field as unknown rather than as silently empty.

use std::ops::Range;

use crate::config::{Mapping, Member, Value, span_of};
use crate::report::{Analysis, Diagnostic, DiagnosticCode, GitPath, Limit, LimitCode, Side, Span};
use crate::side::Findings;

/// The outcome of validating one optional field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Got<T> {
    Absent,
    Valid(T),
    /// Present with the wrong shape; a diagnostic was pushed.
    Invalid,
}

impl<T> Got<T> {
    pub(super) fn valid(&self) -> Option<&T> {
        match self {
            Got::Valid(value) => Some(value),
            Got::Absent | Got::Invalid => None,
        }
    }

    pub(super) fn is_present(&self) -> bool {
        !matches!(self, Got::Absent)
    }
}

/// A string with the span it was written at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub value: String,
    pub at: Option<Range<usize>>,
}

/// A validated list: its valid elements (with their index) and whether any
/// element was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct List<T> {
    pub items: Vec<(u32, T)>,
    pub had_invalid: bool,
}

/// Where findings about one captured document go.
#[derive(Clone, Copy)]
pub(super) struct Doc<'a> {
    pub side: Side,
    pub path: &'a GitPath,
    pub text: &'a str,
}

impl Doc<'_> {
    pub(super) fn span(&self, at: Option<&Range<usize>>) -> Option<Span> {
        at.map(|at| span_of(self.text, at))
    }

    pub(super) fn diagnostic(&self, code: DiagnosticCode, field: &[String], at: Option<&Range<usize>>) -> Diagnostic {
        let mut diagnostic = Diagnostic::error(code, Analysis::Cargo)
            .side(self.side)
            .path(self.path.clone())
            .field(field.to_vec());
        if let Some(span) = self.span(at) {
            diagnostic = diagnostic.location(span);
        }
        diagnostic
    }

    pub(super) fn limit(&self, code: LimitCode, at: Option<&Range<usize>>) -> Limit {
        let mut limit = Limit::new(code, Analysis::Cargo).side(self.side).path(self.path.clone());
        if let Some(span) = self.span(at) {
            limit = limit.location(span);
        }
        limit
    }

    fn invalid_field(&self, findings: &mut Findings, field: &[String], member: &Member) {
        findings.diagnostic(self.diagnostic(DiagnosticCode::InvalidField, field, at_of(member)));
    }

    fn invalid_element(&self, findings: &mut Findings, field: &[String], index: u32, value: &Value) {
        let diagnostic = self.diagnostic(DiagnosticCode::InvalidElement, field, value.span.as_ref());
        findings.diagnostic(diagnostic.index(index));
    }
}

/// The value's span, falling back to its key's.
pub(super) fn at_of(member: &Member) -> Option<&Range<usize>> {
    member.value.span.as_ref().or(member.key_span.as_ref())
}

/// `field` extended with `name`.
pub(super) fn field(base: &[String], name: &str) -> Vec<String> {
    let mut out = base.to_vec();
    out.push(name.to_owned());
    out
}

pub(super) fn table<'v>(doc: Doc<'_>, findings: &mut Findings, field: &[String], member: Option<&'v Member>) -> Got<&'v Mapping> {
    match member {
        None => Got::Absent,
        Some(member) => match member.value.as_mapping() {
            Some(mapping) => Got::Valid(mapping),
            None => {
                doc.invalid_field(findings, field, member);
                Got::Invalid
            }
        },
    }
}

/// A required-or-optional nonempty string.
pub(super) fn string(doc: Doc<'_>, findings: &mut Findings, field: &[String], member: Option<&Member>) -> Got<Text> {
    match member {
        None => Got::Absent,
        Some(member) => match member.value.as_str() {
            Some(text) if !text.is_empty() => Got::Valid(Text {
                value: text.to_owned(),
                at: at_of(member).cloned(),
            }),
            _ => {
                doc.invalid_field(findings, field, member);
                Got::Invalid
            }
        },
    }
}

pub(super) fn boolean(doc: Doc<'_>, findings: &mut Findings, field: &[String], member: Option<&Member>) -> Got<bool> {
    match member {
        None => Got::Absent,
        Some(member) => match member.value.as_bool() {
            Some(flag) => Got::Valid(flag),
            None => {
                doc.invalid_field(findings, field, member);
                Got::Invalid
            }
        },
    }
}

/// An array of nonempty strings.
pub(super) fn string_list(doc: Doc<'_>, findings: &mut Findings, field: &[String], member: Option<&Member>) -> Got<List<Text>> {
    let Some(member) = member else {
        return Got::Absent;
    };
    let Some(items) = member.value.as_array() else {
        doc.invalid_field(findings, field, member);
        return Got::Invalid;
    };
    let mut list = List {
        items: Vec::new(),
        had_invalid: false,
    };
    for (index, item) in (0u32..).zip(items) {
        match item.as_str() {
            Some(text) if !text.is_empty() => list.items.push((
                index,
                Text {
                    value: text.to_owned(),
                    at: item.span.clone(),
                },
            )),
            _ => {
                doc.invalid_element(findings, field, index, item);
                list.had_invalid = true;
            }
        }
    }
    Got::Valid(list)
}

/// One table of an array of tables, with its span.
pub(super) type TableItem<'v> = (&'v Mapping, Option<Range<usize>>);

/// An array of tables (`[[bin]]`, lock `[[package]]`).
pub(super) fn table_list<'v>(
    doc: Doc<'_>,
    findings: &mut Findings,
    field: &[String],
    member: Option<&'v Member>,
) -> Got<List<TableItem<'v>>> {
    let Some(member) = member else {
        return Got::Absent;
    };
    let Some(items) = member.value.as_array() else {
        doc.invalid_field(findings, field, member);
        return Got::Invalid;
    };
    let mut list = List {
        items: Vec::new(),
        had_invalid: false,
    };
    for (index, item) in (0u32..).zip(items) {
        match item.as_mapping() {
            Some(mapping) => list.items.push((index, (mapping, item.span.clone()))),
            None => {
                doc.invalid_element(findings, field, index, item);
                list.had_invalid = true;
            }
        }
    }
    Got::Valid(list)
}

/// A dependency written as a requirement string or as a table.
pub(super) enum DependencyShape<'v> {
    Requirement(Text),
    Table(&'v Mapping),
}

pub(super) fn string_or_dependency_table<'v>(
    doc: Doc<'_>,
    findings: &mut Findings,
    field: &[String],
    member: &'v Member,
) -> Option<DependencyShape<'v>> {
    match (&member.value.as_str(), member.value.as_mapping()) {
        (Some(text), _) if !text.is_empty() => Some(DependencyShape::Requirement(Text {
            value: (*text).to_owned(),
            at: at_of(member).cloned(),
        })),
        (_, Some(mapping)) => Some(DependencyShape::Table(mapping)),
        _ => {
            doc.invalid_field(findings, field, member);
            None
        }
    }
}

/// A lockfile `version`: absent (the legacy unversioned form) or 1–4.
pub(super) fn lock_version(doc: Doc<'_>, findings: &mut Findings, member: Option<&Member>) -> Got<u8> {
    let Some(member) = member else {
        return Got::Absent;
    };
    match member.value.as_integer() {
        Some(version @ 1..=4) => Got::Valid(version as u8),
        _ => {
            doc.invalid_field(findings, &["version".to_owned()], member);
            Got::Invalid
        }
    }
}
