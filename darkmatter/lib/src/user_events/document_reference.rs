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

/// Capture after candidate evidence and source placement.
pub fn attach(issue: &ReferenceIssue, record: &mut Diagnostic) {
    let code = classification(issue);
    if issue.event.occurrence().is_none() && code.is_none() { return; }
    if issue.event.occurrence().is_some() { record.event = issue.event.clone(); return; }
    let code = code.expect("classified reference verdict or retained occurrence");
    let detail = match issue.event.pending_facts() {
        Some(facts) => facts.detail().clone(),
        None if super::document::template_owns_reference_evidence(code) => facts(issue, record),
        // The style template words a malformed `@import` from its token.
        None if issue.code == ReferenceIssueCode::MalformedCssImport => {
            json!({ "reason": issue.code.token(), "reference": issue.reference_display })
        }
        // An unreachable host names the URL; an unreadable file names the
        // reference and the resolver's class of failure.
        None => {
            let mut detail = json!({
                "reason": issue.code.token(),
                "construct": issue.origin.syntax.construct_phrase().trim_start_matches("in "),
            });
            if code.starts_with("system/network/") {
                detail["url"] = issue.reference_display.clone().into();
            } else {
                detail["reference"] = issue.reference_display.clone().into();
                if let Some(failure) = issue.resolution_failure() {
                    detail["failure"] = crate::markdown::errors::resolution_failure_name(failure).into();
                }
            }
            if let Some(supplier) = &issue.supplier {
                detail["via"] = supplier.site.as_str().into();
                if super::document::declares_detail(code, "supplier_key") {
                    supplier.write_operands(detail.as_object_mut().expect("reference facts are an object"));
                }
            }
            detail
        }
    };
    let mut captured = record.clone();
    captured.event = Default::default();
    if let Some(facts) = issue.event.pending_facts() { captured.event.defer(facts.clone()); }
    // The template words the reason, the detail, and the supplier from the
    // facts, so the rows a reference table printed for them are not evidence.
    let supplied = issue.supplier.as_ref().map(|supplier| format!("the value came from {}", supplier.noun));
    captured.display.notes.retain(|note| {
        Some(note) != issue.detail.as_ref() && Some(note) != supplied.as_ref() && note != issue.code.reason_phrase()
    });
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

/// The typed facts of a reference issue: the issue's variant as `reason`, the
/// reference and the construct that wrote it, and whatever resolver evidence
/// the record already holds (its base, resolved path, searched locations, and
/// nearby files, in the order the resolver found them).
fn facts(issue: &ReferenceIssue, record: &Diagnostic) -> serde_json::Value {
    let mut detail = json!({
        "reason": issue.code.token(),
        "reference": issue.reference_display,
        "construct": issue.origin.syntax.construct_phrase().trim_start_matches("in "),
    });
    if let Some(failure) = issue.resolution_failure() {
        detail["failure"] = crate::markdown::errors::resolution_failure_name(failure).into();
        if failure.glob_hint(&issue.reference_display).is_some() { detail["literal_glob"] = true.into(); }
    }
    match issue.code {
        // The URL parser's own words: the issue's only quoted text.
        ReferenceIssueCode::InvalidUrl => if let Some(message) = &issue.detail { detail["parser_message"] = message.clone().into(); },
        ReferenceIssueCode::MissingFragmentTarget => if let Some((_, anchor)) = issue.reference_display.rsplit_once('#') {
            detail["anchor"] = anchor.into();
        },
        _ => {}
    }
    if let Some(supplier) = &issue.supplier {
        detail["supplier"] = supplier.site.as_str().into();
        supplier.write_operands(detail.as_object_mut().expect("reference facts are an object"));
    }
    if let Some(details) = &record.reference_details {
        if let Some(base) = &details.base { detail["base"] = base.clone().into(); }
        if let Some(resolved) = &details.resolved { detail["resolved"] = resolved.clone().into(); }
        if let Some(searched) = &details.searched { detail["searched"] = json!(searched); }
        if let Some(suggestions) = &details.suggestions { detail["suggestions"] = json!(suggestions); }
    }
    detail
}

/// The files on a transclusion cycle, in inclusion order, each relative to
/// the folder of the first when it lies beneath it. The first file is the one
/// the reader composed, so the list reads like the `::file` targets they wrote.
pub fn cycle_chain<'a>(paths: impl IntoIterator<Item = &'a std::path::Path>) -> Vec<String> {
    let paths: Vec<_> = paths.into_iter().collect();
    let folder = paths.first().and_then(|first| first.parent());
    paths.iter().map(|path| {
        let shown = folder.and_then(|folder| {
            path.strip_prefix(folder).map(std::path::Path::to_path_buf).ok().or_else(|| {
                // The first file is spelled as the caller reached it, the
                // others as they resolved.
                let respelled = crate::markdown::compose::passive::respelled_under(folder, path)?;
                respelled.strip_prefix(folder).map(std::path::Path::to_path_buf).ok()
            })
        });
        biscuit_file::to_forward_slash_string(shown.as_deref().unwrap_or(path))
    }).collect()
}
