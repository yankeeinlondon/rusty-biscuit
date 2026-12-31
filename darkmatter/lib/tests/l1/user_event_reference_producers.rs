//! F2/L1: the real Darkmatter producers of `transclude/*`, `link/*`, and
//! `image/*` send a typed `reason` token and only the facts their producer
//! index claims, and the shipped templates render them without the fallback
//! message, a quoted native `Display`, or a note that repeats the template.

use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{ExpressionError, RemoteCause, RemoteReadKind};
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, reference_issue_diagnostic, warning_diagnostic};
use darkmatter::markdown::compose::transclusion::TransclusionError;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::reference::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::{ReferenceIssue, ReferenceValidationOptions};
use darkmatter::markdown::MarkdownError;
use darkmatter::user_events::UserEvent;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    assert!(occurrence.evidence().notes.is_empty(), "a note repeats the template: {:#?}", occurrence.evidence().notes);
    event
}

/// `occurrence` checked against `producer`'s claim, with its code and token.
fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str) -> Arc<UserEvent> {
    assert_eq!(occurrence.facts().classification.as_str(), code, "{:#?}", occurrence.facts());
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{:#?}", occurrence.facts());
    check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
    rendered(occurrence)
}

fn error_occurrence(error: &(dyn std::error::Error + 'static)) -> EventOccurrence {
    let records = error_diagnostics(error);
    records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence: {records:#?}"))
}

/// An error's occurrence proven against `producer`; its native message is never quoted.
fn proven_error(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> (EventOccurrence, Arc<UserEvent>) {
    let occurrence = error_occurrence(error);
    let event = proven(producer, &occurrence, code, reason);
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    (occurrence, event)
}

fn options(root: &Path) -> ComposeOptions {
    ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, "")).with_source_file(root.join("doc.md"))
}

/// The error composing `doc.md` among `files` raises, anchored in a tempdir.
fn compose_error(files: &[(&str, &str)]) -> MarkdownError {
    let directory = tempfile::tempdir().unwrap();
    for (name, text) in files { std::fs::write(directory.path().join(name), text).unwrap(); }
    let file = directory.path().join("doc.md");
    let request = crate::request_support::request_at(directory.path(), options(directory.path()));
    Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap_err().error
}

/// The error composing `doc.md` (written as `text`) beside a binary `logo.png`.
/// The directory is returned too: the projector reads the target's bytes to
/// decide `binary`, as it does in a real run right after the failure.
fn compose_binary_error(text: &str) -> (tempfile::TempDir, MarkdownError) {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("doc.md"), text).unwrap();
    std::fs::write(directory.path().join("logo.png"), [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0xff, 0xfe]).unwrap();
    let file = directory.path().join("doc.md");
    let request = crate::request_support::request_at(directory.path(), options(directory.path()));
    let error = Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap_err().error;
    (directory, error)
}

fn issues(root: &Path, text: &str, fragments: bool) -> Vec<ReferenceIssue> {
    let file = root.join("doc.md");
    std::fs::write(&file, text).unwrap();
    let request = crate::request_support::request_at(root, ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, "")));
    let mut validation = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    validation.validate_fragments = fragments;
    Markdown::try_from(file.as_path()).unwrap().validate_references(validation).unwrap().issues
}

#[test]
fn reference_validation_sends_the_issue_token_and_its_resolver_evidence() {
    let cases: &[(&str, bool, &str, &str)] = &[
        ("[Guide](./gone.md)\n", false, "link/missing-file", "missing_local_target"),
        ("![Logo](./gone.png)\n", false, "image/missing-file", "missing_local_target"),
        ("::file ./gone.md\n", false, "transclude/missing-file", "missing_local_target"),
        ("[Guide](@)\n", false, "link/malformed", "invalid_reference"),
        ("![Logo](@)\n", false, "image/malformed-url", "invalid_reference"),
        ("[Guide](http://[bad)\n", false, "link/malformed-url", "invalid_url"),
        ("[Guide]()\n", false, "link/empty", "empty_target"),
        ("![Logo]()\n", false, "image/empty", "empty_target"),
        ("# Intro\n\n[Jump](#nowhere)\n", true, "link/missing-anchor", "missing_fragment_target"),
    ];
    for (text, fragments, code, reason) in cases {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("guide.md"), "# Guide\n").unwrap();
        let found = issues(directory.path(), text, *fragments);
        assert_eq!(found.len(), 1, "{text}: {found:#?}");
        let record = reference_issue_diagnostic(&found[0]);
        let occurrence = record.event.occurrence().cloned().unwrap_or_else(|| panic!("{text}: {record:#?}"));
        let event = proven("darkmatter.document_reference", &occurrence, code, reason);
        let detail = occurrence.facts().detail();
        assert_eq!(detail["reference"], found[0].reference_display, "{text}");
        assert!(detail.get("reference_details").is_none() && detail.get("property").is_none(), "{text}: {detail:#?}");
        if *code == "link/missing-anchor" { assert_eq!(detail["anchor"], "nowhere"); }
        if *code == "link/malformed-url" {
            // The URL parser's words are the only quoted text.
            assert!(detail["parser_message"].is_string(), "{detail:#?}");
        }
        // Only the URL parser's words may appear; no other native sentence does.
        if let Some(native) = found[0].detail.as_deref().filter(|_| *code != "link/malformed-url") {
            assert!(!event.message().contains(native), "{text}: {}", event.message());
        }
    }
}

#[test]
fn a_missing_link_names_its_nearby_files_from_the_template() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("guide.md"), "# Guide\n").unwrap();
    let found = issues(directory.path(), "[Guide](./guid.md)\n", false);
    let occurrence = reference_issue_diagnostic(&found[0]).event.occurrence().cloned().unwrap();
    let event = proven("darkmatter.document_reference", &occurrence, "link/missing-file", "missing_local_target");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["failure"], "no-match");
    assert!(detail["base"].is_string() && detail["resolved"].as_str().unwrap().ends_with("guid.md"), "{detail:#?}");
    assert!(detail["suggestions"].as_array().unwrap().iter().any(|path| path.as_str().unwrap().ends_with("guide.md")), "{detail:#?}");
    assert!(event.message().contains("guide.md"), "{}", event.message());
}

/// The composed file keeps the spelling it was reached by, and the files it
/// includes resolve to another: a link here, a short name on Windows.
#[test]
fn a_cycle_names_its_files_relative_to_the_first_whichever_way_they_are_spelled() {
    let dir = tempfile::tempdir().unwrap();
    let (real, alias) = (dir.path().join("real"), dir.path().join("alias"));
    std::fs::create_dir_all(real.join("parts")).unwrap();
    crate::host_registration_snapshot::link_directory(&real, &alias);
    let outside = dir.path().join("outside.md");
    let chain = [alias.join("a.md"), real.join("parts/b.md"), outside.clone(), real.join("a.md")];

    let shown = darkmatter::user_events::document_reference::cycle_chain(chain.iter().map(std::path::PathBuf::as_path));

    assert_eq!(shown, ["a.md", "parts/b.md", &biscuit_file::to_forward_slash_string(&outside), "a.md"]);
}

#[test]
fn composition_reference_failures_send_a_token_and_their_operands() {
    let producer = "darkmatter.document_events.references";
    let missing = compose_error(&[("doc.md", "::file ./absent.md\n")]);
    let (occurrence, _) = proven_error(producer, &missing, "transclude/missing-file", "target_not_found");
    assert_eq!(occurrence.facts().detail()["reference"], "./absent.md");

    let cycle = compose_error(&[("doc.md", "::file ./a.md\n"), ("a.md", "::file ./doc.md\n")]);
    let (occurrence, event) = proven_error(producer, &cycle, "transclude/cycle", "cycle_detected");
    let chain = occurrence.facts().detail()["chain"].as_array().unwrap().clone();
    assert!(chain.iter().any(|file| file.as_str().unwrap().ends_with("a.md")), "{chain:?}");
    assert!(event.message().contains("a.md"), "{}", event.message());

    let not_an_object = compose_error(&[("doc.md", "::file ./a.md set=42\n"), ("a.md", "A\n")]);
    let (occurrence, _) = proven_error(producer, &not_an_object, "transclude/invalid-option", "assignment_not_object");
    assert_eq!((occurrence.facts().detail()["option"].as_str(), occurrence.facts().detail()["value"].as_str()), (Some("set"), Some("42")));

    let (_binary_dir, binary) = compose_binary_error("::file ./logo.png\n");
    let (occurrence, event) = proven_error(producer, &binary, "transclude/invalid-option", "unsupported_file_type");
    assert_eq!(occurrence.facts().detail()["binary"], true, "{:#?}", occurrence.facts());
    assert!(occurrence.facts().detail().get("construct").is_none(), "a body directive names no section key");
    assert!(event.message().contains("cannot show it"), "a binary file is never offered `::code`: {}", event.message());

    let (_section_dir, section) = compose_binary_error("---\nprologue: ./logo.png\n---\nBody\n");
    let (occurrence, event) = proven_error(producer, &section, "transclude/invalid-option", "unsupported_file_type");
    assert_eq!(occurrence.facts().detail()["construct"], "prologue:", "{:#?}", occurrence.facts());
    assert!(event.message().contains("prologue"), "the remedy names the section key: {}", event.message());

    let reassigned = compose_error(&[("doc.md", "::file ./a.md set.name=\"Bob\" set.name=\"Mary\"\n"), ("a.md", "A\n")]);
    let (occurrence, _) = proven_error(producer, &reassigned, "transclude/conflict", "reassigned_property");
    assert_eq!(occurrence.facts().detail()["property"], "name");
}

#[test]
fn a_read_function_miss_names_the_expression_that_called_it() {
    let producer = "darkmatter.document_events.references";
    let body = compose_error(&[("doc.md", "Value: {{ frontmatter(\"missing.md\").title }}\n")]);
    let (occurrence, event) = proven_error(producer, &body, "transclude/missing-file", "not_found");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["name"].as_str(), detail["via"].as_str()), (Some("frontmatter"), Some("body")), "{detail:#}");
    assert!(event.message().contains("`frontmatter()` reads"), "{}", event.message());
    assert!(event.message().contains("The call is in `frontmatter(\"missing.md\").title`."), "{}", event.message());

    let valued = compose_error(&[("doc.md", "---\nsummary: '{{ frontmatter(\"missing.md\").title }}'\n---\nBody\n")]);
    let (occurrence, event) = proven_error(producer, &valued, "transclude/missing-file", "not_found");
    assert_eq!(occurrence.facts().detail()["via"], "frontmatter");
    assert!(event.message().contains("the value of `summary`"), "{}", event.message());
}

#[test]
fn a_list_template_read_names_its_list_place() {
    use darkmatter::markdown::lists::{ListError, ListErrorCode};
    let cause = ExpressionError::RemoteRead {
        function: "load_data", reference: "https://example.com/rows.json".into(), kind: RemoteReadKind::Transport, message: "connection refused".into(), cause: RemoteCause::Provider, config: None,
    };
    let error = ListError::new(ListErrorCode::TemplateExpression, "load_data failed").at("/template/who").with_row(2).with_key("who").with_cause(cause);
    let (occurrence, event) = proven_error("darkmatter.list_template_references", &error, "transclude/not-readable", "transport");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["list"]["key"].as_str(), detail["list"]["row"].as_u64()), (Some("who"), Some(2)), "{detail:#}");
    assert!(event.message().contains("the template of the list key `who`"), "{}", event.message());
    assert!(event.message().contains("The failing row is number 2."), "{}", event.message());
}

#[test]
fn remote_and_resolver_failures_send_a_token_and_typed_operands() {
    let producer = "darkmatter.document_events.references";
    let url = "https://example.com/guide.md";
    let approval: MarkdownError = TransclusionError::RemoteNeedsApproval { url: url.into(), host: "example.com".into() }.into();
    let (occurrence, _) = proven_error(producer, &approval, "transclude/not-approved/non-interactive", "remote_needs_approval");
    assert_eq!((occurrence.facts().detail()["host"].as_str(), occurrence.facts().detail()["permission"].as_str()), (Some("example.com"), Some("network")));

    let disabled: MarkdownError = TransclusionError::UrlExecutionDisabled { url: url.into() }.into();
    proven_error(producer, &disabled, "transclude/not-approved/non-interactive", "url_execution_disabled");

    // Only the HTTP client's words are quoted as a provider's.
    let fetch: MarkdownError = TransclusionError::RemoteFetchFailed { url: url.into(), reason: "HTTP 503".into(), cause: RemoteCause::Provider, config: None }.into();
    let (occurrence, _) = proven_error(producer, &fetch, "transclude/not-readable", "remote_fetch_failed");
    assert_eq!(occurrence.facts().detail()["provider_message"], "HTTP 503");
    assert!(occurrence.facts().detail().get("remote_failure").is_none());

    // A verdict the remote runtime reached itself is a token, and each one
    // reads with its own correction; its sentence is never a provider's.
    let mut messages = std::collections::BTreeSet::new();
    for (cause, token, wording) in [
        (RemoteCause::InvalidConfiguration, "invalid_configuration", "the configuration is invalid"),
        (RemoteCause::InvalidUtf8, "invalid_utf8", "not UTF-8 text"),
        (RemoteCause::NotRegistered, "not_registered", "a defect in Darkmatter"),
    ] {
        const OWN: &str = "the remote runtime's own sentence";
        let own: MarkdownError = TransclusionError::RemoteFetchFailed { url: url.into(), reason: OWN.into(), cause, config: None }.into();
        let (occurrence, event) = proven_error(producer, &own, "transclude/not-readable", "remote_fetch_failed");
        assert_eq!(occurrence.facts().detail()["remote_failure"], token);
        assert!(occurrence.facts().detail().get("provider_message").is_none(), "{token}");
        assert!(event.message().contains(wording), "{token}: {}", event.message());
        crate::user_event_sentences::assert_no_generated_sentence(&occurrence, &[OWN]);
        assert!(messages.insert(event.message().to_string()), "{token}");
    }

    let unset: MarkdownError = TransclusionError::FileReference(biscuit_file::FileReferenceError::MissingEnvironmentVariable { name: "DOCS_HOME".into() }).into();
    let (occurrence, _) = proven_error(producer, &unset, "transclude/not-ready", "missing_environment_variable");
    assert_eq!(occurrence.facts().detail()["variable"], "DOCS_HOME");

    let scheme: MarkdownError = TransclusionError::FileReference(biscuit_file::FileReferenceError::UnsupportedScheme {
        scheme: "ftp".into(), reference: "ftp://example.com/a.md".into(),
    }).into();
    let (occurrence, _) = proven_error(producer, &scheme, "transclude/malformed-path", "unsupported_scheme");
    assert_eq!(occurrence.facts().detail()["scheme"], "ftp");
    assert_eq!(occurrence.facts().detail()["reference"], "ftp://example.com/a.md");

    let escape: MarkdownError = TransclusionError::FileReference(biscuit_file::FileReferenceError::RelativeTreeEscape {
        base_dir: "/work".into(), candidate: "/outside.md".into(), reference: "../outside.md".into(),
    }).into();
    let (occurrence, event) = proven_error(producer, &escape, "transclude/malformed-path", "relative_tree_escape");
    assert_eq!(occurrence.facts().detail()["reference"], "../outside.md");
    assert!(event.message().contains("leaves the file tree"), "{}", event.message());

    let remote = ExpressionError::RemoteRead { function: "load_data", reference: url.into(), kind: RemoteReadKind::Transport, message: "connection refused".into(), cause: RemoteCause::Provider, config: None };
    let (occurrence, _) = proven_error(producer, &remote, "transclude/not-readable", "transport");
    assert_eq!((occurrence.facts().detail()["name"].as_str(), occurrence.facts().detail()["provider_message"].as_str()), (Some("load_data"), Some("connection refused")));
}

#[test]
fn link_title_warnings_send_a_token_and_the_ignored_properties() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, "[Docs](./a.md \"class='x'\")\n\n[More](./a.md '{ qp: { line: null } }')\n").unwrap();
    let request = crate::request_support::request_at(directory.path(), options(directory.path()));
    let (_, report) = Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap();
    let occurrences: Vec<_> = report.warnings.iter().filter(|warning| warning.code.as_deref().is_some_and(|code| code.starts_with("dm.link.")))
        .map(|warning| warning_diagnostic(warning).event.occurrence().cloned().expect("typed link-title warning")).collect();
    assert_eq!(occurrences.len(), 2, "{occurrences:#?}");
    proven("darkmatter.link_title", &occurrences[0], "link/deprecated", "legacy_title");
    let event = proven("darkmatter.link_title", &occurrences[1], "link/malformed", "malformed_title");
    assert_eq!(occurrences[1].facts().detail()["ignored"], serde_json::json!(["qp.line"]));
    assert!(event.message().contains("qp.line"), "{}", event.message());
}

#[test]
fn execution_reference_failures_send_a_token_and_their_operands() {
    let producer = "darkmatter.execution.references";
    let non_portable = MarkdownError::NonPortableLink { reference: "/home/me/notes.md".into(), resolved: "/home/me/notes.md".into() };
    let (occurrence, _) = proven_error(producer, &non_portable, "link/malformed", "non_portable_link");
    assert_eq!(occurrence.facts().detail()["file"], "/home/me/notes.md");

    let host = darkmatter::effects::EffectError::HostNotAllowed("example.com".into());
    let (occurrence, _) = proven_error(producer, &host, "transclude/not-approved/rejected", "host_not_allowed");
    assert_eq!((occurrence.facts().detail()["host"].as_str(), occurrence.facts().detail()["operation"].as_str()), (Some("example.com"), Some("post")));
}
