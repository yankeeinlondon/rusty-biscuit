//! End-to-end `md compose` coverage for the call warnings (criterion 20): a
//! category 3 call composes successfully, and each such argument, in the
//! body or in a lifecycle `when`, is one warning on stderr naming the call,
//! its authored position, and its category; under `--deny all` the same document
//! fails. A category 5 call in the same position fails the command with no
//! document on stdout.

use crate::common;

use common::CliProcessFixture;

const DOCUMENT: &str = "---
$schema:
  label: string
label: \"7\"
composed:
  - when: min(label, 5) > 100
    then:
      - stdout: never
---
Body {{ min(label, 5) }}
";

#[test]
fn a_category_3_call_composes_with_one_warning_per_argument() {
    let fixture = CliProcessFixture::named("compose_call_warnings");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);

    let output = fixture.command().arg("compose").arg(&document).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(stdout.trim_end(), "Body 5", "stderr: {stderr}");
    assert_eq!(stderr.matches("might not have a type the function accepts").count(), 2, "{stderr}");
    assert_eq!(stderr.matches("Wrong Argument Type: min").count(), 2, "each warning names the call: {stderr}");
    assert_eq!(stderr.matches("argument 1 (`a`) expects number but is string").count(), 2, "{stderr}");
    assert_eq!(stderr.lines().filter(|line| line.trim() == "┃ doc.md:6:15").count(), 1, "the lifecycle call's argument: {stderr}");
    assert_eq!(stderr.lines().filter(|line| line.trim() == "┃ doc.md:10:13").count(), 1, "the body call's argument: {stderr}");
    assert_eq!(stderr.matches("(expression/arguments/invalid-type)").count(), 2, "one entry per argument: {stderr}");
    assert!(!stderr.contains("\\("), "prepared text must not retain legacy escaping: {stderr}");
    // Each warning shows the authored line of its own call, inside the
    // frontmatter or the body that wrote it.
    let stderr = stderr.replace("\r\n", "\n");
    let rows: Vec<&str> = stderr.lines().map(str::trim).collect();
    let block = |expected: &[&str]| rows.windows(expected.len()).filter(|window| *window == expected).count();
    let lifecycle =
        ["┃ doc.md:6:15", "┃   label: \"7\"", "┃   composed:", "┃ ▶   - when: min(label, 5) > 100", "┃                 ^", "┃       then:", "┃         - stdout: never"];
    assert_eq!(block(&lifecycle), 1, "{stderr}");
    assert_eq!(block(&["┃ doc.md:10:13", "┃ ▶ Body {{ min(label, 5) }}", "┃               ^"]), 1, "{stderr}");
    let data = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();
    assert!(data.status.success(), "{}", String::from_utf8_lossy(&data.stdout));
    assert!(data.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&data.stdout).unwrap();
    let warnings = report["diagnostics"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{report:#}");
    for warning in warnings {
        assert_eq!(warning["detail"]["reason"], "uncertain", "{warning:#}");
        assert_eq!(warning["detail"]["name"], "min", "{warning:#}");
        assert_eq!(warning["detail"]["arguments"][0]["position"], 1, "{warning:#}");
        assert_eq!(warning["detail"]["arguments"][0]["parameter"], "a", "typed operands stay unescaped: {warning:#}");
        let message = warning["message"].as_str().unwrap();
        assert!(!message.contains("min(label, 5)") && !message.contains('▶'), "no excerpt in a machine message: {warning:#}");
    }
}

#[test]
fn a_category_5_call_fails_with_no_document() {
    let fixture = CliProcessFixture::named("compose_call_warnings_rejected");
    let document = fixture.write_file("cwd/doc.md", &DOCUMENT.replace("Body {{ min(label, 5) }}", "Body {{ min(true, 5) }}"));

    let output = fixture.command().arg("compose").arg(&document).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_ne!(output.status.code(), Some(0), "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&output.stdout));
    assert!(stderr.contains("Wrong Argument Type: min") && stderr.contains("expects number but is boolean"), "{stderr}");
}

/// A rejected call in a lifecycle `when` is located in the frontmatter that
/// wrote it, as the warning for the same position is.
#[test]
fn a_rejected_lifecycle_call_shows_its_authored_line_between_its_neighbors() {
    let fixture = CliProcessFixture::named("compose_call_warnings_rejected_lifecycle");
    let document = fixture.write_file("cwd/doc.md", &DOCUMENT.replace("when: min(label, 5) > 100", "when: min(true, 5) > 100"));

    let output = fixture.command().arg("compose").arg(&document).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");

    assert_ne!(output.status.code(), Some(0), "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&output.stdout));
    assert!(stderr.contains("■ Error") && stderr.contains("expects number but is boolean"), "{stderr}");
    let rows: Vec<&str> = stderr.lines().map(str::trim).collect();
    let expected =
        ["┃ doc.md:6:15", "┃   label: \"7\"", "┃   composed:", "┃ ▶   - when: min(true, 5) > 100", "┃                 ^", "┃       then:", "┃         - stdout: never"];
    assert_eq!(rows.windows(expected.len()).filter(|window| *window == expected).count(), 1, "{stderr}");
}

#[test]
fn deny_all_fails_the_category_3_document() {
    let fixture = CliProcessFixture::named("compose_call_warnings_denied");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);
    // The lifecycle-free body alone takes the composition path.
    let body_only = fixture.write_file("cwd/body.md", "---\n$schema:\n  label: string\nlabel: \"7\"\n---\nBody {{ min(label, 5) }}\n");

    for path in [&document, &body_only] {
        let output = fixture.command().args(["compose", "--deny", "all"]).arg(path).output().unwrap();
        let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.status.code(), Some(1), "{}: {stderr}", path.display());
        assert!(output.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&output.stdout));
        // A denied warning keeps its grade; the status says the run failed.
        assert_eq!(stderr.matches("(expression/arguments/invalid-type)").count(), 1, "{stderr}");
        assert!(!stderr.contains("■ Error"), "{stderr}");
        assert!(stderr.contains("might not have a type the function accepts"), "the severity and message are unchanged: {stderr}");
    }
}

#[test]
fn an_invalid_call_in_an_empty_callback_rejects_before_execution() {
    let fixture = CliProcessFixture::named("compose_callback_call_rejected");
    let document = fixture.write_file("cwd/doc.md", "Body {{ map([], x => min(true, 5)) }}\n");
    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();
    assert_ne!(output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["document"].is_null(), "{report}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|diagnostic| {
        diagnostic["code"] == "expression/arguments/invalid-type"
            && diagnostic["message"].as_str().unwrap().contains("min")
    }), "{report}");
}

#[test]
fn callback_expressions_compose_through_frontmatter_body_and_conditions() {
    let fixture = CliProcessFixture::named("compose_callback_surfaces");
    let document = fixture.write_file("cwd/doc.md", "---\nselected: \"{{ filter([1, 2, 3], n => n > 1) }}\"\n---\n::block when=\"map(selected, n -> n * 2)\"\n{{ map(selected, n => n * 2) }}\n::end-block\n");
    let output = fixture.command().arg("compose").arg(&document).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "[4,6]");
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn a_misplaced_lambda_has_a_located_cli_diagnostic_and_no_document() {
    let fixture = CliProcessFixture::named("compose_misplaced_callback");
    let document = fixture.write_file("cwd/doc.md", "before\n{{ n => n }}\n");
    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["document"].is_null(), "{report}");
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "expression/malformed", "{report}");
    assert!(diagnostic.to_string().contains("doc.md"), "{report}");
    assert_eq!(diagnostic["location"]["line"], 2, "{report}");
    assert_eq!(diagnostic["location"]["column"], 1, "{report}");
}

#[test]
fn a_callback_file_failure_keeps_key_context_location_and_no_document() {
    let fixture = CliProcessFixture::named("compose_callback_failure");
    let document = fixture.write_file("cwd/doc.md", "before\n{{ map({team: [1]}, {value} => filter(value, n => frontmatter('./missing.md'))) }}\n");
    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["document"].is_null(), "{report}");
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "transclude/missing-file", "{report}");
    assert!(diagnostic.to_string().contains("doc.md"), "{report}");
    assert_eq!(diagnostic["location"]["line"], 2, "{report}");
    assert_eq!(diagnostic["location"]["column"], 1, "{report}");
    assert_eq!(diagnostic["trail"], serde_json::json!([
        {"frame": "iteration", "collection": "map", "label": "team"},
        {"frame": "iteration", "collection": "filter", "label": 0}
    ]), "{report}");
}

/// A handler that misuses a member of the error it guards for is refused
/// before any of the document's actions runs.
#[test]
fn a_call_the_guarded_error_can_never_satisfy_is_refused_before_anything_runs() {
    let fixture = CliProcessFixture::named("compose_error_record_calls");
    for (index, (code, read)) in [
        ("err.code == 'data/malformed'", "err.detail.data_location.column"),
        ("err.code == 'lifecycle/failed' && err.cause.code == 'data/malformed'", "err.cause.detail.data_location.column"),
    ].into_iter().enumerate() {
        let written = |expression: &str| format!(
            "---\ninitialize:\n  - stderr: initialize ran\nfailed:\n  - when: \"{code} && {read} != null\"\n    then:\n      - warn: \"{{{{ {expression} }}}}\"\n---\nBody\n"
        );
        let refused = fixture.write_file(format!("cwd/refused-{index}.md"), &written(&format!("keys({read})")));
        let output = fixture.command().arg("compose").arg(&refused).output().unwrap();
        let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));
        assert_ne!(output.status.code(), Some(0), "{stderr}");
        assert!(output.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&output.stdout));
        assert!(stderr.contains("Wrong Argument Type: keys") && stderr.contains("number(integer)"), "{stderr}");
        assert!(!stderr.contains("initialize ran"), "{stderr}");

        let accepted = fixture.write_file(format!("cwd/accepted-{index}.md"), &written(&format!("{read} + 1")));
        let output = fixture.command().arg("compose").arg(&accepted).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        assert!(stderr.contains("initialize ran"), "{stderr}");
    }
}

/// A guarded `::file` whose target holds an uncertain call: inactive, the
/// target is never reached, so `--deny all` composes it and no advisory is
/// reported; active, the advisory is reported at its authored argument and
/// `--deny all` stops the document at the target.
fn guarded_target_document(enabled: bool) -> String {
    format!(
        "---\nyear: \"2026\"\nenabled: {enabled}\n$schema:\n  year: string\n  enabled: boolean\n---\nIntro\n\n::file \"./reports/{{{{ min(year, 2025) }}}}.md\" when=\"enabled\"\n\nOutro\n"
    )
}

#[test]
fn an_unreached_guarded_target_reports_no_call_advisory_under_deny_all() {
    let fixture = CliProcessFixture::named("compose_call_warnings_unreached_target");
    let document = fixture.write_file("cwd/doc.md", &guarded_target_document(false));

    let output = fixture.command().args(["compose", "--deny", "all", "--output", "json"]).arg(&document).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#}");
    assert_eq!(report["diagnostics"], serde_json::json!([]), "{report:#}");
}

#[test]
fn a_reached_guarded_target_reports_its_call_advisory_and_deny_all_blocks_it() {
    let fixture = CliProcessFixture::named("compose_call_warnings_reached_target");
    fixture.write_file("cwd/reports/2025.md", "REPORT\n");
    let document = fixture.write_file("cwd/doc.md", &guarded_target_document(true));

    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#}");
    let [warning] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("one advisory: {report:#}") };
    assert_eq!(warning["code"], "expression/arguments/invalid-type", "{warning:#}");
    assert_eq!((&warning["location"]["line"], &warning["location"]["column"]), (&serde_json::json!(10), &serde_json::json!(26)), "{warning:#}");

    let output = fixture.command().args(["compose", "--deny", "all", "--output", "json"]).arg(&document).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{report:#}");
    let codes: Vec<_> = report["diagnostics"].as_array().unwrap().iter().map(|diagnostic| diagnostic["code"].clone()).collect();
    assert_eq!(codes, [serde_json::json!("expression/arguments/invalid-type")], "{report:#}");
}
