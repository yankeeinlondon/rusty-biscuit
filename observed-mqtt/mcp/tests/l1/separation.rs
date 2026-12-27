//! A session comes and goes without touching collection.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::answers::{NOW, text};
use crate::broker::Sent;
use crate::service::Service;
use crate::session::{Session, params};

const VENICE: usize = 0;
/// How many watches one profile allows at once.
const PLACES: usize = 8;

fn watch(more: Value) -> Value {
    let mut arguments = json!({ "profile": "venice", "filter": "zigbee2mqtt/#", "timeout": "30s" });
    arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    arguments
}

/// Fill every place for a watch, and wait until the daemon refuses one more.
async fn fill(session: &Session) -> Vec<tokio::task::JoinHandle<()>> {
    let waiting = (0..PLACES).map(|_| {
        let client = session.client.peer().clone();
        tokio::spawn(async move {
            // The probe below can hold a place for a moment, so a refused watch
            // tries again. It ends with the session.
            while client.call_tool(params("mqtt_watch", watch(json!({ "count": 100 })))).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
    });
    let waiting = waiting.collect();
    until_watching(session, false).await;
    waiting
}

/// Wait until a short watch is, or is not, admitted.
async fn until_watching(session: &Session, admitted: bool) {
    let started = Instant::now();
    loop {
        // Finds a stored message at once, so an admitted one does not wait.
        let (value, _) = session.call("mqtt_watch", watch(json!({ "count": 1, "after_seq": "0" }))).await;
        if value["ok"] == admitted {
            if !admitted {
                assert_eq!(value["error"]["code"], "mqtt.limit.exceeded", "{value:#}");
            }
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "admitted: {}", !admitted);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collection_continues_when_a_session_is_killed_while_it_waits() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let mut service = Service::collecting(corpus, NOW).await;
    let connections = async |session: &Session| session.call("mqtt_connections", json!({})).await.0["data"].clone();

    let first = Session::start(&service.runtime_dir()).await;
    let before = connections(&first).await;
    let waiting = fill(&first).await;
    service.deliver(VENICE, 101, "zigbee2mqtt/kitchen", b"while watched").await;
    first.kill().await;
    for call in waiting {
        call.await.unwrap();
    }

    // Nobody is connected now.
    service.deliver(VENICE, 102, "zigbee2mqtt/kitchen", b"while alone").await;

    let second = Session::start(&service.runtime_dir()).await;
    until_watching(&second, true).await;
    let question = json!({ "profile": "venice", "topic": "zigbee2mqtt/kitchen", "since": "15m" });
    let (history, _) = second.call("mqtt_history", question).await;
    let items = history["data"]["items"].as_array().unwrap();
    let payloads: Vec<&str> = items.iter().map(|item| text(&item["payload"])).collect();
    assert_eq!(payloads, ["while alone", "while watched", "22", "21"]);

    // A watch in the new session continues from the last message.
    let last = items[0]["seq"].clone();
    let next = second.call("mqtt_watch", watch(json!({ "count": 1, "after_seq": last })));
    let (watched, ()) = tokio::join!(next, service.deliver(VENICE, 103, "zigbee2mqtt/kitchen", b"live"));
    assert_eq!(watched.0["data"]["items"][0]["payload"], "live");

    // The same connections with the same subscriptions, and nothing asked of a
    // broker but the acknowledgment of what it sent.
    assert_eq!(connections(&second).await, before);
    let sent = service.sent_until_acknowledged(VENICE, 103).await;
    assert!(sent.iter().all(|sent| matches!(sent, Sent::Puback(_))), "{sent:?}");
    assert!(sent.ends_with(&[Sent::Puback(101), Sent::Puback(102), Sent::Puback(103)]), "{sent:?}");
    assert_eq!(second.end().await.code, Some(0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_the_input_gives_the_places_of_all_watches_back() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let service = Service::collecting(corpus, NOW).await;
    let session = Session::start(&service.runtime_dir()).await;
    let other = Session::start(&service.runtime_dir()).await;
    let waiting = fill(&session).await;
    until_watching(&other, false).await;
    assert_eq!(session.end().await.code, Some(0));
    for call in waiting {
        call.await.unwrap();
    }
    until_watching(&other, true).await;
    assert_eq!(other.end().await.code, Some(0));
}

/// Without `--allow-control` the tools only read. What the user changes with `mqtt` can be looked up.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_changes_nothing_but_can_look_up_a_change() {
    use observed_mqtt::model::ControlReceipt;
    use observed_mqtt::wire::{Operation, Request, RequestFrame};
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let mut service = Service::collecting(corpus, NOW).await;
    let session = Session::start(&service.runtime_dir()).await;
    let before = session.call("mqtt_connections", json!({})).await.0["data"].clone();
    for (operation, arguments) in [
        (Operation::Connect, json!({ "profile": "venice" })),
        (Operation::Disconnect, json!({ "profile": "venice" })),
        (Operation::Publish, json!({ "profile": "venice", "topic": "zigbee2mqtt/a", "payload": "on" })),
        (Operation::ClearRetained, json!({ "profile": "venice", "topic": "a", "confirm_topic": "a" })),
    ] {
        let tool = operation.mcp_name().unwrap();
        assert!(session.try_call(tool, arguments).await.is_err(), "{operation:?}");
    }
    assert_eq!(session.call("mqtt_connections", json!({})).await.0["data"], before);

    let publish = json!({ "profile": "venice", "topic": "testing/lamp", "payload": "on" });
    let frame = RequestFrame::new(Request::from_arguments(Operation::Publish, publish).unwrap());
    let sent = service.client.request::<ControlReceipt>(&frame).await;
    let id = sent.request_id;
    assert_eq!(service.published(VENICE).await.payload, b"on", "the first one that this broker gets");
    let (status, said) = session.call("mqtt_status", json!({ "request_id": id })).await;
    let mut expected = serde_json::to_value(sent.outcome.unwrap()).unwrap();
    expected["kind"] = json!("profile");
    assert_eq!(status["data"]["receipt"], expected);
    assert!(said.contains("sent") && !said.contains("testing/lamp"), "{said}");
    assert_eq!(session.end().await.code, Some(0));
}
