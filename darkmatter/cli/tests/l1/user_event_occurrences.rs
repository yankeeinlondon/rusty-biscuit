//! F2/L1: the normal `md compose` host keeps lifecycle order and the public event.

use crate::common::CliProcessFixture;
use serde_json::Value;

const DOCUMENT: &str = "---\ninitialize:\n  - info: 'event:initialize'\ncomposed:\n  - info: 'event:composed'\nfailed:\n  - info: 'event:failed {{ err.code }}'\n  - info: 'clock={{ err.at }}|{{ err.code }}'\n  - info: 'record={{ as_json([err]) }}'\nfinalize:\n  - info: 'event:finalize'\n---\nHello {{ nmae }}\n";
const OBSERVE: &str = "  - info: 'clock={{ err.at }}|{{ err.code }}'\n  - info: 'record={{ as_json([err]) }}'\n";

/// The plain warning input: one undefined interpolation and no handlers.
const PLAIN: &str = "Hello {{ nmae }}\n";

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

    let warned = run(&["--output", "json"]);
    assert_eq!(warned.status.code(), Some(0), "{}", String::from_utf8_lossy(&warned.stderr));
    let envelope: Value = serde_json::from_slice(&warned.stdout).unwrap();
    let stages: Vec<_> = envelope["lifecycle_output"].as_array().unwrap().iter().map(|step| step["stage"].as_str().unwrap()).collect();
    assert!(stages.contains(&"composed"), "{envelope:#}");
    assert!(!stages.contains(&"failed"), "a warning alone never enters `failed`: {envelope:#}");
    assert_undefined_warning(&envelope);

    let denied = run(&["--deny", "all", "--timestamps", "--output", "markdown"]);
    let stderr = String::from_utf8_lossy(&denied.stderr);
    assert_eq!(denied.status.code(), Some(1), "{stderr}");
    assert!(denied.stdout.is_empty(), "a stopped compose writes no document");
    assert_eq!(markers(&stderr), ["initialize", "failed", "finalize"], "{stderr}");
    assert!(stderr.contains("event:failed interpolate/undefined-untyped"), "the handler reads the same active occurrence: {stderr}");
    assert_eq!(stderr.lines().filter(|line| line.starts_with("■ Warning: Undefined Variable: nmae")).count(), 1, "{stderr}");
    assert_header_time(&stderr, "interpolate/undefined-untyped");
}

#[test]
fn a_policy_stop_retains_the_json_envelope_and_warning_grade() {
    let fixture = CliProcessFixture::named("event-occurrence-json");
    let doc = fixture.write_file("cwd/doc.md", DOCUMENT);
    let output = fixture.command_builder().host_path().build()
        .args(["compose", "--deny", "all", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(envelope["document"].is_null(), "{envelope:#}");
    assert_undefined_warning(&envelope);
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert!(diagnostics[0].get("source").is_none());
    assert!(diagnostics[0].get("msg").is_none());
    assert!(diagnostics[0].get("at").is_some());
    assert_eq!(diagnostics[0]["detail"]["name"], "nmae");
    assert!(diagnostics[0]["title"].as_str().unwrap().contains("nmae"));
    assert_eq!(handler_record(&envelope, "failed"), diagnostics[0]);

    let failed: Vec<_> = envelope["lifecycle_output"].as_array().unwrap().iter()
        .filter(|step| step["stage"] == "failed")
        .filter_map(|step| step["text"].as_str())
        .collect();
    assert_eq!(failed.iter().filter(|text| text.starts_with("event:failed")).count(), 1, "{envelope:#}");
    let clocks: Vec<_> = failed.iter().filter_map(|text| text.strip_prefix("clock=")).collect();
    assert_eq!(clocks.len(), 1, "{envelope:#}");
    let (at, code) = clocks[0].split_once('|').unwrap();
    assert_eq!(code, diagnostics[0]["code"], "{envelope:#}");
    assert_eq!(at, diagnostics[0]["at"], "{envelope:#}");
}

/// Asserts `envelope` reports exactly the one undefined-variable warning.
fn assert_undefined_warning(envelope: &Value) {
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{envelope:#}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic["code"], "interpolate/undefined-untyped", "{diagnostic:#}");
    assert_eq!(diagnostic["severity"], "warn", "{diagnostic:#}");
    assert_eq!(diagnostic["type"], "interpolate", "{diagnostic:#}");
    assert_eq!(diagnostic["subtype"], "undefined-untyped", "{diagnostic:#}");
    assert!(diagnostic["trail"].is_array(), "{diagnostic:#}");
    assert!(diagnostic["related"].is_array(), "{diagnostic:#}");
}

/// `md compose` over the plain warning input with `args` and `--output json`.
fn plain_json_run(name: &str, args: &[&str]) -> std::process::Output {
    let fixture = CliProcessFixture::named(name);
    let doc = fixture.write_file("cwd/doc.md", PLAIN);
    fixture.command_builder().build().arg("compose").args(args).args(["--output", "json"]).arg(&doc).output().unwrap()
}

#[test]
fn an_undefined_variable_is_one_json_warning() {
    let output = plain_json_run("event-plain-warning", &[]);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_undefined_warning(&envelope);
    assert_eq!(envelope["document"].as_str().map(str::trim_end), Some("Hello"), "{envelope:#}");
}

#[test]
fn deny_all_preserves_the_undefined_variable_json_warning() {
    let output = plain_json_run("event-plain-deny-all", &["--deny", "all"]);
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(envelope["document"].is_null(), "{envelope:#}");
    assert_undefined_warning(&envelope);
}

#[test]
fn exact_interpolation_selector_keeps_warning_grade() {
    let output = plain_json_run("event-plain-deny-code", &["--deny", "interpolate/undefined-untyped"]);
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(envelope["document"].is_null(), "{envelope:#}");
    assert_undefined_warning(&envelope);
}

#[test]
fn retired_interpolation_selector_is_refused() {
    let output = plain_json_run("event-plain-retired", &["--deny", "dm.expression.undeclared_property"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("unknown identifier `dm.expression.undeclared_property`"), "{stderr}");
    assert!(output.stdout.is_empty(), "a refused argument composes nothing");
}

fn handler_record(envelope: &Value, stage: &str) -> Value {
    let records: Vec<_> = envelope["lifecycle_output"].as_array().unwrap().iter()
        .filter(|step| step["stage"] == stage)
        .filter_map(|step| step["text"].as_str()?.strip_prefix("record="))
        .collect();
    assert_eq!(records.len(), 1, "{envelope:#}");
    let captured: Vec<Value> = serde_json::from_str(records[0]).unwrap();
    assert_eq!(captured.len(), 1, "{envelope:#}");
    captured.into_iter().next().unwrap()
}

fn assert_header_time(stderr: &str, code: &str) {
    // An entry's excerpt may quote the handler's own frontmatter line.
    let printed = stderr.lines().filter(|line| !line.trim_start().starts_with('┃'));
    let (at_text, handler_code) = printed.into_iter().find_map(|line| line.split_once("clock=").and_then(|(_, marker)| marker.trim().split_once('|')))
        .unwrap_or_else(|| panic!("the lifecycle handler did not print its observation time: {stderr}"));
    assert_eq!(handler_code, code, "{stderr}");
    let at = chrono::DateTime::parse_from_rfc3339(at_text).unwrap();
    let local_time = at.with_timezone(&chrono::Local).format("%H:%M:%S %:z").to_string();
    let code = format!("({code})");
    let headers: Vec<_> = stderr.lines()
        .filter(|line| line.trim_start().starts_with('■') && line.contains(&code))
        .collect();
    assert_eq!(headers.len(), 1, "{stderr}");
    assert!(headers[0].ends_with(&local_time), "expected the handler's local time {local_time} in {stderr}");
}

fn assert_observed_failure(
    run: impl Fn(&[&str]) -> std::process::Output,
    flags: &[&str],
    stage: &str,
    code: &str,
    index: usize,
) -> Value {
    let machine = run(&[flags, &["--output", "json"]].concat());
    assert_eq!(machine.status.code(), Some(1));
    assert!(machine.stderr.is_empty(), "{}", String::from_utf8_lossy(&machine.stderr));
    let envelope: Value = serde_json::from_slice(&machine.stdout).unwrap();
    assert!(envelope["document"].is_null(), "{envelope:#}");
    let diagnostic = &envelope["diagnostics"][index];
    assert_eq!(diagnostic["code"], code, "{envelope:#}");
    assert_eq!(handler_record(&envelope, stage), *diagnostic, "{envelope:#}");

    let human = run(&[flags, &["--timestamps"]].concat());
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert_eq!(human.status.code(), Some(1), "{stderr}");
    assert!(human.stdout.is_empty(), "a refused compose writes no document");
    assert_header_time(&stderr, code);
    envelope
}

macro_rules! reference_occurrences {
    ($($name:ident: $body:literal, $code:literal, $reference:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named(stringify!($name));
            fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\n{}\n", $body));
            let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
                .args(["compose", "doc.md"]).args(args).output().unwrap();
            let envelope = assert_observed_failure(run, &[], "failed", $code, 0);
            let rows = envelope["diagnostics"].as_array().unwrap();
            assert_eq!(rows.len(), 1, "{envelope:#}");
            assert_eq!(rows[0]["severity"], "error");
            assert_eq!(rows[0]["detail"]["reference"], $reference);
            assert_eq!(rows[0]["location"]["line"], 6);
        }
    )*};
}

reference_occurrences! {
    an_authored_missing_link_shares_its_occurrence: "[Missing](./gone.md)", "link/missing-file", "./gone.md";
    an_authored_missing_image_shares_its_occurrence: "![Missing](./gone.png)", "image/missing-file", "./gone.png";
    an_authored_missing_transclusion_shares_its_occurrence: "::file ./gone.md", "transclude/missing-file", "./gone.md";
}

#[test]
fn a_reference_warning_selects_the_exact_denial_without_reordering_the_report() {
    let fixture = CliProcessFixture::named("event-reference-warning");
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\n[recovered](./gone.md), ![empty](), and [empty]()\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &["--allow", "all", "--deny", "link/empty"], "failed", "link/empty", 2);
    let rows = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{envelope:#}");
    assert_eq!(rows[0]["code"], "link/missing-file");
    assert_eq!(rows[1]["code"], "image/empty");
    assert_eq!(rows[2]["severity"], "warn");
    assert_eq!(rows[2]["detail"]["reference"], "[empty]()");
}

#[test]
fn the_condition_blind_preflight_shares_the_inclusion_that_stopped_it() {
    let fixture = CliProcessFixture::named("event-combined-inclusion");
    // The walk reads the child whatever the block's condition; the miss is
    // the child's own inclusion.
    fixture.write_file("cwd/changes.md", "::file ./gone.md\n");
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\nIntro [empty]().\n\n::block when=\"false\"\n::file ./changes.md\n::end-block\n\n{{{{ 3 / 0 }}}}\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "failed", "transclude/missing-file", 1);
    let rows = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{envelope:#}");
    assert_eq!(rows[0]["code"], "link/empty");
    assert_eq!(rows[1]["detail"]["reference"], "./gone.md");
    assert_eq!(rows[2]["code"], "dm.check.not_checked");
    assert!(rows[2].get("at").is_none(), "{envelope:#}");
}

#[test]
fn a_combined_report_shares_the_call_that_stopped_the_reference_check() {
    let fixture = CliProcessFixture::named("event-combined-call");
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\n{{{{ upper(1, 2, 3) }}}}\n\n::file ./gone.md\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "failed", "expression/arguments/too-many", 1);
    let rows = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "{envelope:#}");
    assert_eq!(rows[0]["code"], "transclude/missing-file");
    assert_eq!(rows[1]["detail"]["name"], "upper");
    assert_eq!(rows[2]["code"], "dm.check.not_checked");
    assert_eq!(rows[3]["code"], "dm.check.not_checked");
}

#[test]
fn a_combined_report_shares_the_schema_problem_that_stopped_the_reference_check() {
    let fixture = CliProcessFixture::named("event-combined-schema");
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}$schema:\n  count: number(required)\ncount: abc\n---\nhello\n::file ./gone.md\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "failed", "parameters/invalid-type", 1);
    let rows = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{envelope:#}");
    assert_eq!(rows[0]["code"], "transclude/missing-file");
    assert_eq!(rows[1]["detail"]["property"], "/count");
    assert_eq!(rows[2]["code"], "dm.check.not_checked");
}

#[test]
fn a_combined_report_keeps_the_original_pending_section_refusal() {
    let fixture = CliProcessFixture::named("event-combined-pending-section");
    fixture.write_file("cwd/doc.md", &format!("---\nepilogue: '$(echo ./section.md)'\nfailed:\n{OBSERVE}---\nVisible [empty]().\n{{{{ 3 / 0 }}}}\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "failed", "transclude/not-ready", 1);
    let rows = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{envelope:#}");
    assert_eq!(rows[0]["code"], "link/empty");
    assert_eq!(rows[1]["detail"]["property"], "epilogue");
    assert_eq!(rows[2]["code"], "dm.check.not_checked");
}

#[test]
fn an_authored_composed_failure_renders_the_event_finalize_reads() {
    let fixture = CliProcessFixture::named("event-composed-error");
    fixture.write_file("cwd/doc.md", &format!("---\ncomposed:\n  - error: blocked at publication\nfinalize:\n{OBSERVE}---\nbody\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "finalize", "lifecycle/failed", 0);
    assert_eq!(envelope["diagnostics"][0]["detail"]["reason"], "authored_error");
    assert_eq!(envelope["diagnostics"][0]["detail"]["authored_message"], "blocked at publication");
}

#[test]
fn a_cleanup_error_with_the_previous_reason_is_a_distinct_occurrence() {
    let fixture = CliProcessFixture::named("event-distinct-cleanup-error");
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n  - error: the document has unresolved references\nfinalize:\n{OBSERVE}---\n::file ./gone.md\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "finalize", "lifecycle/failed", 1);
    let rows = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{envelope:#}");
    assert_eq!(rows[0]["code"], "transclude/missing-file");
    assert_eq!(rows[1]["detail"]["reason"], "authored_error");
    assert_eq!(rows[1]["detail"]["authored_message"], "the document has unresolved references");
}

#[test]
fn a_nonzero_lifecycle_command_renders_its_captured_verdict() {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;

    let fixture = CliProcessFixture::named("event-composed-shell");
    let command = install_recorder(&fixture);
    fixture.shell_permissions(&[&format!("exact {command}")]);
    fixture.write_file("cwd/doc.md", &format!("---\ncomposed:\n  - shell: {command}\nfinalize:\n{OBSERVE}---\nbody\n"));
    let no_parent = fixture.cwd().join("not-created/record");
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .env(ARGV_RECORDER_FILE, &no_parent).args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "finalize", "shell/failed", 0);
    assert_eq!(envelope["diagnostics"][0]["detail"]["exit_code"], 2);
    assert_eq!(envelope["diagnostics"][0]["detail"]["command"], command);
    assert!(!no_parent.exists());
}

#[test]
fn a_lifecycle_preflight_refusal_renders_the_event_failed_reads() {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;

    let fixture = CliProcessFixture::named("event-shell-preflight-refusal");
    let command = install_recorder(&fixture);
    let recorded = fixture.tmp_dir().join("unexpected-argv");
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\n::shell {command}\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .env(ARGV_RECORDER_FILE, &recorded).args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "failed", "shell/not-approved/non-interactive", 0);
    let detail = &envelope["diagnostics"][0]["detail"];
    assert_eq!(detail["command"], command);
    assert_eq!(detail["suggested_rules"][0]["rules"][0], format!("exact {command}"));
    assert!(!recorded.exists());
}

#[test]
fn a_nonzero_body_command_shares_its_failure_with_the_failed_handler() {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;

    let fixture = CliProcessFixture::named("event-body-shell");
    let command = install_recorder(&fixture);
    fixture.shell_permissions(&[&format!("exact {command}")]);
    fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\n::shell {command}\n"));
    let no_parent = fixture.cwd().join("not-created/record");
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .env(ARGV_RECORDER_FILE, &no_parent).args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(|args| {
        let output = run(args);
        if args.contains(&"--timestamps") {
            assert!(String::from_utf8_lossy(&output.stderr).contains("argv recorder: cannot write"));
        }
        output
    }, &[], "failed", "shell/failed", 0);
    let detail = &envelope["diagnostics"][0]["detail"];
    assert_eq!(detail["command"], command);
    assert_eq!(detail["exit_code"], 2);
    assert!(detail["stderr"].as_str().unwrap().contains("argv recorder: cannot write"));
    assert!(!no_parent.exists());
}

fn install_recorder(fixture: &CliProcessFixture) -> String {
    let executable = format!("argv-recorder{}", std::env::consts::EXE_SUFFIX);
    let recorder = biscuit_test_harness::bin_exe!("darkmatter-argv-recorder");
    std::fs::copy(recorder, fixture.bin_dir().join(executable)).unwrap();
    "argv-recorder".to_owned()
}

#[test]
fn a_refused_edit_renders_the_same_event_and_immediate_cause() {
    use crate::editor_support::{editor_dir, install_fake_editor};
    use test_toolkit::fake_editor::FAKE_EDITOR_RECORD;

    let fixture = CliProcessFixture::named("event-refused-edit");
    let editors = editor_dir();
    let editor = install_fake_editor(editors.path(), "code");
    let editor_record = fixture.tmp_dir().join("editor-record");
    let target = fixture.workspace_path().join("outside.md");
    fixture.write_file("cwd/doc.md", &format!("---\ninitialize:\n  - edit: ../outside.md\nfailed:\n{OBSERVE}---\nbody\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .env("EDITOR", &editor).env_remove("VISUAL").env(FAKE_EDITOR_RECORD, &editor_record)
        .args(["compose", "doc.md"]).args(args).output().unwrap();
    let envelope = assert_observed_failure(run, &[], "failed", "lifecycle/failed", 0);
    let event = &envelope["diagnostics"][0];
    assert_eq!(event["detail"]["property"], "initialize[0].edit");
    assert_eq!(event["cause"]["code"], "system/file/not-allowed");
    assert_eq!(event["cause"]["detail"]["reason"], "outside_mutation_root");
    assert!(event["cause"]["detail"]["path"].as_str().unwrap().ends_with("/outside.md"));
    assert!(event["cause"].get("cause").is_none());
    assert!(!target.exists() && !editor_record.exists());
}

#[test]
fn schema_aggregate_events_are_shared_with_failed_handler() {
    let fixture = CliProcessFixture::named("schema-aggregate-failed-handler");
    let source = "---\nfailed:\n  - stdout: '{{ as_json([err]) }}'\n$schema:\n  count: number(required)\n  limit: number(min(1))\ncount: abc\nlimit: 0\n---\nbody\n";
    let doc = fixture.write_file("cwd/doc.md", source);
    let output = fixture.command_builder().build()
        .args(["compose", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 2, "{envelope:#}");
    assert_eq!(diagnostics[0]["code"], "parameters/invalid-type");
    assert_eq!(diagnostics[0]["detail"]["property"], "/count");
    assert_eq!(diagnostics[1]["code"], "parameters/invalid-value");
    assert_eq!(diagnostics[1]["detail"]["property"], "/limit");
    let entries = diagnostics[0]["detail"]["validation_problems"]
        .as_array().unwrap_or_else(|| panic!("selected schema problem has no aggregate detail: {envelope:#}"));
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["code"], "parameters/invalid-type");
    assert_eq!(entries[0]["property"], "/count");
    assert_eq!(entries[0]["location"]["line"], 7);
    assert_eq!(entries[1]["code"], "parameters/invalid-value");
    assert_eq!(entries[1]["property"], "/limit");
    assert_eq!(entries[1]["minimum"], 1);
    assert_eq!(entries[1]["location"]["line"], 8);
    assert!(diagnostics[1]["detail"].get("validation_problems").is_none());
    let steps = envelope["lifecycle_output"].as_array().unwrap();
    assert_eq!(steps.len(), 1, "{envelope:#}");
    assert_eq!(steps[0]["stage"], "failed");
    let handler: Vec<serde_json::Value> = serde_json::from_str(steps[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(handler, [diagnostics[0].clone()]);
}

#[test]
fn a_raw_expression_failure_shares_its_report_occurrence_with_the_handler() {
    let fixture = CliProcessFixture::named("expression-failed-handler");
    let source = "---\nfailed:\n  - stdout: '{{ as_json([err]) }}'\n---\n{{ 1 / 0 }}\n";
    let doc = fixture.write_file("cwd/doc.md", source);
    let output = fixture.command_builder().build()
        .args(["compose", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{envelope:#}");
    assert_eq!(diagnostics[0]["code"], "expression/arguments/invalid-value");
    assert_eq!(diagnostics[0]["location"]["line"], 5);
    let steps = envelope["lifecycle_output"].as_array().unwrap();
    assert_eq!(steps.len(), 1, "{envelope:#}");
    assert_eq!(steps[0]["stage"], "failed");
    let handler: Vec<serde_json::Value> = serde_json::from_str(steps[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(handler, [diagnostics[0].clone()]);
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

#[test]
fn missing_expression_files_offer_live_terminal_candidates_only() {
    let fixture = CliProcessFixture::named("event-terminal-file-candidate");
    fixture.write_file("cwd/doc.md", "---\nsummary: '{{ frontmatter(\"spec.md\", \"summary\") }}'\n---\nBody\n");
    fixture.write_file("cwd/specs.md", "---\nsummary: Candidate\n---\nBody\n");
    let run = |extra: &[&str]| fixture.command_builder().plain_terminal(120, 40).build()
        .args(["compose", "doc.md"]).args(extra).output().unwrap();

    let human = run(&[]);
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert_eq!(human.status.code(), Some(1), "{stderr}");
    assert!(human.stdout.is_empty());
    assert_eq!(stderr.matches("did you mean: specs.md").count(), 1, "{stderr}");

    let data = run(&["--output", "json"]);
    assert_eq!(data.status.code(), Some(1));
    assert!(data.stderr.is_empty());
    let report: Value = serde_json::from_slice(&data.stdout).unwrap();
    let rows = report["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "transclude/missing-file");
    assert_eq!(rows[0]["detail"]["failure"], "no-match");
    assert!(rows[0]["detail"].get("suggestions").is_none(), "{report:#}");
    assert!(!data.stdout.windows(b"specs.md".len()).any(|window| window == b"specs.md"), "{report:#}");
}

#[test]
fn schema_error_entries_keep_document_and_property_descriptions_at_their_sites() {
    let fixture = CliProcessFixture::named("event-terminal-schema-descriptions");
    fixture.write_file("cwd/doc.md", "---\n$schema:\n  count: 'number(required) -> How many workers should run'\n  limit: 'number(required) -> Maximum capacity of each worker'\ndescription: Worker arrangement for authors\n---\nBody\n");
    let output = fixture.command_builder().plain_terminal(120, 40).build()
        .args(["compose", "doc.md"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty());
    assert_eq!(stderr.lines().filter(|line| line.trim() == "┃ Worker arrangement for authors").count(), 1, "{stderr}");
    let entries: Vec<_> = stderr.split("■ Error: ").skip(1).collect();
    assert_eq!(entries.len(), 2, "{stderr}");
    for (own, other, evidence) in [
        ("/count (parameters/missing)", "Maximum capacity of each worker", "┃ How many workers should run"),
        ("/limit (parameters/missing)", "How many workers should run", "┃ Maximum capacity of each worker"),
    ] {
        let entry = entries.iter().find(|entry| entry.contains(own)).unwrap_or_else(|| panic!("{own}: {stderr}"));
        assert_eq!(entry.lines().filter(|line| line.trim() == evidence).count(), 1, "{entry}");
        // The excerpt's context may quote the other declaration as authored;
        // only its description must not appear as this entry's evidence.
        assert!(!entry.lines().any(|line| line.trim() == format!("┃ {other}")), "{entry}");
    }
}

/// The `condition/always-false` warnings of `envelope` as
/// `(directive, line, column)`, after checking each names `doc` at warn grade.
fn constant_false_warnings(envelope: &Value, doc: &std::path::Path) -> Vec<(String, u64, u64)> {
    let file = biscuit_file::canonicalize_simplified(doc).unwrap().display().to_string();
    envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|diagnostic| diagnostic["code"] == "condition/always-false")
        .map(|diagnostic| {
            assert_eq!(diagnostic["severity"], "warn", "{diagnostic:#}");
            // The root keeps the spelling it was opened with (`/var/…` on macOS).
            let reported = std::path::Path::new(diagnostic["location"]["file"].as_str().unwrap());
            assert_eq!(biscuit_file::canonicalize_simplified(reported).unwrap().display().to_string(), file, "{diagnostic:#}");
            let location = &diagnostic["location"];
            (
                diagnostic["detail"]["directive"].as_str().unwrap().to_string(),
                location["line"].as_u64().unwrap(),
                location["column"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// A reached constant-false inclusion guard composes with one located
/// warning; denying exactly that code stops the run, and the `failed`
/// handler receives the same occurrence, `at` included.
#[test]
fn constant_false_guard_is_a_located_warning_that_its_exact_denial_shares_with_failed() {
    let fixture = CliProcessFixture::named("event-constant-false-guard");
    // Line 8; the condition value `false` starts at column 26.
    let doc = fixture.write_file("cwd/doc.md", &format!("---\nfailed:\n{OBSERVE}---\nIntro\n\n::file ./absent.md when=\"false\"\n\nOutro\n"));
    let run = |args: &[&str]| fixture.command_builder().plain_terminal(160, 40).build()
        .args(["compose", "doc.md"]).args(args).output().unwrap();

    let allowed = run(&["--output", "json"]);
    assert_eq!(allowed.status.code(), Some(0), "{}", String::from_utf8_lossy(&allowed.stderr));
    let envelope: Value = serde_json::from_slice(&allowed.stdout).unwrap();
    assert_eq!(envelope["diagnostics"].as_array().unwrap().len(), 1, "{envelope:#}");
    assert_eq!(constant_false_warnings(&envelope, &doc), [("file".to_string(), 8, 26)], "{envelope:#}");
    let document = envelope["document"].as_str().unwrap();
    assert!(document.contains("Intro") && document.contains("Outro"), "{envelope:#}");
    assert!(envelope["lifecycle_output"].as_array().unwrap().iter().all(|step| step["stage"] != "failed"), "{envelope:#}");

    let envelope = assert_observed_failure(run, &["--deny", "condition/always-false"], "failed", "condition/always-false", 0);
    assert_eq!(envelope["diagnostics"].as_array().unwrap().len(), 1, "{envelope:#}");
    assert_eq!(constant_false_warnings(&envelope, &doc), [("file".to_string(), 8, 26)], "{envelope:#}");
}

/// A constant guard repeated by a `::map` body warns once, and one behind a
/// false outer `::block` is never reached: only the outer guard warns.
#[test]
fn constant_false_guard_warns_once_per_reached_authored_guard() {
    let fixture = CliProcessFixture::named("event-constant-false-counts");
    let run = |name: &str, content: &str| {
        let doc = fixture.write_file(format!("cwd/{name}"), content);
        let output = fixture.command_builder().build().args(["compose", "--output", "json"]).arg(&doc).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
        let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(envelope["diagnostics"].as_array().unwrap().len(), 1, "{envelope:#}");
        constant_false_warnings(&envelope, &doc)
    };

    let repeated = run(
        "map.md",
        "---\n$schema:\n  items: string[](required)\nitems: [a, b, c]\n---\n::map items \"item => item\"\n- {{ item }}\n\n::file ./absent.md when=\"false\"\n::end-map\n",
    );
    assert_eq!(repeated, [("file".to_string(), 9, 26)]);

    let nested = run("nested.md", "Intro\n\n::block when=\"false\"\n::file ./x.md when=\"false\"\n::end-block\n\nOutro\n");
    assert_eq!(nested, [("block".to_string(), 3, 15)]);
}

/// `md compose` classifies a `when=` as the gate reads it: an escaped
/// constant comparison warns at its authored condition, and an explicit
/// `and(…)` call is a call, so exact denial exits 1 / 1 / 0 for `false`,
/// the escaped comparison, and the call.
fn assert_cli_constant_shape(name: &str, when: &str, warns: bool) {
    let fixture = CliProcessFixture::named(name);
    let doc = fixture.write_file("cwd/doc.md", &format!("Intro\n\n::file ./absent.md when={when}\n\nOutro\n"));
    let run = |args: &[&str]| fixture.command_builder().build()
        .args(["compose", "--output", "json"]).args(args).arg(&doc).output().unwrap();
    // Line 3; the authored condition starts after `when="`, at column 26.
    let expected: Vec<_> = warns.then(|| ("file".to_string(), 3, 26)).into_iter().collect();

    let allowed = run(&[]);
    assert_eq!(allowed.status.code(), Some(0), "{}", String::from_utf8_lossy(&allowed.stderr));
    let envelope: Value = serde_json::from_slice(&allowed.stdout).unwrap();
    assert_eq!(constant_false_warnings(&envelope, &doc), expected, "{envelope:#}");

    let denied = run(&["--deny", "condition/always-false"]);
    assert_eq!(denied.status.code(), Some(if warns { 1 } else { 0 }), "{}", String::from_utf8_lossy(&denied.stdout));
    let envelope: Value = serde_json::from_slice(&denied.stdout).unwrap();
    assert_eq!(constant_false_warnings(&envelope, &doc), expected, "{envelope:#}");
}

#[test]
fn constant_false_shape_false_is_denied_by_its_exact_code() {
    assert_cli_constant_shape("event-constant-shape-false", r#""false""#, true);
}

#[test]
fn constant_false_shape_escaped_comparison_is_denied_by_its_exact_code() {
    assert_cli_constant_shape("event-constant-shape-escaped", r#""\"a\" == \"b\"""#, true);
}

#[test]
fn constant_false_shape_and_call_passes_its_exact_denial() {
    assert_cli_constant_shape("event-constant-shape-and-call", r#""and(false, true)""#, false);
}

/// A false guard that reads the file system is not constant: the reachable
/// document composes with no warning even under `--deny all`.
#[test]
fn guarded_inclusion_with_a_nonconstant_false_guard_passes_deny_all() {
    let fixture = CliProcessFixture::named("event-nonconstant-guard");
    let doc = fixture.write_file("cwd/doc.md", "Intro\n\n::file ./absent.md when=\"file_exists('./absent.md')\"\n\nOutro\n");
    let output = fixture.command_builder().build().args(["compose", "--deny", "all", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["diagnostics"], serde_json::json!([]), "{envelope:#}");
    let document = envelope["document"].as_str().unwrap();
    assert!(document.contains("Intro") && document.contains("Outro"), "{envelope:#}");
}
