use super::*;
use darkmatter::user_events::producer_contracts::check_occurrence;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The occurrence `error` sends, checked against its producer claim, with
/// its finished message proven to come from the template.
fn proven(error: &DocumentArgumentError) -> (serde_json::Value, String) {
    let diagnostic = error.diagnostic();
    let occurrence = diagnostic.event.occurrence().expect("an occurrence");
    check_occurrence("darkmatter.document_argument", occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    (occurrence.facts().detail().clone(), event.message().to_string())
}

#[test]
fn an_unresolved_argument_names_its_reference_and_failure() {
    let (detail, message) = proven(&DocumentArgumentError::no_match("nope.md".into()));
    assert_eq!(detail["reason"], "document_argument");
    assert_eq!(detail["failure"], "no-match");
    assert!(detail.get("setter").is_none(), "{detail:#}");
    assert!(message.contains("`nope.md`"), "{message}");
}

#[test]
fn a_misspelled_setter_argument_suggests_the_setter() {
    let error = DocumentArgumentError::no_match("stlye.ul.x=4".into()).with_setter_hint("style.ul.x=4".into());
    let (detail, message) = proven(&error);
    assert_eq!(detail["setter"], "style.ul.x=4");
    assert!(message.contains("write the setter `style.ul.x=4`"), "{message}");
}

#[test]
fn a_missing_argument_that_looks_like_a_glob_says_globs_are_literal() {
    let (detail, message) = proven(&DocumentArgumentError::no_match("docs/*.md".into()));
    assert_eq!(detail["literal_glob"], true);
    assert!(message.contains("`::file-links`"), "{message}");

    let (detail, _) = proven(&DocumentArgumentError::no_match("docs/missing.md".into()));
    assert!(detail.get("literal_glob").is_none(), "{detail:#}");
}
