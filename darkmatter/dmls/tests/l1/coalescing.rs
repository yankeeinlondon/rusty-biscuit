//! Level-1 sessions for coalesced edits: a burst publishes once, at its last
//! version, while a request or a background result between two edits still
//! sees the text before it.
//!
//! [`LspFixture::hold_inbox`] blocks dispatch, so each test decides which
//! messages the server has read when it next looks.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::common::{LspFixture, LspWorkspace};
use dmls::StartupEvent;
use dmls::clock::ManualClock;
use dmls::work_counters::work_counts;
use lsp_server::{RequestId, Response};
use serde_json::{Value, json};

/// Line 2 closes the frontmatter, so a hover there finds nothing.
const TITLE_ON_LINE_1: &str = "---\ntitle: One\n---\n\n# Heading\n";
/// Line 2 is the `title` property.
const TITLE_ON_LINE_2: &str = "---\n# A comment\ntitle: One\n---\n\n# Heading\n";

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

fn initialize(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace) {
    fixture.initialize(json!({
        "processId": null,
        "rootUri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(),
        "capabilities": {}
    }));
}

fn open(fixture: &LspFixture<'_>, uri: &str, version: i32, text: &str) {
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "markdown", "version": version, "text": text } }),
    );
}

fn change(fixture: &LspFixture<'_>, uri: &str, version: i32, text: &str) {
    fixture.notify(
        "textDocument/didChange",
        json!({ "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }] }),
    );
}

fn close(fixture: &LspFixture<'_>, uri: &str) {
    fixture.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } }));
}

/// Sends a hover of line 2.
fn send_hover(fixture: &LspFixture<'_>, id: i32, uri: &str) {
    fixture.send_request_with_id(
        RequestId::from(id),
        "textDocument/hover",
        json!({ "textDocument": { "uri": uri }, "position": { "line": 2, "character": 2 } }),
    );
}

fn send_symbols(fixture: &LspFixture<'_>, id: i32, uri: &str) {
    fixture.send_request_with_id(
        RequestId::from(id),
        "textDocument/documentSymbol",
        json!({ "textDocument": { "uri": uri } }),
    );
}

/// Whether the hover found the `title` property.
fn hovered(response: &Response) -> bool {
    assert!(response.error.is_none(), "{response:?}");
    response.result.as_ref().is_some_and(|result| !result.is_null())
}

fn body(version: i32) -> String {
    format!("---\ntitle: One\n---\n\n# Version {version}\n")
}

/// The versions of the publications buffered for `uri`, oldest first;
/// `None` for a closed file's.
fn take_versions(fixture: &mut LspFixture<'_>, uri: &str) -> Vec<Option<i64>> {
    let mut versions: Vec<_> = std::iter::from_fn(|| fixture.take_buffered_diagnostics(uri))
        .map(|params| params["version"].as_i64())
        .collect();
    versions.reverse();
    versions
}

/// Opens `doc.md` at version 1 and discards what opening it published.
fn open_doc(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace) -> String {
    let doc = uri(&workspace.path().join("doc.md"));
    open(fixture, &doc, 1, TITLE_ON_LINE_1);
    fixture.flush_server();
    assert!(!take_versions(fixture, &doc).is_empty(), "opening the document publishes");
    doc
}

#[test]
fn requests_between_edits_read_the_edit_before_them_and_only_the_last_is_published() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_gate(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);

    fixture.hold_inbox();
    let before = work_counts();
    change(&fixture, &doc, 2, TITLE_ON_LINE_2);
    send_hover(&fixture, 901, &doc);
    change(&fixture, &doc, 3, &body(3));
    send_symbols(&fixture, 902, &doc);
    change(&fixture, &doc, 4, TITLE_ON_LINE_1);
    send_hover(&fixture, 903, &doc);
    fixture.notify("dmls/test/barrier", json!({ "token": 7000 }));
    fixture.wait_for_admitted("dmls/test/barrier");
    fixture.release_inbox_hold();

    assert!(hovered(&fixture.expect_response(RequestId::from(901))), "version 2 has the title there");
    let symbols = fixture.expect_response(RequestId::from(902)).result.unwrap().to_string();
    assert!(symbols.contains("Version 3"), "the index has version 3: {symbols}");
    assert!(!hovered(&fixture.expect_response(RequestId::from(903))), "version 4 has no title there");
    fixture.barrier();
    assert_eq!(take_versions(&mut fixture, &doc), [Some(4)]);
    let work = work_counts().since(before);
    assert_eq!((work.refresh_batches, work.publishes), (1, 1), "{work:?}");
    fixture.shutdown();
}

#[test]
fn twenty_queued_changes_publish_the_last_version_in_at_most_two_batches() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_gate(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);

    fixture.hold_inbox();
    let before = work_counts();
    for version in 2..=21 {
        change(&fixture, &doc, version, &body(version));
    }
    for _ in 2..=21 {
        fixture.wait_for_admitted("textDocument/didChange");
    }
    fixture.release_inbox_hold();
    fixture.barrier();

    let versions = take_versions(&mut fixture, &doc);
    assert_eq!(versions.last(), Some(&Some(21)), "{versions:?}");
    let work = work_counts().since(before);
    assert!((1..=2).contains(&work.refresh_batches), "{work:?}");
    assert_eq!(work.publishes, versions.len(), "{work:?}");
    assert_eq!(versions.len(), work.refresh_batches, "{versions:?}");
    // The index follows the published text, not one skipped on the way.
    let symbols = fixture.request("textDocument/documentSymbol", json!({ "textDocument": { "uri": doc } }));
    assert!(symbols.result.unwrap().to_string().contains("Version 21"));
    fixture.shutdown();
}

/// The hover parked behind its document's held preparation resumes against
/// the edit that came after it.
#[test]
fn a_parked_request_resumes_against_the_current_text() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_registry_gate(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = uri(&workspace.path().join("doc.md"));
    open(&fixture, &doc, 1, TITLE_ON_LINE_1);
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    send_hover(&fixture, 901, &doc);
    change(&fixture, &doc, 2, TITLE_ON_LINE_2);
    fixture.barrier();
    fixture.open_registry_gate();
    assert!(hovered(&fixture.expect_response(RequestId::from(901))));
    fixture.shutdown();
}

/// A background result handled between an edit and the messages behind it
/// sees that edit: the parked completion, whose anchors come from the index,
/// is answered for version 2 while dispatch is stopped at the last hold, before
/// any diagnostics are due.
#[test]
fn a_background_result_behind_an_edit_sees_it() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_and_registry_gates(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = uri(&workspace.path().join("doc.md"));
    let other = uri(&workspace.path().join("other.md"));
    let text = |heading: &str| format!("---\ntitle: One\n---\n\n[to](#)\n\n# {heading}\n");
    open(&fixture, &doc, 1, &text("Alpha"));
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    open(&fixture, &other, 1, TITLE_ON_LINE_1);
    fixture.barrier();
    fixture.send_request_with_id(
        RequestId::from(901),
        "textDocument/completion",
        json!({ "textDocument": { "uri": doc }, "position": { "line": 4, "character": 6 } }),
    );
    fixture.hold_inbox();
    change(&fixture, &doc, 2, &text("Omega"));
    fixture.queue_inbox_hold();
    fixture.queue_inbox_hold();
    for _ in 0..2 {
        fixture.wait_for_admitted("dmls/test/hold");
    }
    fixture.release_inbox_hold();
    fixture.wait_for_event(StartupEvent::InboxHeld);
    // The worker takes the second document's job once it has handed over
    // the first's result.
    fixture.release_registry_job();
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    fixture.release_inbox_hold();
    let anchors = fixture.expect_response(RequestId::from(901)).result.unwrap().to_string();
    assert!(anchors.contains("omega") && !anchors.contains("alpha"), "{anchors}");
    assert_eq!(take_versions(&mut fixture, &doc), []);

    fixture.release_inbox_hold();
    fixture.open_registry_gate();
    fixture.wait_for_registry_jobs();
    let versions = take_versions(&mut fixture, &doc);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == Some(2)), "{versions:?}");
    fixture.shutdown();
}

#[test]
fn an_earlier_barriers_token_does_not_stand_for_a_later_edits_publication() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);
    fixture.notify("dmls/test/barrier", json!({ "token": 7000 }));
    change(&fixture, &doc, 2, &body(2));
    fixture.barrier();
    assert_eq!(take_versions(&mut fixture, &doc), [Some(2)]);
    fixture.shutdown();
}

#[test]
fn a_barrier_publishes_whatever_is_queued_behind_it() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_gate(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);

    fixture.hold_inbox();
    change(&fixture, &doc, 2, &body(2));
    fixture.notify("dmls/test/barrier", json!({ "token": 7000 }));
    change(&fixture, &doc, 3, &body(3));
    fixture.queue_inbox_hold();
    fixture.wait_for_admitted("dmls/test/hold");
    fixture.release_inbox_hold();
    fixture.wait_for_event(StartupEvent::Barrier(7000));
    let published = fixture.wait_for_diagnostics_params(&doc);
    assert_eq!(published["version"], json!(2));
    fixture.wait_for_event(StartupEvent::InboxHeld);
    fixture.release_inbox_hold();
    fixture.barrier();
    assert_eq!(take_versions(&mut fixture, &doc), [Some(3)]);
    fixture.shutdown();
}

#[test]
fn closing_drops_the_pending_publication_and_reopening_starts_again() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_gate(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);

    fixture.hold_inbox();
    change(&fixture, &doc, 2, &body(2));
    close(&fixture, &doc);
    open(&fixture, &doc, 10, TITLE_ON_LINE_2);
    fixture.wait_for_admitted("textDocument/didOpen");
    fixture.release_inbox_hold();
    fixture.barrier();
    assert_eq!(take_versions(&mut fixture, &doc), [None, Some(10)]);

    // With no reopening, the close's publication is the last one.
    fixture.hold_inbox();
    change(&fixture, &doc, 11, &body(11));
    close(&fixture, &doc);
    fixture.wait_for_admitted("textDocument/didClose");
    fixture.release_inbox_hold();
    fixture.barrier();
    assert_eq!(take_versions(&mut fixture, &doc), [None]);
    fixture.shutdown();
}

/// Queues `hold, change v2, change v3, hold, change v4`, lets `waited` pass
/// while dispatch is stopped at the second hold, and returns the versions
/// published and the batches run.
fn versions_after_waiting(waited: Duration) -> (Vec<Option<i64>>, usize) {
    let workspace = LspWorkspace::new();
    let clock = Arc::new(ManualClock::new());
    let mut fixture = LspFixture::start_with_inbox_gate_and_clock(&workspace, clock.clone());
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);

    fixture.hold_inbox();
    let before = work_counts();
    change(&fixture, &doc, 2, &body(2));
    change(&fixture, &doc, 3, &body(3));
    fixture.queue_inbox_hold();
    change(&fixture, &doc, 4, &body(4));
    for _ in 2..=4 {
        fixture.wait_for_admitted("textDocument/didChange");
    }
    fixture.release_inbox_hold();
    fixture.wait_for_event(StartupEvent::InboxHeld);
    clock.advance(waited);
    fixture.release_inbox_hold();
    fixture.barrier();
    let versions = take_versions(&mut fixture, &doc);
    fixture.shutdown();
    (versions, work_counts().since(before).refresh_batches)
}

#[test]
fn a_refresh_that_waited_500_ms_publishes_before_the_next_message() {
    assert_eq!(versions_after_waiting(Duration::from_millis(500)), (vec![Some(3), Some(4)], 2));
}

#[test]
fn a_burst_shorter_than_500_ms_publishes_once() {
    assert_eq!(versions_after_waiting(Duration::from_millis(499)), (vec![Some(4)], 1));
}

#[test]
fn shutdown_drops_the_pending_publication() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_gate(&workspace);
    initialize(&mut fixture, &workspace);
    let doc = open_doc(&mut fixture, &workspace);

    fixture.hold_inbox();
    let before = work_counts();
    change(&fixture, &doc, 2, &body(2));
    fixture.send_request_with_id(RequestId::from(901), "shutdown", Value::Null);
    fixture.wait_for_admitted("shutdown");
    fixture.release_inbox_hold();
    let response = fixture.expect_response(RequestId::from(901));
    fixture.exit_after_shutdown(response);
    // The server has ended, so nothing more can be published.
    let work = work_counts().since(before);
    assert_eq!((work.refresh_batches, work.publishes), (0, 0), "{work:?}");
}
