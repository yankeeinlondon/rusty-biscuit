//! Stopping, crashing, and suspending.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use observed_mqtt::ErrorCode;
use observed_mqtt::engine::ShutdownReport;
use observed_mqtt::error::{ConnectionProblem, ErrorDetail};
use observed_mqtt::model::{ConnectionState, GapReason};
use serde_json::json;

use crate::broker::{Broker, Sent, qos0, qos1, within};
use crate::rig::{Rig, payloads, profile, request, venice};

#[tokio::test]
async fn a_shutdown_stores_and_acknowledges_what_it_accepted_before_it_disconnects() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let mut rig = Rig::new();
        // Nothing is due before the shutdown itself makes it so.
        rig.settings = "[storage]\nbatch_ms = 1000".to_string();
        let tables = [profile("venice", &broker.url(), protocol, &[("#", 1)])];
        let engine = rig.start(&tables).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        for id in 1..=3 {
            peer.publish(qos1(id, "home/a", format!("{id}").as_bytes())).await;
        }
        engine.until_status(|status| status.queue.messages == 3).await;
        let handle = engine.handle.clone();
        assert_eq!(engine.stop().await, ShutdownReport { clean: true, unsaved: 0 });
        for id in 1..=3 {
            assert_eq!(peer.next().await, Sent::Puback(id));
        }
        assert_eq!(peer.next().await, Sent::Disconnect);
        let refused = handle.status(&request(json!({}))).await.unwrap_err();
        assert_eq!(refused.code(), ErrorCode::DaemonUnavailable);

        let engine = rig.start(&tables).await;
        let _peer = broker.serve().await;
        assert_eq!(payloads(&engine.stored("venice", 3).await), ["1", "2", "3"]);
        let down = engine.gaps("venice", GapReason::CollectorDown).await;
        assert!(!down[0].uncertain, "a clean stop is certain");
    }
}

#[tokio::test]
async fn a_shutdown_that_runs_out_of_time_is_not_clean() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.store.busy_timeout = Duration::from_millis(200);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let pause = engine.pause_writer().await;
    peer.publish(qos1(1, "home/a", b"1")).await;
    engine.until_status(|status| status.queue.messages == 1).await;
    let deadline = Instant::now() + Duration::from_millis(50);
    let report = within("shutdown", engine.engine.shutdown(deadline)).await.unwrap();
    assert_eq!(report, ShutdownReport { clean: false, unsaved: 1 });
    assert_eq!(peer.next().await, Sent::Nothing);
    pause.release().await;

    // The archive is free again, and remembers that nobody said goodbye.
    let engine = rig.start(&[venice(&broker)]).await;
    assert!(engine.gaps("venice", GapReason::CollectorDown).await[0].uncertain);
}

/// The clock jumps, as it does when a laptop wakes up.
#[tokio::test]
async fn every_connection_is_renewed_after_the_host_was_suspended() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.heartbeat = Duration::from_millis(20);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    rig.ahead.store(3_600_000_000, Ordering::Relaxed);
    assert_eq!(peer.next().await, Sent::Nothing);
    let connection = engine.until("venice", |found| found.last_error.is_some()).await;
    assert!(
        matches!(
            connection.last_error.as_ref().unwrap().detail(),
            Some(ErrorDetail::Connection { problem: ConnectionProblem::Suspended, .. })
        ),
        "{connection:?}"
    );
    let gaps = engine.until_gaps("venice", GapReason::CollectorDown, 1).await;
    let missing = gaps[0].end.unwrap().as_micros() - gaps[0].start.as_micros();
    assert!(gaps[0].uncertain && missing >= 3_500_000_000, "{gaps:?}");
    let _peer = broker.serve().await;
    engine.ready("venice").await;
}

#[tokio::test]
async fn connections_are_paged_in_the_order_of_the_configuration() {
    // Nothing listens on this port, so no profile ever connects.
    let tables: Vec<String> = ["c", "a", "b"]
        .map(|id| profile(id, "mqtt://127.0.0.1:1", "5", &[("#", 1)]))
        .to_vec();
    let engine = Rig::new().start(&tables).await;
    let first = engine.handle.connections(&request(json!({ "limit": 2 }))).await.unwrap().data;
    let cursor = first.next_cursor.unwrap();
    let rest = engine.handle.connections(&request(json!({ "cursor": cursor }))).await.unwrap().data;
    let names: Vec<String> =
        first.items.iter().chain(&rest.items).map(|found| found.profile.to_string()).collect();
    assert_eq!(names, ["c", "a", "b"]);
    assert_eq!(rest.next_cursor, None);
    let status = engine.until_status(|status| status.active_gaps == 3).await;
    assert!(!status.ready && status.storage.writable);
    assert!(engine.stop().await.clean, "stopping needs no broker");
}

#[tokio::test]
async fn one_archive_has_one_engine() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let config = rig.config(&[venice(&broker)]);
    let refused = observed_mqtt::engine::Engine::start(config).await.err().unwrap();
    assert_eq!(refused.code(), ErrorCode::StorageBusy);
    let mut peer = broker.serve().await;
    peer.publish(qos0("home/a", b"1")).await;
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["1"]);
    assert_eq!(engine.connection("venice").await.state, ConnectionState::Ready);
}

#[tokio::test]
async fn activity_counts_what_was_stored_and_what_was_too_large() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.settings = "[limits]\nmessage_bytes = 4".to_string();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    for payload in [&b"1234"[..], b"12345", b""] {
        peer.publish(qos0("home/a", payload)).await;
    }
    assert_eq!(payloads(&engine.stored("venice", 2).await), ["1234", ""]);
    engine.until_status(|status| status.queue.messages == 0).await;
    let activity = engine.handle.activity();
    assert_eq!((activity.stored, activity.oversize), (2, 1));
    assert!(activity.commit_time > Duration::ZERO);
}

/// The clock is the one part of the writer that a test can break from outside.
#[tokio::test]
async fn an_engine_that_loses_its_writer_says_so() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    let broken = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (inner, switch) = (rig.options.clock.clone(), broken.clone());
    rig.options.clock = std::sync::Arc::new(move || {
        assert!(!switch.load(Ordering::Relaxed), "the clock is broken");
        inner()
    });
    rig.options.tuning.heartbeat = Duration::from_millis(20);
    let mut engine = rig.start(&[venice(&broker)]).await;
    let healthy = tokio::time::timeout(Duration::from_millis(50), engine.engine.failed()).await;
    assert!(healthy.is_err(), "a working engine never fails");
    broken.store(true, Ordering::Relaxed);
    within("the failure", engine.engine.failed()).await;
    broken.store(false, Ordering::Relaxed);
    assert!(!engine.stop().await.clean);
}

/// The configuration of someone who removed the last broker.
#[tokio::test]
async fn a_service_without_brokers_runs_and_answers() {
    let mut rig = Rig::new();
    rig.settings = "profiles = []".to_string();
    let engine = rig.start(&[]).await;
    let connections = engine.handle.connections(&request(json!({}))).await.unwrap().data;
    assert!(connections.items.is_empty());
    assert_eq!(engine.stop().await, ShutdownReport { clean: true, unsaved: 0 });
}
