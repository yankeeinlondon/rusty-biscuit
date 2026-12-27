//! Topics that start with `$`, which `#` does not cover: an answer that can
//! contain them must not claim more than was observed of them.

use observed_mqtt::model::{Coverage, GapReason};
use observed_mqtt::{Error, WarningCode};
use observed_mqtt::query::Answer;
use serde_json::{Value, json};

use crate::broker::{Broker, qos0};
use crate::rig::{Rig, Running, profile, request};

const EVERYTHING: &[(&str, u8)] = &[("#", 1), ("$SYS/#", 1)];

async fn small(broker: &Broker, filters: &[(&str, u8)]) -> Running {
    let mut rig = Rig::new();
    rig.settings = "[limits]\nmessage_bytes = 8".to_string();
    rig.start(&[profile("venice", &broker.url(), "3.1.1", filters)]).await
}

/// What a query found, and what it says about what it could not find.
async fn asked(engine: &Running, query: &str, since: &str) -> (Vec<String>, Coverage) {
    fn told<T: serde::Serialize>(
        answer: Result<Answer<T>, Error>,
        coverage: impl Fn(&T) -> Coverage,
    ) -> (Vec<String>, Coverage) {
        let answer = answer.unwrap();
        let coverage = coverage(&answer.data);
        let warned = answer.warnings.contains(&WarningCode::CoverageGap);
        assert_eq!(warned, coverage != Coverage::Complete);
        let data = serde_json::to_value(&answer.data).unwrap();
        let items = data["items"].as_array().cloned().unwrap_or_default();
        let name = |item: &Value| item["topic"].as_str().or(item["filter"].as_str()).unwrap_or("*").to_string();
        (items.iter().map(name).collect(), coverage)
    }
    let handle = &engine.handle;
    let (operation, argument) = query.split_once(' ').unwrap_or((query, ""));
    let with = |more: Value| {
        let mut arguments = json!({ "profile": "venice" });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        arguments
    };
    match operation {
        "search" => told(handle.search(&request(with(json!({ "query": argument })))).await, |d| d.coverage),
        "search-history" => {
            let query = json!({ "query": argument, "scope": "history", "since": since });
            told(handle.search(&request(with(query))).await, |d| d.coverage)
        }
        "topics" if argument.is_empty() => {
            told(handle.topics(&request(with(json!({})))).await, |d| d.page.coverage)
        }
        "topics" => told(handle.topics(&request(with(json!({ "prefix": argument })))).await, |d| d.page.coverage),
        "latest" => told(handle.latest(&request(with(json!({ "filter": argument })))).await, |d| d.coverage),
        "history" => {
            told(handle.history(&request(with(json!({ "topic": argument, "since": since })))).await, |d| d.coverage)
        }
        "export" => {
            told(handle.export(&request(with(json!({ "topic": argument, "since": since })))).await, |d| d.coverage)
        }
        "stats" => {
            told(handle.stats(&request(with(json!({ "filter": argument, "since": since })))).await, |d| d.coverage)
        }
        "silent" => {
            told(handle.silent(&request(with(json!({ "filter": argument, "since": since })))).await, |d| d.coverage)
        }
        "gaps" => told(handle.gaps(&request(with(json!({ "since": since })))).await, |d| d.coverage),
        other => unreachable!("{other}"),
    }
}

#[tokio::test]
async fn a_loss_of_a_system_topic_qualifies_every_answer_that_can_contain_it() {
    use Coverage::{Complete, Partial};
    let broker = Broker::new().await;
    let engine = small(&broker, EVERYTHING).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let up = "$SYS/broker/uptime";
    peer.publish(qos0(up, b"old")).await;
    peer.publish(qos0("home/a", b"ok")).await;
    let first = engine.stored_below("venice", "$SYS/#", 1).await.remove(0);
    engine.stored("venice", 1).await;
    let since = first.received_at.to_string();

    // The query, the topics it finds, and its coverage before and after the loss.
    // No filter says "starts with $SYS", so that prefix is never fully covered.
    let expected: &[(&str, &[&str], Coverage, Coverage)] = &[
        ("search $SYS", &[up], Complete, Partial),
        ("search-history $SYS", &[up], Complete, Partial),
        ("topics", &[up, "home/a"], Complete, Partial),
        ("topics $SYS", &[up], Partial, Partial),
        ("topics $SYS/", &[up], Complete, Partial),
        ("topics $SYS/bro", &[up], Complete, Partial),
        ("topics home/", &["home/a"], Complete, Complete),
        ("latest $SYS/#", &[up], Complete, Partial),
        ("latest #", &["home/a"], Complete, Complete),
        (&format!("history {up}"), &[up], Complete, Partial),
        ("history home/a", &["home/a"], Complete, Complete),
        (&format!("export {up}"), &[up], Complete, Partial),
        ("stats $SYS/#", &[], Complete, Partial),
        ("silent $SYS/#", &[], Complete, Partial),
    ];
    let mut wrong = Vec::new();
    for (query, found, before, _) in expected {
        let answer = asked(&engine, query, &since).await;
        if answer.0 != *found || answer.1 != *before {
            wrong.push(format!("{query} before the loss: {answer:?}"));
        }
    }
    assert_eq!(asked(&engine, "gaps", &since).await, (Vec::new(), Complete));

    peer.publish(qos0(up, b"123456789")).await;
    engine.until_gaps("venice", GapReason::Oversize, 1).await;
    for (query, found, _, after) in expected {
        let answer = asked(&engine, query, &since).await;
        if answer.0 != *found || answer.1 != *after {
            wrong.push(format!("{query} after the loss: {answer:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(asked(&engine, "gaps", &since).await, (vec![up.to_string()], Partial));
}

/// `$share/x` names a topic, but as a filter it would be a shared subscription.
#[tokio::test]
async fn a_loss_whose_topic_is_no_filter_counts_against_the_whole_profile() {
    let broker = Broker::new().await;
    let engine = small(&broker, &[("#", 1)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    peer.publish(qos0("$share/x", b"123456789")).await;
    let gaps = engine.until_gaps("venice", GapReason::Oversize, 1).await;
    assert_eq!((gaps[0].filter.as_ref(), gaps[0].lost_count), (None, Some(1)));
}
