//! F2/L1: Claudine consumes Darkmatter's classified warning without changing
//! the command's preview verdict, provider dispatch, or classified report envelope.

use std::fs;
use std::sync::Arc;

use claudine::composition::{
    CompositionError, LifecycleErrorInfo, PrepareOptions, ResolvedCompositionSource,
    load_yaml_document, prepare_direct, prepare_inline, resolve_composition_source_in_context,
    resolve_sequence_plan,
};
use claudine::composition::report_diagnostics::{ReportContext, composition_warning_diagnostics, failure_diagnostics};
use claudine::diagnostics::ClaudineDiagnostics;
use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
use rstest::rstest;
use serde_json::{Value, json};

use crate::common::{CliProcessFixture, strip_ansi};

const DIRECT: &str = "---\nagent: goose\nname: World\n---\nHello {{ nmae }}.\n";
const INLINE: &str = "---\nagent: goose\nname: World\nprompt: \"Hello {{ nmae }}.\"\n---\nKeep this body until the provider writes a replacement.\n";
const SEQUENCE: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: greeting\n    prompt: ./doc.md\n";

fn fixture(source: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("user-event-occurrences");
    fixture.seed_user_config();
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join("doc.md"), source).unwrap();
    fs::write(fixture.cwd().join("flow.yaml"), SEQUENCE).unwrap();
    fixture
}

fn run(fixture: &CliProcessFixture, route: &str, extra: &[&str]) -> std::process::Output {
    let file = if route == "sequence" { "flow.yaml" } else { "doc.md" };
    fixture.command()
        .env("PROVIDER_MARKER", fixture.cwd().join("launches.txt"))
        .args([route, "--goose", file]).args(extra).output().unwrap()
}

fn launches(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(fixture.cwd().join("launches.txt")).map_or(0, |text| text.lines().count())
}

fn assert_launch(route: &str, source: &str, status: i32) {
    let fixture = fixture(source);
    let output = run(&fixture, route, &[]);
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(status), "{stderr}");
    assert_eq!(launches(&fixture), 1, "a tolerated warning must permit provider dispatch: {stderr}");
    if status == 1 { assert_eq!(stderr.matches("(output/unchanged)").count(), 1, "{stderr}"); }
    assert_eq!(stderr.matches("■ Warning: Undefined Variable: nmae (interpolate/undefined-untyped)").count(), 1, "{stderr}");
    assert!(stderr.contains("nmae"), "{stderr}");
    assert_ne!(crate::common::stable_entry_times(&stderr), stderr, "Claudine entries include local occurrence time");
}

#[test]
fn compose_dispatches_once_after_the_undeclared_warning() {
    assert_launch("compose", DIRECT, 0);
}

#[test]
fn inline_compose_dispatches_once_then_preserves_the_unchanged_body_verdict() {
    assert_launch("inline-compose", INLINE, 1);
}

#[test]
fn sequence_prompt_dispatches_once_after_the_undeclared_warning() {
    assert_launch("sequence", DIRECT, 0);
}

#[test]
fn sequence_body_warning_is_delivered_once_after_validation_probes() {
    let fixture = fixture(DIRECT);
    fs::write(fixture.cwd().join("flow.md"),
        "---\nagent: goose\nsequence:\n  - name: greeting\n---\nHello {{ nmae }}.\n").unwrap();
    let output = fixture.command()
        .env("PROVIDER_MARKER", fixture.cwd().join("launches.txt"))
        .args(["sequence", "--goose", "flow.md"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(launches(&fixture), 1);
    assert_eq!(stderr.matches("■ Warning: Undefined Variable: nmae (interpolate/undefined-untyped)").count(), 1, "{stderr}");
}

fn assert_preview(route: &str, source: &str) {
    let fixture = fixture(source);
    let output = run(&fixture, route, &["--dry-run", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(launches(&fixture), 0);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "interpolate/undefined-untyped").collect();
    assert_eq!(warnings.len(), 1, "{report:#}");
    assert_eq!(warnings[0]["severity"], "warn");
    assert_eq!(warnings[0]["detail"]["name"], "nmae");
    assert!(warnings[0]["title"].as_str().unwrap().contains("nmae"));
    assert!(warnings[0]["message"].as_str().unwrap().contains("no value at run time"));
    assert!(warnings[0]["at"].as_str().is_some(), "the occurrence time is public: {report:#}");
    assert_eq!(warnings[0]["type"], "interpolate");
    assert!(warnings[0].get("hint").is_none());
    assert!(warnings[0].get("source").is_none());
}

#[test]
fn compose_preview_retains_warning_exit_and_never_dispatches() {
    assert_preview("compose", DIRECT);
}

#[test]
fn inline_preview_retains_warning_exit_and_never_dispatches() {
    assert_preview("inline-compose", INLINE);
}

#[test]
fn sequence_preview_retains_warning_exit_and_never_dispatches() {
    assert_preview("sequence", DIRECT);
}

#[rstest]
#[case::compose("compose", DIRECT, 0)]
#[case::inline("inline-compose", INLINE, 1)]
#[case::sequence("sequence", DIRECT, 0)]
fn silent_routes_still_dispatch_and_do_not_deliver_the_warning(
    #[case] route: &str, #[case] source: &str, #[case] status: i32,
) {
    let fixture = fixture(source);
    let output = run(&fixture, route, &["--silent"]);
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert_eq!(launches(&fixture), 1);
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(!stderr.contains("dm.expression.undeclared_property"), "{stderr}");
    assert!(!stderr.contains("nmae"), "{stderr}");
}

#[test]
fn direct_inline_and_sequence_prompt_preparation_project_the_shared_classified_facts() {
    let fixture = fixture(INLINE);
    let snapshot = RequestSnapshot::new(fixture.cwd()).with_home(Some(fixture.home().to_path_buf()));
    let context = build_resolution_context(&snapshot).unwrap();
    let source = resolve_composition_source_in_context("./doc.md", &context).unwrap();
    let direct = prepare_direct(&source, PrepareOptions::new(context.clone())).unwrap();
    let inline = prepare_inline(&source, PrepareOptions::new(context.clone())).unwrap();
    let root_path = fixture.cwd().join("flow.yaml");
    let root = ResolvedCompositionSource {
        original_ref: "./flow.yaml".into(), resolved_path: root_path.clone(),
        original_text: SEQUENCE.into(), markdown: load_yaml_document(&root_path).unwrap(),
    };
    let plan = resolve_sequence_plan(&root, &context).unwrap().unwrap();
    let prompt = plan.steps[0].executable.as_ref().unwrap().value.as_str().unwrap();
    let task_source = resolve_composition_source_in_context(prompt, &context).unwrap();
    let task = prepare_direct(&task_source, PrepareOptions::new(context)).unwrap();
    let mut details = Vec::new();
    for prepared in [&direct, &inline, &task] {
        let warning = prepared.warnings.iter().find(|warning| warning.code.as_deref() == Some("dm.expression.undeclared_property"))
            .expect("the misspelled root warns");
        let event = warning.user_event().expect("the producer attached an occurrence");
        let records = composition_warning_diagnostics(&prepared.warnings);
        let record = records.iter().find(|record| record.code == "dm.expression.undeclared_property").unwrap();
        assert!(Arc::ptr_eq(&event, &record.user_event().unwrap()), "the host must not prepare a second occurrence");
        let value = serde_json::to_value(&*event).unwrap();
        assert_eq!(value["code"], "interpolate/undefined-untyped");
        assert_eq!(value["severity"], "warn");
        assert_eq!(value["detail"]["name"], "nmae");
        assert_eq!(value["detail"]["certain"], true);
        assert!(value["detail"].get("suggestion").is_none());
        assert_eq!(value["title"], "Undefined Variable: nmae");
        assert!(value["message"].as_str().unwrap().contains("no value at run time"));
        assert_eq!(serde_json::to_value(record).unwrap()["code"], json!("interpolate/undefined-untyped"));
        let stop = CompositionError::ComposeFailed(darkmatter::markdown::MarkdownError::BlockedDiagnostics {
            blocking: vec![warning.clone()], earlier: Vec::new(),
        });
        let stopped = failure_diagnostics(&stop, &ReportContext::for_document(Some(&source.resolved_path)));
        let [stopped] = stopped.as_slice() else { panic!("one blocking occurrence: {stopped:?}") };
        assert!(Arc::ptr_eq(&event, &stopped.user_event().unwrap()));
        let lifecycle = LifecycleErrorInfo::from_error_or_action_with(&ClaudineDiagnostics, "compose", &stop);
        let lifecycle_event = lifecycle.user_event().expect("the wrapper retains the stopping occurrence");
        assert!(Arc::ptr_eq(&event, &lifecycle_event));
        assert_eq!(lifecycle.to_value(), value,
            "machine and lifecycle views keep identical observation, message, and evidence");
        details.push(value["detail"].clone());
    }
    assert_eq!(details[0], details[1], "direct and inline composition established the same facts");
    assert_eq!(details[0], details[2], "the sequence task established the same facts");
}

#[test]
fn two_classified_problems_keep_report_order() {
    let fixture = fixture("---\nagent: goose\nname: Ada\nage: 35\n---\nHello {{ nmae }} {{ agge }}.\n");
    let output = run(&fixture, "compose", &["--dry-run", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stderr.is_empty());
    assert_eq!(launches(&fixture), 0);
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    let events = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(events.len(), 2, "{envelope:#}");
    assert_eq!(events.iter().map(|event| event["detail"]["name"].as_str().unwrap()).collect::<Vec<_>>(), ["nmae", "agge"]);
    for event in events {
        assert_eq!(event["code"], "interpolate/undefined-untyped");
        assert_eq!(event["severity"], "warn");
        assert!(event["at"].is_string());
    }
}

/// F2/L1: captured native evidence, lifecycle handlers, and terminal delivery share one verdict.
#[test]
fn native_rejection_reuses_the_occurrence_in_handlers_and_terminal() {
    let fixture = fixture("---\nagent: goose\nfailure:\n  - append_line: [events.txt, '{{ err.at }}|{{ err.code }}|{{ err.detail.option }}']\nfinalize:\n  - append_line: [events.txt, '{{ err.at }}|{{ err.code }}|{{ err.detail.option }}']\n---\nDo the work.\n");
    let launch_dir = fixture.cwd().join("native-launches");
    let output = fixture.command().env("FAKE_DIR", &launch_dir).env("FAKE_PLAN", "fail")
        .env("FAKE_STDERR", "error: unexpected argument '--bogus' found")
        .args(["compose", "doc.md", "--", "--bogus"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(7), "{stderr}");
    assert!(launch_dir.join("launch-1.txt").exists());
    assert!(!launch_dir.join("launch-2.txt").exists());
    let records = fs::read_to_string(fixture.cwd().join("events.txt")).unwrap();
    let rows: Vec<_> = records.lines().collect();
    assert_eq!(rows.len(), 2, "{records}\n{stderr}");
    assert_eq!(rows[0], rows[1], "failure and finalize retain the same occurrence");
    let values: Vec<_> = rows[0].split('|').collect();
    assert_eq!(values[1], "parameters/invalid-value", "{records}\n{stderr}");
    assert_eq!(values[2], "--bogus");
    let at = chrono::DateTime::parse_from_rfc3339(values[0]).unwrap().with_timezone(&chrono::Local);
    assert!(stderr.contains(&at.format("%H:%M:%S %:z").to_string()), "{stderr}");
    assert_eq!(stderr.matches("(parameters/invalid-value)").count(), 1, "{stderr}");
    assert!(!stderr.contains("The message for this event could not be prepared."), "{stderr}");
}

/// F2/L1: provider stderr stays provider output; the selected failure owns its log entry.
#[test]
fn native_api_failure_preserves_provider_json_and_the_shared_entry() {
    let fixture = fixture("---\nagent: codex\nfailure:\n  - append_line: [events.txt, '{{ err.at }}|{{ err.code }}']\nfinalize:\n  - append_line: [events.txt, '{{ err.at }}|{{ err.code }}']\n---\nDo the work.\n");
    fixture.install_fake_provider("codex");
    let line = r#"API Error: 529 {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"},"request_id":"req_abc123"}"#;
    let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("native-api-launches"))
        .env("FAKE_PLAN", "fail").env("FAKE_STDERR", line).args(["compose", "doc.md"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(7), "{stderr}");
    assert!(stderr.contains(line), "the original provider record remains intact: {stderr}");
    let records = fs::read_to_string(fixture.cwd().join("events.txt")).unwrap();
    let rows: Vec<_> = records.lines().collect();
    assert_eq!(rows.len(), 2, "{records}");
    assert_eq!(rows[0], rows[1]);
    assert!(rows[0].ends_with("|system/network/failed"), "{records}\n{stderr}");
    assert_eq!(stderr.matches("(system/network/failed)").count(), 1, "{stderr}");
    assert!(!stderr.contains("The message for this event could not be prepared."));
}
