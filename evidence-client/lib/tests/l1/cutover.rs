//! The evidence authority every staged caller reads before it reuses or
//! publishes (`migration::read_authority`).

use evidence_client::keys::Keys;
use evidence_client::migration::{Authority, AuthoritySource, read_authority};
use evidence_client::{EvidenceError, RepositoryContext};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;

const KEY: &str = "rb/control/cutover.json";

fn keys() -> Keys {
    Keys::new(&RepositoryContext::rusty_biscuit())
}

fn state(state: &str) -> String {
    format!(r#"{{"kind":"cutover_state","reason":"operator","schema_version":1,"state":"{state}"}}"#)
}

#[test]
fn the_cutover_key_is_the_control_document() {
    assert_eq!(keys().cutover().expect("key").0, KEY);
}

#[test]
fn no_configured_store_keeps_the_notes_path_without_a_read() {
    let reading = ready(read_authority(None, &keys()));
    assert_eq!(reading.authority, Authority::Notes);
    assert_eq!(reading.source, AuthoritySource::Unconfigured);
    assert_eq!(reading.to_json().as_object().and_then(|o| o.get("source")).and_then(|v| v.as_str()), Some("unconfigured"));
}

#[test]
fn an_absent_document_is_notes() {
    let store = MemoryStore::new();
    let reading = ready(read_authority(Some(&store), &keys()));
    assert_eq!(reading.authority, Authority::Notes);
    assert_eq!(reading.source, AuthoritySource::Absent);
    assert_eq!(store.count(Op::Get), 1);
}

#[test]
fn each_stored_state_selects_its_authority() {
    for (stored, authority) in [("notes", Authority::Notes), ("paused", Authority::Paused), ("r2", Authority::R2)] {
        let store = MemoryStore::new();
        store.insert(KEY, state(stored));
        let reading = ready(read_authority(Some(&store), &keys()));
        assert_eq!(reading.authority, authority, "{stored}");
        let AuthoritySource::Stored(document) = &reading.source else { panic!("{stored}: {:?}", reading.source) };
        assert_eq!(document.state, stored);
        assert_eq!(document.reason, "operator");
    }
}

#[test]
fn an_outage_reads_as_paused_never_notes_or_r2() {
    let store = MemoryStore::new();
    store.insert(KEY, state("r2"));
    store.hook(Op::Get, KEY, 1, |_| Some(Fault::Fail(EvidenceError::Unavailable("503".to_owned()))));
    let reading = ready(read_authority(Some(&store), &keys()));
    assert_eq!(reading.authority, Authority::Paused);
    assert!(matches!(&reading.source, AuthoritySource::Unreadable(why) if why.contains("503")), "{:?}", reading.source);
}

#[test]
fn an_invalid_document_reads_as_paused_naming_the_problem() {
    let cases = [
        ("unknown state", r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":"both"}"#.to_owned(), "state"),
        ("state absent", r#"{"kind":"cutover_state","reason":"x","schema_version":1}"#.to_owned(), "state"),
        ("state null", r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":null}"#.to_owned(), "state"),
        ("state wrong type", r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":3}"#.to_owned(), "state"),
        ("state empty", r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":""}"#.to_owned(), "state"),
        ("reason absent", r#"{"kind":"cutover_state","schema_version":1,"state":"r2"}"#.to_owned(), "reason"),
        ("another version", r#"{"kind":"cutover_state","reason":"x","schema_version":2,"state":"r2"}"#.to_owned(), "version"),
        ("another kind", r#"{"kind":"main_pointer","reason":"x","schema_version":1,"state":"r2"}"#.to_owned(), "kind"),
        ("duplicate key", r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":"notes","state":"r2"}"#.to_owned(), "state"),
        ("trailing content", format!("{} x", state("r2")), "cutover"),
        ("unknown member", r#"{"extra":1,"kind":"cutover_state","reason":"x","schema_version":1,"state":"r2"}"#.to_owned(), "extra"),
    ];
    for (name, bytes, needle) in cases {
        let store = MemoryStore::new();
        store.insert(KEY, bytes);
        let reading = ready(read_authority(Some(&store), &keys()));
        assert_eq!(reading.authority, Authority::Paused, "{name}");
        let AuthoritySource::Unreadable(why) = &reading.source else { panic!("{name}: {:?}", reading.source) };
        assert!(why.contains(KEY), "{name}: {why}");
        assert!(why.contains(needle), "{name}: {why}");
    }
}
