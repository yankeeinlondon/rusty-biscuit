//! One trial of a broker: how far it gets, and what it leaves behind.

use std::net::{Ipv6Addr, TcpListener};
use std::path::Path;
use std::time::Duration;

use observed_mqtt::engine::{TRIAL_LIMIT, probe};
use observed_mqtt::error::ConnectionProblem;
use observed_mqtt::helper::PROBE_DEADLINE;
use observed_mqtt::model::Grant;
use observed_mqtt::probe::{ProbeLogin, ProbeReason, ProbeReply, ProbeRequest, ProbeStage};
use observed_mqtt::profile::{Protocol, Subscription, TlsFiles};
use observed_mqtt::ErrorCode;
use serde_json::json;
use tokio::task::JoinHandle;

use crate::broker::{Authority, Broker, Connect, LIMIT, Peer, Sent, qos0, qos1, within};
use crate::private_temp::private_temp;

const VERSIONS: [Protocol; 2] = [Protocol::V311, Protocol::V5];
/// For trials that end only because nobody answers.
const IMPATIENT: Duration = Duration::from_millis(300);

fn request(url: &str, protocol: Protocol) -> ProbeRequest {
    let subscription = |filter: &str, qos: u8| -> Subscription {
        serde_json::from_value(json!({ "filter": filter, "qos": qos })).unwrap()
    };
    ProbeRequest {
        url: url.parse().unwrap(),
        protocol,
        client_id: "observed-mqtt-trial-0123456789abcdef0123456789abcdef".parse().unwrap(),
        subscriptions: vec![subscription("home/#", 1), subscription("$SYS/#", 0), subscription("+/x", 1)],
        tls: TlsFiles { ca: None, client: None },
        login: None,
    }
}

fn login(username: &str, password: Option<&str>) -> Option<ProbeLogin> {
    let login = json!({ "username": username, "password": password });
    Some(match password {
        Some(_) => serde_json::from_value(login).unwrap(),
        None => ProbeLogin { username: username.to_string(), password: None },
    })
}

fn trust(request: &mut ProbeRequest, directory: &Path, ca_pem: &str) {
    let file = directory.join("ca.pem");
    std::fs::write(&file, ca_pem).unwrap();
    request.tls.ca = Some(file);
}

fn start(request: ProbeRequest, limit: Duration) -> JoinHandle<ProbeReply> {
    tokio::spawn(async move { probe(request, limit).await.unwrap() })
}

async fn reply(trial: JoinHandle<ProbeReply>) -> ProbeReply {
    within("the end of the trial", trial).await.unwrap()
}

fn ended(stage: ProbeStage, problem: ConnectionProblem) -> ProbeReply {
    ProbeReply::Ended { stage, reason: ProbeReason::Connection { problem, http_status: None } }
}

fn granted(qos: i64) -> Grant {
    Grant::Granted { qos: qos.try_into().unwrap() }
}

#[test]
fn a_trial_ends_before_the_program_that_asked_gives_up() {
    assert!(TRIAL_LIMIT < PROBE_DEADLINE);
}

/// Deliveries that come before the answer are neither acknowledged nor
/// reported, and the session leaves nothing on the broker.
#[tokio::test]
async fn each_transport_and_version_connects_subscribes_and_leaves() {
    for scheme in ["mqtt", "mqtts", "ws", "wss"] {
        for protocol in VERSIONS {
            let directory = private_temp();
            let authority = matches!(scheme, "mqtts" | "wss").then(|| Authority::issuing("127.0.0.1"));
            let ca = authority.as_ref().map(|authority| authority.ca_pem.clone());
            let broker = Broker::at(([127, 0, 0, 1], 0).into(), scheme, authority).await;
            let mut wanted = request(&broker.url(), protocol);
            wanted.login = login("historian", Some("s3cret "));
            if let Some(ca) = ca {
                trust(&mut wanted, directory.path(), &ca);
            }
            let trial = start(wanted, LIMIT);

            let mut peer = broker.accept().await;
            assert_eq!(peer.path.as_deref(), scheme.starts_with("ws").then_some("/some//path"));
            assert_eq!(peer.connect.client_id, "observed-mqtt-trial-0123456789abcdef0123456789abcdef");
            assert_eq!(peer.connect.username.as_deref(), Some("historian"));
            assert_eq!(peer.connect.password.as_deref(), Some("s3cret "));
            assert!(peer.connect.clean);
            assert_eq!(peer.session_expiry, 0);
            peer.connack(0).await;
            let subscribe = peer.subscribe().await;
            let filters = [("home/#", 1), ("$SYS/#", 0), ("+/x", 1)];
            assert_eq!(subscribe.filters, filters.map(|(filter, qos)| (filter.to_string(), qos)));
            peer.publish(qos0("home/a", b"early")).await;
            peer.publish(qos1(9, "home/b", b"early")).await;
            peer.suback(subscribe.id, &[1, 0, 0]).await;

            assert_eq!(peer.next().await, Sent::Disconnect, "{scheme} {protocol:?}");
            let grants = vec![granted(1), granted(0), granted(0)];
            assert_eq!(reply(trial).await, ProbeReply::Subscribed { grants }, "{scheme} {protocol:?}");
            assert!(broker.is_quiet().await);
        }
    }
}

#[tokio::test]
async fn an_ipv6_address_works_with_every_transport() {
    if TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).is_err() {
        eprintln!("skipped: this host has no IPv6 loopback");
        return;
    }
    for scheme in ["mqtt", "mqtts", "ws", "wss"] {
        let directory = private_temp();
        let authority = matches!(scheme, "mqtts" | "wss").then(|| Authority::issuing("::1"));
        let ca = authority.as_ref().map(|authority| authority.ca_pem.clone());
        let broker = Broker::at((Ipv6Addr::LOCALHOST, 0).into(), scheme, authority).await;
        let mut wanted = request(&broker.url(), Protocol::V5);
        if let Some(ca) = ca {
            trust(&mut wanted, directory.path(), &ca);
        }
        let trial = start(wanted, LIMIT);
        let _peer = broker.serve().await;
        assert!(reply(trial).await.is_success(), "{scheme}");
    }
}

#[tokio::test]
async fn a_name_can_be_sent_without_a_password() {
    for protocol in VERSIONS {
        for (given, username) in [(login("historian", None), Some("historian")), (None, None)] {
            let broker = Broker::new().await;
            let mut wanted = request(&broker.url(), protocol);
            wanted.login = given;
            let trial = start(wanted, LIMIT);
            let peer = broker.serve().await;
            let Connect { username: sent, password, .. } = &peer.connect;
            assert_eq!((sent.as_deref(), password.as_deref()), (username, None), "{protocol:?}");
            assert!(reply(trial).await.is_success());
        }
    }
}

/// Refused logins, refused addresses, and unknown versions all come this way.
#[tokio::test]
async fn a_refused_greeting_reports_the_brokers_code_and_is_not_repeated() {
    for (protocol, codes) in [(Protocol::V311, [1, 4, 5]), (Protocol::V5, [0x84, 0x86, 0x87])] {
        for reason_code in codes {
            let broker = Broker::new().await;
            let trial = start(request(&broker.url(), protocol), LIMIT);
            broker.accept().await.connack(reason_code).await;
            let reason = ProbeReason::Rejected { reason_code };
            let expected = ProbeReply::Ended { stage: ProbeStage::Greeting, reason };
            assert_eq!(reply(trial).await, expected, "{protocol:?}");
            assert!(broker.is_quiet().await, "it connected again");
        }
    }
}

/// Such a broker answers in the only format it knows.
#[tokio::test]
async fn an_old_broker_that_refuses_mqtt_5_is_understood() {
    let broker = Broker::new().await;
    let trial = start(request(&broker.url(), Protocol::V5), LIMIT);
    broker.accept().await.raw(&[0x20, 2, 0, 1]).await;
    let reason = ProbeReason::Rejected { reason_code: 0x84 };
    assert_eq!(reply(trial).await, ProbeReply::Ended { stage: ProbeStage::Greeting, reason });
}

#[tokio::test]
async fn refused_filters_are_reported_in_the_order_of_the_request() {
    for (protocol, code) in [(Protocol::V311, 0x80), (Protocol::V5, 0x87)] {
        let broker = Broker::new().await;
        let trial = start(request(&broker.url(), protocol), LIMIT);
        let _peer = broker.granting(|filter| if filter == "$SYS/#" { code } else { 1 }).await;
        let ProbeReply::Subscribed { grants } = reply(trial).await else { panic!("no grants") };
        assert_eq!((&grants[0], &grants[2]), (&granted(1), &granted(1)));
        assert_eq!(grants[1], Grant::Refused { reason_code: code });
    }
}

#[tokio::test]
async fn a_closed_connection_is_reported_with_the_stage_it_ended_at() {
    for protocol in VERSIONS {
        let broker = Broker::new().await;
        let trial = start(request(&broker.url(), protocol), LIMIT);
        drop(broker.accept().await);
        assert_eq!(reply(trial).await, ended(ProbeStage::Greeting, ConnectionProblem::Closed));
        assert!(broker.is_quiet().await, "it connected again");

        let trial = start(request(&broker.url(), protocol), LIMIT);
        let mut peer = broker.accept().await;
        peer.connack(0).await;
        peer.subscribe().await;
        drop(peer);
        assert_eq!(reply(trial).await, ended(ProbeStage::Subscribe, ConnectionProblem::Closed));
        assert!(broker.is_quiet().await, "it connected again");
    }
}

#[tokio::test]
async fn silence_is_reported_with_the_stage_it_began_at() {
    // Nothing accepts these, so the operating system does all there is.
    for (scheme, stage) in [("mqtts", ProbeStage::Tls), ("ws", ProbeStage::Websocket)] {
        let broker = Broker::at(([127, 0, 0, 1], 0).into(), scheme, None).await;
        let trial = start(request(&broker.url(), Protocol::V5), IMPATIENT);
        assert_eq!(reply(trial).await, ended(stage, ConnectionProblem::Timeout));
    }
    for protocol in VERSIONS {
        let broker = Broker::new().await;
        let trial = start(request(&broker.url(), protocol), IMPATIENT);
        let _peer = broker.accept().await;
        assert_eq!(reply(trial).await, ended(ProbeStage::Greeting, ConnectionProblem::Timeout));

        let trial = start(request(&broker.url(), protocol), IMPATIENT);
        let mut peer: Peer = broker.accept().await;
        peer.connack(0).await;
        assert_eq!(reply(trial).await, ended(ProbeStage::Subscribe, ConnectionProblem::SubscribeTimeout));
    }
}

#[tokio::test]
async fn a_closed_port_is_reported_as_refused() {
    // There is no test for a name that does not exist: some networks answer
    // every name, and the attempt would then reach somebody's broker.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let refused = request(&format!("mqtt://127.0.0.1:{port}"), Protocol::V5);
    assert_eq!(reply(start(refused, LIMIT)).await, ended(ProbeStage::Connect, ConnectionProblem::Refused));
}

#[tokio::test]
async fn a_failed_certificate_check_is_final() {
    for scheme in ["mqtts", "wss"] {
        for (issued_for, trusted, expected) in [
            ("127.0.0.1", false, ConnectionProblem::CertificateUntrusted),
            ("other.example.com", true, ConnectionProblem::CertificateName),
        ] {
            let directory = private_temp();
            let authority = Authority::issuing(issued_for);
            let ca = if trusted { authority.ca_pem.clone() } else { Authority::issuing(issued_for).ca_pem };
            let broker = Broker::at(([127, 0, 0, 1], 0).into(), scheme, Some(authority)).await;
            let mut wanted = request(&broker.url(), Protocol::V311);
            wanted.login = login("historian", Some("s3cret"));
            trust(&mut wanted, directory.path(), &ca);
            let trial = start(wanted, LIMIT);
            broker.fail_handshake().await;
            assert_eq!(reply(trial).await, ended(ProbeStage::Tls, expected), "{scheme}");
            assert!(broker.is_quiet().await, "it connected again");
        }
    }
}

/// Anything else could come from someone who wants the next attempt to be
/// unencrypted.
#[tokio::test]
async fn only_an_http_answer_proves_that_a_server_does_not_speak_tls() {
    let http = b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n".as_slice();
    for (answer, not_tls) in [
        (http, true),
        (b"HTTP/1.0 400 Bad Request\n", true),
        (b"HTTP/1.1 4", false),
        (b"SSH-2.0-OpenSSH_9.6\r\n", false),
        (&[0x20, 2, 0, 1], false),
        (b"", false),
    ] {
        let broker = Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", None).await;
        let trial = start(request(&broker.url(), Protocol::V5), LIMIT);
        drop(broker.answer_with(answer).await);
        let ProbeReply::Ended { stage, reason } = reply(trial).await else { panic!("it connected") };
        assert_eq!(stage, ProbeStage::Tls);
        // Closing with unread bytes can reset the connection before the
        // answer is read, which is no proof either.
        let reset = matches!(reason, ProbeReason::Connection { .. });
        assert!((reason == ProbeReason::NotTls {}) == not_tls || (not_tls && reset), "{answer:?}: {reason:?}");
    }
    // On a connection that stays open nothing gets lost.
    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", None).await;
    let trial = start(request(&broker.url(), Protocol::V5), LIMIT);
    let _open = broker.answer_with(http).await;
    let expected = ProbeReply::Ended { stage: ProbeStage::Tls, reason: ProbeReason::NotTls {} };
    assert_eq!(reply(trial).await, expected);
}

#[tokio::test]
async fn a_refused_websocket_reports_its_status() {
    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "ws", None).await;
    let trial = start(request(&broker.url(), Protocol::V5), LIMIT);
    broker.refuse_websocket(403).await;
    let problem = ConnectionProblem::WebsocketRejected;
    let reason = ProbeReason::Connection { problem, http_status: Some(403) };
    assert_eq!(reply(trial).await, ProbeReply::Ended { stage: ProbeStage::Websocket, reason });
}

/// Such a server talks something else over its WebSockets.
#[tokio::test]
async fn a_websocket_that_is_not_for_mqtt_is_refused() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    let trial = start(request(&url, Protocol::V5), LIMIT);
    let stream = within("a connection", listener.accept()).await.unwrap().0;
    let _open = async_tungstenite::tokio::accept_async(stream).await;
    let expected = ended(ProbeStage::Websocket, ConnectionProblem::WebsocketRejected);
    assert_eq!(reply(trial).await, expected);
}

#[tokio::test]
async fn an_answer_that_is_not_mqtt_is_a_protocol_problem() {
    for protocol in VERSIONS {
        let broker = Broker::new().await;
        let trial = start(request(&broker.url(), protocol), LIMIT);
        let mut peer = broker.accept().await;
        // A length that never ends.
        peer.raw(&[0x20, 0xff, 0xff, 0xff, 0xff, 0xff]).await;
        assert_eq!(reply(trial).await, ended(ProbeStage::Greeting, ConnectionProblem::Protocol));

        // Too few answers, and an answer to another request.
        for (offset, codes) in [(0, &[1, 1][..]), (1, &[1, 1, 1])] {
            let trial = start(request(&broker.url(), protocol), LIMIT);
            let mut peer = broker.accept().await;
            peer.connack(0).await;
            let subscribe = peer.subscribe().await;
            peer.suback(subscribe.id + offset, codes).await;
            let expected = ended(ProbeStage::Subscribe, ConnectionProblem::Protocol);
            assert_eq!(reply(trial).await, expected, "{protocol:?} {codes:?}");
        }
    }
}

#[tokio::test]
async fn a_trial_that_is_dropped_hangs_up() {
    let broker = Broker::new().await;
    let trial = start(request(&broker.url(), Protocol::V5), LIMIT);
    let mut peer = broker.accept().await;
    trial.abort();
    assert_eq!(peer.next().await, Sent::Nothing);
    assert!(broker.is_quiet().await);
}

#[tokio::test]
async fn an_unusable_certificate_file_is_not_the_brokers_fault() {
    let directory = private_temp();
    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", None).await;
    let mut wanted = request(&broker.url(), Protocol::V5);
    trust(&mut wanted, directory.path(), "not a certificate");
    let error = probe(wanted, LIMIT).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::RequestInvalid);
    assert!(error.message().starts_with("ca_file: "), "{}", error.message());
    assert!(broker.is_quiet().await);
}
