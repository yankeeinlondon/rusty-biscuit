//! The commands that change something: what they send, and what they say about
//! what became of it.

use std::path::Path;
use std::process::Output;

use serde_json::{Value, json};

use crate::answers::NOW;
use crate::broker::Sent;
use crate::command::{Ran, ask, command, mqtt};
use crate::fake::{Fake, Reply};
use crate::schemas::assert_conforms;
use crate::service::Service;

const VENICE: usize = 0;
const PUBLISH: [&str; 4] = ["publish", "--profile", "venice", "testing/lamp"];

async fn service() -> Service {
    Service::collecting(include_str!("../../../lib/tests/fixtures/two_profiles.json"), NOW).await
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// Run and print JSON.
async fn run(service: &Service, arguments: &[&str]) -> Ran {
    ask(&service.runtime_dir(), &[arguments, &["--output", "json"]].concat()).await
}

/// A change's receipt, as the status reports it.
fn in_status(receipt: &Value) -> Value {
    let mut recorded = receipt["data"].clone();
    recorded["kind"] = json!("profile");
    recorded
}

async fn finish(command: std::process::Command) -> Output {
    let mut command = command;
    tokio::task::spawn_blocking(move || command.output()).await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_sends_the_bytes_it_was_given() {
    let mut service = service().await;
    let file = service.file("payload");
    std::fs::write(&file, b"\x00\xff\n").unwrap();
    for (payload, expected) in [
        (&["--payload", "-1 \u{2713}"][..], "-1 \u{2713}".as_bytes()),
        (&["--payload", ""], b""),
        (&["--payload-file", text(&file)], b"\x00\xff\n"),
    ] {
        let ran = run(&service, &[&PUBLISH[..], payload].concat()).await;
        assert_eq!(ran.code, Some(0), "{ran:?}");
        let receipt = ran.json();
        assert_eq!(receipt["data"]["outcome"], "sent");
        assert_eq!(receipt["data"]["request_id"], receipt["request_id"]);
        let message = service.published(VENICE).await;
        assert_eq!((message.payload.as_slice(), message.id, message.retained), (expected, 0, false));

        let id = receipt["request_id"].as_str().unwrap();
        let status = run(&service, &["status", "--request-id", id]).await.json();
        assert_eq!(status["data"]["receipt"], in_status(&receipt));
    }

    let stdin = [&PUBLISH[..], &["--stdin"]].concat();
    let mut command = command(Some(&service.runtime_dir()), &stdin);
    command.stdin(std::fs::File::open(&file).unwrap());
    let output = finish(command).await;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let shown = String::from_utf8(output.stdout).unwrap();
    for expected in ["Nothing confirms that the broker has it", "testing/lamp", "Request ID"] {
        assert!(shown.contains(expected), "{expected:?}: {shown}");
    }
    assert_eq!(service.published(VENICE).await.payload, b"\x00\xff\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_receipt_of_a_publish_fits_its_schema() {
    let service = service().await;
    let ran = run(&service, &[&PUBLISH[..], &["--payload", "on"]].concat()).await;
    assert_eq!(ran.code, Some(0), "{ran:?}");
    assert_conforms("publish", &ran.json());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_receipt_in_the_status_fits_its_schema() {
    let service = service().await;
    let sent = run(&service, &[&PUBLISH[..], &["--payload", "on"]].concat()).await.json();
    let id = sent["request_id"].as_str().unwrap();
    let status = run(&service, &["status", "--request-id", id]).await.json();
    assert_eq!(status["data"]["receipt"], in_status(&sent));
    assert_conforms("status", &status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_retained_message_is_set_and_deleted_for_one_confirmed_topic() {
    let mut service = service().await;
    let runtime_dir = service.runtime_dir();
    let topic = ["--profile", "venice", "testing/lamp", "--confirm-topic", "testing/lamp"];
    let more = ["--output", "json"];
    let publish = [&["publish"][..], &topic, &["--payload", "on", "--retain", "--qos", "1"], &more].concat();
    let clear = [&["clear-retained"][..], &topic, &more].concat();
    let mut receipt = Value::Null;
    for (arguments, payload) in [(publish, &b"on"[..]), (clear, b"")] {
        let (ran, message) = tokio::join!(ask(&runtime_dir, &arguments), service.published(VENICE));
        assert_eq!(ran.code, Some(0), "{ran:?}");
        receipt = ran.json();
        assert_eq!(receipt["data"]["outcome"], "acknowledged");
        assert_eq!((message.payload.as_slice(), message.retained), (payload, true));
        assert_ne!(message.id, 0, "at QoS 1");
    }
    assert_conforms("clear-retained", &receipt);
}

/// Disconnect or connect, and return the receipt.
async fn change_session(service: &Service, command: &str, outcome: &str) -> Value {
    let ran = run(service, &[command, "--profile", "venice"]).await;
    assert_eq!(ran.code, Some(0), "{ran:?}");
    let receipt = ran.json();
    assert_eq!(receipt["data"]["outcome"], outcome);
    assert!(receipt["data"].get("topic").is_none());
    receipt
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_profile_is_disconnected_on_request() {
    let service = service().await;
    assert_conforms("disconnect", &change_session(&service, "disconnect", "disconnected").await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disconnected_profile_is_connected_on_request() {
    let service = service().await;
    change_session(&service, "disconnect", "disconnected").await;
    assert_conforms("connect", &change_session(&service, "connect", "session_requested").await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_that_cannot_be_made_says_that_nothing_was_changed() {
    let mut service = service().await;
    let on = ["--payload", "on"];
    let unknown = ["publish", "--profile", "atlantis", "testing/lamp", "--payload", "on"];
    let ran = run(&service, &unknown).await;
    assert_eq!((ran.code, &ran.json()["error"]["code"]), (Some(1), &json!("mqtt.profile.unknown")));
    change_session(&service, "disconnect", "disconnected").await;
    let ran = run(&service, &[&PUBLISH[..], &on].concat()).await;
    assert_eq!((ran.code, &ran.json()["error"]["code"]), (Some(1), &json!("mqtt.broker.unavailable")));

    // For a person, with the way to look it up.
    let ran = ask(&service.runtime_dir(), &[&PUBLISH[..], &on].concat()).await;
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    assert!(ran.stderr.contains("Request ID: "), "{ran:?}");
    assert!(!ran.stderr.contains("testing/lamp"), "{ran:?}");
    // None of them reached the broker: it was only told goodbye.
    let sent = service.sent_until_closed(VENICE).await;
    assert!(!sent.iter().any(|sent| matches!(sent, Sent::Publish(_))), "{sent:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_request_is_not_a_failure_but_is_pointed_out() {
    let service = service().await;
    let id = "2da691f2-048c-4dfe-b646-e6f2a715fc28";
    let ran = run(&service, &["status", "--request-id", id]).await;
    assert_eq!(ran.code, Some(0));
    assert!(ran.json()["data"].get("receipt").is_none());
    let ran = ask(&service.runtime_dir(), &["status", "--request-id", id]).await;
    assert_eq!(ran.code, Some(0));
    assert!(ran.stderr.contains("no such request"), "{ran:?}");
}

#[test]
fn an_unusable_change_is_refused_before_anything_is_asked() {
    let directory = tempfile::tempdir().unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = directory.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let (full, over) = (file("full", &[b'x'; 65_536]), file("over", &[b'x'; 65_537]));
    let absent = directory.path().join("absent");
    let with = |more: &[&str]| mqtt(Some(&directory.path().join("run")), &[&PUBLISH[..], more].concat());
    // As large as it may be: there is only no one to take it.
    assert_eq!(with(&["--payload-file", text(&full)]).code, Some(1));
    let on = ["--payload", "on"];
    for (more, reason) in [
        (vec!["--payload-file", text(&over)], "--payload-file holds more than 65536 bytes"),
        (vec!["--payload-file", text(&absent)], "--payload-file cannot be read"),
        ([&on[..], &["--stdin"]].concat(), "cannot be used with"),
        ([&on[..], &["--retain"]].concat(), "--confirm-topic must repeat the exact topic"),
        ([&on[..], &["--confirm-topic", "testing/lam"]].concat(), "--confirm-topic must repeat"),
        (vec!["--payload", "", "--retain"], "--payload an empty retained publish deletes"),
        ([&on[..], &["--qos", "2"]].concat(), "--qos"),
        ([&on[..], &["--control-token-file", "secret"]].concat(), "unexpected argument"),
    ] {
        let ran = with(&more);
        assert_eq!((ran.code, ran.stdout.as_str()), (Some(2), ""), "{more:?}: {ran:?}");
        assert!(ran.stderr.contains(reason), "{more:?}: {}", ran.stderr);
        assert!(!ran.stderr.contains(text(directory.path())), "{}", ran.stderr);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_answer_is_an_unknown_outcome_with_the_id_to_look_up() {
    let fake = Fake::new(|_| Reply::HangUp).await;
    let mut arguments = [&PUBLISH[..], &["--payload", "on"]].concat();
    let shown = ask(&fake.runtime_dir(), &arguments).await;
    assert_eq!((shown.code, shown.stdout.as_str()), (Some(1), ""));
    fake.until_asked(1).await;
    let request = fake.asked()[0].clone();
    let look_up = format!("mqtt status --request-id {}", request["request_id"].as_str().unwrap());
    assert!(shown.stderr.contains(&look_up) && shown.stderr.contains("Do not simply repeat it"), "{shown:?}");
    assert_eq!((&request["op"], &request["args"]["payload"]), (&json!("publish"), &json!("on")));

    arguments.extend(["--output", "json"]);
    let value = ask(&fake.runtime_dir(), &arguments).await.json();
    assert_conforms("publish", &value);
    assert_eq!(value["error"]["code"], "mqtt.publish.unknown");
    fake.until_asked(2).await;
    let asked = fake.asked();
    assert_eq!(asked.len(), 2, "each command asked once");
    let id = &asked[1]["request_id"];
    assert_eq!((&value["request_id"], &value["error"]["detail"]["request_id"]), (id, id));
}
