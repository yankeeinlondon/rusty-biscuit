//! Every data output has a schema, and the schemas refuse what is not one.

use observed_mqtt::ErrorCode;
use observed_mqtt::wire::Operation;
use serde_json::{Value, json};
use simplified_schema::{SchemaSource, SimplifiedSchema};

/// The output schema of a command. Without a context, loading it would first look
/// through the whole repository for packages, in every test that loads one.
fn schema(command: &str) -> SimplifiedSchema {
    let directory = biscuit_test_harness::manifest_dir!().join("schemas/output");
    let path = directory.join(format!("{command}.yaml"));
    let context = biscuit_file::FileResolutionContext::new(directory);
    SimplifiedSchema::try_from_yaml(SchemaSource::from(path).bound(context)).unwrap()
}

/// Check a data output. The schema language lets `null` stand for an absent
/// property, and outputs never contain one.
pub fn assert_conforms(command: &str, value: &Value) {
    let schema = schema(command);
    if let Err(failure) = schema.validate_strict(value) {
        panic!("{command}: {failure:?}\n{value:#}");
    }
    assert!(!has_null(value), "{command}: {value:#}");
}

fn has_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.iter().any(has_null),
        Value::Object(fields) => fields.values().any(has_null),
        _ => false,
    }
}

fn assert_schema_knows_every_error(command: &str) {
    let schema = schema(command);
    let failure = |code: &str| {
        json!({
            "version": 1, "request_id": "r", "ok": false,
            "error": { "code": code, "message": "m", "retryable": false },
        })
    };
    for code in ErrorCode::ALL {
        assert!(schema.validate_strict(&failure(code.as_str())).is_ok(), "{code}");
    }
    for wrong in [
        failure("mqtt.unheard.of"),
        json!({ "version": 1, "request_id": "r", "ok": true }),
        json!({ "version": 1, "request_id": "r", "ok": true, "data": { "surprise": 1 } }),
    ] {
        assert!(schema.validate_strict(&wrong).is_err(), "accepted {wrong}");
    }
}

macro_rules! schemas {
    ($($command:ident)+) => {
        $(#[test]
        fn $command() {
            assert_schema_knows_every_error(&stringify!($command).replace('_', "-"));
        })+

        #[test]
        fn every_command_has_a_schema() {
            let directory = biscuit_test_harness::manifest_dir!().join("schemas/output");
            let names = directory.read_dir().unwrap().map(|entry| entry.unwrap().file_name());
            let mut files: Vec<String> = names.map(|name| name.into_string().unwrap()).collect();
            files.sort();
            let mut commands: Vec<&str> = Operation::ALL.iter().map(|operation| operation.cli_name()).collect();
            commands.sort_unstable();
            let mut tested = vec![$(stringify!($command).replace('_', "-")),+];
            tested.sort_unstable();
            assert_eq!(tested, commands);
            assert_eq!(files, commands.iter().map(|command| format!("{command}.yaml")).collect::<Vec<_>>());
        }
    };
}

schemas! {
    status connections topics latest search history message watch stats silent gaps export
    connect disconnect publish clear_retained
}
