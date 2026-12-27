//! Changing a broker or a connection: what the broker then receives, and what
//! the archive keeps of it.

use std::sync::atomic::Ordering;
use std::time::Duration;

use observed_mqtt::engine::Handle;
use observed_mqtt::error::{ConnectionProblem, ErrorDetail, Violation};
use observed_mqtt::model::{ConnectionState, ControlOutcome, ControlReceipt, GapReason, Receipt};
use observed_mqtt::wire::{Operation, Request, RequestOrigin};
use observed_mqtt::{Error, ErrorCode};
use serde_json::{Value, json};
use sqlx::{Column as _, Row as _, ValueRef as _};
use uuid::Uuid;

use crate::broker::{Broker, Peer, Published, Sent, qos0, within};
use crate::rig::{Rig, Running, payloads, profile, request, venice};

fn asked(op: Operation, arguments: Value) -> Request {
    Request::from_arguments(op, arguments).unwrap()
}

fn publish(topic: &str, payload: &str, qos: u8) -> Request {
    let arguments = json!({ "profile": "venice", "topic": topic, "payload": payload, "qos": qos });
    asked(Operation::Publish, arguments)
}

fn session(op: Operation) -> Request {
    asked(op, json!({ "profile": "venice" }))
}

async fn send(handle: &Handle, id: Uuid, request: Request) -> Result<ControlReceipt, Error> {
    let origin = RequestOrigin::Library;
    within("a change", handle.control(id, origin, request)).await.map(|answer| answer.data)
}

async fn receipt(engine: &Running, id: Uuid) -> Option<ControlReceipt> {
    let query = request(json!({ "request_id": id }));
    match engine.handle.status(&query).await.unwrap().data.receipt {
        Some(Receipt::Profile(receipt)) => Some(receipt),
        Some(other) => panic!("{other:?}"),
        None => None,
    }
}

/// Wait for the receipt to say `outcome`.
async fn until_receipt(engine: &Running, id: Uuid, outcome: ControlOutcome) -> ControlReceipt {
    let look = async {
        loop {
            match receipt(engine, id).await {
                Some(receipt) if receipt.outcome == outcome => return receipt,
                _ => tokio::time::sleep(Duration::from_millis(2)).await,
            }
        }
    };
    within("a receipt", look).await
}

/// Prove that nothing was sent before: the next packet is a message sent now.
async fn nothing_was_sent(engine: &Running, peer: &mut Peer) {
    let marker = Uuid::new_v4().to_string();
    send(&engine.handle, Uuid::new_v4(), publish("testing/marker", &marker, 0)).await.unwrap();
    assert_eq!(peer.published_next().await.payload, marker.as_bytes());
}

#[tokio::test]
async fn a_message_reaches_the_broker_as_it_was_given_and_leaves_a_receipt() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let rig = Rig::new();
        let engine = rig.start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;

        let id = Uuid::new_v4();
        let sent = send(&engine.handle, id, publish("testing/lamp", "on ✓", 0)).await.unwrap();
        let expected = Published {
            topic: "testing/lamp".to_string(),
            payload: "on ✓".as_bytes().to_vec(),
            id: 0,
            retained: false,
            dup: false,
        };
        assert_eq!(peer.published_next().await, expected);
        assert_eq!(sent.outcome, ControlOutcome::Sent, "{protocol}");
        assert_eq!((sent.request_id, sent.action), (id, Operation::Publish));
        assert_eq!(sent.topic.as_ref().unwrap().as_str(), "testing/lamp");
        assert!(sent.finished_at >= Some(sent.started_at));
        assert_eq!(receipt(&engine, id).await, Some(sent));

        let arguments = json!({ "profile": "venice", "topic": "testing/raw", "payload_b64": "AP8=" });
        send(&engine.handle, Uuid::new_v4(), asked(Operation::Publish, arguments)).await.unwrap();
        assert_eq!(peer.published_next().await.payload, [0, 0xFF]);
    }
}

#[tokio::test]
async fn a_message_is_acknowledged_only_when_the_broker_says_so() {
    // The reason is not carried by MQTT 3.1.1.
    for (protocol, reason, outcome) in [
        ("3.1.1", 0, ControlOutcome::Acknowledged),
        ("5", 0, ControlOutcome::Acknowledged),
        ("5", 0x10, ControlOutcome::AcknowledgedNoSubscribers),
    ] {
        let broker = Broker::new().await;
        let rig = Rig::new();
        let engine = rig.start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
        let sending =
            tokio::spawn(async move { send(&handle, id, publish("testing/lamp", "on", 1)).await });
        let message = peer.published_next().await;
        assert_ne!(message.id, 0);
        let waiting = receipt(&engine, id).await.unwrap();
        assert_eq!((waiting.outcome, waiting.finished_at), (ControlOutcome::Pending, None));
        assert!(!sending.is_finished());
        peer.puback(message.id, reason).await;
        let done = sending.await.unwrap().unwrap();
        assert_eq!(done.outcome, outcome);
        assert_eq!(receipt(&engine, id).await, Some(done));
    }
}

#[tokio::test]
async fn a_message_that_the_broker_refuses_is_a_typed_failure() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[profile("venice", &broker.url(), "5", &[("#", 1)])]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
    let sending =
        tokio::spawn(async move { send(&handle, id, publish("testing/lamp", "on", 1)).await });
    let message = peer.published_next().await;
    peer.puback(message.id, 0x87).await;
    let error = sending.await.unwrap().unwrap_err();
    assert_eq!(error.code(), ErrorCode::BrokerRejected);
    let profile = "venice".parse().unwrap();
    assert_eq!(error.detail(), Some(&ErrorDetail::Broker { profile, reason_code: 0x87 }));
    assert_eq!(receipt(&engine, id).await.unwrap().outcome, ControlOutcome::Rejected);
}

#[tokio::test]
async fn a_message_beyond_the_brokers_announced_limits_is_not_sent() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[profile("venice", &broker.url(), "5", &[("#", 1)])]).await;
    let mut peer = broker.accept().await;
    // At most QoS 0, no retained messages, and packets of at most 100 bytes.
    peer.connack_with(&[0x24, 0, 0x25, 0, 0x27, 0, 0, 0, 100]).await;
    let wanted = peer.subscribe().await;
    peer.suback(wanted.id, &[1]).await;
    engine.ready("venice").await;
    let retained = json!({
        "profile": "venice", "topic": "testing/a", "payload": "1", "retain": true,
        "confirm_topic": "testing/a",
    });
    for (request, code) in [
        (publish("testing/a", "1", 1), 0x9B),
        (asked(Operation::Publish, retained), 0x9A),
        (publish("testing/a", &"1".repeat(100), 0), 0x95),
    ] {
        let error = send(&engine.handle, Uuid::new_v4(), request).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::BrokerRejected);
        assert!(matches!(error.detail(), Some(ErrorDetail::Broker { reason_code, .. }) if *reason_code == code));
    }
    nothing_was_sent(&engine, &mut peer).await;
}

#[tokio::test]
async fn clearing_deletes_the_brokers_copy_and_keeps_the_history() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    peer.publish(qos0("testing/lamp", b"old")).await;
    engine.stored("venice", 1).await;
    let arguments =
        json!({ "profile": "venice", "topic": "testing/lamp", "confirm_topic": "testing/lamp" });
    let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
    let clearing = tokio::spawn(async move {
        send(&handle, id, asked(Operation::ClearRetained, arguments)).await
    });
    let message = peer.published_next().await;
    assert_eq!((message.topic.as_str(), message.payload.len()), ("testing/lamp", 0));
    assert!(message.retained && message.id != 0);
    peer.puback(message.id, 0).await;
    let done = clearing.await.unwrap().unwrap();
    assert_eq!((done.action, done.outcome), (Operation::ClearRetained, ControlOutcome::Acknowledged));
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["old"]);
}

#[tokio::test]
async fn a_request_id_can_cause_only_one_change_of_any_kind() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let id = Uuid::new_v4();
    let first = send(&engine.handle, id, publish("testing/a", "first", 0)).await.unwrap();
    assert_eq!(peer.published_next().await.payload, b"first");
    let used = ErrorDetail::Request {
        field: Some("request_id".to_string()),
        violation: Violation::RequestIdUsed,
    };
    for again in [publish("testing/a", "again", 0), session(Operation::Disconnect), session(Operation::Connect)] {
        let error = send(&engine.handle, id, again).await.unwrap_err();
        assert_eq!((error.code(), error.detail()), (ErrorCode::RequestInvalid, Some(&used)));
    }
    let binding = engine.binding().await;
    let error = engine.handle.reload(id, RequestOrigin::Cli, &binding).await.unwrap_err();
    assert_eq!((error.code(), error.detail()), (ErrorCode::RequestInvalid, Some(&used)));

    let reload = Uuid::new_v4();
    engine.handle.reload(reload, RequestOrigin::Cli, &binding).await.unwrap();
    let error = send(&engine.handle, reload, publish("testing/a", "again", 0)).await.unwrap_err();
    assert_eq!(error.detail(), Some(&used));
    nothing_was_sent(&engine, &mut peer).await;
    assert_eq!(receipt(&engine, id).await, Some(first), "the first outcome stands");
}

/// Whoever knows the ID learns the outcome, which program ever asked for it.
#[tokio::test]
async fn a_receipt_names_the_program_that_asked() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    let _peer = broker.serve().await;
    engine.ready("venice").await;
    for origin in [RequestOrigin::Cli, RequestOrigin::Mcp, RequestOrigin::Library] {
        let id = Uuid::new_v4();
        engine.handle.control(id, origin, publish("any/topic", "1", 0)).await.unwrap();
        assert_eq!(receipt(&engine, id).await.unwrap().origin, origin);
    }
    assert_eq!(receipt(&engine, Uuid::new_v4()).await, None, "an unknown ID");
}

#[tokio::test]
async fn a_change_to_an_unknown_profile_is_refused_and_uses_no_id_up() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let id = Uuid::new_v4();
    for (op, arguments) in [
        (Operation::Publish, json!({ "profile": "nowhere", "topic": "a", "payload": "1" })),
        (Operation::Connect, json!({ "profile": "nowhere" })),
        (Operation::Disconnect, json!({ "profile": "nowhere" })),
    ] {
        let error = send(&engine.handle, id, asked(op, arguments)).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::ProfileUnknown);
    }
    let query = asked(Operation::Status, json!({}));
    assert_eq!(send(&engine.handle, id, query).await.unwrap_err().code(), ErrorCode::RequestInvalid);
    send(&engine.handle, id, publish("testing/a", "1", 0)).await.unwrap();
    assert_eq!(peer.published_next().await.payload, b"1");
}

#[tokio::test]
async fn nothing_is_sent_when_the_request_cannot_be_recorded() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.audit_timeout = Duration::from_millis(100);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;

    let pause = engine.pause_writer().await;
    let late = Uuid::new_v4();
    let error = send(&engine.handle, late, publish("testing/a", "late", 0)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::StorageBusy);
    pause.release().await;
    // The writer was at it when time ran out, and must not leave it open.
    until_receipt(&engine, late, ControlOutcome::Rejected).await;

    rig.free.store(0, Ordering::Relaxed);
    let full = Uuid::new_v4();
    let error = send(&engine.handle, full, publish("testing/a", "full", 0)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::StorageLowSpace);
    rig.free.store(u64::MAX, Ordering::Relaxed);
    nothing_was_sent(&engine, &mut peer).await;
    assert_eq!(receipt(&engine, full).await, None);
}

#[tokio::test]
async fn a_caller_that_leaves_does_not_stop_the_record() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
    let sending =
        tokio::spawn(async move { send(&handle, id, publish("testing/lamp", "on", 1)).await });
    let message = peer.published_next().await;
    sending.abort();
    assert!(sending.await.unwrap_err().is_cancelled());
    peer.puback(message.id, 0).await;
    until_receipt(&engine, id, ControlOutcome::Acknowledged).await;
}

#[tokio::test]
async fn a_message_whose_fate_is_unclear_is_reported_so_and_never_sent_again() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let rig = Rig::new();
        let engine = rig.start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
        let sending =
            tokio::spawn(async move { send(&handle, id, publish("testing/lamp", "on", 1)).await });
        peer.published_next().await;
        drop(peer);
        let error = sending.await.unwrap().unwrap_err();
        assert_eq!(error.code(), ErrorCode::PublishUnknown);
        assert_eq!(error.detail(), Some(&ErrorDetail::Receipt { request_id: id }));
        assert_eq!(receipt(&engine, id).await.unwrap().outcome, ControlOutcome::Unknown);

        let mut peer = broker.serve().await;
        engine.ready("venice").await;
        nothing_was_sent(&engine, &mut peer).await;
    }
}

#[tokio::test]
async fn a_broker_that_never_answers_leaves_the_outcome_unknown() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.publish_timeout = Duration::from_millis(100);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let id = Uuid::new_v4();
    let error = send(&engine.handle, id, publish("testing/lamp", "on", 1)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::PublishUnknown);
    // An answer that comes later does not rewrite what the caller was told.
    let message = peer.published_next().await;
    peer.puback(message.id, 0).await;
    nothing_was_sent(&engine, &mut peer).await;
    assert_eq!(receipt(&engine, id).await.unwrap().outcome, ControlOutcome::Unknown);
}

#[tokio::test]
async fn a_restart_ends_what_was_pending_as_unknown_and_sends_nothing() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
    let sending =
        tokio::spawn(async move { send(&handle, id, publish("testing/lamp", "on", 1)).await });
    peer.published_next().await;
    // The way a crash leaves it: the writer is gone before the outcome is known.
    drop(engine);
    assert_eq!(sending.await.unwrap().unwrap_err().code(), ErrorCode::PublishUnknown);

    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let found = receipt(&engine, id).await.unwrap();
    assert_eq!(found.outcome, ControlOutcome::Unknown);
    assert!(found.finished_at.is_some());
    let error = send(&engine.handle, id, publish("testing/lamp", "on", 1)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::RequestInvalid);
    nothing_was_sent(&engine, &mut peer).await;
}

#[tokio::test]
async fn a_stop_waits_for_the_answer_and_records_it() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let (id, handle) = (Uuid::new_v4(), engine.handle.clone());
    let sending =
        tokio::spawn(async move { send(&handle, id, publish("testing/lamp", "on", 1)).await });
    let message = peer.published_next().await;
    let handle = engine.handle.clone();
    let stopping = tokio::spawn(engine.stop());
    let refused = async {
        while handle.status(&request(json!({}))).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    within("the stop to begin", refused).await;
    peer.puback(message.id, 0).await;
    assert_eq!(sending.await.unwrap().unwrap().outcome, ControlOutcome::Acknowledged);
    assert!(stopping.await.unwrap().clean);
    let engine = rig.start(&[venice(&broker)]).await;
    assert_eq!(receipt(&engine, id).await.unwrap().outcome, ControlOutcome::Acknowledged);
}

#[tokio::test]
async fn a_message_for_an_offline_profile_is_refused_and_not_kept_for_later() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.accept().await;
    let id = Uuid::new_v4();
    let error = send(&engine.handle, id, publish("testing/a", "early", 0)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::BrokerUnavailable);
    let problem = ConnectionProblem::Closed;
    assert!(matches!(error.detail(), Some(ErrorDetail::Connection { problem: found, .. }) if *found == problem));
    peer.connack(0).await;
    let wanted = peer.subscribe().await;
    peer.suback(wanted.id, &[1]).await;
    engine.ready("venice").await;
    nothing_was_sent(&engine, &mut peer).await;
    // Nothing happened, so the ID is still good.
    send(&engine.handle, id, publish("testing/a", "now", 0)).await.unwrap();
    assert_eq!(peer.published_next().await.payload, b"now");
}

#[tokio::test]
async fn a_disconnected_profile_stays_so_until_it_is_connected_again() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let done = send(&engine.handle, Uuid::new_v4(), session(Operation::Disconnect)).await.unwrap();
    assert_eq!((done.outcome, done.topic), (ControlOutcome::Disconnected, None));
    let connection = engine.connection("venice").await;
    assert_eq!(connection.state, ConnectionState::Disabled);
    assert_eq!((connection.generation, connection.last_error), (None, None));
    assert_eq!(peer.next().await, Sent::Disconnect);
    assert!(!engine.status().await.ready);
    // Longer than the longest delay between attempts.
    assert!(tokio::time::timeout(Duration::from_millis(100), broker.hang_up()).await.is_err());
    // Asking twice is harmless.
    send(&engine.handle, Uuid::new_v4(), session(Operation::Disconnect)).await.unwrap();

    let done = send(&engine.handle, Uuid::new_v4(), session(Operation::Connect)).await.unwrap();
    assert_eq!(done.outcome, ControlOutcome::SessionRequested);
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let gaps = engine.until_gaps("venice", GapReason::Disabled, 1).await;
    assert_eq!(gaps.len(), 1);
    // A profile that is connected stays as it is.
    send(&engine.handle, Uuid::new_v4(), session(Operation::Connect)).await.unwrap();
    assert!(peer.is_quiet().await);
}

#[tokio::test]
async fn a_change_of_session_ends_the_wait_between_attempts() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    // Only a command can end this wait within the time limit of the test.
    rig.options.tuning.backoff = Duration::from_secs(60);
    rig.options.tuning.backoff_max = Duration::from_secs(60);
    let engine = rig.start(&[venice(&broker)]).await;
    broker.hang_up().await;
    let waiting = |connection: &observed_mqtt::model::Connection| connection.state == ConnectionState::Backoff;
    engine.until("venice", waiting).await;
    send(&engine.handle, Uuid::new_v4(), session(Operation::Disconnect)).await.unwrap();
    assert_eq!(engine.connection("venice").await.state, ConnectionState::Disabled);
    send(&engine.handle, Uuid::new_v4(), session(Operation::Connect)).await.unwrap();
    broker.hang_up().await;
    engine.until("venice", waiting).await;
    send(&engine.handle, Uuid::new_v4(), session(Operation::Connect)).await.unwrap();
    let _peer = broker.serve().await;
    engine.ready("venice").await;
}

#[tokio::test]
async fn a_disconnect_while_connecting_abandons_the_attempt() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.accept().await;
    send(&engine.handle, Uuid::new_v4(), session(Operation::Disconnect)).await.unwrap();
    assert_eq!(peer.next().await, Sent::Nothing);
    assert_eq!(engine.connection("venice").await.state, ConnectionState::Disabled);
    assert!(engine.stop().await.clean);
}

#[tokio::test]
async fn too_many_changes_at_once_are_turned_away() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let mut sending = Vec::new();
    let mut messages = Vec::new();
    for _ in 0..4 {
        let handle = engine.handle.clone();
        sending.push(tokio::spawn(async move {
            send(&handle, Uuid::new_v4(), publish("testing/a", "1", 1)).await
        }));
        messages.push(peer.published_next().await);
    }
    let error = send(&engine.handle, Uuid::new_v4(), publish("testing/a", "5", 0)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::DaemonBusy);
    for message in messages {
        peer.puback(message.id, 0).await;
    }
    for sending in sending {
        assert_eq!(sending.await.unwrap().unwrap().outcome, ControlOutcome::Acknowledged);
    }
    nothing_was_sent(&engine, &mut peer).await;
}

#[tokio::test]
async fn the_record_holds_neither_a_payload_nor_a_path() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    send(&engine.handle, Uuid::new_v4(), publish("testing/a", "private words", 0)).await.unwrap();
    peer.published_next().await;
    std::fs::write(rig.dir.path().join("mqtt.toml"), "private words").unwrap();
    let binding = engine.binding().await;
    engine.handle.reload(Uuid::new_v4(), RequestOrigin::Cli, &binding).await.unwrap_err();
    let mut db = engine.raw().await;
    let rows = sqlx::query("SELECT * FROM control_log").fetch_all(&mut db).await.unwrap();
    assert_eq!(rows.len(), 2);
    let folder = rig.dir.path().display().to_string();
    for row in &rows {
        for column in row.columns() {
            if row.try_get_raw(column.ordinal()).unwrap().is_null() {
                continue;
            }
            let text = row
                .try_get::<String, _>(column.ordinal())
                .or_else(|_| row.try_get::<i64, _>(column.ordinal()).map(|number| number.to_string()))
                .unwrap();
            for secret in ["private words", &folder] {
                assert!(!text.contains(secret), "{} holds a secret", column.name());
            }
        }
    }
}
