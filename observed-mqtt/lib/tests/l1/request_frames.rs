use observed_mqtt::wire::{FrameError, MAX_FRAME_BYTES, MAX_PUBLISH_BYTES, Operation, Request, RequestFrame, RequestOrigin};
use observed_mqtt::{ErrorCode, ErrorDetail, Violation};
use serde_json::{Value, json};

const ID: &str = "2da691f2-048c-4dfe-b646-e6f2a715fc28";

fn frame(op: &str, args: Value) -> Value {
    let mut frame = json!({ "version": 2, "request_id": ID, "origin": "cli", "op": op, "args": args });
    if op == "reload" {
        frame["expected_config"] = json!(binding());
    }
    frame
}

fn binding() -> String {
    "0123456789abcdef".repeat(4)
}

fn decode(frame: &Value) -> Result<RequestFrame, FrameError> {
    RequestFrame::decode(&serde_json::to_vec(frame).unwrap())
}

/// The code, field, and rule a frame is refused with.
fn refusal(error: FrameError) -> (ErrorCode, Option<String>, Violation) {
    match error.error.detail() {
        Some(ErrorDetail::Request { field, violation }) => {
            (error.error.code(), field.clone(), violation.clone())
        }
        other => panic!("expected request detail, got {other:?}"),
    }
}

fn refused(op: &str, args: Value) -> (ErrorCode, String, Violation) {
    let error = decode(&frame(op, args.clone())).expect_err(&format!("{op} accepted {args}"));
    assert_eq!(error.request_id, Some(ID.parse().unwrap()), "the refusal must stay matchable");
    let (code, field, violation) = refusal(error);
    (code, field.unwrap_or_default(), violation)
}

fn history() -> Value {
    json!({ "profile": "venice", "topic": "zigbee2mqtt/kitchen" })
}

fn with(mut args: Value, field: &str, value: Value) -> Value {
    args[field] = value;
    args
}

/// Every operation with its smallest valid arguments, and its names.
fn operations() -> Vec<(&'static str, Option<&'static str>, Option<&'static str>, Value)> {
    let filter = json!({ "profile": "venice", "filter": "ratgdo/#" });
    let profile = json!({ "profile": "venice" });
    let publish = json!({ "profile": "venice", "topic": "testing/a", "payload": "on" });
    let clear = json!({ "profile": "venice", "topic": "testing/a", "confirm_topic": "testing/a" });
    vec![
        ("status", Some("status"), Some("mqtt_status"), json!({})),
        ("connections", Some("connections"), Some("mqtt_connections"), json!({})),
        ("topics", Some("topics"), Some("mqtt_topics"), profile.clone()),
        ("latest", Some("latest"), Some("mqtt_latest"), filter.clone()),
        ("search", Some("search"), Some("mqtt_search"), json!({ "profile": "venice", "query": "open" })),
        ("history", Some("history"), Some("mqtt_history"), history()),
        ("message", Some("message"), Some("mqtt_message"), json!({ "profile": "venice", "id": "482" })),
        ("watch", Some("watch"), Some("mqtt_watch"), filter.clone()),
        ("stats", Some("stats"), Some("mqtt_stats"), filter.clone()),
        ("silent", Some("silent"), Some("mqtt_silent"), with(filter, "since", json!("6h"))),
        ("gaps", Some("gaps"), Some("mqtt_gaps"), profile.clone()),
        ("export", Some("export"), Some("mqtt_export"), history()),
        ("config_identity", None, None, json!({})),
        ("reload", None, None, json!({})),
        ("connect", Some("connect"), Some("mqtt_connect"), profile.clone()),
        ("disconnect", Some("disconnect"), Some("mqtt_disconnect"), profile),
        ("publish", Some("publish"), Some("mqtt_publish"), publish),
        ("clear_retained", Some("clear-retained"), Some("mqtt_clear_retained"), clear),
    ]
}

#[test]
fn operation_names_are_frozen_and_every_minimal_request_round_trips() {
    let expected = operations();
    assert_eq!(expected.len(), Operation::ALL.len());
    for (operation, (wire, cli, mcp, args)) in Operation::ALL.iter().zip(expected) {
        assert_eq!((operation.wire_name(), operation.cli_name(), operation.mcp_name()), (wire, cli, mcp));
        let written = frame(wire, args);
        let decoded = decode(&written).unwrap_or_else(|error| panic!("{wire}: {error}"));
        assert_eq!(decoded.request.operation(), *operation);
        let encoded = decoded.encode().unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&encoded).unwrap(), written, "{wire}");
    }
}

#[test]
fn every_optional_argument_round_trips() {
    for (op, args) in [
        ("history", json!({ "profile": "v", "topic": "a", "since": "15m", "until": "2026-12-24T02:15:03.100000Z", "limit": 200, "cursor": "v1.x" })),
        ("watch", json!({ "profile": "v", "filter": "#", "count": 100, "timeout": "30s", "after_seq": "0" })),
        ("search", json!({ "profile": "v", "query": "x", "scope": "history", "since": "1d", "until": "1h" })),
        ("message", json!({ "profile": "v", "id": "1", "offset": 0, "length": 131072 })),
        ("topics", json!({ "profile": "v", "prefix": "a/", "depth": 32, "limit": 1 })),
        ("publish", json!({ "profile": "v", "topic": "a", "payload_b64": "/wAB", "qos": 1, "retain": true, "confirm_topic": "a" })),
        ("status", json!({ "request_id": ID })),
    ] {
        let written = frame(op, args);
        let encoded = decode(&written).unwrap_or_else(|error| panic!("{op}: {error}")).encode().unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&encoded).unwrap(), written, "{op}");
    }
}

/// Field shapes, walked once through the shared argument decoder.
#[test]
fn an_optional_argument_may_be_absent_but_never_null_or_mistyped() {
    let limit = |value| refused("history", with(history(), "limit", value));
    let range = Violation::OutOfRange { min: 1, max: 200 };
    for (value, code, violation) in [
        (Value::Null, ErrorCode::RequestInvalid, Violation::WrongType),
        (json!("50"), ErrorCode::RequestInvalid, Violation::WrongType),
        (json!(1.5), ErrorCode::RequestInvalid, Violation::WrongType),
        (json!([50]), ErrorCode::RequestInvalid, Violation::WrongType),
        (json!(0), ErrorCode::LimitExceeded, range.clone()),
        (json!(-1), ErrorCode::LimitExceeded, range.clone()),
        (json!(201), ErrorCode::LimitExceeded, range.clone()),
        (json!(4_294_967_346_u64), ErrorCode::LimitExceeded, range),
    ] {
        assert_eq!(limit(value.clone()), (code, "args.limit".into(), violation), "{value}");
    }
}

/// One control lives in `operations_…`; each row here proves one field is
/// wired to its validator.
#[test]
fn each_argument_is_wired_to_its_validator() {
    let filter = json!({ "profile": "v", "filter": "a/#" });
    let publish = json!({ "profile": "v", "topic": "a", "payload": "on" });
    for (op, args, code, field, violation) in [
        ("history", with(history(), "profile", json!("Venice")), ErrorCode::RequestInvalid, "args.profile", Violation::ProfileId),
        ("history", with(history(), "topic", json!("a/#")), ErrorCode::TopicInvalid, "args.topic", Violation::TopicWildcard),
        ("history", with(history(), "since", json!("15")), ErrorCode::RequestInvalid, "args.since", Violation::TimeBound),
        ("history", with(history(), "cursor", json!("")), ErrorCode::CursorInvalid, "args.cursor", Violation::CursorSyntax),
        ("history", with(history(), "path", json!("/etc")), ErrorCode::RequestInvalid, "args.path", Violation::UnknownField),
        ("history", json!({ "profile": "v" }), ErrorCode::RequestInvalid, "args.topic", Violation::MissingField),
        ("history", json!([]), ErrorCode::RequestInvalid, "args", Violation::WrongType),
        ("latest", with(filter.clone(), "filter", json!("a/#/b")), ErrorCode::FilterInvalid, "args.filter", Violation::FilterMultiLevel),
        ("topics", json!({ "profile": "v", "prefix": "a/+" }), ErrorCode::TopicInvalid, "args.prefix", Violation::TopicWildcard),
        ("topics", json!({ "profile": "v", "depth": 33 }), ErrorCode::LimitExceeded, "args.depth", Violation::OutOfRange { min: 1, max: 32 }),
        ("watch", with(filter.clone(), "count", json!(101)), ErrorCode::LimitExceeded, "args.count", Violation::OutOfRange { min: 1, max: 100 }),
        ("watch", with(filter.clone(), "timeout", json!("31s")), ErrorCode::LimitExceeded, "args.timeout", Violation::OutOfRange { min: 1, max: 30 }),
        ("watch", with(filter.clone(), "after_seq", json!(4)), ErrorCode::RequestInvalid, "args.after_seq", Violation::WrongType),
        ("silent", filter, ErrorCode::RequestInvalid, "args.since", Violation::MissingField),
        ("message", json!({ "profile": "v", "id": "01" }), ErrorCode::RequestInvalid, "args.id", Violation::MessageId),
        ("message", json!({ "profile": "v", "id": "1", "length": 131_073 }), ErrorCode::LimitExceeded, "args.length", Violation::OutOfRange { min: 1, max: 131_072 }),
        ("search", json!({ "profile": "v", "query": "" }), ErrorCode::RequestInvalid, "args.query", Violation::Empty),
        ("search", json!({ "profile": "v", "query": "x", "scope": "all" }), ErrorCode::RequestInvalid, "args.scope", Violation::UnknownVariant),
        ("search", json!({ "profile": "v", "query": "x", "since": "1h" }), ErrorCode::RequestInvalid, "args.since", Violation::NeedsHistoryScope),
        ("status", json!({ "request_id": "7" }), ErrorCode::RequestInvalid, "args.request_id", Violation::Uuid),
        ("publish", with(publish.clone(), "qos", json!(2)), ErrorCode::LimitExceeded, "args.qos", Violation::OutOfRange { min: 0, max: 1 }),
        ("publish", with(publish, "retain", json!("yes")), ErrorCode::RequestInvalid, "args.retain", Violation::WrongType),
    ] {
        assert_eq!(refused(op, args), (code, field.to_string(), violation), "{op} {field}");
    }
}

#[test]
fn a_publish_needs_one_payload_and_a_retained_one_needs_confirmation() {
    let publish = |extra: Value| {
        let mut args = json!({ "profile": "v", "topic": "testing/a" });
        args.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        args
    };
    let largest = "x".repeat(MAX_PUBLISH_BYTES);
    let too_large = "x".repeat(MAX_PUBLISH_BYTES + 1);
    for accepted in [
        json!({ "payload": "" }),
        json!({ "payload": largest }),
        json!({ "payload": "on", "retain": true, "confirm_topic": "testing/a" }),
    ] {
        assert!(decode(&frame("publish", publish(accepted))).is_ok());
    }
    for (extra, field, violation) in [
        (json!({}), "args.payload", Violation::PayloadChoice),
        (json!({ "payload": "a", "payload_b64": "YQ==" }), "args.payload", Violation::PayloadChoice),
        (json!({ "payload_b64": "YQ" }), "args.payload_b64", Violation::Base64),
        (json!({ "payload": too_large }), "args.payload", Violation::OutOfRange { min: 0, max: 65_536 }),
        (json!({ "payload": "on", "retain": true }), "args.confirm_topic", Violation::TopicConfirmation),
        (json!({ "payload": "on", "confirm_topic": "testing/b" }), "args.confirm_topic", Violation::TopicConfirmation),
        (json!({ "payload": "", "retain": true, "confirm_topic": "testing/a" }), "args.payload", Violation::RetainedEmpty),
    ] {
        let (_, actual_field, actual) = refused("publish", publish(extra));
        assert_eq!((actual_field.as_str(), actual), (field, violation));
    }
    let clear = json!({ "profile": "v", "topic": "testing/a", "confirm_topic": "testing/" });
    let (_, field, violation) = refused("clear_retained", clear);
    assert_eq!((field.as_str(), violation), ("args.confirm_topic", Violation::TopicConfirmation));
}

/// Document shapes, once for the frame loader.
#[test]
fn a_malformed_frame_is_refused_whole() {
    let raw = |body: &str| refusal(RequestFrame::decode(body.as_bytes()).expect_err(body));
    let head = format!(r#""version":2,"request_id":"{ID}","origin":"mcp","op":"gaps""#);
    assert!(RequestFrame::decode(format!(r#"{{{head},"args":{{"profile":"v"}}}}"#).as_bytes()).is_ok());
    for (body, field, violation) in [
        (String::new(), None, Violation::Syntax),
        ("{".into(), None, Violation::Syntax),
        ("[]".into(), None, Violation::WrongType),
        (format!(r#"{{{head},"args":{{"profile":"v"}}}} trailing"#), None, Violation::Syntax),
        (format!(r#"{{{head},"op":"gaps","args":{{"profile":"v"}}}}"#), Some("op"), Violation::DuplicateKey),
        (format!(r#"{{{head},"args":{{"profile":"v","profile":"w"}}}}"#), Some("profile"), Violation::DuplicateKey),
        (format!(r#"{{{head},"args":{{"profile":[{{"a":1,"a":2}}]}}}}"#), Some("a"), Violation::DuplicateKey),
        (format!(r#"{{{head}}}"#), Some("args"), Violation::MissingField),
    ] {
        assert_eq!(raw(&body), (ErrorCode::RequestInvalid, field.map(String::from), violation), "{body}");
    }
    let invalid_utf8 = RequestFrame::decode(b"{\"version\":\"\xff\"}").unwrap_err();
    assert_eq!(refusal(invalid_utf8).2, Violation::Syntax);
}

#[test]
fn frame_fields_are_checked() {
    let gaps = || frame("gaps", json!({ "profile": "v" }));
    for (field, value, violation) in [
        ("op", json!("focus"), Violation::UnknownVariant),
        ("op", Value::Null, Violation::WrongType),
        ("request_id", json!("nope"), Violation::Uuid),
        ("version", json!("2"), Violation::WrongType),
        ("origin", json!("root"), Violation::UnknownVariant),
        ("origin", Value::Null, Violation::WrongType),
        ("control_token", json!("a".repeat(64)), Violation::UnknownField),
        ("agent", json!("me"), Violation::UnknownField),
    ] {
        let (_, actual_field, actual) = refusal(decode(&with(gaps(), field, value)).unwrap_err());
        assert_eq!((actual_field.as_deref(), actual), (Some(field), violation));
    }
}

#[test]
fn every_part_of_a_frame_must_be_there() {
    for field in ["version", "request_id", "origin", "op", "args"] {
        let mut incomplete = frame("status", json!({}));
        incomplete.as_object_mut().unwrap().remove(field);
        let (_, found, _) = refusal(decode(&incomplete).unwrap_err());
        assert_eq!(found.as_deref(), Some(field));
    }
    for (origin, expected) in
        [("cli", RequestOrigin::Cli), ("mcp", RequestOrigin::Mcp), ("library", RequestOrigin::Library)]
    {
        assert_eq!(decode(&with(frame("status", json!({})), "origin", json!(origin))).unwrap().origin, expected);
    }
}

/// A caller names the configuration it means by an identity it was given, never
/// by a path, and only where that decides something.
#[test]
fn a_reload_is_bound_to_a_configuration_and_nothing_else_is() {
    let reload = frame("reload", json!({}));
    assert_eq!(decode(&reload).unwrap().expected_config.unwrap().as_str(), binding());
    let mut unbound = reload.clone();
    unbound.as_object_mut().unwrap().remove("expected_config");
    let field = Some("expected_config".to_string());
    let expected = (ErrorCode::RequestInvalid, field.clone(), Violation::MissingField);
    assert_eq!(refusal(decode(&unbound).unwrap_err()), expected);
    for (value, violation) in [
        (Value::Null, Violation::WrongType),
        (json!(1), Violation::WrongType),
        (json!(""), Violation::ConfigBinding),
        (json!(binding().to_uppercase()), Violation::ConfigBinding),
        (json!(&binding()[1..]), Violation::ConfigBinding),
        (json!("/etc/mqtt.toml"), Violation::ConfigBinding),
    ] {
        let error = decode(&with(reload.clone(), "expected_config", value.clone())).unwrap_err();
        assert_eq!(refusal(error), (ErrorCode::RequestInvalid, field.clone(), violation), "{value}");
    }
    for op in ["config_identity", "status"] {
        let bound = with(frame(op, json!({})), "expected_config", json!(binding()));
        let violation = Violation::Conflict { with: format!("op {op}") };
        assert_eq!(refusal(decode(&bound).unwrap_err()).2, violation);
    }
    for op in ["config_identity", "reload"] {
        let expected = (ErrorCode::RequestInvalid, "args.path".to_string(), Violation::UnknownField);
        assert_eq!(refused(op, json!({ "path": "/etc/mqtt.toml" })), expected);
    }
}

#[test]
fn another_contract_version_is_reported_before_its_unknown_fields() {
    let older = json!({ "version": 1, "request_id": ID, "op": "publish", "args": {}, "control_token": "x" });
    let newer = json!({ "version": 3, "request_id": ID, "new_field": true });
    for other in [older, newer] {
        let error = decode(&other).unwrap_err();
        assert_eq!(error.request_id, Some(ID.parse().unwrap()));
        assert_eq!(error.error.code(), ErrorCode::DaemonIncompatible);
        assert_eq!(error.error.detail(), Some(&ErrorDetail::Version { supported: 2 }));
    }
}

#[test]
fn an_oversize_frame_is_refused_in_both_directions() {
    let body = vec![b' '; MAX_FRAME_BYTES + 1];
    assert_eq!(RequestFrame::decode(&body).unwrap_err().error.code(), ErrorCode::LimitExceeded);

    let search = json!({ "profile": "v", "query": "x" });
    let mut request = decode(&frame("search", search)).unwrap();
    let Request::Search(arguments) = &mut request.request else { panic!("expected a search") };
    arguments.query = "x".repeat(MAX_FRAME_BYTES);
    assert_eq!(request.encode().unwrap_err().code(), ErrorCode::LimitExceeded);
}

#[test]
fn neither_debug_nor_an_error_reveals_a_payload() {
    let publish = json!({ "profile": "v", "topic": "a", "payload": "hunter2" });
    let shown = format!("{:?}", decode(&frame("publish", publish.clone())).unwrap());
    assert!(!shown.contains("hunter2"), "{shown}");

    // serde would quote each of these values in its own message.
    for frame in [
        with(frame("publish", publish.clone()), "origin", json!("hunter2")),
        with(frame("reload", json!({})), "expected_config", json!("hunter2")),
        frame("publish", with(publish.clone(), "retain", json!("hunter2"))),
        frame("publish", with(publish.clone(), "payload", json!({ "hunter2": 1 }))),
        frame("hunter2", publish),
    ] {
        let error = decode(&frame).unwrap_err();
        let shown = format!("{error} {error:?} {}", serde_json::to_string(&error.error).unwrap());
        assert!(!shown.contains("hunter2"), "{shown}");
    }
}
