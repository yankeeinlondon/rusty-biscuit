//! Reaching a broker: transports, certificates, credentials, and versions.

use std::net::{Ipv6Addr, TcpListener};

use observed_mqtt::error::{ConnectionProblem, ErrorDetail};
use observed_mqtt::model::{Connection, ConnectionState, GapReason};
use observed_mqtt::{Error, ErrorCode};

use crate::broker::{Authority, Broker, Connect, Publish, Sent, qos0, qos1, within};
use crate::rig::{Rig, payloads, profile, venice};

fn problem(connection: &Connection) -> Option<ConnectionProblem> {
    match connection.last_error.as_ref().and_then(Error::detail) {
        Some(ErrorDetail::Connection { problem, .. }) => Some(*problem),
        _ => None,
    }
}

fn reason_code(connection: &Connection) -> Option<u8> {
    match connection.last_error.as_ref().and_then(Error::detail) {
        Some(ErrorDetail::Broker { reason_code, .. }) => Some(*reason_code),
        _ => None,
    }
}

/// Verified TLS, an exact WebSocket path, credentials, and stored bytes for
/// every combination of transport and protocol version.
async fn collects_over(scheme: &'static str) {
    for protocol in ["3.1.1", "5"] {
        let rig = Rig::new();
        let encrypted = matches!(scheme, "mqtts" | "wss");
        let authority = encrypted.then(|| Authority::issuing("127.0.0.1"));
        let mut extra = "username = 'historian'\npassword_file = 'password'\n".to_string();
        match &authority {
            Some(authority) => {
                std::fs::write(rig.dir.path().join("ca.pem"), &authority.ca_pem).unwrap();
                extra += "ca_file = 'ca.pem'\n";
            }
            None => extra += "allow_plaintext = true\n",
        }
        std::fs::write(rig.dir.path().join("password"), "s3cret \n").unwrap();
        let broker = Broker::at(([127, 0, 0, 1], 0).into(), scheme, authority).await;
        let table = profile("venice", &broker.url(), protocol, &[("#", 1)]) + &extra;
        let engine = rig.start(&[table]).await;

        let mut peer = broker.serve().await;
        assert_eq!(peer.path.as_deref(), scheme.starts_with("ws").then_some("/some//path"));
        assert_eq!(peer.connect, Connect {
            client_id: "rb-venice".to_string(),
            username: Some("historian".to_string()),
            password: Some("s3cret ".to_string()),
            clean: true,
            keep_alive: 30,
        });
        engine.ready("venice").await;
        let large = vec![b'x'; 200_000];
        peer.publish(qos1(7, "home/large", &large)).await;
        assert_eq!(peer.next().await, Sent::Puback(7), "{scheme} {protocol}");
        let stored = engine.stored("venice", 1).await;
        assert_eq!(stored[0].payload.bytes, 200_000);
        assert!(engine.stop().await.clean);
    }
}

#[tokio::test]
async fn both_versions_collect_over_tcp() {
    collects_over("mqtt").await;
}

#[tokio::test]
async fn both_versions_collect_over_tls() {
    collects_over("mqtts").await;
}

#[tokio::test]
async fn both_versions_collect_over_websockets() {
    collects_over("ws").await;
}

#[tokio::test]
async fn both_versions_collect_over_secure_websockets() {
    collects_over("wss").await;
}

/// Both clients would otherwise join an IPv6 address and a port ambiguously.
#[tokio::test]
async fn an_ipv6_address_is_reachable() {
    if TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).is_err() {
        eprintln!("skipped: this host has no IPv6 loopback");
        return;
    }
    for (scheme, protocol) in [("mqtt", "3.1.1"), ("ws", "5")] {
        let broker = Broker::at((Ipv6Addr::LOCALHOST, 0).into(), scheme, None).await;
        let engine = Rig::new();
        let running = engine.start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        let _peer = broker.serve().await;
        running.ready("venice").await;
    }
}

#[tokio::test]
async fn an_untrusted_certificate_and_a_wrong_name_are_refused_and_told_apart() {
    for scheme in ["mqtts", "wss"] {
        for protocol in ["3.1.1", "5"] {
            for (issued_for, trusted, expected) in [
                ("127.0.0.1", false, ConnectionProblem::CertificateUntrusted),
                ("other.example.com", true, ConnectionProblem::CertificateName),
            ] {
                let rig = Rig::new();
                let authority = Authority::issuing(issued_for);
                let ca = if trusted {
                    authority.ca_pem.clone()
                } else {
                    Authority::issuing(issued_for).ca_pem
                };
                std::fs::write(rig.dir.path().join("ca.pem"), ca).unwrap();
                let broker = Broker::at(([127, 0, 0, 1], 0).into(), scheme, Some(authority)).await;
                let table = profile("venice", &broker.url(), protocol, &[("#", 1)]) + "ca_file = 'ca.pem'\n";
                let engine = rig.start(&[table]).await;
                broker.fail_handshake().await;
                let connection = engine.until("venice", |found| found.last_error.is_some()).await;
                assert_eq!(problem(&connection), Some(expected), "{scheme} {protocol}");
                assert_eq!(connection.last_error.unwrap().code(), ErrorCode::BrokerUnavailable);
                assert_eq!(connection.generation, None);
            }
        }
    }
}

/// A usable certificate is checked before anything starts, not on the first
/// connection.
#[tokio::test]
async fn an_unusable_certificate_file_stops_the_start() {
    let rig = Rig::new();
    std::fs::write(rig.dir.path().join("ca.pem"), "not a certificate").unwrap();
    let table = profile("venice", "mqtts://127.0.0.1:1", "5", &[("#", 1)]) + "ca_file = 'ca.pem'\n";
    let config = rig.config(&[table]);
    let error = observed_mqtt::engine::Engine::start(config).await.err().unwrap();
    assert_eq!(error.code(), ErrorCode::ConfigInvalid);
    assert!(error.message().contains("profiles.venice.ca_file"), "{}", error.message());
    assert!(!rig.dir.path().join("data").exists());
}

#[tokio::test]
async fn a_refusal_is_reported_by_its_code_and_never_by_the_brokers_words() {
    for (protocol, code) in [("3.1.1", 5), ("5", 0x87)] {
        let broker = Broker::new().await;
        let engine = Rig::new().start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        broker.accept().await.connack(code).await;
        let connection = engine.until("venice", |found| found.last_error.is_some()).await;
        assert_eq!(reason_code(&connection), Some(code));
        assert_eq!(connection.last_error.unwrap().code(), ErrorCode::BrokerRejected);
    }

    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "ws", None).await;
    let engine = Rig::new().start(&[venice(&broker)]).await;
    broker.refuse_websocket(404).await;
    let error = engine.until("venice", |found| found.last_error.is_some()).await.last_error.unwrap();
    let Some(ErrorDetail::Connection { problem, http_status, .. }) = error.detail() else {
        panic!("{error:?}")
    };
    assert_eq!((*problem, *http_status), (ConnectionProblem::WebsocketRejected, Some(404)));
    assert!(!serde_json::to_string(&error).unwrap().contains("private"));
}

#[tokio::test]
async fn a_broker_that_is_offline_at_first_is_collected_once_it_answers() {
    let reserved = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reserved.local_addr().unwrap();
    drop(reserved);
    let rig = Rig::new();
    let engine = rig.start(&[profile("venice", &format!("mqtt://{address}"), "5", &[("#", 1)])]).await;
    let offline = engine.until("venice", |found| found.reconnects > 0).await;
    assert_eq!(problem(&offline), Some(ConnectionProblem::Refused));
    assert!(!engine.status().await.ready);

    let broker = Broker::at(address, "mqtt", None).await;
    broker.hang_up().await;
    let mut peer = broker.serve().await;
    let online = engine.ready("venice").await;
    assert_eq!(online.last_error, None);
    assert!(engine.status().await.ready);
    peer.publish(qos0("home/a", b"1")).await;
    assert_eq!(payloads(&engine.stored("venice", 1).await), ["1"]);
}

/// A server that accepts the connection and then says nothing.
#[tokio::test]
async fn a_silent_broker_is_given_up_on() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let mut rig = Rig::new();
        rig.options.tuning.connect_timeout = std::time::Duration::from_millis(500);
        let engine = rig.start(&[profile("venice", &broker.url(), protocol, &[("#", 1)])]).await;
        let mut peer = broker.accept().await;
        let connection = engine.until("venice", |found| found.last_error.is_some()).await;
        assert_eq!(problem(&connection), Some(ConnectionProblem::Timeout));
        assert_eq!(peer.next().await, Sent::Nothing);
    }
}

#[tokio::test]
async fn version_5_metadata_survives_unchanged() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[profile("venice", &broker.url(), "5", &[("#", 1)])]).await;
    let mut peer = broker.serve().await;
    #[rustfmt::skip]
    let properties = [
        0x01, 1,
        0x02, 0, 0, 0, 60,
        0x03, 0, 4, b't', b'e', b'x', b't',
        0x08, 0, 3, b'r', b'/', b't',
        0x09, 0, 2, 0xFF, 0x00,
        0x0B, 7,
        0x26, 0, 1, b'k', 0, 1, b'1',
        0x26, 0, 1, b'k', 0, 1, b'2',
    ];
    peer.publish(Publish { properties: &properties, ..qos0("home/a", b"") }).await;
    peer.publish(qos0("home/b", b"")).await;
    let stored = engine.stored("venice", 2).await;
    assert_eq!(
        serde_json::to_value(&stored[0].properties).unwrap(),
        serde_json::json!({
            "payload_is_utf8": true,
            "expiry_seconds": 60,
            "content_type": "text",
            "response_topic": "r/t",
            "correlation_data_b64": "/wA=",
            "subscription_ids": [7],
            "user_properties": [{ "name": "k", "value": "1" }, { "name": "k", "value": "2" }],
        })
    );
    assert_eq!(stored[1].properties, None);
}

/// An alias replaces the topic for the rest of its connection, and means
/// nothing on the next one.
#[tokio::test]
async fn a_topic_alias_lasts_for_one_connection() {
    let broker = Broker::new().await;
    let engine = Rig::new().start(&[profile("venice", &broker.url(), "5", &[("#", 1)])]).await;
    let mut peer = broker.serve().await;
    let alias = [0x23, 0, 1];
    peer.publish(Publish { properties: &alias, ..qos0("home/a", b"1") }).await;
    peer.publish(Publish { properties: &alias, ..qos0("", b"2") }).await;
    let stored = engine.stored("venice", 2).await;
    assert_eq!(payloads(&stored), ["1", "2"]);
    assert!(stored.iter().all(|message| message.topic.as_str() == "home/a"));

    drop(peer);
    let mut peer = broker.serve().await;
    engine.until("venice", |found| found.state == ConnectionState::Ready && found.reconnects == 1).await;
    peer.publish(Publish { properties: &alias, ..qos0("", b"3") }).await;
    let gaps = engine.until_gaps("venice", GapReason::Malformed, 1).await;
    assert!(gaps[0].uncertain);
    let _peer = within("a new connection", broker.serve()).await;
    engine.ready("venice").await;
    assert_eq!(engine.status().await.queue.messages, 0);
}
