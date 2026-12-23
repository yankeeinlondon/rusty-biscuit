//! Level-1 sessions for the read-ahead inbox: a cancellation the server has
//! received is honored before its request runs, background results are handled
//! while messages wait, and an `exit` read ahead of its `shutdown` ends the
//! session.
//!
//! [`LspFixture::hold_inbox`] blocks dispatch, so each test decides which
//! messages the server has read when it next looks.

use std::path::Path;

use crate::common::{LspFixture, LspWorkspace};
use dmls::StartupEvent;
use dmls::work_counters::work_counts;
use lsp_server::{RequestId, Response};
use serde_json::{Value, json};

/// `RequestCanceled`.
const REQUEST_CANCELED: i32 = -32800;
/// `ServerCancelled`.
const SERVER_CANCELLED: i32 = -32802;

const DOC: &str = "---\ntitle: One\n---\n\n# Heading\n";

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

fn initialize_params(workspace: &LspWorkspace) -> Value {
    json!({
        "processId": null,
        "rootUri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(),
        "capabilities": { "window": { "workDoneProgress": true } }
    })
}

fn open(fixture: &LspFixture<'_>, uri: &str) {
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "markdown", "version": 1, "text": DOC } }),
    );
}

fn hover_params(uri: &str) -> Value {
    json!({ "textDocument": { "uri": uri }, "position": { "line": 1, "character": 2 } })
}

fn cancel(fixture: &mut LspFixture<'_>, id: i32) {
    fixture.notify("$/cancelRequest", json!({ "id": id }));
    fixture.wait_for_admitted("$/cancelRequest");
}

fn assert_cancelled(response: &Response) {
    assert_eq!(response.error.as_ref().map(|error| error.code), Some(REQUEST_CANCELED), "{response:?}");
}

fn assert_hover(response: &Response) {
    assert!(response.error.is_none(), "{response:?}");
    assert!(response.result.as_ref().is_some_and(|result| !result.is_null()), "the hover ran: {response:?}");
}

/// Whether the server announced an index build, which it does as it parks
/// the first request that needs one.
fn index_build_started(fixture: &LspFixture<'_>) -> bool {
    fixture.buffered_server_requests().iter().any(|request| {
        request.method == "window/workDoneProgress/create" && request.params["token"] == json!("dmls/index")
    })
}

/// Two documents whose registry preparations are held: the first running and
/// the second queued behind it. Returns their URIs.
fn hold_two_preparations(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace) -> (String, String) {
    fixture.initialize(initialize_params(workspace));
    let first = uri(&workspace.path().join("first.md"));
    let second = uri(&workspace.path().join("second.md"));
    open(fixture, &first);
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    open(fixture, &second);
    // The preparation is queued by the publication, which waits for the
    // inbox to drain.
    fixture.barrier();
    (first, second)
}

#[test]
fn a_request_cancelled_before_dispatch_does_no_work() {
    let workspace = LspWorkspace::new();
    let doc = uri(&workspace.path().join("doc.md"));
    let mut fixture = LspFixture::start_with_inbox_gate(&workspace);
    fixture.initialize(initialize_params(&workspace));
    open(&fixture, &doc);
    fixture.flush_server();

    let before = work_counts();
    fixture.hold_inbox();
    fixture.send_request_with_id(RequestId::from(901), "textDocument/hover", hover_params(&doc));
    fixture.wait_for_admitted("textDocument/hover");
    cancel(&mut fixture, 901);
    fixture.release_inbox_hold();
    assert_cancelled(&fixture.expect_response(RequestId::from(901)));
    fixture.barrier();
    let work = work_counts().since(before);
    assert_eq!((work.overlay_builds, work.provider_diagnostic_runs), (0, 0), "{work:?}");

    // A second answer to 901 would fail this as an unexpected message.
    assert_hover(&fixture.request("textDocument/hover", hover_params(&doc)));
    fixture.shutdown();
}

#[test]
fn a_request_cancelled_before_dispatch_starts_no_index_build() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_and_index_round_gates(&workspace);
    fixture.initialize(initialize_params(&workspace));

    fixture.hold_inbox();
    fixture.send_request_with_id(RequestId::from(901), "workspace/symbol", json!({ "query": "" }));
    fixture.wait_for_admitted("workspace/symbol");
    cancel(&mut fixture, 901);
    fixture.release_inbox_hold();
    assert_cancelled(&fixture.expect_response(RequestId::from(901)));
    fixture.barrier();
    assert!(!index_build_started(&fixture), "{:?}", fixture.buffered_server_requests());

    // The same request, not cancelled, does start one.
    fixture.open_index_round_gate();
    fixture.round_trip();
    assert!(index_build_started(&fixture), "{:?}", fixture.buffered_server_requests());
    fixture.shutdown();
}

/// A parked hover's registry is ready while its cancellation waits in the
/// inbox: it is cancelled instead of resuming. The worker takes the second
/// document's job only after handing over the first's result, so that result
/// is waiting when the hold ends. The cancellation is spent on that answer:
/// a later request with the same id runs.
#[test]
fn a_cancellation_read_before_a_parked_request_resumes_is_honored_once() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_and_registry_gates(&workspace);
    let (first, _) = hold_two_preparations(&mut fixture, &workspace);
    fixture.send_request_with_id(RequestId::from(901), "textDocument/hover", hover_params(&first));
    fixture.hold_inbox();
    cancel(&mut fixture, 901);
    fixture.release_registry_job();
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    fixture.release_inbox_hold();
    assert_cancelled(&fixture.expect_response(RequestId::from(901)));

    fixture.open_registry_gate();
    fixture.send_request_with_id(RequestId::from(901), "textDocument/hover", hover_params(&first));
    assert_hover(&fixture.expect_response(RequestId::from(901)));
    fixture.shutdown();
}

/// A background result that is ready when one message ends is handled before
/// the messages queued behind it, so a busy inbox cannot hold it back: the
/// parked hover is answered while dispatch is stopped at a second hold.
#[test]
fn a_ready_result_is_handled_between_queued_messages() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_and_registry_gates(&workspace);
    let (first, _) = hold_two_preparations(&mut fixture, &workspace);
    fixture.send_request_with_id(RequestId::from(901), "textDocument/hover", hover_params(&first));
    fixture.hold_inbox();
    fixture.queue_inbox_hold();
    fixture.wait_for_admitted("dmls/test/hold");
    fixture.release_registry_job();
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    fixture.release_inbox_hold();
    assert_hover(&fixture.expect_response(RequestId::from(901)));
    fixture.release_inbox_hold();
    fixture.open_registry_gate();
    fixture.shutdown();
}

#[test]
fn shutdown_answers_parked_requests_when_its_exit_is_already_read() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start_with_inbox_and_registry_gates(&workspace);
    let (first, _) = hold_two_preparations(&mut fixture, &workspace);
    fixture.send_request_with_id(RequestId::from(901), "textDocument/hover", hover_params(&first));
    fixture.hold_inbox();
    fixture.send_request_with_id(RequestId::from(902), "shutdown", Value::Null);
    fixture.notify("exit", Value::Null);
    fixture.wait_for_admitted("shutdown");
    fixture.wait_for_admitted("exit");
    fixture.release_inbox_hold();

    let parked = fixture.expect_response(RequestId::from(901));
    assert_eq!(parked.error.as_ref().map(|error| error.code), Some(SERVER_CANCELLED), "{parked:?}");
    let shutdown = fixture.expect_response(RequestId::from(902));
    fixture.open_registry_gate();
    fixture.exit_after_shutdown(shutdown);
}

/// Each barrier waits for its own token: an acknowledgment left unread by an
/// earlier one does not end it.
#[test]
fn a_barrier_is_not_ended_by_an_earlier_acknowledgment() {
    let workspace = LspWorkspace::new();
    let doc = uri(&workspace.path().join("doc.md"));
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(initialize_params(&workspace));
    fixture.notify("dmls/test/barrier", json!({ "token": 5000 }));
    fixture.wait_for_event(StartupEvent::Barrier(5000));
    fixture.notify("dmls/test/barrier", json!({ "token": 5001 }));
    open(&fixture, &doc);
    fixture.send_request_with_id(RequestId::from(901), "textDocument/foldingRange", json!({ "textDocument": { "uri": doc } }));
    fixture.barrier();
    // Buffered by the barrier, so it was sent before the acknowledgment.
    assert!(fixture.expect_response(RequestId::from(901)).error.is_none());
    fixture.shutdown();
}
