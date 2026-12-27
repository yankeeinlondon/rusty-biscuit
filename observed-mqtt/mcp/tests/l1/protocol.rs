//! The protocol itself: broken frames, unknown names, cancellation, and the
//! end of the input.

use std::time::{Duration, Instant};

use observed_mqtt::wire::Operation;
use serde_json::{Value, json};

use crate::fake::{Fake, Reply};
use crate::session::Wire;

const WATCH: &str = "mqtt_watch";

fn everything() -> Value {
    json!({ "profile": "venice", "filter": "#", "timeout": "30s" })
}

#[tokio::test]
async fn broken_frames_do_not_end_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let (mut wire, _) = Wire::start(&dir.path().join("run")).await;
    // Not JSON at all: there is nobody to answer.
    for broken in ["{", "hello", "{\"jsonrpc\": \"2.0\", \"id\": 1,", "\u{0}", ""] {
        wire.send(broken).await;
    }
    // JSON, but not a message.
    wire.send(r#"{ "jsonrpc": "2.0", "id": {}, "method": "tools/list" }"#).await;
    let refusal = wire.next().await;
    assert_eq!(refusal["error"]["code"], -32600, "{refusal}");
    // Messages that are not what they claim to be.
    wire.request(json!(2), "tools/burn", json!({})).await;
    let unknown = wire.next().await;
    assert_eq!((&unknown["id"], &unknown["error"]["code"]), (&json!(2), &json!(-32601)), "{unknown}");
    for (id, parameters) in [
        (3, json!({})),
        (4, json!({ "name": "mqtt_status", "arguments": null })),
        (5, json!({ "name": "mqtt_status", "arguments": "all" })),
    ] {
        wire.request(json!(id), "tools/call", parameters).await;
        let reply = wire.next().await;
        assert_eq!((&reply["id"], &reply["error"]["code"]), (&json!(id), &json!(-32602)), "{reply}");
    }
    // It still works, and arguments may be left out where none are required.
    wire.request(json!("last"), "tools/call", json!({ "name": "mqtt_status" })).await;
    let reply = wire.next().await;
    assert_eq!(reply["id"], "last");
    assert_eq!(reply["result"]["structuredContent"]["error"]["code"], "mqtt.daemon.unavailable");
    let (rest, ended) = wire.end().await;
    assert_eq!((rest, ended.code), (Vec::new(), Some(0)));
}

#[tokio::test]
async fn a_call_before_the_handshake_is_refused() {
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    let mut wire = Wire::open(&fake.runtime_dir());
    wire.call(1, "mqtt_status", json!({})).await;
    assert!(wire.next().await["error"].is_object());
    let (_, ended) = wire.end().await;
    assert_eq!(ended.code, Some(0));
    assert!(fake.asked().is_empty());
}

/// The registry knows operations that change something, and some that no agent
/// may ever ask for. Asking for one by any name gets the same answer as any
/// unknown tool, and reaches no daemon.
#[tokio::test]
async fn a_forged_control_call_is_an_unknown_tool() {
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    // Even a host that can show a form gets nowhere without `--allow-control`.
    let mut wire = Wire::open(&fake.runtime_dir()).greet(json!({ "elicitation": {} })).await.0;
    let mutations = Operation::ALL.iter().filter(|operation| operation.is_mutation());
    let mut control: Vec<&str> = mutations.filter_map(|operation| operation.mcp_name()).collect();
    assert_eq!(control.len(), 4);
    control.extend(["mqtt_reload", "reload", "mqtt_config_identity", "config_identity"]);
    control.extend(["mqtt_unheard_of", "MQTT_STATUS", ""]);
    let mut answers = Vec::new();
    for name in control {
        let arguments = json!({ "profile": "venice", "topic": "a", "payload": "on", "confirm_topic": "a" });
        wire.call(7, name, arguments).await;
        let reply = wire.next().await;
        assert_eq!(reply["error"]["code"], -32602, "{name}: {reply}");
        answers.push(reply);
    }
    answers.dedup();
    assert_eq!(answers.len(), 1, "nothing tells a control name from an unknown one");
    assert!(fake.asked().is_empty());
    assert_eq!(wire.end().await.1.code, Some(0));
}

#[tokio::test]
async fn a_cancelled_call_gets_no_answer_and_holds_up_no_other() {
    let fake = Fake::new(|request| match request["op"].as_str().unwrap() {
        "watch" => Reply::Silence,
        _ => Reply::Refuse("mqtt.query.timeout", true),
    })
    .await;
    let (mut wire, _) = Wire::start(&fake.runtime_dir()).await;
    wire.call(1, WATCH, everything()).await;
    fake.until_asked(1).await;
    wire.call(2, "mqtt_status", json!({})).await;
    assert_eq!(wire.next().await["id"], 2, "a watch does not block other calls");
    let cancel = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } });
    wire.send(&cancel.to_string()).await;
    wire.call(3, "mqtt_status", json!({})).await;
    assert_eq!(wire.next().await["id"], 3);
    let (rest, ended) = wire.end().await;
    assert_eq!((rest, ended.code), (Vec::new(), Some(0)));
    assert!(ended.stderr.contains("cancelled"), "{}", ended.stderr);
}

/// The MCP library alone would let the watch run for five more seconds.
#[tokio::test]
async fn closing_the_input_ends_a_watch_at_once() {
    let fake = Fake::new(|_| Reply::Silence).await;
    let (mut wire, _) = Wire::start(&fake.runtime_dir()).await;
    wire.call(1, WATCH, everything()).await;
    fake.until_asked(1).await;
    let started = Instant::now();
    let (_, ended) = wire.end().await;
    assert_eq!(ended.code, Some(0));
    assert!(started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());
}

/// A script can write its requests, close the input, and read the answers.
#[tokio::test]
async fn a_query_is_still_answered_after_the_input_closes() {
    let fake = Fake::new(|_| {
        std::thread::sleep(Duration::from_millis(100));
        Reply::Refuse("mqtt.query.timeout", true)
    })
    .await;
    let (mut wire, _) = Wire::start(&fake.runtime_dir()).await;
    wire.call(1, "mqtt_status", json!({})).await;
    let (rest, ended) = wire.end().await;
    assert_eq!(rest.len(), 1, "{rest:?}");
    assert_eq!(rest[0]["result"]["structuredContent"]["error"]["code"], "mqtt.query.timeout");
    assert_eq!(ended.code, Some(0));
}
