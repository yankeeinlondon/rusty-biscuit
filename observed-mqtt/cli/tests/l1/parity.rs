//! `mqtt` says what the engine says, for the shared corpus of two brokers.

use observed_mqtt::error::WarningCode;
use observed_mqtt::wire::{Envelope, Operation};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::answers::{NOW, recorded, settled, text};
use crate::command::ask;
use crate::schemas::assert_conforms;
use crate::service::Service;

/// One test per command: the engine's own answer, the local client's, that of
/// `mqtt`, and the recorded one, which the MCP tools must give as well, are the
/// same value, and it fits the schema. `$check` then looks at that
/// value. That the other data formats hold the same is tested beside their code.
macro_rules! parity {
    ($($name:ident: $arguments:tt, $command:expr, $check:expr;)+) => {
        $(#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
            let service = Service::collecting(corpus, NOW).await;
            let answers = include_str!("../../../lib/tests/fixtures/two_profiles_answers.json");
            let (arguments, answer) = recorded(answers, stringify!($name));
            assert_eq!(arguments, json!($arguments));
            let query = serde_json::from_value(arguments).unwrap();
            let direct = service.handle.$name(&query).await;
            let over_ipc = service.client.$name(&query).await;
            let envelope = |answer: Result<observed_mqtt::wire::Answer<_>, observed_mqtt::Error>| {
                let (outcome, warnings) = match answer {
                    Ok(answer) => (Ok(answer.data), answer.warnings),
                    Err(error) => (Err(error), Vec::<WarningCode>::new()),
                };
                settled(serde_json::to_value(Envelope { request_id: Uuid::nil(), outcome, warnings }).unwrap())
            };
            let expected = envelope(direct);
            assert_eq!(expected, answer);
            assert_eq!(envelope(over_ipc), expected);

            let command: &[&str] = &$command;
            let ran = ask(&service.runtime_dir(), &[command, &["--output", "json"]].concat()).await;
            assert_eq!(ran.code, Some(0), "{ran:?}");
            let value = ran.json();
            assert_conforms(command[0], &value);
            assert_eq!(settled(value), expected);
            let check: fn(&Value) = $check;
            check(&expected);
        })+

        #[test]
        fn every_read_command_is_compared() {
            let mut compared = vec!["export", $(stringify!($name)),+];
            let reads = Operation::ALL.iter().filter(|operation| !operation.is_mutation() && operation.cli_name().is_some());
            let mut expected: Vec<&str> = reads.map(|operation| operation.wire_name()).collect();
            compared.sort_unstable();
            expected.sort_unstable();
            assert_eq!(compared, expected);
        }
    };
}

parity! {
    status: {}, ["status"], |reply| {
        assert_eq!(reply["data"]["ready"], false, "one filter was refused");
        assert_eq!((&reply["data"]["profiles_ready"], &reply["data"]["idle"]), (&json!(1), &json!(false)));
    };
    connections: {}, ["connections"], |reply| {
        let venice = &reply["data"]["items"][0];
        assert_eq!(venice["state"], "degraded");
        assert_eq!(venice["filters"][1]["grant"], json!({ "outcome": "refused", "reason_code": 128 }));
    };
    topics: { "profile": "venice", "prefix": "zigbee2mqtt/", "depth": 2 },
        ["topics", "--profile", "venice", "--prefix", "zigbee2mqtt/", "--depth", "2"], |reply| {
        let topics: Vec<&str> = reply["data"]["items"].as_array().unwrap().iter().map(|t| text(&t["topic"])).collect();
        assert_eq!(topics, ["zigbee2mqtt/garage", "zigbee2mqtt/kitchen"]);
        assert!(reply["data"]["items"][0].get("last_live").is_none(), "only ever replayed");
    };
    latest: { "profile": "london", "filter": "#" }, ["latest", "--profile", "london", "#"], |reply| {
        let item = &reply["data"]["items"][0];
        assert_eq!((&item["payload"], &item["bytes"]), (&json!(""), &json!(0)), "empty, and not missing");
    };
    search: { "profile": "venice", "query": "22", "scope": "history", "since": "1h" },
        ["search", "--profile", "venice", "22", "--scope", "history", "--since", "1h"], |reply| {
        assert_eq!(reply["data"]["items"].as_array().unwrap().len(), 1);
    };
    history: { "profile": "venice", "topic": "zigbee2mqtt/kitchen", "since": "15m" },
        ["history", "--profile", "venice", "zigbee2mqtt/kitchen", "--since", "15m"], |reply| {
        let payloads: Vec<&str> = reply["data"]["items"].as_array().unwrap().iter().map(|m| text(&m["payload"])).collect();
        assert_eq!(payloads, ["22", "21"], "the other broker's messages of this topic are not here");
        assert_eq!((&reply["data"]["coverage"], &reply["warnings"][0]), (&json!("partial"), &json!("mqtt.coverage.gap")));
    };
    message: { "profile": "london", "id": "3", "offset": 1 },
        ["message", "--profile", "london", "3", "--offset", "1"], |reply| {
        assert_eq!(reply["data"]["message"]["payload"], "/wAB");
        assert_eq!(reply["data"]["range"], json!({ "offset": 1, "payload_b64": "AAE=" }));
    };
    watch: { "profile": "venice", "filter": "zigbee2mqtt/#", "count": 2, "after_seq": "0" },
        ["watch", "--profile", "venice", "zigbee2mqtt/#", "--count", "2", "--after-seq", "0"], |reply| {
        assert_eq!((&reply["data"]["stop"], &reply["data"]["resume_seq"]), (&json!("count"), &json!("2")));
    };
    stats: { "profile": "venice", "filter": "zigbee2mqtt/#" },
        ["stats", "--profile", "venice", "zigbee2mqtt/#"], |reply| {
        let data = &reply["data"];
        assert_eq!((&data["messages"], &data["retained"], &data["duplicates"]), (&json!(3), &json!(1), &json!(1)));
    };
    silent: { "profile": "venice", "filter": "zigbee2mqtt/#", "since": "10m" },
        ["silent", "--profile", "venice", "zigbee2mqtt/#", "--since", "10m"], |reply| {
        let items = reply["data"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["status"], "uncertain", "the outage could have hidden a message");
    };
    gaps: { "profile": "venice", "since": "24h" }, ["gaps", "--profile", "venice", "--since", "24h"], |reply| {
        let outage = json!({
            "reason": "transport_outage", "uncertain": false,
            "start": "2026-12-24T02:14:00.000000Z", "end": "2026-12-24T02:15:00.000000Z",
        });
        assert!(reply["data"]["items"].as_array().unwrap().contains(&outage), "{reply:#}");
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_history_is_read_page_by_page_without_loss_or_repeats() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let service = Service::collecting(corpus, NOW).await;
    let run = service.runtime_dir();
    let command = ["history", "--profile", "venice", "zigbee2mqtt/kitchen", "--since", "15m", "--limit", "1", "--output", "json"];
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let more = cursor.iter().flat_map(|cursor| ["--cursor", cursor.as_str()]);
        let page = ask(&run, &command.into_iter().chain(more).collect::<Vec<_>>()).await.json();
        if cursor.is_none() {
            assert_conforms("history", &page);
        }
        for item in page["data"]["items"].as_array().unwrap() {
            seen.push(text(&item["seq"]).to_string());
        }
        cursor = page["data"]["next_cursor"].as_str().map(str::to_string);
        if cursor.is_none() {
            break;
        }
        assert!(seen.len() < 5, "a cursor that never ends");
    }
    assert_eq!(seen, ["5", "2"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_profile_is_the_engines_error() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let service = Service::collecting(corpus, NOW).await;
    let query = serde_json::from_value(json!({ "profile": "atlantis", "topic": "a" })).unwrap();
    let error = service.handle.history(&query).await.unwrap_err();
    let ran = ask(&service.runtime_dir(), &["history", "--profile", "atlantis", "a", "--output", "json"]).await;
    let value = ran.json();
    assert_conforms("history", &value);
    assert_eq!((ran.code, &value["error"]), (Some(1), &serde_json::to_value(&error).unwrap()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_export_holds_the_records_of_the_history() {
    let corpus = include_str!("../../../lib/tests/fixtures/two_profiles.json");
    let service = Service::collecting(corpus, NOW).await;
    let to = service.runtime_dir().with_file_name("kitchen.jsonl");
    let command = ["export", "--profile", "london", "zigbee2mqtt/kitchen", "--to", to.to_str().unwrap(), "--output", "json"];
    let ran = ask(&service.runtime_dir(), &command).await;
    assert_eq!(ran.code, Some(0), "{ran:?}");
    let receipt = ran.json();
    assert_conforms("export", &receipt);
    assert_eq!((&receipt["data"]["rows"], &receipt["data"]["payload_bytes"]), (&json!(2), &json!(3)));
    let lines = std::fs::read_to_string(&to).unwrap();
    assert_eq!(receipt["data"]["file_bytes"], lines.len());
    let records: Vec<Value> = lines.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let record = |seq, received_at, qos, payload_b64| {
        json!({
            "profile": "london", "seq": seq, "topic": "zigbee2mqtt/kitchen", "received_at": received_at,
            "qos": qos, "retained": false, "dup": false, "payload_b64": payload_b64, "props_json": null,
        })
    };
    let expected = [
        record("4", "2026-12-24T02:14:20.000000Z", 0, ""),
        record("3", "2026-12-24T02:14:10.000000Z", 1, "/wAB"),
    ];
    assert_eq!(records, expected);

    // The file holds the messages of the page that the MCP tool returns.
    let answers = include_str!("../../../lib/tests/fixtures/two_profiles_answers.json");
    let (arguments, answer) = recorded(answers, "export");
    assert_eq!(arguments, json!({ "profile": "london", "topic": "zigbee2mqtt/kitchen" }));
    let page = answer["data"]["items"].as_array().unwrap();
    assert_eq!(page.len(), records.len());
    for (item, record) in page.iter().zip(&records) {
        for column in ["seq", "topic", "received_at", "qos", "retained", "dup"] {
            assert_eq!(item[column], record[column], "{column}");
        }
    }
}
