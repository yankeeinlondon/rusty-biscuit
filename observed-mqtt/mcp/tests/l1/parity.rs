//! The tools say what the engine and the CLI say, for the shared corpus of two
//! brokers.

use observed_mqtt::wire::{Envelope, Operation};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::answers::{NOW, recorded, settled, text};
use crate::service::Service;
use crate::session::Session;

/// One test per tool: the engine's own answer, the structured content of the
/// tool, and the recorded answer, which `mqtt` must give as well, are the same
/// value. `$summary` is part of the text beside it.
macro_rules! parity {
    ($($name:ident: $tool:literal, $summary:literal;)+) => {
        $(#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
            let answers = include_str!("../../../lib/tests/fixtures/two_profiles_answers.json");
            let (arguments, answer) = recorded(answers, stringify!($name));
            let service = Service::collecting(corpus, NOW).await;
            let query = serde_json::from_value(arguments.clone()).unwrap();
            let direct = service.handle.$name(&query).await.unwrap();
            let direct = Envelope { request_id: Uuid::nil(), outcome: Ok(direct.data), warnings: direct.warnings };
            assert_eq!(settled(serde_json::to_value(direct).unwrap()), answer);

            let session = Session::start(&service.runtime_dir()).await;
            let (value, summary) = session.call($tool, arguments).await;
            assert_eq!(settled(value), answer);
            assert!(summary.contains($summary), "{summary}");
            assert!(!summary.contains("zigbee2mqtt"), "a topic is data: {summary}");
            let ended = session.end().await;
            assert_eq!(ended.code, Some(0));
            assert!(!ended.stderr.contains("zigbee2mqtt"), "{}", ended.stderr);
        })+

        #[test]
        fn every_tool_is_compared() {
            let compared = [$((stringify!($name), $tool)),+];
            let reads = Operation::ALL.iter().filter(|operation| !operation.is_mutation());
            let named = reads.filter_map(|operation| Some((operation.wire_name(), operation.mcp_name()?)));
            let expected: Vec<_> = named.collect();
            assert_eq!(compared.to_vec(), expected);
        }
    };
}

parity! {
    status: "mqtt_status", "mqttd is running but not ready.";
    connections: "mqtt_connections", "2 profiles, 1 ready.";
    topics: "mqtt_topics", "2 topics.";
    latest: "mqtt_latest", "1 message.";
    search: "mqtt_search", "1 message.";
    history: "mqtt_history", "2 messages. Coverage is partial: messages may be missing. mqtt_gaps shows";
    message: "mqtt_message", "1 message of 3 bytes.";
    watch: "mqtt_watch", "2 messages. The watch ended because the requested number arrived. To continue, repeat the call with `after_seq` \"2\".";
    stats: "mqtt_stats", "3 messages,";
    silent: "mqtt_silent", "1 topic without a live message: 0 silent, 0 retained only, 1 uncertain.";
    gaps: "mqtt_gaps", "of collection.";
    export: "mqtt_export", "2 messages.";
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pages_join_without_loss_and_a_cursor_belongs_to_its_query() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let service = Service::collecting(corpus, NOW).await;
    let session = Session::start(&service.runtime_dir()).await;
    for tool in ["mqtt_history", "mqtt_export"] {
        let page = |more: Value| {
            let mut arguments =
                json!({ "profile": "venice", "topic": "zigbee2mqtt/kitchen", "since": "15m", "limit": 1 });
            arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            session.call(tool, arguments)
        };
        let (first, summary) = page(json!({})).await;
        assert!(summary.contains("There is more"), "{summary}");
        let cursor = first["data"]["next_cursor"].clone();
        assert!(!summary.contains(text(&cursor)));

        let mut seen = vec![text(&first["data"]["items"][0]["seq"]).to_string()];
        let mut next = cursor.clone();
        while next.is_string() {
            assert!(seen.len() < 5, "a cursor that never ends");
            let (more, _) = page(json!({ "cursor": next })).await;
            let items = more["data"]["items"].as_array().unwrap();
            seen.extend(items.iter().map(|item| text(&item["seq"]).to_string()));
            next = more["data"]["next_cursor"].clone();
        }
        assert_eq!(seen, ["5", "2"], "{tool}");

        // The engine's own error, for a cursor of another query.
        let other = json!({ "profile": "venice", "topic": "zigbee2mqtt/garage", "since": "15m", "cursor": cursor });
        let query = serde_json::from_value(other.clone()).unwrap();
        let error = service.handle.history(&query).await.unwrap_err();
        let (refused, _) = session.call(tool, other).await;
        assert_eq!(refused["error"]["code"], "mqtt.cursor.invalid", "{tool}");
        if tool == "mqtt_history" {
            assert_eq!(refused["error"], serde_json::to_value(&error).unwrap());
        }
    }
    assert_eq!(session.end().await.code, Some(0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_profile_and_a_missing_message_are_the_engines_errors() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let service = Service::collecting(corpus, NOW).await;
    let session = Session::start(&service.runtime_dir()).await;

    let arguments = json!({ "profile": "atlantis", "topic": "a" });
    let query = serde_json::from_value(arguments.clone()).unwrap();
    let error = service.handle.history(&query).await.unwrap_err();
    let (value, summary) = session.call("mqtt_history", arguments).await;
    assert_eq!(value["error"], serde_json::to_value(&error).unwrap());
    assert!(summary.contains("mqtt.profile.unknown") && summary.contains("mqtt_connections"), "{summary}");

    // Message 3 exists, but at the other broker.
    let arguments = json!({ "profile": "venice", "id": "3" });
    let query = serde_json::from_value(arguments.clone()).unwrap();
    let error = service.handle.message(&query).await.unwrap_err();
    let (value, _) = session.call("mqtt_message", arguments).await;
    assert_eq!(value["error"], serde_json::to_value(&error).unwrap());
    assert_eq!(value["error"]["code"], "mqtt.message.unavailable");
    assert_eq!(session.end().await.code, Some(0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_watch_that_reaches_its_deadline_is_a_success_that_can_be_resumed() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let mut service = Service::collecting(corpus, NOW).await;
    let session = Session::start(&service.runtime_dir()).await;
    let watch = |more: Value| {
        let mut arguments = json!({ "profile": "venice", "filter": "zigbee2mqtt/#", "count": 1, "timeout": "1s" });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        session.call("mqtt_watch", arguments)
    };
    let (quiet, summary) = watch(json!({})).await;
    assert_eq!((&quiet["ok"], &quiet["data"]["stop"]), (&json!(true), &json!("deadline")), "{quiet:#}");
    assert_eq!(quiet["data"]["items"], json!([]));
    let resume = text(&quiet["data"]["resume_seq"]);
    assert!(summary.contains(&format!("`after_seq` \"{resume}\"")), "{summary}");

    // What arrives between two watches is not missed.
    service.deliver(0, 101, "zigbee2mqtt/kitchen", b"in between").await;
    let (caught_up, _) = watch(json!({ "after_seq": resume })).await;
    assert_eq!(caught_up["data"]["items"][0]["payload"], "in between", "{caught_up:#}");
    assert_eq!(session.end().await.code, Some(0));
}
