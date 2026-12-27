//! Watching: only committed messages, only existing subscriptions.

use std::time::Duration;

use observed_mqtt::ErrorCode;
use observed_mqtt::error::WarningCode;
use observed_mqtt::model::{ConnectionState, Coverage, StopReason};
use serde_json::json;
use sqlx::Executor as _;

use crate::broker::{Broker, qos0, within};
use crate::rig::{Rig, Running, payloads, request, venice};

async fn collecting(broker: &Broker) -> (Running, crate::broker::Peer) {
    let engine = Rig::new().start(&[venice(broker)]).await;
    let peer = broker.serve().await;
    engine.ready("venice").await;
    (engine, peer)
}

#[tokio::test]
async fn a_watch_returns_new_matching_messages_without_subscribing() {
    let broker = Broker::new().await;
    let (engine, mut peer) = collecting(&broker).await;
    peer.publish(qos0("home/a", b"old")).await;
    engine.stored("venice", 1).await;

    let handle = engine.handle.clone();
    let watch = tokio::spawn(async move {
        let query = json!({ "profile": "venice", "filter": "home/+", "count": 2, "timeout": "30s" });
        handle.watch(&request(query)).await.unwrap()
    });
    // This test has one thread, so the watch registers before anything arrives.
    tokio::task::yield_now().await;
    for payload in [&b"1"[..], b"2", b"3"] {
        peer.publish(qos0("garden/a", b"other")).await;
        peer.publish(qos0("home/a", payload)).await;
    }
    let answer = within("the watch", watch).await.unwrap();
    assert_eq!(payloads(&answer.data.items), ["1", "2"]);
    assert_eq!((answer.data.stop, answer.data.coverage), (StopReason::Count, Coverage::Complete));
    assert_eq!(answer.data.resume_seq, answer.data.items[1].seq);
    assert!(answer.warnings.is_empty());

    // The subscriber sent nothing but keep-alives, and continuing misses none.
    assert!(peer.is_quiet().await, "a watch sent something to the broker");
    let resume = answer.data.resume_seq;
    let query = json!({
        "profile": "venice", "filter": "home/+", "count": 1, "after_seq": resume, "timeout": "30s",
    });
    assert_eq!(payloads(&engine.watch(query).await.unwrap().data.items), ["3"]);
}

#[tokio::test]
async fn a_watch_ends_at_its_deadline_and_can_be_resumed() {
    let broker = Broker::new().await;
    let (engine, mut peer) = collecting(&broker).await;
    peer.publish(qos0("garden/a", b"other")).await;
    let last = engine.stored("venice", 1).await[0].seq;
    let query = json!({ "profile": "venice", "filter": "home/a", "timeout": "1s" });
    let batch = engine.watch(query).await.unwrap().data;
    assert_eq!((batch.stop, batch.items.len()), (StopReason::Deadline, 0));
    assert_eq!((batch.resume_seq, batch.coverage), (last, Coverage::Complete));
}

/// A page never exceeds its size. What does not fit is left for the next call.
#[tokio::test]
async fn a_watch_stops_before_a_message_that_does_not_fit() {
    let broker = Broker::new().await;
    let (engine, mut peer) = collecting(&broker).await;
    // Long topics fill a page faster than previews can.
    let topics: Vec<String> = (0..12).map(|n| format!("home/{n:02}{}", "x".repeat(60_000))).collect();
    for topic in &topics {
        peer.publish(qos0(topic, b"")).await;
    }
    let (mut after, mut seen, mut stops) = ("0".to_string(), Vec::new(), Vec::new());
    while seen.len() < topics.len() {
        let query = json!({
            "profile": "venice", "filter": "home/+", "count": 12 - seen.len(), "after_seq": after,
            "timeout": "30s",
        });
        let batch = engine.watch(query).await.unwrap().data;
        after = batch.resume_seq.to_string();
        seen.extend(batch.items.into_iter().map(|message| message.topic.to_string()));
        stops.push(batch.stop);
    }
    assert_eq!(seen, topics);
    assert_eq!(stops, [StopReason::PageLimit, StopReason::Count]);
}

#[tokio::test]
async fn a_disconnect_during_a_watch_makes_its_result_partial() {
    let broker = Broker::new().await;
    let (engine, mut peer) = collecting(&broker).await;
    peer.publish(qos0("home/a", b"1")).await;
    engine.stored("venice", 1).await;
    drop(peer);
    let mut peer = broker.serve().await;
    engine
        .until("venice", |found| found.state == ConnectionState::Ready && found.reconnects == 1)
        .await;
    peer.publish(qos0("home/a", b"2")).await;
    let query = json!({
        "profile": "venice", "filter": "home/a", "count": 2, "after_seq": "0", "timeout": "30s",
    });
    let answer = engine.watch(query).await.unwrap();
    assert_eq!(payloads(&answer.data.items), ["1", "2"]);
    assert_eq!(answer.data.coverage, Coverage::Partial);
    assert_eq!(answer.warnings, [WarningCode::CoverageGap]);
}

#[tokio::test]
async fn catching_up_past_expired_messages_reports_the_gap_first() {
    let broker = Broker::new().await;
    let (engine, mut peer) = collecting(&broker).await;
    for payload in [&b"1"[..], b"2", b"3"] {
        peer.publish(qos0("home/a", payload)).await;
    }
    engine.stored("venice", 3).await;
    // As retention leaves it when the second message expired before the first.
    engine
        .raw()
        .await
        .execute(
            "DELETE FROM messages WHERE seq = 2;
             UPDATE profiles SET max_pruned_seq = 2, prune_epoch = prune_epoch + 1",
        )
        .await
        .unwrap();
    let query = |after: &str| json!({
        "profile": "venice", "filter": "home/a", "count": 1, "after_seq": after, "timeout": "30s",
    });
    let survivors = engine.watch(json!({
        "profile": "venice", "filter": "home/a", "count": 5, "after_seq": "0", "timeout": "30s",
    }));
    let answer = survivors.await.unwrap();
    assert_eq!(payloads(&answer.data.items), ["1"]);
    assert_eq!((answer.data.stop, answer.data.coverage), (StopReason::Gap, Coverage::Partial));
    assert!(answer.warnings.contains(&WarningCode::HistoryPruned));
    let resumed = engine.watch(query(&answer.data.resume_seq.to_string())).await.unwrap().data;
    assert_eq!((payloads(&resumed.items), resumed.stop), (vec!["3"], StopReason::Count));

    let future = engine.watch(query("99")).await.unwrap_err();
    assert_eq!(future.code(), ErrorCode::MessageUnavailable);
}

#[tokio::test]
async fn watches_are_limited_and_free_their_place_when_dropped() {
    let broker = Broker::new().await;
    let (engine, _peer) = collecting(&broker).await;
    let query = json!({ "profile": "venice", "filter": "home/a", "timeout": "30s" });
    let mut running = Vec::new();
    for _ in 0..8 {
        let (handle, query) = (engine.handle.clone(), request(query.clone()));
        running.push(tokio::spawn(async move { handle.watch(&query).await }));
    }
    tokio::task::yield_now().await;
    let refused = engine.watch(query).await.unwrap_err();
    assert_eq!(refused.code(), ErrorCode::LimitExceeded);

    let cancelled = running.pop().unwrap();
    cancelled.abort();
    assert!(cancelled.await.unwrap_err().is_cancelled());
    let query = json!({ "profile": "venice", "filter": "home/a", "timeout": "1s" });
    assert_eq!(engine.watch(query).await.unwrap().data.stop, StopReason::Deadline);

    // Stopping the engine ends the others long before their deadline.
    engine.stop().await;
    for watch in running {
        let ended = tokio::time::timeout(Duration::from_secs(4), watch).await.unwrap().unwrap();
        assert_eq!(ended.unwrap_err().code(), ErrorCode::DaemonUnavailable);
    }
}
