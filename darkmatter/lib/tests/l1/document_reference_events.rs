//! F2/L1: real reference validation feeds the public report and event views.

use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::compose::report_diagnostics::{reference_issue_diagnostic, reference_issue_legacy_diagnostic};
use darkmatter::markdown::reference::{ReferenceGraphOptions, ReferenceKind};
use darkmatter::markdown::reference::validate::{ReferenceIssue, ReferenceIssueCode, ReferenceValidationOptions};
use darkmatter::user_events::catalog::embedded_catalog;
use serde_json::json;

fn issues(root: &Path, text: &str, fragments: bool) -> Vec<ReferenceIssue> {
    let file = root.join("doc.md");
    std::fs::write(&file, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""));
    let request = crate::request_support::request_at(root, options);
    let mut validation = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    validation.validate_fragments = fragments;
    Markdown::try_from(file.as_path()).unwrap().validate_references(validation).unwrap().issues
}

macro_rules! reference_cases {
    ($($name:ident: $input:expr => $classification:literal;)+) => {$(
        #[test]
        fn $name() {
            let dir = tempfile::tempdir().unwrap();
            let found = issues(dir.path(), $input, false);
            assert_eq!(found.len(), 1, "{found:#?}");
            let issue = &found[0];
            let record = reference_issue_diagnostic(issue);
            let event = record.user_event().expect("reference verdict is classified");
            assert_eq!(event.facts().classification.as_str(), $classification);
            assert_eq!(event.facts().detail()["reference"], issue.reference_display);
            assert_eq!(event.facts().detail()["certain"], true);
            let location = event.facts().location.as_ref().unwrap();
            assert!(location.file.ends_with("doc.md"));
            assert_eq!(location.line.map(usize::from), Some(1));
            embedded_catalog().unwrap().finish(event.facts(), None).unwrap();
            let legacy = reference_issue_legacy_diagnostic(issue);
            let again = reference_issue_diagnostic(&issue.clone());
            assert!(Arc::ptr_eq(&event, &legacy.user_event().unwrap()));
            assert!(Arc::ptr_eq(&event, &again.user_event().unwrap()));
            assert_eq!(legacy.code, record.code);
            let wire = serde_json::to_value(&legacy).unwrap();
            assert_eq!(wire, serde_json::to_value(event.as_ref()).unwrap());
            assert!(wire["at"].is_string());
            assert!(wire.get("event").is_none());
            assert!(wire.get("user_event").is_none());
        }
    )+};
}

reference_cases! {
    missing_link: "[Guide](./gone.md)\n" => "link/missing-file";
    missing_image: "![Guide](./gone.png)\n" => "image/missing-file";
    missing_transclusion: "::file ./gone.md\n" => "transclude/missing-file";
    malformed_link: "[Guide](@)\n" => "link/malformed";
    quoted_malformed_link: "[Guide](<@>)\n" => "link/malformed";
    malformed_image: "![Guide](@)\n" => "image/malformed-url";
    malformed_url: "[Guide](http://[bad)\n" => "link/malformed-url";
    empty_link: "[Guide]()\n" => "link/empty";
    empty_image: "![Guide]()\n" => "image/empty";
}

#[test]
fn missing_target_keeps_candidate_evidence_and_identity() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("guide.md"), "# Guide\n").unwrap();
    let found = issues(dir.path(), "[Guide](./guid.md)\n[Again](./guid.md)\n", false);
    assert_eq!(found.len(), 2);
    let records: Vec<_> = found.iter().map(reference_issue_diagnostic).collect();
    assert_ne!(records[0].identity.key(), records[1].identity.key());
    let facts = records[0].user_event().unwrap();
    let detail = facts.facts().detail();
    assert_eq!(detail["reference"], "./guid.md");
    assert_eq!(detail["failure"], "no-match");
    assert_eq!(detail["reason"], "missing_local_target");
    assert!(detail["resolved"].as_str().unwrap().ends_with("guid.md"));
    assert!(detail["suggestions"].as_array().unwrap().iter().any(|value| value.as_str().unwrap().ends_with("guide.md")));
    // The template owns the remedy and the nearby files; no note repeats them.
    assert!(records[0].event.occurrence().unwrap().evidence().notes.is_empty());
    assert!(facts.message().contains("Create the file") && facts.message().contains("guide.md"), "{}", facts.message());
    let mut sink = darkmatter::findings::FindingSink::new();
    let subject = sink.register_subject(darkmatter::findings::Subject::document("doc", Some(dir.path().join("doc.md"))));
    let first = sink.push(subject, records[0].clone());
    assert_eq!(sink.push(subject, records[0].clone()), first);
    assert_ne!(sink.push(subject, records[1].clone()), first);
    assert!(Arc::ptr_eq(&facts, &sink.get(first).unwrap().user_event().unwrap()));
}

#[test]
fn related_target_parse_failure_retains_its_typed_cause() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("target.md"), "---\nvalue: [\n---\n# Target\n").unwrap();
    let found = issues(dir.path(), "[Target](./target.md#missing)\n", true);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].target_error.is_some());
    let event = reference_issue_diagnostic(&found[0]).user_event().unwrap();
    let cause = event.cause.as_ref().expect("the target loader's typed cause remains available");
    assert_eq!(cause.facts().classification.as_str(), "frontmatter/malformed");
    assert_eq!(event.facts().detail()["reference"], "./target.md#missing");
}

#[test]
fn finite_reference_issue_splits_and_routine_exclusions_are_explicit() {
    let dir = tempfile::tempdir().unwrap();
    let base = issues(dir.path(), "[Guide](./gone.md)\n", false).remove(0);
    let cases = [
        (ReferenceIssueCode::MissingLocalTarget, Some("link/missing-file")),
        (ReferenceIssueCode::EmptyTarget, Some("link/empty")),
        (ReferenceIssueCode::InvalidUrl, Some("link/malformed-url")),
        (ReferenceIssueCode::RemoteUnreachable, Some("system/network/unreachable")),
        (ReferenceIssueCode::RemoteDisallowed, None),
        (ReferenceIssueCode::MissingSourceContext, None),
        (ReferenceIssueCode::UnsupportedScheme, Some("link/malformed-url")),
        (ReferenceIssueCode::InvalidReference, Some("link/malformed")),
        (ReferenceIssueCode::MissingFragmentTarget, Some("link/missing-anchor")),
        (ReferenceIssueCode::UnreadableTarget, Some("system/file/not-readable")),
        (ReferenceIssueCode::MalformedHtmlTag, Some("link/malformed")),
        (ReferenceIssueCode::MalformedCssImport, Some("style/invalid-value")),
        (ReferenceIssueCode::MalformedMetaTag, Some("link/malformed")),
    ];
    for (code, expected) in cases {
        let mut issue = base.clone();
        issue.code = code;
        issue.event = Default::default();
        let record = reference_issue_diagnostic(&issue);
        assert_eq!(record.user_event().as_ref().map(|event| event.facts().classification.as_str()), expected, "{code:?}");
        if let Some(expected) = expected {
            assert!(darkmatter::user_events::migration::replacement(&record.code).unwrap().classifications.contains(&expected),
                "{} must cover {expected}", record.code);
        }
    }
    for (kind, failure, expected) in [
        (ReferenceKind::Hyperlink, biscuit_file::ResolutionFailure::NoMatch, "link/missing-file"),
        (ReferenceKind::Image, biscuit_file::ResolutionFailure::Io, "system/file/not-readable"),
        (ReferenceKind::Transclusion, biscuit_file::ResolutionFailure::UnsupportedRemote, "transclude/not-approved/non-interactive"),
    ] {
        let mut issue = base.clone();
        issue.code = ReferenceIssueCode::InvalidReference;
        issue.kind = kind;
        issue.failure = Some(failure);
        issue.event = Default::default();
        let record = reference_issue_diagnostic(&issue);
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), expected);
        assert!(darkmatter::user_events::migration::replacement(&record.code).unwrap().classifications.contains(&expected),
            "{} must cover {expected}", record.code);
        assert_eq!(event.facts().detail()["certain"], json!(true));
    }
}

#[test]
fn collector_enrichment_keeps_the_event_trail_and_related_locations() {
    use darkmatter::findings::{DiagnosticRelated, DiagnosticSource, FindingSink, Subject, Trail};
    let dir = tempfile::tempdir().unwrap();
    let found = issues(dir.path(), "[Guide](./gone.md)\n", false);
    let record = reference_issue_diagnostic(&found[0]);
    let observed_at = record.event.occurrence().unwrap().facts().at;
    let record = record.with_trail(Trail::host("task", "check", "sequence[0]"));
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc", Some(dir.path().join("doc.md"))));
    let id = sink.push(subject, record);
    sink.add_related(id, DiagnosticRelated {
        source: DiagnosticSource::at(Some(dir.path().join("caller.md")), 4, 2),
        message: "The caller reaches this document here.".into(),
    });
    let event = sink.get(id).unwrap().user_event().unwrap();
    assert_eq!(event.facts().at, observed_at);
    assert_eq!(event.facts().trail.len(), 1);
    assert_eq!(event.facts().related.len(), 1);
    assert!(event.facts().related[0].location.file.ends_with("caller.md"));
    assert_eq!(event.facts().related[0].location.line.unwrap().get(), 4);
    assert_eq!(event.facts().related[0].note, "The caller reaches this document here.");
    assert_eq!(serde_json::to_value(event.as_ref()).unwrap()["trail"][0]["frame"], "task");
}

#[test]
fn routine_reference_projection_keeps_the_original_notice_evidence() {
    use darkmatter::findings::{Diagnostic, Severity};
    let dir = tempfile::tempdir().unwrap();
    let base = issues(dir.path(), "[Guide](./gone.md)\n", false).remove(0);
    for code in [ReferenceIssueCode::RemoteDisallowed, ReferenceIssueCode::MissingSourceContext] {
        let mut issue = base.clone();
        issue.code = code;
        issue.supplier = Some(Box::new(darkmatter::markdown::compose::SupplyFacts::caller("the command line")));
        issue.event = Default::default();
        let mut record = Diagnostic::projected("dm.reference.remote_disallowed", Severity::Info, "original notice", None)
            .with_display_note("original notice evidence");
        darkmatter::user_events::document_reference::attach(&issue, &mut record);
        assert!(record.user_event().is_none(), "routine context is not an action");
        assert_eq!(record.message, "original notice");
        assert_eq!(record.display.notes, ["original notice evidence"]);
    }
}
