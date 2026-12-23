use crate::common::{CliProcessFixture, strip_ansi, write};
use serde_json::Value;

/// `reason` is the refusal's token; `expected` is a phrase of its template's message.
fn run_refs(route: &str, args: &[&str], code: &str, reason: &str, expected: &str, actual_type: Option<&str>) {
    let fixture = CliProcessFixture::named("classified-setter-refusal");
    write(&fixture.cwd().join("prompt.md"), "---\nprompt: Say hello.\n---\nSay hello.\n");
    write(&fixture.cwd().join("flow.yaml"), "kind: sequence\nsequence:\n  - name: hello\n    prompt: ./prompt.md\n");
    let file = if route == "sequence" { "flow.yaml" } else { "prompt.md" };
    let live = fixture.command().args([route, file]).args(args).output().unwrap();
    let text = strip_ansi(&String::from_utf8_lossy(&live.stderr));
    assert_eq!(live.status.code(), Some(1), "{text}");
    assert!(text.contains(&format!("({code})")), "{text}");
    assert!(crate::common::report_words(&text).contains(expected), "{text}");
    assert!(!text.contains("(internal/bug)"), "{text}");

    let check = fixture.command().args([route, file, "--dry-run", "--json"]).args(args).output().unwrap();
    assert!(!check.status.success(), "{:?}", check.status);
    assert!(check.stderr.is_empty(), "{}", String::from_utf8_lossy(&check.stderr));
    let data: Value = serde_json::from_slice(&check.stdout).unwrap();
    let diagnostics = data["diagnostics"].as_array().unwrap();
    let events: Vec<_> = diagnostics.iter().filter(|row| row["code"] == code).collect();
    assert_eq!(events.len(), 1, "{data}");
    let event = events[0];
    assert_eq!(event["origin"], "caller", "{event}");
    assert_eq!(event["severity"], "error", "{event}");
    assert_eq!(event["detail"]["reason"], reason, "{event}");
    assert!(crate::common::report_words(event["message"].as_str().unwrap()).contains(expected), "{event}");
    assert_eq!(event["detail"]["actual_type"].as_str(), actual_type, "{event}");
    if let Some(actual_type) = actual_type {
        assert_eq!(event["detail"]["expected_type"], "object", "{actual_type}: {event}");
    }
    assert!(!diagnostics.iter().any(|row| row["code"] == "internal/bug"), "{data}");
}

macro_rules! refusals {
    ($($name:ident: $route:literal, $args:expr, $code:literal, $reason:literal, $text:literal $(, $actual:literal)?;)+) => {$(
        #[test]
        fn $name() {
            let actual_type = [$($actual),*].first().copied();
            run_refs($route, $args, $code, $reason, $text, actual_type);
        }
    )+};
}

refusals! {
    compose_malformed: "compose", &["--set", "nope"], "command/malformed", "set_malformed", "is not valid JSON or JSON5";
    compose_null_root: "compose", &["--set", "null"], "command/invalid-type", "set_not_object", "takes an object", "null";
    compose_empty_setter_name: "compose", &["=x"], "command/invalid-value", "empty_setter_key", "A setter has an empty key";
    inline_empty_json: "inline-compose", &["--set="], "command/malformed", "set_malformed", "is not valid JSON or JSON5";
    inline_number_root: "inline-compose", &["--set", "1"], "command/invalid-type", "set_not_object", "takes an object", "number";
    inline_empty_setter_name: "inline-compose", &["=x"], "command/invalid-value", "empty_setter_key", "A setter has an empty key";
    sequence_trailing_json: "sequence", &["--set", "{} tail"], "command/malformed", "set_malformed", "is not valid JSON or JSON5";
    sequence_array_root: "sequence", &["--set", "[]"], "command/invalid-type", "set_not_object", "takes an object", "array";
    sequence_boolean_root: "sequence", &["--set", "false"], "command/invalid-type", "set_not_object", "takes an object", "boolean";
    sequence_string_root: "sequence", &["--set", "'text'"], "command/invalid-type", "set_not_object", "takes an object", "string";
    sequence_empty_setter_name: "sequence", &["=x"], "command/invalid-value", "empty_setter_key", "A setter has an empty key";
}

macro_rules! admitted_set_overrides {
    ($($name:ident: $args:expr),+ $(,)?) => {$(
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named(stringify!($name));
            write(&fixture.cwd().join("prompt.md"), "Say hello.\n");
            let result = fixture.command()
                .args(["compose", "prompt.md", "--dry-run", "--json", "--model", "one", "model=two"])
                .args($args).output().unwrap();
            assert_eq!(result.status.code(), Some(2));
            assert!(result.stderr.is_empty(), "{}", String::from_utf8_lossy(&result.stderr));
            let data: Value = serde_json::from_slice(&result.stdout).unwrap();
            let codes: Vec<_> = data["diagnostics"].as_array().unwrap().iter()
                .map(|row| row["code"].as_str().unwrap()).collect();
            assert_eq!(codes, ["command/invalid-value", "dm.check.not_checked"], "{data}");
            assert_eq!(data["diagnostics"][0]["detail"]["reason"], "flag_setter_conflict", "{data}");
            assert_eq!(data["diagnostics"][0]["detail"]["option"], "--model", "{data}");
            darkmatter::user_events::producer_contracts::check_record(&["claudine_cli.document_check_arguments"], &data["diagnostics"][0]).unwrap_or_else(|mismatch| panic!("{mismatch}"));
        }
    )+};
}

admitted_set_overrides! {
    no_set_option_reaches_flag_validation: &[] as &[&str],
    empty_object_reaches_flag_validation: ["--set", "{}"],
    json5_comments_and_nested_data_reach_flag_validation: ["--set", "{data:[1, null, false, {}], /* allowed */}"],
    duplicate_json5_keys_reach_flag_validation: ["--set", "{dup: 1, dup: 2}"],
}

macro_rules! no_source {
    ($($name:ident: $route:literal),+ $(,)?) => {$(
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named(stringify!($name));
            let result = fixture.command().args([$route, "title=value"]).output().unwrap();
            let text = strip_ansi(&String::from_utf8_lossy(&result.stderr));
            assert_eq!(result.status.code(), Some(1), "{text}");
            assert!(text.contains("(command/invalid-value)"), "{text}");
            assert!(crate::common::report_words(&text).contains("No file was named."), "{text}");
            assert!(!text.contains("(internal/bug)"), "{text}");
        }
    )+};
}

no_source! {
    compose_without_a_source: "compose",
    inline_without_a_source: "inline-compose",
    sequence_without_a_source: "sequence",
}
