//! What a host is offered, and which arguments a tool takes.

use observed_mqtt::wire::{Operation, Request};
use serde_json::{Value, json};

use crate::answers::recorded;
use crate::session::{Session, Wire};

fn reads() -> impl Iterator<Item = Operation> {
    Operation::ALL.iter().copied().filter(|operation| operation.mcp_name().is_some() && !operation.is_mutation())
}

/// The snapshot locks names, order, descriptions, schemas, and annotations. A
/// change to any of them changes what agents do, so it must be deliberate.
#[tokio::test]
async fn the_tools_are_the_read_operations_and_need_no_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("run");
    let session = Session::start(&missing).await;
    let tools = session.client.list_all_tools().await.unwrap();
    assert!(session.end().await.code == Some(0) && !missing.exists());

    let names: Vec<&str> = tools.iter().map(|tool| &*tool.name).collect();
    assert_eq!(names, reads().filter_map(Operation::mcp_name).collect::<Vec<_>>());
    assert_eq!(names.len(), 12);
    let tools = serde_json::to_value(&tools).unwrap();
    for tool in tools.as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let hints = &tool["annotations"];
        assert_eq!((&hints["readOnlyHint"], &hints["destructiveHint"]), (&json!(true), &json!(false)), "{name}");
        let schema = &tool["inputSchema"];
        assert_eq!(schema["additionalProperties"], false, "{name}");
        let global = ["mqtt_status", "mqtt_connections"].contains(&name);
        let needs_profile = schema["required"].as_array().unwrap().contains(&json!("profile"));
        assert_eq!(needs_profile, !global, "{name}");
    }
    insta::assert_snapshot!(serde_json::to_string_pretty(&sorted(tools)).unwrap());
}

/// The order of keys depends on a feature of `serde_json` that any other package
/// in the same build may enable.
pub fn sorted(value: Value) -> Value {
    match value {
        Value::Array(items) => items.into_iter().map(sorted).collect(),
        Value::Object(fields) => {
            let fields: std::collections::BTreeMap<_, _> =
                fields.into_iter().map(|(name, value)| (name, sorted(value))).collect();
            fields.into_iter().collect()
        }
        other => other,
    }
}

#[tokio::test]
async fn a_host_learns_how_to_use_the_tools() {
    let dir = tempfile::tempdir().unwrap();
    let (wire, welcome) = Wire::start(&dir.path().join("run")).await;
    let welcome = &welcome["result"];
    assert_eq!(welcome["serverInfo"]["name"], "mqtt-mcp");
    assert_eq!(welcome["capabilities"], json!({ "tools": {} }));
    let instructions = welcome["instructions"].as_str().unwrap();
    for expected in ["Start with mqtt_connections", "coverage", "next_cursor", "untrusted data"] {
        assert!(instructions.contains(expected), "{expected:?}: {instructions}");
    }
    assert_eq!(wire.end().await.1.code, Some(0));
}

fn validator(operation: Operation) -> jsonschema::Validator {
    jsonschema::draft202012::options()
        .should_validate_formats(true)
        .build(&operation.argument_schema())
        .unwrap()
}

#[test]
fn every_recorded_question_fits_its_schema() {
    let answers = include_str!("../../../lib/tests/fixtures/two_profiles_answers.json");
    for operation in reads() {
        let (arguments, _) = recorded(answers, operation.wire_name());
        assert!(validator(operation).is_valid(&arguments), "{operation:?}: {arguments}");
        Request::from_arguments(operation, arguments).unwrap();
    }
}

/// Take a complete, valid request apart: the schema and the decoder must agree
/// about every argument that is missing, unknown, null, or of the wrong type,
/// and about both ends of every range.
#[test]
fn the_schema_and_the_decoder_agree() {
    let complete = |operation| match operation {
        Operation::Status => json!({ "request_id": "2da691f2-048c-4dfe-b646-e6f2a715fc28" }),
        Operation::Connections => json!({ "limit": 200, "cursor": "v1.a-_" }),
        Operation::Topics => json!({ "profile": "v-1_a", "prefix": "a/b", "depth": 32, "limit": 1, "cursor": "c" }),
        Operation::Latest => json!({ "profile": "v", "filter": "+/a/#", "limit": 1, "cursor": "c" }),
        Operation::Search => json!({
            "profile": "v", "query": "on", "scope": "history", "since": "7d",
            "until": "2026-12-24T02:15:00+01:00", "limit": 1, "cursor": "c",
        }),
        Operation::History | Operation::Export => json!({
            "profile": "v", "topic": "/a b//é", "since": "1h", "until": "5m", "limit": 1, "cursor": "c",
        }),
        Operation::Message => json!({ "profile": "v", "id": "0", "offset": 0, "length": 131_072 }),
        Operation::Watch => json!({ "profile": "v", "filter": "#", "count": 100, "timeout": "30s", "after_seq": "10" }),
        Operation::Stats => json!({ "profile": "v", "filter": "#", "since": "1h", "until": "5m", "cursor": "c" }),
        Operation::Silent => json!({
            "profile": "v", "filter": "#", "since": "1h", "until": "5m", "limit": 1, "cursor": "c",
        }),
        Operation::Gaps => json!({ "profile": "v", "since": "1h", "until": "5m", "limit": 1, "cursor": "c" }),
        _ => unreachable!(),
    };
    for operation in reads() {
        let validator = validator(operation);
        let schema = operation.argument_schema();
        let complete = complete(operation);
        let agree = |arguments: Value, expected: bool| {
            let decoded = Request::from_arguments(operation, arguments.clone());
            assert_eq!(decoded.is_ok(), expected, "{operation:?}: {arguments}: {decoded:?}");
            assert_eq!(validator.is_valid(&arguments), expected, "the schema of {operation:?}: {arguments}");
        };
        agree(complete.clone(), true);
        let with = |name: &str, value: Value| {
            let mut arguments = complete.clone();
            arguments[name] = value;
            arguments
        };
        for path in ["runtime_dir", "to", "save_to", "Profile"] {
            agree(with(path, json!("/etc/passwd")), false);
        }
        let known = schema["properties"].as_object().unwrap();
        assert_eq!(known.len(), complete.as_object().unwrap().len(), "{operation:?}");
        for name in known.keys() {
            let property = &schema["properties"][name];
            assert!(property["description"].is_string(), "{operation:?}.{name} is not described");
            let mut without = complete.clone();
            without.as_object_mut().unwrap().remove(name);
            let required = schema["required"].as_array().unwrap().contains(&json!(name));
            if name == "scope" {
                continue;
            }
            agree(without, !required);
            for wrong in [json!(null), json!([]), json!({}), json!(true), json!("")] {
                agree(with(name, wrong), false);
            }
            if property["type"] == "string" {
                agree(with(name, json!(7)), false);
            } else {
                agree(with(name, json!("7")), false);
                agree(with(name, json!(-1)), false);
                agree(with(name, json!(1.5)), false);
            }
            for (bound, beyond) in [("minimum", -1), ("maximum", 1)] {
                if let Some(bound) = property.get(bound).and_then(Value::as_i64) {
                    agree(with(name, json!(bound)), true);
                    agree(with(name, json!(bound + beyond)), false);
                }
            }
        }
    }
}
