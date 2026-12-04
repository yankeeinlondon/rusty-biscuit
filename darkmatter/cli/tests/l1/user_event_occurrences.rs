//! F2/L1: the normal `md compose` host keeps lifecycle order and the public event.

use crate::common::CliProcessFixture;

const DOCUMENT: &str = "---\ninitialize:\n  - info: 'event:initialize'\ncomposed:\n  - info: 'event:composed'\nfailed:\n  - info: 'event:failed {{ err.code }}'\nfinalize:\n  - info: 'event:finalize'\n---\nHello {{ nmae }}\n";

fn markers(stderr: &str) -> Vec<&str> {
    stderr.lines().filter_map(|line| line.split("event:").nth(1))
        .map(|line| line.split_whitespace().next().unwrap()).collect()
}

#[test]
fn a_warning_allows_composed_but_a_policy_stop_runs_failed_and_finalize_once() {
    let fixture = CliProcessFixture::named("event-occurrence-host");
    let doc = fixture.write_file("cwd/doc.md", DOCUMENT);
    let run = |args: &[&str]| fixture.command_builder().host_path().build().arg("compose").arg(&doc).args(args).output().unwrap();
    let allowed = run(&[]);
    let stderr = String::from_utf8_lossy(&allowed.stderr);
    assert_eq!(allowed.status.code(), Some(0), "{stderr}");
    assert_eq!(markers(&stderr), ["initialize", "composed", "finalize"]);
    assert_eq!(String::from_utf8_lossy(&allowed.stdout).trim_end(), "Hello");

    let denied = run(&["--deny", "all"]);
    let stderr = String::from_utf8_lossy(&denied.stderr);
    assert_eq!(denied.status.code(), Some(1), "{stderr}");
    assert!(denied.stdout.is_empty(), "a stopped compose writes no document");
    assert_eq!(markers(&stderr), ["initialize", "failed", "finalize"], "{stderr}");
    assert!(stderr.contains("event:failed interpolate/undefined-untyped"), "the handler reads the same active occurrence: {stderr}");
    assert_eq!(crate::common::unwrapped(&stderr).matches("Undefined Variable: nmae").count(), 1, "{stderr}");
}

#[test]
fn a_policy_stop_retains_the_json_envelope_and_warning_grade() {
    let fixture = CliProcessFixture::named("event-occurrence-json");
    let doc = fixture.write_file("cwd/doc.md", "Hello {{ nmae }}\n");
    let output = fixture.command_builder().host_path().build()
        .args(["compose", "--deny", "all", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{envelope}");
    assert_eq!(diagnostics[0]["code"], "interpolate/undefined-untyped");
    assert_eq!(diagnostics[0]["severity"], "warn");
    assert_eq!(diagnostics[0]["type"], "interpolate");
    assert!(diagnostics[0].get("source").is_none());
    assert!(diagnostics[0].get("msg").is_none());
    assert!(diagnostics[0].get("at").is_some());
    assert_eq!(diagnostics[0]["detail"]["name"], "nmae");
    assert!(diagnostics[0]["title"].as_str().unwrap().contains("nmae"));
}

// F2/L1: each shipped serializer receives the same ordered event records.
macro_rules! data_formats {
    ($($name:ident => $format:literal),* $(,)?) => {$ (
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named($format);
            let doc = fixture.write_file("cwd/doc.md", "Hello {{ nmae }} and {{ otehr }}\n");
            let output = fixture.command_builder().build()
                .args(["compose", "--output", $format]).arg(&doc).output().unwrap();
            assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
            assert!(output.stderr.is_empty());
            let text = String::from_utf8(output.stdout).unwrap();
            let value: serde_json::Value = match $format {
                "json" => serde_json::from_str(&text).unwrap(),
                "json5" => biscuit_file::Json5::from_str(&text).unwrap().value().clone(),
                "yaml" => serde_yaml_ng::from_str(&text).unwrap(),
                "toml" => serde_json::to_value(toml::from_str::<toml::Value>(&text).unwrap()).unwrap(),
                _ => unreachable!(),
            };
            let events = value["diagnostics"].as_array().unwrap();
            assert_eq!(events.len(), 2, "{value}");
            assert_eq!(events[0]["detail"]["name"], "nmae");
            assert_eq!(events[1]["detail"]["name"], "otehr");
            for event in events {
                assert_eq!(event["code"], "interpolate/undefined-untyped");
                assert_eq!(event["severity"], "warn");
                assert!(event["trail"].is_array());
                assert!(event["related"].is_array());
                assert!(event["at"].as_str().is_some());
                assert!(event.get("source").is_none());
            }
        }
    )*};
}

data_formats! {
    ordered_events_json => "json",
    ordered_events_json5 => "json5",
    ordered_events_yaml => "yaml",
    ordered_events_toml => "toml",
}

#[test]
fn exact_site_selector_preserves_the_other_undefined_site() {
    let fixture = CliProcessFixture::named("event-site-selector");
    let doc = fixture.write_file("cwd/doc.md", "::block when=\"nmae\"\nhidden\n::end-block\nvisible\n");
    let output = fixture.command_builder().build()
        .args(["compose", "--deny", "interpolate/undefined-untyped", "--output", "json"])
        .arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["diagnostics"][0]["code"], "condition/undefined-untyped");
    assert_eq!(value["diagnostics"][0]["detail"]["site"], "condition");
    assert!(value["document"].as_str().unwrap().contains("visible"));
}

#[test]
fn an_unopened_document_retains_the_callers_reference_in_a_finished_event() {
    let fixture = CliProcessFixture::named("event-unopened-document");
    let output = fixture.command_builder().build()
        .args(["render", "missing.md", "--output", "json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let event = &value["diagnostics"][0];
    assert_eq!(event["code"], "parameters/missing-file", "{value}");
    assert_eq!(event["detail"]["reference"], "missing.md");
    assert_eq!(event["origin"], "caller");
    assert!(event.get("location").is_none(), "an unopened argument proves no authored file");
    assert!(event["at"].is_string());
    assert!(value["document"].is_null());
}

#[test]
fn an_invalid_style_setter_is_classified_before_document_rendering() {
    let fixture = CliProcessFixture::named("event-style-setter");
    fixture.write_file("cwd/doc.md", "document\n");
    let output = fixture.command_builder().build()
        .args(["render", "doc.md", "style..x=1", "--output", "json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let event = &value["diagnostics"][0];
    assert_eq!(event["code"], "style/invalid-value", "{value}");
    assert!(event["detail"]["property"].as_str().unwrap().contains("..x"));
    assert!(event.get("location").is_none());
    assert!(value["document"].is_null());
}

#[test]
fn a_non_mapping_style_file_has_a_typed_located_entry() {
    let fixture = CliProcessFixture::named("event-style-root");
    fixture.write_file("cwd/doc.md", "document\n");
    fixture.write_file("cwd/style.yaml", "[]\n");
    let output = fixture.command_builder().build()
        .args(["render", "doc.md", "--style", "style.yaml", "--output", "json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let event = &value["diagnostics"][0];
    assert_eq!(event["code"], "style/invalid-type", "{value}");
    assert!(event["location"]["file"].as_str().unwrap().ends_with("style.yaml"));
    assert!(value["document"].is_null());
}

#[test]
fn schema_detect_keeps_a_parse_failure_as_a_finished_frontmatter_event() {
    let fixture = CliProcessFixture::named("event-detect-parse");
    fixture.write_file("cwd/doc.md", "---\nbroken: [\n---\ndocument\n");
    let output = fixture.command_builder().build()
        .args(["schema", "detect", "doc.md", "--output", "json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let event = &value["diagnostics"][0];
    assert_eq!(event["code"], "frontmatter/malformed", "{value}");
    assert!(event["location"]["file"].as_str().unwrap().ends_with("doc.md"));
    assert!(event["at"].is_string());
    assert!(value["value"].is_null());
}

#[test]
fn repeated_argument_views_reuse_the_original_occurrence_time() {
    let error = darkmatter_cli::io::DocumentArgumentError::no_match("missing.md".to_string());
    let first = error.diagnostic();
    let second = error.diagnostic();
    assert!(std::sync::Arc::ptr_eq(&first.user_event().unwrap(), &second.user_event().unwrap()));
    assert_eq!(serde_json::to_value(&first).unwrap(), serde_json::to_value(&second).unwrap());
    let human = error.entry();
    assert_eq!(first.user_event().unwrap().facts().at, human.user_event().unwrap().facts().at);
    assert_eq!(first.user_event().unwrap().facts().classification, human.user_event().unwrap().facts().classification);
}

#[test]
fn grouped_reference_entries_use_classified_headers_and_timestamps() {
    let fixture = CliProcessFixture::named("event-reference-timestamps");
    fixture.write_file("cwd/doc.md", "::file ./gone.md\n");
    let output = fixture.command().args(["compose", "doc.md", "--timestamps"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.contains("■ Error: Missing File for Transclusion"), "{stderr}");
    assert!(stderr.contains("(transclude/missing-file)"), "{stderr}");
    assert!(!stderr.contains("dm.reference."), "{stderr}");
    assert!(stderr.lines().any(|line| line.split_whitespace().any(|word| {
        let bytes = word.as_bytes();
        bytes.len() == 8 && bytes[2] == b':' && bytes[5] == b':'
    })), "the grouped entry retains the captured occurrence time: {stderr}");
}
