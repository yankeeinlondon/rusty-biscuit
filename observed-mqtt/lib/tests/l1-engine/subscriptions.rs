//! What a broker grants, and how one profile's trouble stays its own.

use std::time::Duration;

use observed_mqtt::ErrorCode;
use observed_mqtt::error::{ConnectionProblem, ErrorDetail};
use observed_mqtt::model::{ConnectionState, Coverage, GapReason, Grant};
use observed_mqtt::profile::Qos;
use serde_json::json;

use crate::broker::{Broker, Sent, qos0};
use crate::rig::{Rig, payloads, profile, request, venice};

const REFUSED: u8 = 0x80;

fn granted(qos: Qos) -> Grant {
    Grant::Granted { qos }
}

#[tokio::test]
async fn a_refused_filter_degrades_the_profile_while_accepted_ones_collect() {
    let broker = Broker::new().await;
    let table = profile("venice", &broker.url(), "3.1.1", &[("#", 1), ("zigbee2mqtt/#", 1)]);
    let engine = Rig::new().start(&[table]).await;
    let mut peer = broker.granting(|filter| if filter == "#" { REFUSED } else { 1 }).await;

    let connection = engine.until("venice", |found| found.state == ConnectionState::Degraded).await;
    let grants: Vec<Grant> = connection.filters.iter().map(|filter| filter.grant).collect();
    assert_eq!(grants, [Grant::Refused { reason_code: REFUSED }, granted(Qos::AtLeastOnce)]);
    let error = connection.last_error.unwrap();
    assert_eq!(error.code(), ErrorCode::BrokerRejected);
    assert!(!engine.status().await.ready);

    peer.publish(qos0("zigbee2mqtt/a", b"1")).await;
    assert_eq!(payloads(&engine.stored_below("venice", "zigbee2mqtt/#", 1).await), ["1"]);
    let refused = engine.watch(json!({ "profile": "venice", "filter": "home/a" })).await.unwrap_err();
    assert_eq!(refused.code(), ErrorCode::WatchUncovered);
}

#[tokio::test]
async fn a_connection_without_an_accepted_subscription_is_never_ready() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let table = profile("venice", &broker.url(), protocol, &[("a/#", 1), ("b/#", 0)]);
        let engine = Rig::new().start(&[table]).await;
        let mut peer = broker.accept().await;
        peer.connack(0).await;
        let wanted = peer.subscribe().await;
        assert_eq!(wanted.filters, [("a/#".to_string(), 1), ("b/#".to_string(), 0)]);
        // Connected, and still waiting for an answer.
        let waiting = engine.connection("venice").await;
        assert_ne!(waiting.state, ConnectionState::Ready);
        assert!(!engine.status().await.ready);
        peer.suback(wanted.id, &[REFUSED, REFUSED]).await;
        let connection = engine.until("venice", |found| found.last_error.is_some()).await;
        assert_eq!(connection.state, ConnectionState::Degraded);
        assert!(!engine.status().await.ready);
    }
}

#[tokio::test]
async fn a_lower_grant_is_kept_but_is_not_full_service() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    let mut peer = broker.granting(|_| 0).await;
    let connection = engine.until("venice", |found| found.state == ConnectionState::Degraded).await;
    assert_eq!(connection.filters[0].grant, granted(Qos::AtMostOnce));
    peer.publish(qos0("home/a", b"1")).await;
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["1"]);
    assert_eq!(engine.gaps("venice", GapReason::SubscriptionRefused).await.len(), 1);
}

#[tokio::test]
async fn only_the_refused_filters_are_asked_for_again() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.refused_retry = Duration::from_millis(50);
    let table = profile("venice", &broker.url(), "5", &[("home/#", 1), ("garden/#", 1)]);
    let engine = rig.start(&[table]).await;
    let mut peer = broker.granting(|filter| if filter == "home/#" { 1 } else { 0x87 }).await;
    engine.until("venice", |found| found.state == ConnectionState::Degraded).await;

    let again = peer.subscribe().await;
    assert_eq!(again.filters, [("garden/#".to_string(), 1)]);
    peer.suback(again.id, &[1]).await;
    let connection = engine.ready("venice").await;
    assert_eq!((connection.last_error, connection.reconnects), (None, 0));
}

#[tokio::test]
async fn an_unanswered_subscription_ends_in_a_new_connection() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.subscribe_timeout = Duration::from_millis(50);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.accept().await;
    peer.connack(0).await;
    peer.subscribe().await;
    assert_eq!(peer.next().await, Sent::Nothing);
    let connection = engine.until("venice", |found| found.last_error.is_some()).await;
    let error = connection.last_error.unwrap();
    assert!(
        matches!(
            error.detail(),
            Some(ErrorDetail::Connection { problem: ConnectionProblem::SubscribeTimeout, .. })
        ),
        "{error:?}"
    );
    let _peer = broker.serve().await;
    engine.ready("venice").await;
}

/// Two brokers with the same topic and different bytes, one of which fails.
#[tokio::test]
async fn trouble_with_one_broker_leaves_the_other_profile_untouched() {
    let (first, second) = (Broker::new().await, Broker::new().await);
    let rig = Rig::new();
    let tables = [venice(&first), profile("london", &second.url(), "5", &[("#", 1)])];
    let engine = rig.start(&tables).await;
    let (mut left, mut right) = (first.serve().await, second.serve().await);
    engine.ready("venice").await;
    engine.ready("london").await;
    left.publish(qos0("home/a", b"venice")).await;
    right.publish(qos0("home/a", b"london")).await;
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["venice"]);
    assert_eq!(payloads(&engine.stored("london", 1).await), ["london"]);

    drop((left, first));
    engine.until("venice", |found| found.reconnects > 0).await;
    right.publish(qos0("home/a", b"still here")).await;
    assert_eq!(payloads(&engine.stored("london", 2).await), ["london", "still here"]);
    let london = engine.connection("london").await;
    assert_eq!((london.state, london.reconnects), (ConnectionState::Ready, 0));
    assert!(engine.gaps("london", GapReason::TransportOutage).await.is_empty());
    assert_eq!(engine.gaps("venice", GapReason::TransportOutage).await.len(), 1);

    // Both histories survive a restart, still apart.
    assert!(engine.stop().await.clean);
    let engine = rig.start(&tables).await;
    let query = json!({ "profile": "venice", "topic": "home/a" });
    let history = engine.handle.history(&request(query)).await.unwrap().data;
    assert_eq!(payloads(&history.items), ["venice"]);
    assert_eq!(history.coverage, Coverage::Partial);
}

/// A broker drops the older of two clients that share an ID.
#[tokio::test]
async fn being_replaced_by_the_same_client_id_reconnects_with_growing_delays() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let engine = Rig::new().start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        for replaced in 0..3 {
            let peer = broker.serve().await;
            engine
                .until("venice", |found| {
                    found.state == ConnectionState::Ready && found.reconnects == replaced
                })
                .await;
            peer.disconnect(0x8E).await;
            let connection = engine.until("venice", |found| found.reconnects > replaced).await;
            // By now it may already be connecting again; the error remains.
            let error = connection.last_error.unwrap();
            let told = match error.detail() {
                Some(ErrorDetail::Broker { reason_code: 0x8E, .. }) => protocol == "5",
                Some(ErrorDetail::Connection { problem: ConnectionProblem::Closed, .. }) => {
                    protocol == "3.1.1"
                }
                _ => false,
            };
            assert!(told, "{error:?}");
        }
        let _peer = broker.serve().await;
        assert_eq!(engine.until_gaps("venice", GapReason::TransportOutage, 3).await.len(), 3);
    }
}
