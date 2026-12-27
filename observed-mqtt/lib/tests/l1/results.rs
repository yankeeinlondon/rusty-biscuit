use observed_mqtt::model::{Cursor, Encoding, Message, Page, PayloadView, Receipt, Seq, SetupApplication, SetupResult};
use observed_mqtt::wire::{Envelope, Operation, OperationClass};
use observed_mqtt::{Error, ErrorCode, ErrorDetail, Violation};
use serde_json::{Value, json};
use uuid::Uuid;

const HISTORY_REPLY: &str = include_str!("../fixtures/contract/history_reply.json");

type History = Page<Message>;
type Edit = fn(&mut Value);

#[test]
fn the_documented_history_reply_survives_a_round_trip() {
    let reply = Envelope::<History>::decode(HISTORY_REPLY.as_bytes()).unwrap();
    let message = &reply.outcome.as_ref().unwrap().items[0];
    assert_eq!((message.seq.get(), message.payload.payload.as_str()), (482, "21"));

    let written = reply.encode().unwrap();
    let expected: Value = serde_json::from_str(HISTORY_REPLY).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&written).unwrap(), expected);
    assert_eq!(Envelope::<History>::decode(&written).unwrap(), reply);
}

#[test]
fn a_failure_replaces_data_with_a_typed_error() {
    let error = Error::new(ErrorCode::PublishUnknown, "the broker did not answer")
        .with_detail(ErrorDetail::Receipt { request_id: Uuid::nil() });
    let reply = Envelope::<History> { request_id: Uuid::nil(), outcome: Err(error), warnings: vec![] };
    let written = reply.encode().unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&written).unwrap(),
        json!({
            "version": 2,
            "request_id": Uuid::nil(),
            "ok": false,
            "error": {
                "code": "mqtt.publish.unknown",
                "message": "the broker did not answer",
                "detail": { "kind": "receipt", "request_id": Uuid::nil() },
                "retryable": false,
            },
        })
    );
    assert_eq!(Envelope::<History>::decode(&written).unwrap(), reply);
}

#[test]
fn a_contradictory_reply_is_refused() {
    let edit = |change: Edit| {
        let mut reply: Value = serde_json::from_str(HISTORY_REPLY).unwrap();
        change(&mut reply);
        Envelope::<History>::decode(&serde_json::to_vec(&reply).unwrap())
    };
    assert!(edit(|_| {}).is_ok());
    let rejected: [(Edit, ErrorCode); 6] = [
        (|r| r["ok"] = json!(false), ErrorCode::RequestInvalid),
        (|r| r["data"] = Value::Null, ErrorCode::RequestInvalid),
        (|r| r["extra"] = json!(1), ErrorCode::RequestInvalid),
        (|r| r["version"] = json!(1), ErrorCode::DaemonIncompatible),
        (|r| r["data"]["items"][0]["seq"] = json!(482), ErrorCode::RequestInvalid),
        (|r| r["warnings"] = json!(["mqtt.unheard.of"]), ErrorCode::RequestInvalid),
    ];
    assert!(edit(|r| r["warnings"] = json!(["mqtt.coverage.gap", "mqtt.coverage.pruned"])).is_ok());
    for (index, (change, code)) in rejected.into_iter().enumerate() {
        assert_eq!(edit(change).unwrap_err().code(), code, "edit {index}");
    }
}

#[test]
fn an_uncertain_publish_cannot_be_marked_retryable() {
    let error = json!({ "code": "mqtt.publish.unknown", "message": "m", "retryable": true });
    assert!(serde_json::from_value::<Error>(error).is_err());
}

#[test]
fn error_codes_are_frozen() {
    let retryable: Vec<&str> =
        ErrorCode::ALL.iter().filter(|code| code.retryable()).map(|code| code.as_str()).collect();
    assert_eq!(
        retryable,
        [
            "mqtt.daemon.unavailable",
            "mqtt.daemon.busy",
            "mqtt.endpoint.owned",
            "mqtt.storage.busy",
            "mqtt.storage.low_space",
            "mqtt.query.timeout",
            "mqtt.broker.unavailable",
        ]
    );
    let codes: Vec<&str> = ErrorCode::ALL.iter().map(|code| code.as_str()).collect();
    assert_eq!(
        codes,
        [
            "mqtt.config.invalid",
            "mqtt.config.stale_edit",
            "mqtt.setup.probe_failed",
            "mqtt.setup.broker_rejected",
            "mqtt.setup.apply_failed",
            "mqtt.service.failed",
            "mqtt.mcp.approval_failed",
            "mqtt.profile.unknown",
            "mqtt.request.invalid",
            "mqtt.request.canceled",
            "mqtt.topic.invalid",
            "mqtt.filter.invalid",
            "mqtt.limit.exceeded",
            "mqtt.cursor.invalid",
            "mqtt.cursor.expired",
            "mqtt.message.unavailable",
            "mqtt.watch.uncovered",
            "mqtt.daemon.unavailable",
            "mqtt.daemon.busy",
            "mqtt.daemon.incompatible",
            "mqtt.daemon.config_mismatch",
            "mqtt.daemon.restart_required",
            "mqtt.endpoint.owned",
            "mqtt.path.unsafe",
            "mqtt.output.exists",
            "mqtt.output.failed",
            "mqtt.storage.busy",
            "mqtt.storage.failed",
            "mqtt.storage.low_space",
            "mqtt.query.timeout",
            "mqtt.broker.unavailable",
            "mqtt.broker.rejected",
            "mqtt.publish.unknown",
        ]
    );
}

/// The facts of a saved change stand beside `kind`, where scripts look for them.
#[test]
fn a_saved_change_that_is_not_in_effect_keeps_its_facts() {
    let result = SetupResult {
        affected: vec!["venice".parse().unwrap()],
        file_changed: true,
        application: SetupApplication::Failed,
    };
    let detail = ErrorDetail::Setup {
        result,
        request_id: Some(Uuid::nil()),
        cause: Some(ErrorCode::DaemonUnavailable),
        restart: Vec::new(),
    };
    let error = Error::new(ErrorCode::SetupApplyFailed, "m").with_detail(detail);
    let written = serde_json::to_value(&error).unwrap();
    assert_eq!(
        written["detail"],
        json!({
            "kind": "setup", "affected": ["venice"], "file_changed": true, "application": "failed",
            "request_id": Uuid::nil(), "cause": "mqtt.daemon.unavailable",
        })
    );
    assert_eq!(serde_json::from_value::<Error>(written).unwrap(), error);
}

#[test]
fn a_payload_preview_keeps_characters_whole_and_reports_the_original_size() {
    let view = |payload: &[u8], limit| {
        let view = PayloadView::new(payload, limit);
        (view.encoding, view.bytes, view.truncated, view.payload)
    };
    assert_eq!(view(b"", 4), (Encoding::Utf8, 0, false, String::new()));
    assert_eq!(view(b"21", 4), (Encoding::Utf8, 2, false, "21".into()));
    assert_eq!(view("abcé".as_bytes(), 4), (Encoding::Utf8, 5, true, "abc".into()));
    assert_eq!(view("abcé".as_bytes(), 5), (Encoding::Utf8, 5, false, "abcé".into()));
    assert_eq!(view(b"\xff\x00\x01", 4), (Encoding::Base64, 3, false, "/wAB".into()));
    // Invalid past the preview still makes the whole payload binary.
    assert_eq!(view(b"abcd\xff", 3), (Encoding::Base64, 5, true, "YWJj".into()));
}

#[test]
fn an_id_has_exactly_one_spelling() {
    let largest = i64::MAX.to_string();
    for text in ["0", "482", &largest] {
        assert_eq!(text.parse::<Seq>().unwrap().to_string(), text);
    }
    for text in ["", "-1", "+1", "01", "1.0", " 1", "9223372036854775808"] {
        assert_eq!(text.parse::<Seq>(), Err(Violation::MessageId), "{text:?}");
    }
}

#[test]
fn a_cursor_is_an_opaque_token() {
    assert!(Cursor::new("v1.abc_DEF-9").is_ok());
    for text in ["", "a b", "a/b"] {
        assert_eq!(Cursor::new(text), Err(Violation::CursorSyntax), "{text:?}");
    }
}

/// A mutation is recorded before it runs, so this decides what leaves a receipt.
#[test]
fn every_operation_that_can_change_something_is_a_mutation() {
    let mutations: Vec<&str> = Operation::ALL
        .iter()
        .filter(|operation| operation.class() == OperationClass::Mutation)
        .map(|operation| operation.wire_name())
        .collect();
    assert_eq!(mutations, ["reload", "connect", "disconnect", "publish", "clear_retained"]);
}

#[test]
fn a_receipt_says_what_kind_of_change_it_records() {
    let profile = json!({
        "kind": "profile", "request_id": Uuid::nil(), "origin": "mcp", "action": "connect",
        "profile": "a", "outcome": "pending", "started_at": "2026-12-24T02:15:03.100000Z",
    });
    let reload = json!({
        "kind": "reload", "request_id": Uuid::nil(), "origin": "library", "outcome": "applied",
        "result": {
            "application": "applied", "added": ["b"], "changed": [], "removed": [], "unchanged": ["a"],
            "restart": [],
        },
        "started_at": "2026-12-24T02:15:03.100000Z", "finished_at": "2026-12-24T02:15:04.100000Z",
    });
    for written in [profile.clone(), reload] {
        let receipt: Receipt = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(serde_json::to_value(receipt).unwrap(), written);
    }
    for (field, value) in [("kind", json!("other")), ("kind", Value::Null), ("origin", json!("root")), ("outcome", json!("denied"))] {
        let mut wrong = profile.clone();
        wrong[field] = value;
        assert!(serde_json::from_value::<Receipt>(wrong.clone()).is_err(), "accepted {wrong}");
    }
}
