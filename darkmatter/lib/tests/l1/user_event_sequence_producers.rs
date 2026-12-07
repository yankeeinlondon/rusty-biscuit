//! F2/L1: the real Darkmatter producers of `sequence/*` send a typed
//! `reason` token and only the facts their producer index claims, and the
//! shipped templates render them without the fallback message.

use biscuit_file::{FileReference, FileResolutionContext};
use darkmatter::findings::HostConstruct;
use darkmatter::findings::reference::{DocumentConstruct, ListingMemo, missing_document};
use darkmatter::user_events::producer_contracts::check_occurrence;

const FALLBACK: &str = "The message for this event could not be prepared.";
const PROMPT: HostConstruct = HostConstruct { property: "prompt:", noun: "prompt file" };

#[test]
fn a_missing_host_document_sends_missing_document_and_its_field() {
    let directory = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::new(directory.path());
    let resolution = FileReference::new("./absent.md").unwrap().resolve_detailed(&context);
    let finding = missing_document(DocumentConstruct { host: PROMPT, launch_dir: None }, &resolution, &mut ListingMemo::new())
        .expect("a no-match builds the finding");
    let occurrence = finding.record().event.occurrence().unwrap().clone();
    assert_eq!(occurrence.facts().classification.as_str(), "sequence/missing-file");
    assert_eq!(occurrence.facts().detail()["reason"], "missing_document");
    assert_eq!(occurrence.facts().detail()["property"], "prompt:");
    let paths = check_occurrence("darkmatter.missing_document.sequence", &occurrence).unwrap();
    assert!(paths.iter().all(|path| path != "literal_glob"), "{paths:?}");
    let event = occurrence.finished();
    assert_ne!(event.message(), FALLBACK);
    assert_eq!(event.title(), "Sequence Target Is Missing: ./absent.md");
    assert!(event.message().contains("The `prompt:` reference `./absent.md` names no document"), "{}", event.message());
    assert!(!event.message().contains(&finding.record().message), "the native message is quoted: {}", event.message());
    // The template writes the remedy; the producer's hint is not repeated beneath it.
    assert!(occurrence.evidence().notes.is_empty(), "{:?}", occurrence.evidence().notes);

    // A glob-looking name is read literally; the event says so.
    let resolution = FileReference::new("steps/*.md").unwrap().resolve_detailed(&context);
    let finding = missing_document(DocumentConstruct { host: PROMPT, launch_dir: None }, &resolution, &mut ListingMemo::new())
        .expect("a no-match builds the finding");
    let occurrence = finding.record().event.occurrence().unwrap().clone();
    assert_eq!(occurrence.facts().detail()["literal_glob"], true);
    check_occurrence("darkmatter.missing_document.sequence", &occurrence).unwrap();
    assert!(occurrence.finished().message().contains("reads `*`, `?`, and `[` literally"), "{}", occurrence.finished().message());
}
