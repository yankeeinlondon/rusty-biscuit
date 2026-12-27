//! The messages of a broker trial, through their public decoders.

use observed_mqtt::error::ConnectionProblem;
use observed_mqtt::model::Grant;
use observed_mqtt::probe::{
    MAX_PROBE_BYTES, ProbeReason, ProbeReply, ProbeRequest, ProbeStage, ProbeVersion,
};
use observed_mqtt::profile::Qos;
use observed_mqtt::{Error, ErrorCode, ErrorDetail, ProbeProblem, Violation};
use serde_json::{Value, json};

/// Absolute on the system the test runs on.
fn absolute(name: &str) -> String {
    let root = if cfg!(windows) { "C:\\" } else { "/" };
    format!("{root}{name}")
}

fn request() -> Value {
    json!({
        "version": 1,
        "url": "mqtts://venice.example.com:8883",
        "protocol": "5",
        "client_id": "observed-mqtt-trial-0123456789abcdef0123456789abcdef",
        "subscriptions": [{ "filter": "zigbee2mqtt/#", "qos": 1 }, { "filter": "a, b/+", "qos": 0 }],
        "ca_file": absolute("ca.pem"),
        "cert_file": absolute("cert.pem"),
        "key_file": absolute("key.pem"),
        "login": { "username": "historian", "password": "hunter2" },
    })
}

fn decode(request: &Value) -> Result<ProbeRequest, Error> {
    ProbeRequest::decode(&serde_json::to_vec(request).unwrap())
}

fn violation(error: Error) -> (String, Violation) {
    match error.detail() {
        Some(ErrorDetail::Request { field, violation }) => (field.clone().unwrap_or_default(), violation.clone()),
        other => panic!("{error}: {other:?}"),
    }
}

/// Set the value at a JSON pointer, or remove it.
fn edited(mut document: Value, pointer: &str, value: Option<Value>) -> Value {
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = document.pointer_mut(parent).unwrap();
    match (parent, value) {
        (Value::Object(map), Some(value)) => drop(map.insert(key.into(), value)),
        (Value::Object(map), None) => drop(map.remove(key).expect(pointer)),
        (Value::Array(list), Some(value)) => list[key.parse::<usize>().unwrap()] = value,
        _ => panic!("{pointer}"),
    }
    document
}

#[test]
fn a_request_survives_a_round_trip() {
    let decoded = decode(&request()).unwrap();
    assert_eq!(decoded.login.as_ref().unwrap().password.as_ref().unwrap().expose(), "hunter2");
    let written: Value = serde_json::from_slice(&decoded.encode().unwrap()).unwrap();
    assert_eq!(written, request());

    let mut least = request();
    for key in ["ca_file", "cert_file", "key_file", "login"] {
        least = edited(least, &format!("/{key}"), None);
    }
    let decoded = decode(&least).unwrap();
    assert!(decoded.login.is_none() && decoded.tls == Default::default());
    assert_eq!(serde_json::from_slice::<Value>(&decoded.encode().unwrap()).unwrap(), least);

    let name_only = decode(&edited(request(), "/login/password", None)).unwrap();
    assert!(name_only.login.unwrap().password.is_none());
}

#[test]
fn each_field_of_a_request_has_one_meaning_or_is_refused() {
    use Violation as V;
    let null = || Some(Value::Null);
    for (pointer, value, field, expected) in [
        ("/version", None, "version", V::MissingField),
        ("/version", Some(json!(2)), "version", V::UnsupportedVersion),
        ("/version", Some(json!("1")), "version", V::WrongType),
        ("/url", None, "url", V::MissingField),
        ("/url", null(), "url", V::WrongType),
        ("/url", Some(json!("venice")), "url", V::UrlSyntax),
        ("/protocol", Some(json!("4")), "protocol", V::UnknownVariant),
        ("/client_id", Some(json!("")), "client_id", V::ClientId),
        ("/subscriptions", None, "subscriptions", V::MissingField),
        ("/subscriptions", null(), "subscriptions", V::WrongType),
        ("/subscriptions", Some(json!([])), "subscriptions", V::OutOfRange { min: 1, max: 128 }),
        ("/subscriptions/1", Some(json!("#")), "subscriptions[1]", V::WrongType),
        ("/subscriptions/1/filter", Some(json!("a/#/b")), "subscriptions[1].filter", V::FilterMultiLevel),
        ("/subscriptions/1/filter", Some(json!("zigbee2mqtt/#")), "subscriptions[1].filter", V::DuplicateValue),
        ("/subscriptions/1/retain", Some(json!(true)), "subscriptions[1].retain", V::UnknownField),
        ("/ca_file", null(), "ca_file", V::WrongType),
        ("/ca_file", Some(json!("")), "ca_file", V::NeedsAbsolutePath),
        ("/ca_file", Some(json!("ca.pem")), "ca_file", V::NeedsAbsolutePath),
        ("/cert_file", null(), "cert_file", V::WrongType),
        ("/cert_file", None, "key_file", V::ClientCertificatePair),
        ("/key_file", None, "cert_file", V::ClientCertificatePair),
        ("/url", Some(json!("mqtt://venice:1883")), "ca_file", V::NeedsTls),
        ("/login", null(), "login", V::WrongType),
        ("/login/username", None, "login.username", V::MissingField),
        ("/login/username", Some(json!("")), "login.username", V::Empty),
        ("/login/username", Some(json!("a\0")), "login.username", V::NulCharacter),
        ("/login/password", null(), "login.password", V::WrongType),
        ("/login/password", Some(json!("")), "login.password", V::Empty),
        ("/login/token", Some(json!("x")), "login.token", V::UnknownField),
        ("/plaintext", Some(json!(true)), "plaintext", V::UnknownField),
    ] {
        let shown = format!("{pointer} {value:?}");
        let error = decode(&edited(request(), pointer, value)).expect_err(&shown);
        assert!(!format!("{error} {error:?}").contains("hunter2"));
        assert_eq!(violation(error), (field.to_string(), expected), "{shown}");
    }
}

/// The request bypasses the shared JSON reader, so it has its own controls.
#[test]
fn a_malformed_request_is_refused_as_a_whole() {
    let text = request().to_string();
    assert!(ProbeRequest::decode(text.as_bytes()).is_ok());
    let refused = |text: &str| violation(ProbeRequest::decode(text.as_bytes()).unwrap_err());
    let twice = text.replacen('{', "{\"version\":1,", 1);
    assert_eq!(refused(&twice), ("version".into(), Violation::DuplicateKey));
    let twice = text.replace("\"username\":", "\"username\":\"a\",\"username\":");
    assert_eq!(refused(&twice), ("login.username".into(), Violation::DuplicateKey));
    for text in [format!("{text} {{}}"), format!("{text}x"), text.replacen('{', "{ // no\n", 1), text[..9].into(), String::new()] {
        assert_eq!(refused(&text).1, Violation::Syntax, "{text}");
    }
    let padded = |length: usize| format!("{text}{}", " ".repeat(length - text.len()));
    assert!(ProbeRequest::decode(padded(MAX_PROBE_BYTES).as_bytes()).is_ok());
    assert_eq!(refused(&padded(MAX_PROBE_BYTES + 1)).1, Violation::FileTooLarge);
}

#[test]
fn a_request_that_cannot_be_decoded_cannot_be_encoded() {
    let mut relative = decode(&request()).unwrap();
    relative.tls.ca = Some("ca.pem".into());
    assert_eq!(violation(relative.encode().unwrap_err()).0, "ca_file");

    let mut large = decode(&request()).unwrap();
    let filters = (0..128).map(|index| {
        let filter = format!("{index}/{}", "x".repeat(60_000)).parse().unwrap();
        observed_mqtt::profile::Subscription { filter, qos: Qos::AtLeastOnce }
    });
    large.subscriptions = filters.collect();
    let error = large.encode().unwrap_err();
    assert_eq!(error.code(), ErrorCode::ProbeFailed);
    assert_eq!(error.detail(), Some(&ErrorDetail::Probe { problem: ProbeProblem::InvalidRequest }));
}

fn reply() -> Value {
    json!({
        "version": 1,
        "stage": "subscribed",
        "grants": [{ "outcome": "granted", "qos": 1 }, { "outcome": "refused", "reason_code": 135 }],
    })
}

fn ended(stage: &str, reason: Value) -> Value {
    json!({ "version": 1, "stage": stage, "reason": reason, "grants": [] })
}

fn decode_reply(reply: &Value) -> Result<ProbeReply, Error> {
    ProbeReply::decode(&serde_json::to_vec(reply).unwrap(), &decode(&request()).unwrap())
}

#[test]
fn a_reply_survives_a_round_trip() {
    let subscribed = decode_reply(&reply()).unwrap();
    let grants = vec![Grant::Granted { qos: Qos::AtLeastOnce }, Grant::Refused { reason_code: 135 }];
    assert_eq!(subscribed, ProbeReply::Subscribed { grants });
    assert!(!subscribed.is_success());
    let accepted = edited(reply(), "/grants/1", Some(json!({ "outcome": "granted", "qos": 0 })));
    assert!(decode_reply(&accepted).unwrap().is_success());

    for (stage, reason, expected) in [
        ("connect", json!({ "kind": "connection", "problem": "refused" }), ProbeStage::Connect),
        ("tls", json!({ "kind": "not_tls" }), ProbeStage::Tls),
        ("websocket", json!({ "kind": "connection", "problem": "websocket_rejected", "http_status": 404 }), ProbeStage::Websocket),
        ("greeting", json!({ "kind": "rejected", "reason_code": 5 }), ProbeStage::Greeting),
        ("subscribe", json!({ "kind": "connection", "problem": "subscribe_timeout" }), ProbeStage::Subscribe),
    ] {
        let written = ended(stage, reason);
        let decoded = decode_reply(&written).unwrap();
        assert!(matches!(decoded, ProbeReply::Ended { stage, .. } if stage == expected));
        assert_eq!(serde_json::from_slice::<Value>(&decoded.encode().unwrap()).unwrap(), written);
    }
    assert_eq!(
        decode_reply(&ended("resolve", json!({ "kind": "connection", "problem": "unreachable" }))).unwrap(),
        ProbeReply::Ended {
            stage: ProbeStage::Resolve,
            reason: ProbeReason::Connection { problem: ConnectionProblem::Unreachable, http_status: None },
        }
    );
}

#[test]
fn a_contradictory_reply_is_refused() {
    use Violation as V;
    let conflict = || V::Conflict { with: "stage".into() };
    let pair = || V::OutOfRange { min: 2, max: 2 };
    let granted = json!({ "outcome": "granted", "qos": 1 });
    let refused = json!({ "kind": "connection", "problem": "refused" });
    let failure = || ended("connect", refused.clone());
    for (reply, field, expected) in [
        (edited(reply(), "/version", Some(json!(2))), "version", V::UnsupportedVersion),
        (edited(reply(), "/version", None), "version", V::MissingField),
        (edited(reply(), "/stage", None), "stage", V::MissingField),
        (edited(reply(), "/stage", Some(json!("done"))), "stage", V::UnknownVariant),
        (edited(reply(), "/grants", None), "grants", V::MissingField),
        (edited(reply(), "/grants", Some(Value::Null)), "grants", V::WrongType),
        (edited(reply(), "/grants", Some(json!([]))), "grants", pair()),
        (edited(reply(), "/grants", Some(json!([granted]))), "grants", pair()),
        (edited(reply(), "/grants", Some(json!([granted, granted, granted]))), "grants", pair()),
        (edited(reply(), "/grants/1", Some(json!(1))), "grants[1]", V::WrongType),
        (edited(reply(), "/grants/1", Some(json!({ "outcome": "pending" }))), "grants[1]", conflict()),
        (edited(reply(), "/reason", Some(refused.clone())), "reason", conflict()),
        (edited(reply(), "/reason", Some(Value::Null)), "reason", V::WrongType),
        (edited(reply(), "/topics", Some(json!([]))), "topics", V::UnknownField),
        (edited(failure(), "/reason", None), "reason", V::MissingField),
        (edited(failure(), "/grants", Some(json!([granted]))), "grants", conflict()),
        (ended("connect", json!({ "kind": "rejected", "reason_code": 5 })), "reason", conflict()),
        (ended("connect", json!({ "kind": "not_tls" })), "reason", conflict()),
    ] {
        let shown = reply.to_string();
        assert_eq!(violation(decode_reply(&reply).expect_err(&shown)), (field.to_string(), expected), "{shown}");
    }
}

/// Once for the shared JSON reader.
#[test]
fn a_malformed_reply_is_refused_as_a_whole() {
    let request = decode(&request()).unwrap();
    let text = reply().to_string();
    let refused = |text: String| violation(ProbeReply::decode(text.as_bytes(), &request).unwrap_err()).1;
    assert_eq!(refused(text.replacen('{', "{\"version\":1,", 1)), Violation::DuplicateKey);
    assert_eq!(refused(text.replace("\"qos\":1", "\"qos\":0,\"qos\":1")), Violation::DuplicateKey);
    for text in [format!("{text}{text}"), text.replace("]", ",]"), text.replacen('{', "{/**/", 1), String::new()] {
        assert_eq!(refused(text), Violation::Syntax);
    }
}

#[test]
fn a_version_names_exactly_one_number() {
    assert_eq!(ProbeVersion::CURRENT.encode().unwrap(), b"{\"probe_version\":1}");
    assert_eq!(ProbeVersion::decode(b"{\"probe_version\":1}\n"), Ok(ProbeVersion::CURRENT));
    for text in ["1", "{}", "{\"probe_version\":\"1\"}", "{\"probe_version\":1,\"x\":1}", "mqttd 0.1.0"] {
        assert!(ProbeVersion::decode(text.as_bytes()).is_err(), "{text}");
    }
}
