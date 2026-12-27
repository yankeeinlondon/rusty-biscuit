//! The tools that change something: when they are offered, and what they do.

use observed_mqtt::wire::Operation;
use serde_json::{Value, json};

use crate::answers::NOW;
use crate::fake::{Fake, Reply};
use crate::service::Service;
use crate::session::Session;
use crate::tools::sorted;

const VENICE: usize = 0;

async fn service() -> Service {
    Service::controlled(include_str!("../../../lib/tests/fixtures/two_profiles.json"), NOW).await
}

/// The tools beyond the reading ones, which are always there.
async fn changes(session: &Session) -> Vec<String> {
    let tools = session.client.list_all_tools().await.unwrap();
    let reads = Operation::ALL.iter().filter(|operation| !operation.is_control());
    let names: Vec<String> = tools.iter().map(|tool| tool.name.to_string()).collect();
    let (first, rest) = names.split_at(12);
    assert_eq!(first, reads.map(|operation| operation.mcp_name()).collect::<Vec<_>>());
    rest.to_vec()
}

fn instructions(session: &Session) -> String {
    session.client.peer_info().unwrap().instructions.clone().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_tools_that_the_token_allows_are_offered() {
    let service = service().await;
    for (who, offered) in [
        ("lab", &["mqtt_publish", "mqtt_clear_retained"][..]),
        ("ops", &["mqtt_connect", "mqtt_disconnect"]),
        ("stranger", &[]),
    ] {
        let session = Session::with_control(&service.runtime_dir(), &service.token_file(who)).await;
        assert_eq!(changes(&session).await, offered, "{who}");
        let told = instructions(&session);
        assert_eq!(told.contains("exact profile, topic, QoS"), !offered.is_empty(), "{told}");
        assert_eq!(told.contains("They change nothing"), offered.is_empty(), "{told}");
        let refused = session.try_call("mqtt_connect", json!({ "profile": "venice" })).await;
        assert_eq!(refused.is_err(), who != "ops", "a tool that is not offered does not exist");
        let ended = session.end().await;
        assert_eq!(ended.stderr.contains("no control tools are offered"), who == "stranger", "{ended:?}");
    }
    // Control that the daemon allows is still not offered unasked.
    let session = Session::start(&service.runtime_dir()).await;
    assert!(changes(&session).await.is_empty());
    session.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_daemon_that_answers_only_reading_is_offered() {
    let dir = tempfile::tempdir().unwrap();
    let token = dir.path().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    let session = Session::with_control(&dir.path().join("run"), &token).await;
    assert!(changes(&session).await.is_empty());
    assert!(session.end().await.stderr.contains("mqtt.daemon.unavailable"));
}

/// The snapshot locks what an agent reads about the tools that can do harm.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_changing_tools_are_described_as_what_they_are() {
    let capabilities: Vec<&str> = Operation::ALL.iter().map(|operation| operation.wire_name()).collect();
    let fake = Fake::new(move |_| allowing(&capabilities)).await;
    let session = against(&fake).await;
    let tools = session.client.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), Operation::ALL.len());
    session.end().await;
    let tools = serde_json::to_value(&tools[12..]).unwrap();
    for tool in tools.as_array().unwrap() {
        let hints = &tool["annotations"];
        assert_eq!(hints["readOnlyHint"], false, "{tool}");
        assert_eq!(hints["destructiveHint"], tool["name"] != "mqtt_connect", "{tool}");
        for (name, property) in tool["inputSchema"]["properties"].as_object().unwrap() {
            assert!(property["description"].is_string(), "{name} is not described");
        }
    }
    insta::assert_snapshot!(serde_json::to_string_pretty(&sorted(tools)).unwrap());
}

/// The status of a daemon that allows these operations.
fn allowing(capabilities: &[&str]) -> Reply {
    Reply::Data(json!({
        "version": "0", "uptime_seconds": 1, "ready": true, "active_gaps": 0,
        "storage": {
            "writable": true, "payload_bytes": 0, "payload_budget_bytes": 1, "file_bytes": 0, "free_bytes": 1,
        },
        "queue": { "messages": 0, "bytes": 0 }, "capabilities": capabilities,
    }))
}

fn publish(topic: &str) -> Value {
    json!({ "profile": "venice", "topic": topic, "payload": "on", "qos": 1 })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_reaches_the_broker_once_and_its_receipt_can_be_found() {
    let mut service = service().await;
    let session = Session::with_control(&service.runtime_dir(), &service.token_file("lab")).await;
    // Offered is not granted: the topic is decided at each call.
    let (denied, said) = session.call("mqtt_publish", publish("home/lamp")).await;
    assert_eq!(denied["error"]["code"], "mqtt.control.denied");
    assert!(said.contains("Nothing was changed"), "{said}");
    let (invalid, _) = session.call("mqtt_publish", json!({ "profile": "venice", "topic": "testing/#" })).await;
    assert_eq!(invalid["ok"], false);

    let (called, message) =
        tokio::join!(session.call("mqtt_publish", publish("testing/lamp")), service.published(VENICE));
    let (made, said) = called;
    assert_eq!((message.topic.as_str(), message.payload.as_slice()), ("testing/lamp", &b"on"[..]));
    assert_eq!(made["data"]["outcome"], "acknowledged");
    assert!(said.contains("does not show that a device acted"), "{said}");
    assert!(!said.contains("testing/lamp"), "{said}");

    let (status, said) = session.call("mqtt_status", json!({ "request_id": made["request_id"] })).await;
    assert_eq!(status["data"]["receipt"], made["data"]);
    assert!(said.contains("acknowledged by the broker"), "{said}");
    let ended = session.end().await;
    for private in ["testing/lamp", "home/lamp", &"1".repeat(64)] {
        assert!(!ended.stderr.contains(private), "{private:?} is in {}", ended.stderr);
    }
    // Only one: the next message is the next one asked for.
    let session = Session::with_control(&service.runtime_dir(), &service.token_file("lab")).await;
    let next = json!({ "profile": "venice", "topic": "testing/next", "payload_b64": "AP8=" });
    session.call("mqtt_publish", next).await;
    assert_eq!(service.published(VENICE).await.payload, [0, 0xFF]);
    session.end().await;
}

async fn against(fake: &Fake) -> Session {
    let token = fake.files().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    Session::with_control(&fake.runtime_dir(), &token).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_answer_tells_the_agent_not_to_repeat_the_call() {
    let fake = Fake::new(|request| match request["op"].as_str() {
        Some("status") => allowing(&["status", "publish"]),
        _ => Reply::HangUp,
    })
    .await;
    let session = against(&fake).await;
    assert_eq!(changes(&session).await, ["mqtt_publish"]);
    let (lost, said) = session.call("mqtt_publish", publish("testing/lamp")).await;
    assert_eq!(lost["error"]["code"], "mqtt.publish.unknown");
    assert!(said.contains("Do not repeat the call") && said.contains("mqtt_status"), "{said}");
    let asked: Vec<Value> = fake.asked().into_iter().filter(|request| request["op"] == "publish").collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["request_id"], lost["request_id"]);
    session.end().await;
}
