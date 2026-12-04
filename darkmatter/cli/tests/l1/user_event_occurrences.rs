//! F2/L1: the normal `md compose` host keeps lifecycle order and legacy output.

use crate::common::CliProcessFixture;

const DOCUMENT: &str = "---\ninitialize:\n  - info: 'event:initialize'\ncomposed:\n  - info: 'event:composed'\nfailed:\n  - info: 'event:failed {{ err.variant }}'\nfinalize:\n  - info: 'event:finalize'\n---\nHello {{ nmae }}\n";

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
    assert!(stderr.contains("event:failed compose"), "the existing handler adapter stays live: {stderr}");
    assert_eq!(crate::common::unwrapped(&stderr).matches("undeclared document property").count(), 1, "{stderr}");
}

#[test]
fn a_policy_stop_retains_the_legacy_json_envelope_and_warning_grade() {
    let fixture = CliProcessFixture::named("event-occurrence-json");
    let doc = fixture.write_file("cwd/doc.md", "Hello {{ nmae }}\n");
    let output = fixture.command_builder().host_path().build()
        .args(["compose", "--deny", "all", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{envelope}");
    assert_eq!(diagnostics[0]["code"], "dm.expression.undeclared_property");
    assert_eq!(diagnostics[0]["severity"], "warning");
    assert!(diagnostics[0]["message"].as_str().unwrap().contains("nmae"));
}
