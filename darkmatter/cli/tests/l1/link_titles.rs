//! Link-title warnings and migration through the real `md` binary: the report
//! JSON, `--deny` on `md compose` and `md render`, and `md clean` as a fixed
//! point that keeps code intact.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;

const LEGACY: &str = "link/deprecated";
const MALFORMED: &str = "link/malformed";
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
    assert_eq!(legacy["severity"], "warn");
    assert_eq!((legacy["detail"]["reason"].as_str(), legacy["detail"]["reference"].as_str()), (Some("legacy_title"), Some("https://example.com/a")), "{legacy:#}");
    assert!(legacy["message"].as_str().unwrap().contains("md clean"), "{legacy:#}");
    assert_eq!((&legacy["location"]["line"], &legacy["location"]["column"]), (&Value::from(5), &Value::from(1)), "{legacy:#}");

    let malformed = diagnostic(&report, MALFORMED);
    assert_eq!((malformed["detail"]["reason"].as_str(), malformed["detail"]["reference"].as_str()), (Some("malformed_title"), Some("https://example.com/b")), "{malformed:#}");
    assert_eq!((&malformed["location"]["line"], &malformed["location"]["column"]), (&Value::from(7), &Value::from(6)), "{malformed:#}");
}

#[test]
fn compose_human_link_title_warnings_keep_both_locations() {
    human_link_title_warnings("compose");
}

/// `md render` shows each warning as its own log entry at its authored line.
#[test]
fn render_human_link_title_warnings_keep_both_locations() {
    let fixture = CliProcessFixture::named("link-title-human-render");
    let path = fixture.write_file("cwd/doc.md", BOTH_TITLES);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["render", "--output", "markdown"]).arg(&path).output().unwrap();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("[Docs]") && stdout.contains("[Bad]"), "{stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains('\x1b'), "{stderr:?}");
    assert_eq!(stderr.lines().filter(|line| line.starts_with("■ Warning: ") && line.ends_with(&format!("({LEGACY})"))).count(), 1, "{stderr}");
    assert_eq!(stderr.lines().filter(|line| line.starts_with("■ Warning: ") && line.ends_with(&format!("({MALFORMED})"))).count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ doc.md\n┃\n┃ ▶ [Docs]").count(), 1, "{stderr}");
    assert_eq!(
        stderr.matches("┃ doc.md\n┃\n┃   [Docs](https://example.com/a \"class='x'\")\n┃\n┃ ▶ Then [Bad]").count(),
        1,
        "{stderr}"
    );
    assert_eq!(stderr.matches("Run `md clean`").count(), 1, "{stderr}");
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
    let mut sites = common::shown_sites(&stderr, "doc.md", BOTH_TITLES);
    sites.sort_unstable();
    assert_eq!(sites, [(5, 1), (7, 6)], "{stderr}");
    assert_eq!(stderr.matches("removed `key=value` form").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("is not a JSON5 object").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("Run `md clean`").count(), 1, "{stderr}");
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
    render_denied_link_title_warning(LEGACY);
}

#[test]
fn render_denial_keeps_the_malformed_title_location() {
    render_denied_link_title_warning(MALFORMED);
}

/// `md render --deny <code>` stops before the page with the failure's
/// records as log entries: the denied warning keeps its `Warning` label and
/// location, and the other, which the stop held back, is reported once beside
/// it, as a data output reports both.
fn render_denied_link_title_warning(code: &str) {
    let fixture = CliProcessFixture::named("link-title-deny-render");
    let path = fixture.write_file("cwd/doc.md", BOTH_TITLES);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["render", "--output", "markdown", "--deny", code]).arg(&path).output().unwrap();

    let raw = String::from_utf8_lossy(&output.stderr);
    assert!(!raw.contains('\x1b'), "{raw:?}");
    let stderr = common::unwrapped(&raw);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(raw.lines().filter(|line| line.starts_with("■ Warning: ") && line.ends_with(&format!("({code})"))).count(), 1, "{raw}");
    assert_eq!(raw.matches("■ ").count(), 2, "{raw}");
    let mut sites = common::shown_sites(&raw, "doc.md", BOTH_TITLES);
    sites.sort_unstable();
    assert_eq!(sites, [(5, 1), (7, 6)], "{stderr}");
    // Each entry's title names its link's destination.
    for destination in ["https://example.com/a", "https://example.com/b"] {
        assert_eq!(raw.lines().filter(|line| line.starts_with("■ Warning: ") && line.contains(destination)).count(), 1, "{raw}");
    }
    assert_eq!(stderr.matches("Run `md clean`").count(), 1, "{stderr}");
}

/// `md compose --deny <code>` stops before the document with the failure's
/// records as log entries, as `md render` does: the denied warning keeps its
/// `Warning` label, and the earlier one the stop held back is reported once
/// beside it, as the data output reports both.
fn denied_link_title_warning(command: &str, code: &str) {
    let fixture = CliProcessFixture::named("link-title-deny");
    let path = fixture.write_file("cwd/doc.md", BOTH_TITLES);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args([command, "--output", "markdown", "--deny", code]).arg(&path).output().unwrap();

    let raw = String::from_utf8_lossy(&output.stderr);
    assert!(!raw.contains('\x1b'), "{raw:?}");
    let stderr = common::unwrapped(&raw);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(raw.lines().filter(|line| line.starts_with("■ Warning: ") && line.ends_with(&format!("({code})"))).count(), 1, "{raw}");
    assert_eq!(raw.matches("■ ").count(), 2, "{raw}");
    let mut sites = common::shown_sites(&raw, "doc.md", BOTH_TITLES);
    sites.sort_unstable();
    assert_eq!(sites, [(5, 1), (7, 6)], "{stderr}");
    // Each entry's title names its link's destination.
    for destination in ["https://example.com/a", "https://example.com/b"] {
        assert_eq!(raw.lines().filter(|line| line.starts_with("■ Warning: ") && line.contains(destination)).count(), 1, "{raw}");
    }
    assert_eq!(stderr.matches("Run `md clean`").count(), 1, "{stderr}");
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
