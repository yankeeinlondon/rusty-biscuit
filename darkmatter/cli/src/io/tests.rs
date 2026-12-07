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

/// A document read that failed, proven against the CLI's system-input claim.
fn unreadable_input(path: Option<&Path>) -> (serde_json::Value, String, String) {
    let io = std::io::Error::new(std::io::ErrorKind::InvalidData, "stream did not contain valid UTF-8");
    let report = DocumentInputFailure::wrap(Report::new(io).wrap_err("Failed to read the input"), path);
    let failure = report.downcast_ref::<DocumentInputFailure>().expect("the input failure");
    let records = failure.diagnostics("Failed to read the input");
    let [record] = records.as_slice() else { panic!("one record: {records:#?}") };
    let occurrence = record.event.occurrence().expect("an occurrence");
    assert_eq!(occurrence.facts().classification.as_str(), "system/file/not-readable");
    check_occurrence("darkmatter_cli.system_inputs", occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    assert!(!event.message().contains("Failed to read the input"), "the caller's sentence is not quoted: {}", event.message());
    (occurrence.facts().detail().clone(), event.title().to_string(), event.message().replace('\\', ""))
}

#[test]
fn an_unreadable_document_file_names_its_path_and_the_os_message() {
    let (detail, title, message) = unreadable_input(Some(Path::new("notes/doc.md")));
    assert_eq!((detail["reason"].as_str(), detail["path"].as_str(), detail["io_kind"].as_str()), (Some("document_input_read"), Some("notes/doc.md"), Some("invalid_data")));
    assert!(detail.get("stream").is_none(), "{detail:#}");
    assert_eq!(title, "File Could Not Be Read: notes/doc.md");
    assert!(message.contains("`notes/doc.md` could not be read."), "{message}");
    assert!(message.contains("The operating system reported: `stream did not contain valid UTF-8`"), "{message}");
}

#[test]
fn an_unreadable_piped_document_names_the_stream_not_a_file() {
    let (detail, title, message) = unreadable_input(None);
    assert_eq!(detail["stream"], "stdin");
    assert!(detail.get("path").is_none(), "{detail:#}");
    assert_eq!(title, "Standard Input Could Not Be Read");
    assert!(message.contains("The document could not be read from stdin."), "{message}");
    assert!(!message.contains("approval"), "a piped document is not an approval answer: {message}");
}
