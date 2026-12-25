//! The commands that change something: what they send, and what they say about
//! what became of it.

use std::path::Path;
use std::process::{Output, Stdio};

use serde_json::{Value, json};

use crate::answers::NOW;
use crate::command::{Ran, ask, command, mqtt};
use crate::exports::interrupt;
use crate::fake::{Fake, Reply};
use crate::schemas::assert_conforms;
use crate::service::Service;

const VENICE: usize = 0;
const PUBLISH: [&str; 4] = ["publish", "--profile", "venice", "testing/lamp"];

async fn service() -> Service {
    Service::controlled(include_str!("../../../lib/tests/fixtures/two_profiles.json"), NOW).await
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// Run with the token of `who`, printing JSON.
async fn run_as(service: &Service, who: &str, arguments: &[&str]) -> Ran {
    let token = service.token_file(who);
    let more = ["--control-token-file", text(&token), "--output", "json"];
    ask(&service.runtime_dir(), &[arguments, &more].concat()).await
}

async fn finish(command: std::process::Command) -> Output {
    let mut command = command;
    tokio::task::spawn_blocking(move || command.output()).await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_sends_the_bytes_it_was_given() {
    let mut service = service().await;
    let file = service.token_file("payload");
    std::fs::write(&file, b"\x00\xff\n").unwrap();
    for (payload, expected) in [
        (&["--payload", "-1 \u{2713}"][..], "-1 \u{2713}".as_bytes()),
        (&["--payload", ""], b""),
        (&["--payload-file", text(&file)], b"\x00\xff\n"),
    ] {
        let ran = run_as(&service, "lab", &[&PUBLISH[..], payload].concat()).await;
        assert_eq!(ran.code, Some(0), "{ran:?}");
        let receipt = ran.json();
        assert_eq!(receipt["data"]["outcome"], "sent");
        assert_eq!(receipt["data"]["request_id"], receipt["request_id"]);
        let message = service.published(VENICE).await;
        assert_eq!((message.payload.as_slice(), message.id, message.retained), (expected, 0, false));

        let id = receipt["request_id"].as_str().unwrap();
        let status = run_as(&service, "lab", &["status", "--request-id", id]).await.json();
        assert_eq!(status["data"]["receipt"], receipt["data"]);
    }

    let token = service.token_file("lab");
    let stdin = [&PUBLISH[..], &["--stdin", "--control-token-file", text(&token)]].concat();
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

// Building a schema is slow in a debug build, so each of these checks one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_receipt_of_a_publish_fits_its_schema() {
    let service = service().await;
    let ran = run_as(&service, "lab", &[&PUBLISH[..], &["--payload", "on"]].concat()).await;
    assert_eq!(ran.code, Some(0), "{ran:?}");
    assert_conforms("publish", &ran.json());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_receipt_in_the_status_fits_its_schema() {
    let service = service().await;
    let sent = run_as(&service, "lab", &[&PUBLISH[..], &["--payload", "on"]].concat()).await.json();
    let id = sent["request_id"].as_str().unwrap();
    let status = run_as(&service, "lab", &["status", "--request-id", id]).await.json();
    assert_eq!(status["data"]["receipt"], sent["data"]);
    assert_conforms("status", &status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_retained_message_is_set_and_deleted_for_one_confirmed_topic() {
    let mut service = service().await;
    let (runtime_dir, token) = (service.runtime_dir(), service.token_file("lab"));
    let topic = ["--profile", "venice", "testing/lamp", "--confirm-topic", "testing/lamp"];
    let more = ["--control-token-file", text(&token), "--output", "json"];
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
    let ran = run_as(service, "ops", &[command, "--profile", "venice"]).await;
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
async fn a_token_allows_only_what_it_is_granted() {
    let mut service = service().await;
    let on = ["--payload", "on"];
    for (who, arguments) in [
        ("stranger", [&PUBLISH[..], &on].concat()),
        ("ops", [&PUBLISH[..], &on].concat()),
        ("lab", vec!["publish", "--profile", "venice", "home/lamp", "--payload", "on"]),
        ("lab", vec!["publish", "--profile", "london", "testing/lamp", "--payload", "on"]),
        ("lab", vec!["disconnect", "--profile", "venice"]),
        ("stranger", vec!["status"]),
    ] {
        let ran = run_as(&service, who, &arguments).await;
        assert_eq!(ran.code, Some(1), "{who} {arguments:?}: {ran:?}");
        assert_eq!(ran.json()["error"]["code"], "mqtt.control.denied", "{who} {arguments:?}");
    }
    let capabilities = async |who| {
        let status = run_as(&service, who, &["status"]).await.json();
        status["data"]["capabilities"].as_array().unwrap()[12..].to_vec()
    };
    assert_eq!(capabilities("lab").await, ["publish", "clear_retained"]);
    assert_eq!(capabilities("ops").await, ["connect", "disconnect"]);

    // For a person, with the way to look it up.
    let token = service.token_file("stranger");
    let arguments = [&PUBLISH[..], &on, &["--control-token-file", text(&token)]].concat();
    let ran = ask(&service.runtime_dir(), &arguments).await;
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    assert!(ran.stderr.contains("Nothing was changed") && ran.stderr.contains("Request ID: "), "{ran:?}");

    // None of them reached the broker, so this is the first message it gets.
    run_as(&service, "lab", &[&PUBLISH[..], &["--payload", "first"]].concat()).await;
    assert_eq!(service.published(VENICE).await.payload, b"first");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_request_is_not_a_failure_but_is_pointed_out() {
    let service = service().await;
    let id = "2da691f2-048c-4dfe-b646-e6f2a715fc28";
    let ran = run_as(&service, "lab", &["status", "--request-id", id]).await;
    assert_eq!(ran.code, Some(0));
    assert!(ran.json()["data"].get("receipt").is_none());
    let token = service.token_file("lab");
    let arguments = ["status", "--request-id", id, "--control-token-file", text(&token)];
    let ran = ask(&service.runtime_dir(), &arguments).await;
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
    let token = file("good-token", "a".repeat(64).as_bytes());
    let bad = file("bad-token", b"hunter2");
    let (full, over) = (file("full", &[b'x'; 65_536]), file("over", &[b'x'; 65_537]));
    let absent = directory.path().join("absent");
    let with = |token: &Path, more: &[&str]| {
        let arguments = [&PUBLISH[..], more, &["--control-token-file", text(token)]].concat();
        mqtt(Some(&directory.path().join("run")), &arguments)
    };
    // As large as it may be: there is only no one to take it.
    assert_eq!(with(&token, &["--payload-file", text(&full)]).code, Some(1));
    let on = ["--payload", "on"];
    for (token, more, reason) in [
        (&token, vec!["--payload-file", text(&over)], "--payload-file holds more than 65536 bytes"),
        (&token, vec!["--payload-file", text(&absent)], "--payload-file cannot be read"),
        (&token, [&on[..], &["--stdin"]].concat(), "cannot be used with"),
        (&token, [&on[..], &["--retain"]].concat(), "--confirm-topic must repeat the exact topic"),
        (&token, [&on[..], &["--confirm-topic", "testing/lam"]].concat(), "--confirm-topic must repeat"),
        (&token, vec!["--payload", "", "--retain"], "--payload an empty retained publish deletes"),
        (&token, [&on[..], &["--qos", "2"]].concat(), "--qos"),
        (&bad, on.to_vec(), "--control-token-file must be 64 lowercase hexadecimal digits"),
        (&absent, on.to_vec(), "--control-token-file the file does not exist"),
    ] {
        let ran = with(token, &more);
        assert_eq!((ran.code, ran.stdout.as_str()), (Some(2), ""), "{more:?}: {ran:?}");
        assert!(ran.stderr.contains(reason), "{more:?}: {}", ran.stderr);
        for private in ["hunter2", "bad-token", text(directory.path())] {
            assert!(!ran.stderr.contains(private), "{private:?}: {}", ran.stderr);
        }
    }
}

/// A token file and a publish that any fake daemon will do for.
fn publish_with(fake: &Fake) -> Vec<String> {
    let token = fake.files().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    let more = ["--payload", "on", "--control-token-file", text(&token)];
    PUBLISH.iter().chain(&more).map(ToString::to_string).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_answer_is_an_unknown_outcome_with_the_id_to_look_up() {
    let fake = Fake::new(|_| Reply::HangUp).await;
    let arguments = publish_with(&fake);
    let mut arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_interrupted_change_names_the_request() {
    let fake = Fake::new(|_| Reply::Silence).await;
    let arguments = publish_with(&fake);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mut command = command(Some(&fake.runtime_dir()), &arguments);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    // Its own process group, so that the interruption reaches only it.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    let child = command.spawn().unwrap();
    fake.until_asked(1).await;
    interrupt(child.id());
    let output = tokio::task::spawn_blocking(move || child.wait_with_output()).await.unwrap().unwrap();
    assert_eq!((output.status.code(), output.stdout.as_slice()), (Some(130), &b""[..]));
    let stderr = String::from_utf8(output.stderr).unwrap();
    let id: Value = fake.asked()[0]["request_id"].clone();
    assert!(stderr.contains(id.as_str().unwrap()), "{stderr}");
}
