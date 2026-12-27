//! From the network to the archive: acknowledgements, limits, and losses.

use observed_mqtt::error::{ConnectionProblem, ErrorDetail};
use observed_mqtt::model::{ConnectionState, Coverage, GapReason};
use observed_mqtt::profile::Qos;
use observed_mqtt::time::Timestamp;
use serde_json::json;
use sqlx::Executor as _;

use crate::broker::{Broker, Publish, Sent, qos0, qos1};
use crate::rig::{Rig, Running, payloads, profile, request, venice};

fn is_problem(connection: &observed_mqtt::model::Connection, expected: ConnectionProblem) -> bool {
    matches!(
        connection.last_error.as_ref().and_then(observed_mqtt::Error::detail),
        Some(ErrorDetail::Connection { problem, .. }) if *problem == expected
    )
}

#[tokio::test]
async fn a_message_is_acknowledged_and_announced_only_after_its_commit() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;

    let pause = engine.pause_writer().await;
    let handle = engine.handle.clone();
    let watch = tokio::spawn(async move {
        let query = json!({ "profile": "venice", "filter": "home/a", "count": 1, "timeout": "30s" });
        handle.watch(&request(query)).await.unwrap().data
    });
    peer.publish(qos1(9, "home/a", b"1")).await;
    engine.until_status(|status| status.queue.messages == 1).await;
    assert!(peer.is_quiet().await, "acknowledged before the commit");
    assert!(!watch.is_finished(), "announced before the commit");
    let query = json!({ "profile": "venice", "topic": "home/a" });
    assert!(engine.handle.history(&request(query)).await.unwrap().data.items.is_empty());

    pause.release().await;
    assert_eq!(peer.next().await, Sent::Puback(9));
    assert_eq!(payloads(&watch.await.unwrap().items), ["1"]);
    engine.until_status(|status| status.queue.messages == 0 && status.last_commit.is_some()).await;
}

/// The insert works and the transaction then fails, so nothing may escape.
#[tokio::test]
async fn a_failed_commit_is_a_recorded_loss_without_an_acknowledgement() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    engine
        .raw()
        .await
        .execute(
            "CREATE TRIGGER broken AFTER INSERT ON topics WHEN NEW.topic = 'home/bad'
             BEGIN SELECT RAISE(ABORT, 'secret words'); END",
        )
        .await
        .unwrap();
    peer.publish(qos1(1, "home/bad", b"lost")).await;
    // Storage trouble ends the session; the message was never acknowledged.
    assert_eq!(peer.next().await, Sent::Nothing);

    let mut peer = broker.serve().await;
    let connection = engine.ready("venice").await;
    assert_eq!(connection.reconnects, 1);
    peer.publish(qos1(1, "home/good", b"kept")).await;
    assert_eq!(peer.next().await, Sent::Puback(1));
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["kept"]);
    let gaps = engine.until_gaps("venice", GapReason::StorageFailure, 2).await;
    assert!(gaps.iter().any(|gap| gap.lost_count == Some(1) && !gap.uncertain), "{gaps:?}");
}

#[tokio::test]
async fn a_full_disk_halts_collection_until_there_is_room() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let since = Timestamp::now();
    rig.free.store(0, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(coverage(&engine, since).await, Coverage::Complete);
    peer.publish(qos1(1, "home/a", b"waiting")).await;
    assert_eq!(peer.next().await, Sent::Nothing);
    let connection = engine.until("venice", |found| found.last_error.is_some()).await;
    assert!(is_problem(&connection, ConnectionProblem::Storage), "{connection:?}");
    let status = engine.status().await;
    assert!(!status.ready && !status.storage.writable);
    // Nobody is listening now, and reading, which goes on, says so.
    engine.until_status(|status| status.active_gaps == 1).await;
    let gaps = engine.gaps("venice", GapReason::StorageFailure).await;
    assert!(gaps.len() == 1 && gaps[0].end.is_none(), "{gaps:?}");
    assert_eq!(coverage(&engine, since).await, Coverage::Partial);

    rig.free.store(u64::MAX, std::sync::atomic::Ordering::Relaxed);
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    // Accepted before the trouble, so it was kept all along. Its connection is
    // gone, and the new one must not see an acknowledgement for it.
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["waiting"]);
    peer.publish(qos1(2, "home/a", b"next")).await;
    assert_eq!(peer.next().await, Sent::Puback(2));
    assert!(!engine.until_gaps("venice", GapReason::StorageFailure, 1).await.is_empty());
}

async fn coverage(engine: &Running, since: Timestamp) -> Coverage {
    let window = json!({ "profile": "venice", "topic": "home/a", "since": since });
    engine.handle.history(&request(window)).await.unwrap().data.coverage
}

/// The interruption itself cannot be recorded either, but no answer may claim
/// that somebody was listening.
#[tokio::test]
async fn an_archive_that_refuses_every_write_does_not_vouch_for_the_present() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.store.busy_timeout = std::time::Duration::from_millis(20);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let since = Timestamp::now();
    let pause = engine.pause_writer().await;
    peer.publish(qos1(1, "home/a", b"waiting")).await;
    engine.until("venice", |found| found.last_error.is_some()).await;
    assert!(engine.gaps("venice", GapReason::StorageFailure).await.is_empty());
    assert_eq!(coverage(&engine, since).await, Coverage::Partial);

    pause.release().await;
    let _peer = broker.serve().await;
    engine.ready("venice").await;
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["waiting"]);
    let gaps = engine.until_gaps("venice", GapReason::StorageFailure, 1).await;
    assert!(gaps[0].end.is_some(), "{gaps:?}");
    assert_eq!(coverage(&engine, since).await, Coverage::Partial);
}

/// A message committed just before a crash was never acknowledged, so the
/// broker sends it again. Both deliveries are kept.
#[tokio::test]
async fn a_redelivery_after_a_crash_is_a_second_record_marked_as_duplicate() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;

    let pause = engine.pause_writer().await;
    peer.publish(qos1(3, "home/a", b"once")).await;
    engine.until_status(|status| status.queue.messages == 1).await;
    // The connection breaks before the commit, so the acknowledgement that
    // follows it has nowhere to go.
    drop(peer);
    let mut peer = broker.accept().await;
    peer.connack(0).await;
    pause.release().await;
    let wanted = peer.subscribe().await;
    peer.suback(wanted.id, &[1]).await;
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["once"]);
    peer.publish(qos1(3, "home/other", b"new")).await;
    assert_eq!(peer.next().await, Sent::Puback(3));
    assert!(peer.is_quiet().await, "an acknowledgement crossed connections");

    drop(engine);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    peer.publish(Publish { dup: true, ..qos1(3, "home/a", b"once") }).await;
    assert_eq!(peer.next().await, Sent::Puback(3));
    let stored = engine.stored("venice", 3).await;
    assert_eq!(payloads(&stored), ["once", "new", "once"]);
    let marks: Vec<_> = stored.iter().map(|message| (message.dup, message.qos)).collect();
    assert_eq!(marks, [(false, Qos::AtLeastOnce), (false, Qos::AtLeastOnce), (true, Qos::AtLeastOnce)]);
    assert!(stored[2].generation > stored[1].generation);
    let crash = &engine.gaps("venice", GapReason::CollectorDown).await[0];
    assert!(crash.uncertain);
}

#[tokio::test]
async fn retained_messages_replayed_on_every_connection_are_all_kept() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    for _ in 0..2 {
        let mut peer = broker.serve().await;
        peer.publish(Publish { retained: true, ..qos1(1, "home/a", b"on") }).await;
        assert_eq!(peer.next().await, Sent::Puback(1));
    }
    let stored = engine.stored("venice", 2).await;
    assert!(stored.iter().all(|message| message.retained && !message.dup));
    assert!(stored[0].generation < stored[1].generation);
}

#[tokio::test]
async fn qos_0_messages_over_the_limit_are_dropped_and_counted() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.settings = "[limits]\nqueue_messages = 4".to_string();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;

    let pause = engine.pause_writer().await;
    for number in 0..10 {
        peer.publish(qos0("home/a", format!("{number}").as_bytes())).await;
    }
    // The full queue refuses this one, which ends the connection.
    peer.publish(qos1(1, "home/a", b"10")).await;
    assert_eq!(peer.next().await, Sent::Nothing);
    assert_eq!(engine.status().await.queue.messages, 4);
    pause.release().await;
    let _peer = broker.serve().await;
    assert_eq!(payloads(&engine.stored("venice", 4).await), ["0", "1", "2", "3"]);
    let gaps = engine.until_gaps("venice", GapReason::Overload, 1).await;
    let lost: u64 = gaps.iter().filter_map(|gap| gap.lost_count).sum();
    assert_eq!(lost, 6, "{gaps:?}");
    let query = json!({ "profile": "venice", "topic": "home/a" });
    let history = engine.handle.history(&request(query)).await.unwrap();
    assert_eq!(history.data.coverage, Coverage::Partial);
}

#[tokio::test]
async fn a_qos_1_message_without_room_closes_only_its_own_connection() {
    let (broker, other) = (Broker::new().await, Broker::new().await);
    let mut rig = Rig::new();
    rig.settings = "[limits]\nqueue_messages = 2".to_string();
    let london = profile("london", &other.url(), "5", &[("#", 1)]);
    let engine = rig.start(&[venice(&broker), london]).await;
    let (mut peer, mut calm) = (broker.serve().await, other.serve().await);
    engine.ready("venice").await;
    engine.ready("london").await;

    let pause = engine.pause_writer().await;
    for id in 1..=3 {
        peer.publish(qos1(id, "home/a", b"x")).await;
    }
    assert_eq!(peer.next().await, Sent::Nothing);
    let connection = engine.until("venice", |found| found.last_error.is_some()).await;
    assert!(is_problem(&connection, ConnectionProblem::Overload), "{connection:?}");
    calm.publish(qos1(1, "home/a", b"y")).await;
    pause.release().await;
    assert_eq!(calm.next().await, Sent::Puback(1));
    let _peer = broker.serve().await;
    assert_eq!(engine.until_gaps("venice", GapReason::Overload, 1).await.len(), 1);
    assert_eq!(engine.connection("london").await.reconnects, 0);
    assert_eq!(engine.stored("venice", 2).await.len(), 2);
}

/// Messages over a configured or fixed limit, but small enough to read: the
/// protocol version, the payload, and the MQTT 5 properties.
fn oversize_cases() -> [(&'static str, &'static [u8], Vec<u8>); 3] {
    let mut property = vec![0x26, 0, 1, b'k', 0x80, 0];
    property.extend([b'v'; 0x8000]);
    [("3.1.1", b"123456789", vec![]), ("5", b"123456789", vec![]), ("5", b"x", property)]
}

async fn with_small_limit(broker: &Broker, protocol: &str) -> Running {
    let mut rig = Rig::new();
    rig.settings = "[limits]\nmessage_bytes = 8".to_string();
    rig.start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await
}

async fn assert_loss_of_home_big(engine: &Running, case: &str) {
    let gaps = engine.until_gaps("venice", GapReason::Oversize, 1).await;
    assert_eq!(gaps.len(), 1, "{case}");
    assert_eq!(gaps[0].filter.as_ref().unwrap().as_str(), "home/big");
    assert_eq!((gaps[0].lost_count, gaps[0].uncertain), (Some(1), false));
    assert_eq!(engine.handle.activity().oversize, 1, "{case}");
}

/// An acknowledgement would tell the broker that the message is safe.
#[tokio::test]
async fn an_oversize_qos_1_message_ends_the_connection_unacknowledged() {
    for (protocol, payload, properties) in oversize_cases() {
        let case = format!("{protocol}, {} bytes of properties", properties.len());
        let broker = Broker::new().await;
        let engine = with_small_limit(&broker, protocol).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        peer.publish(qos1(1, "home/small", b"12345678")).await;
        assert_eq!(peer.next().await, Sent::Puback(1), "{case}");
        peer.publish(Publish { properties: &properties, ..qos1(2, "home/big", payload) }).await;
        peer.publish(qos1(3, "home/small", b"late")).await;
        assert_eq!(peer.next().await, Sent::Nothing, "{case}");
        let connection = engine.until("venice", |found| found.last_error.is_some()).await;
        assert!(is_problem(&connection, ConnectionProblem::Oversize), "{case} {connection:?}");

        let mut peer = broker.serve().await;
        assert_eq!(engine.ready("venice").await.reconnects, 1, "{case}");
        peer.publish(qos1(1, "home/small", b"")).await;
        assert_eq!(peer.next().await, Sent::Puback(1), "{case}");
        assert_eq!(payloads(&engine.stored("venice", 2).await), ["12345678", ""], "{case}");
        assert_loss_of_home_big(&engine, &case).await;
    }
}

/// Nobody waits for an acknowledgement, so the connection can go on.
#[tokio::test]
async fn an_oversize_qos_0_message_is_a_loss_of_its_topic_alone() {
    for (protocol, payload, properties) in oversize_cases() {
        let case = format!("{protocol}, {} bytes of properties", properties.len());
        let broker = Broker::new().await;
        let engine = with_small_limit(&broker, protocol).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        peer.publish(Publish { properties: &properties, ..qos0("home/big", payload) }).await;
        peer.publish(qos1(1, "home/small", b"12345678")).await;
        assert_eq!(peer.next().await, Sent::Puback(1), "{case}");
        assert_loss_of_home_big(&engine, &case).await;
        assert_eq!(payloads(&engine.stored("venice", 1).await), ["12345678"], "{case}");
        assert_eq!(engine.connection("venice").await.reconnects, 0, "{case}");
    }
}

/// The WebSocket library has limits of its own, and reports them, like a frame
/// it cannot read, as a failed read.
#[tokio::test]
async fn a_websocket_frame_that_cannot_be_read_is_a_recorded_loss() {
    for protocol in ["3.1.1", "5"] {
        for (header, reason, problem) in [
            // A binary frame that announces 256 MiB.
            (&[0x82, 127, 0, 0, 0, 0, 0x10, 0, 0, 0][..], GapReason::Oversize, ConnectionProblem::Oversize),
            // A reserved opcode.
            (&[0x83, 0], GapReason::Malformed, ConnectionProblem::Protocol),
        ] {
            let broker = Broker::at(([127, 0, 0, 1], 0).into(), "ws", None).await;
            let engine = Rig::new().start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
            let peer = broker.serve().await;
            engine.ready("venice").await;
            peer.unframed(header);
            let connection = engine.until("venice", |found| found.last_error.is_some()).await;
            assert!(is_problem(&connection, problem), "{protocol} {connection:?}");
            let gaps = engine.until_gaps("venice", reason, 1).await;
            assert!(gaps[0].uncertain && gaps[0].filter.is_none(), "{protocol} {gaps:?}");
        }
    }
}

#[tokio::test]
async fn a_packet_that_cannot_be_read_ends_the_connection_and_is_recorded() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let engine = Rig::new().start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        for (bytes, reason, problem) in [
            // A PUBLISH that announces 100 MiB.
            (&[0x30, 0x80, 0x80, 0x80, 0x32][..], GapReason::Oversize, ConnectionProblem::Oversize),
            // A topic longer than its packet.
            (&[0x30, 0x03, 0x00, 0x09, b'a'], GapReason::Malformed, ConnectionProblem::Protocol),
            // A topic with a wildcard.
            (&[0x30, 0x04, 0x00, 0x01, b'#', 0x00], GapReason::Malformed, ConnectionProblem::Protocol),
        ] {
            let before = engine.gaps("venice", reason).await.len();
            let mut peer = broker.serve().await;
            let failed = engine.ready("venice").await.reconnects;
            peer.raw(bytes).await;
            let connection = engine.until("venice", |found| found.reconnects > failed).await;
            assert!(is_problem(&connection, problem), "{protocol} {connection:?}");
            let gaps = engine.until_gaps("venice", reason, before + 1).await;
            assert!(gaps.iter().all(|gap| gap.uncertain));
        }
        let _peer = broker.serve().await;
        let connection = engine.ready("venice").await;
        assert_eq!(connection.state, ConnectionState::Ready);
    }
}

/// The clients report a failed read as one of a packet they cannot decode. It is
/// an outage, and no fault of the broker.
#[tokio::test]
async fn a_connection_that_is_reset_is_an_outage_and_not_a_broken_packet() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let engine = Rig::new().start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        peer.publish(qos1(1, "home/a", b"x")).await;
        peer.reset().await;
        let connection = engine.until("venice", |found| found.reconnects > 0).await;
        assert!(is_problem(&connection, ConnectionProblem::Closed), "{protocol} {connection:?}");
        let _peer = broker.serve().await;
        engine.ready("venice").await;
        engine.until_gaps("venice", GapReason::TransportOutage, 1).await;
        assert!(engine.gaps("venice", GapReason::Malformed).await.is_empty(), "{protocol}");
    }
}

/// Sending is asynchronous, so the acknowledgements of a large batch can outrun
/// the network. The messages are safe, but the session cannot go on without
/// telling the broker so.
#[tokio::test]
async fn too_many_waiting_acknowledgements_close_the_connection() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.ack_queue = 1;
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let pause = engine.pause_writer().await;
    for id in 1..=40 {
        peer.publish(qos1(id, "home/a", b"x")).await;
    }
    engine.until_status(|status| status.queue.messages == 40).await;
    pause.release().await;
    let mut acknowledged = 0;
    while let Sent::Puback(id) = peer.next().await {
        acknowledged += 1;
        assert_eq!(id, acknowledged, "acknowledged out of order");
    }
    assert!(acknowledged < 40);
    let _peer = broker.serve().await;
    assert_eq!(engine.stored("venice", 40).await.len(), 40);
    assert_eq!(engine.until_gaps("venice", GapReason::Overload, 1).await.len(), 1);
}

/// One full queue must not hold back the other profile's messages.
#[tokio::test]
async fn a_batch_takes_turns_between_profiles() {
    let (busy, quiet) = (Broker::new().await, Broker::new().await);
    let mut rig = Rig::new();
    rig.settings = "[storage]\nbatch_messages = 4".to_string();
    let london = profile("london", &quiet.url(), "5", &[("#", 1)]);
    let engine = rig.start(&[venice(&busy), london]).await;
    let (mut left, mut right) = (busy.serve().await, quiet.serve().await);
    engine.ready("venice").await;
    engine.ready("london").await;
    let pause = engine.pause_writer().await;
    for _ in 0..40 {
        left.publish(qos0("home/a", b"x")).await;
    }
    engine.until_status(|status| status.queue.messages == 40).await;
    right.publish(qos0("home/a", b"y")).await;
    engine.until_status(|status| status.queue.messages == 41).await;
    pause.release().await;
    let seq = engine.stored("london", 1).await[0].seq.get();
    // Behind the batch that was already taken, and at most one more.
    assert!(seq <= 8, "stored as message {seq}");
}
