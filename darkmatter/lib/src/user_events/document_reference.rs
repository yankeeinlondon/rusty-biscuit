//! Reference verdicts retain the resolver's evidence and the author's syntax.

use serde_json::json;

use crate::findings::Diagnostic;
use crate::markdown::reference::ReferenceKind;
use crate::markdown::reference::validate::{ReferenceIssue, ReferenceIssueCode};

/// Routine context/remote-check availability notices remain outside the catalog.
pub fn classification(issue: &ReferenceIssue) -> Option<&'static str> {
    if let Some(facts) = issue.event.pending_facts() { return Some(facts.classification.as_str()); }
    use ReferenceIssueCode as Code;
    use biscuit_file::ResolutionFailure;
    let image = issue.kind == ReferenceKind::Image;
    let transclude = issue.kind == ReferenceKind::Transclusion;
    let missing = || if transclude { "transclude/missing-file" } else if image { "image/missing-file" } else { "link/missing-file" };
    let malformed = || if transclude { "transclude/malformed-path" } else if image { "image/malformed-url" } else { "link/malformed" };
    Some(match issue.code {
        Code::MissingLocalTarget => missing(),
        Code::EmptyTarget => if transclude { "transclude/missing" } else if image { "image/empty" } else { "link/empty" },
        Code::InvalidUrl => if transclude { "transclude/malformed-url" } else if image { "image/malformed-url" } else { "link/malformed-url" },
        Code::InvalidReference => match issue.resolution_failure() {
            Some(ResolutionFailure::NoMatch) => missing(),
            Some(ResolutionFailure::Io) => if transclude { "transclude/not-readable" } else { "system/file/not-readable" },
            Some(ResolutionFailure::UnsupportedRemote) => if transclude { "transclude/not-approved/non-interactive" } else if image { "image/unsupported" } else { "link/malformed-url" },
            Some(ResolutionFailure::InvalidReference | ResolutionFailure::MissingContext) | None => malformed(),
        },
        Code::RemoteUnreachable => "system/network/unreachable",
        Code::UnsupportedScheme => if image { "image/unsupported" } else if transclude { "transclude/malformed-url" } else { "link/malformed-url" },
        Code::MissingFragmentTarget => "link/missing-anchor",
        Code::UnreadableTarget => if transclude { "transclude/not-readable" } else { "system/file/not-readable" },
        Code::MalformedCssImport => "style/invalid-value",
        Code::MalformedHtmlTag | Code::MalformedMetaTag => "link/malformed",
        Code::RemoteDisallowed | Code::MissingSourceContext => return None,
    })
}

/// Capture after candidate evidence, supplier attribution, and source placement.
pub fn attach(issue: &ReferenceIssue, record: &mut Diagnostic) {
    let code = classification(issue);
    if issue.event.occurrence().is_none() && code.is_none() { return; }
    if let Some(supplier) = &issue.supplier {
        let note = format!("the value came from {supplier}");
        if !record.display.notes.contains(&note) { record.display.notes.push(note); }
    }
    if issue.event.occurrence().is_some() { record.event = issue.event.clone(); return; }
    let code = code.expect("classified reference verdict or retained occurrence");
    let mut detail = issue.event.pending_facts().map_or_else(|| json!({ "reason": issue.detail.as_deref().unwrap_or(issue.code.reason_phrase()) }), |facts| facts.detail().clone());
    detail["reference"] = issue.reference_display.clone().into();
    detail["property"] = issue.origin.syntax.construct_phrase().trim_start_matches("in ").into();
    if let Some(failure) = issue.resolution_failure() {
        detail["failure"] = crate::markdown::errors::resolution_failure_name(failure).into();
    }
    if let Some(supplier) = &issue.supplier { detail["via"] = supplier.clone().into(); }
    let mut captured = record.clone();
    captured.event = Default::default();
    if let Some(facts) = issue.event.pending_facts() { captured.event.defer(facts.clone()); }
    captured.display.notes.retain(|note| Some(note) != issue.detail.as_ref());
    super::document::attach(&mut captured, code, detail, true);
    if let Some(error) = &issue.target_error {
        let cause = crate::markdown::compose::report_diagnostics::error_diagnostics(error.as_ref())
            .into_iter().find_map(|record| record.event.occurrence().cloned());
        if let Some(cause) = cause {
            captured.event = captured.event.occurrence().expect("reference event captured").clone().with_cause(cause).into();
        }
    }
    record.event = issue.event.clone();
    record.event.get_or_init(|| captured.event.occurrence().expect("reference event captured").clone());
}
