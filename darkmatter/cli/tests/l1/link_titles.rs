//! Link-title warnings and migration through the real `md` binary: the report
//! JSON, `--deny` on `md compose` and `md render`, and `md clean` as a fixed
//! point that keeps code intact.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;

const LEGACY: &str = "dm.link.legacy_structured_title";
const MALFORMED: &str = "dm.link.malformed_structured_title";
const BOTH_TITLES: &str = "---\nkey: value\n---\n\n[Docs](https://example.com/a \"class='x'\")\n\nThen [Bad](https://example.com/b \"{ class: \").\n";

fn report_of(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("not JSON ({error}): {}", String::from_utf8_lossy(&output.stdout)))
}

fn diagnostic<'a>(report: &'a Value, code: &str) -> &'a Value {
    report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"] == code)
        .unwrap_or_else(|| panic!("no {code}: {report:#}"))
}

#[test]
fn json_output_locates_both_warnings_and_succeeds() {
    let fixture = CliProcessFixture::named("link-title-report");
    let path = fixture.write_file("cwd/doc.md", BOTH_TITLES);
    let output = fixture.command().args(["compose", "--output", "json"]).arg(&path).output().unwrap();
    let report = report_of(&output);
    assert_eq!(report["outcome"], "success", "{report:#}");

    let legacy = diagnostic(&report, LEGACY);
    assert_eq!(legacy["severity"], "warning");
    assert!(legacy["message"].as_str().unwrap().contains("[Docs](https://example.com/a)"), "{legacy:#}");
    assert!(legacy["message"].as_str().unwrap().contains("md clean"), "{legacy:#}");
    assert_eq!((&legacy["source"]["line"], &legacy["source"]["column"]), (&Value::from(5), &Value::from(1)), "{legacy:#}");

    let malformed = diagnostic(&report, MALFORMED);
    assert!(malformed["message"].as_str().unwrap().contains("[Bad](https://example.com/b)"), "{malformed:#}");
    assert_eq!((&malformed["source"]["line"], &malformed["source"]["column"]), (&Value::from(7), &Value::from(6)), "{malformed:#}");
}

#[test]
fn compose_human_link_title_warnings_keep_both_locations() {
    human_link_title_warnings("compose");
}

#[test]
fn render_human_link_title_warnings_keep_both_locations() {
    human_link_title_warnings("render");
}

fn human_link_title_warnings(command: &str) {
    let fixture = CliProcessFixture::named("link-title-human");
    let path = fixture.write_file("cwd/doc.md", BOTH_TITLES);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args([command, "--output", "markdown"]).arg(&path).output().unwrap();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("[Docs]") && stdout.contains("[Bad]"), "{stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("at doc.md:5:1").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("at doc.md:7:6").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("legacy `key=value` title").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("malformed structured title").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("run `md clean` to migrate it").count(), 1, "{stderr}");
}

#[test]
fn a_failing_composition_reports_the_warning_too() {
    let fixture = CliProcessFixture::named("link-title-failure");
    let path = fixture.write_file("cwd/doc.md", "[Docs](https://example.com/a \"class='x'\")\n\n{{ 1 / 0 }}\n");
    let output = fixture.command().args(["compose", "--output", "json"]).arg(&path).output().unwrap();
    assert!(!output.status.success());
    let report = report_of(&output);
    assert_eq!(report["document"], Value::Null);
    diagnostic(&report, LEGACY);
}

#[test]
fn compose_denial_keeps_the_legacy_title_location_and_edit() {
    denied_link_title_warning("compose", LEGACY);
}

#[test]
fn compose_denial_keeps_the_malformed_title_location() {
    denied_link_title_warning("compose", MALFORMED);
}

#[test]
fn render_denial_keeps_the_legacy_title_location_and_edit() {
    denied_link_title_warning("render", LEGACY);
}

#[test]
fn render_denial_keeps_the_malformed_title_location() {
    denied_link_title_warning("render", MALFORMED);
}

fn denied_link_title_warning(command: &str, code: &str) {
    let fixture = CliProcessFixture::named("link-title-deny");
    let path = fixture.write_file("cwd/doc.md", BOTH_TITLES);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args([command, "--output", "markdown", "--deny", code]).arg(&path).output().unwrap();

    let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(stderr.matches(&format!("({code})")).count(), 1, "{stderr}");
    let (location, other_location) = if code == LEGACY { ("doc.md:5:1", "doc.md:7:6") } else { ("doc.md:7:6", "doc.md:5:1") };
    assert_eq!(stderr.matches(location).count(), 1, "{stderr}");
    assert!(!stderr.contains(other_location), "{stderr}");
    assert_eq!(stderr.matches("[Docs](https://example.com/a)").count(), usize::from(code == LEGACY), "{stderr}");
    assert_eq!(stderr.matches("[Bad](https://example.com/b)").count(), usize::from(code == MALFORMED), "{stderr}");
    assert_eq!(stderr.matches("run `md clean` to migrate it").count(), usize::from(code == LEGACY), "{stderr}");
}

#[test]
fn clean_migrates_once_and_leaves_code_alone() {
    let fixture = CliProcessFixture::named("link-title-clean");
    let source = "[Docs](https://example.com/docs \"class='docs-link' target='_blank' data-section='help'\")\n\n```text\n[a](./a.md \"class='x'\")\nkey=value\n```\n\n`[b](./b.md \"class='y'\")`\n";
    let path = fixture.write_file("cwd/doc.md", source);

    let saved = fixture.command().args(["clean", "--save"]).arg(&path).output().unwrap();
    assert!(saved.status.success(), "{saved:?}");
    let first = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        first,
        source.replace(
            "\"class='docs-link' target='_blank' data-section='help'\"",
            "'{ class: \"docs-link\", target: \"_blank\", \"data-section\": \"help\" }'",
        )
    );

    let again = fixture.command().args(["clean", "--save"]).arg(&path).output().unwrap();
    assert!(again.status.success(), "{again:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first, "a second clean is byte-identical");

    let output = fixture.command().args(["compose", "--output", "json"]).arg(&path).output().unwrap();
    let report = report_of(&output);
    assert!(
        report["diagnostics"].as_array().unwrap().iter().all(|diagnostic| diagnostic["code"] != LEGACY),
        "{report:#}"
    );
}
