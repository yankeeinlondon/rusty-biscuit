//! End-to-end `md compose` coverage for `interpolate/undefined-untyped`: a
//! constant member selector whose base has a known closed object type that
//! does not declare the member composes with one located warning, and
//! `--deny` with the code or `all` turns that warning into a failure with no
//! deliverable, its entry still graded a warning.

use crate::common;

use common::CliProcessFixture;

const CODE: &str = "interpolate/undefined-untyped";

const DOCUMENT: &str = "---
$schema:
  server: \"{ name: string, port: number }\"
server: { name: web, port: 80 }
---
x {{ server.nmae }}
";

#[test]
fn an_undeclared_member_composes_with_a_located_warning() {
    let fixture = CliProcessFixture::named("compose_member_warnings");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);

    let output = fixture.command().arg("compose").arg(&document).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));

    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(stdout.trim_end(), "x", "the missing member renders empty; stderr: {stderr}");
    assert_eq!(stderr.matches(&format!("■ Warning: Undefined Member: nmae of server ({CODE})")).count(), 1, "one warning entry: {stderr}");
    assert!(stderr.contains("A substitution reads `nmae` of `server`, but `server` is declared as `{name: string,port: number} | null`, which has no such member."), "{stderr}");
    assert_eq!(common::shown_sites(&String::from_utf8_lossy(&output.stderr), "doc.md", DOCUMENT), [(6, 13)], "the selector's position: {stderr}");
}

/// The warning's entry on a pinned-width plain stderr: its header, message,
/// and launch-relative location, as separate rows of the entry, and no
/// escape bytes.
#[test]
fn the_warning_is_one_plain_entry_on_stderr() {
    let fixture = CliProcessFixture::named("compose_member_warnings_entry");
    fixture.write_file("cwd/doc.md", DOCUMENT);

    let output = fixture
        .command_builder()
        .rendering_input("MD_TEST_STDERR_COLUMNS", "120")
        .build()
        .args(["compose", "doc.md"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");

    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(!stderr.contains('\x1b'), "a piped stderr is plain: {stderr:?}");
    let rows: Vec<&str> = stderr.lines().collect();
    assert_eq!(rows.first().copied(), Some(""), "{stderr}");
    assert_eq!(rows.get(1).copied(), Some(format!("■ Warning: Undefined Member: nmae of server ({CODE})").as_str()), "{stderr}");
    assert!(rows.contains(&"┃ A substitution reads `nmae` of `server`, but `server` is declared as `{name: string,port: number} | null`, which has"), "{stderr}");
    assert!(rows.contains(&"┃ doc.md"), "{stderr}");
}

fn assert_denied_without_a_document(fixture_name: &str, selector: &str) {
    let fixture = CliProcessFixture::named(fixture_name);
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);

    let output = fixture.command().args(["compose", "--deny", selector]).arg(&document).output().unwrap();
    let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));

    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&output.stdout));
    // One entry, still graded a warning: the status says the run failed.
    assert_eq!(stderr.matches(&format!("■ Warning: Undefined Member: nmae of server ({CODE})")).count(), 1, "{stderr}");
    assert!(!stderr.contains("■ Error"), "{stderr}");
    assert!(stderr.contains("Undefined Member: nmae of server"), "the message is unchanged: {stderr}");
    assert_eq!(common::shown_sites(&String::from_utf8_lossy(&output.stderr), "doc.md", DOCUMENT), [(6, 13)], "the selector's position: {stderr}");
}

#[test]
fn denying_the_code_fails_with_no_document() {
    assert_denied_without_a_document("compose_member_warnings_deny_code", CODE);
}

#[test]
fn denying_all_fails_with_no_document() {
    assert_denied_without_a_document("compose_member_warnings_deny_all", "all");
}

#[test]
fn the_json_envelope_carries_the_located_warning() {
    let fixture = CliProcessFixture::named("compose_member_warnings_json");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);

    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|diagnostic| diagnostic["code"] == CODE).collect();
    assert_eq!(warnings.len(), 1, "{report}");
    assert_eq!(warnings[0]["severity"], "warn", "{report}");
    // Line 6 is the body line; column 13 is the `nmae` segment after `x {{ server.`.
    assert_eq!(warnings[0]["location"]["line"], 6, "{report}");
    assert_eq!(warnings[0]["location"]["column"], 13, "{report}");
}

#[test]
fn compose_help_lists_the_code() {
    let fixture = CliProcessFixture::named("compose_member_warnings_help");
    let output = fixture.command().args(["compose", "--help"]).output().unwrap();
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(help.contains(CODE), "{help}");
}

/// A composition that fails after reading an undeclared member, in the same
/// `::file` condition, still reports the member warning beside its error in
/// the structured output, with nothing on stderr. (Only composition evaluates
/// a transclusion condition; the reference check that runs first does not.)
#[test]
fn a_failed_composition_keeps_the_earlier_member_warning() {
    let fixture = CliProcessFixture::named("compose_member_warnings_failure_json");
    fixture.write_file("cwd/child.md", "child\n");
    let document = fixture.write_file(
        "cwd/doc.md",
        &DOCUMENT.replace(
            "x {{ server.nmae }}",
            "::file ./child.md when=\"[server.nmae, load_data('absent.yaml', 'string[]')]\"",
        ),
    );

    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let diagnostics = report["diagnostics"].as_array().unwrap();
    let warnings: Vec<_> = diagnostics.iter().filter(|diagnostic| diagnostic["code"] == "condition/undefined-untyped").collect();
    assert_eq!(warnings.len(), 1, "{report}");
    assert_eq!(warnings[0]["severity"], "warn", "{report}");
    // Line 6 is the body line; column 33 is the `nmae` segment after
    // `::file ./child.md when="[server.`.
    assert_eq!(warnings[0]["location"]["line"], 6, "{report}");
    assert_eq!(warnings[0]["location"]["column"], 33, "{report}");
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["severity"] == "error"
            && diagnostic["code"] == "transclude/missing-file"
            && diagnostic["detail"]["reference"] == "absent.yaml"),
        "the original error names the absent file: {report}"
    );
}

/// The reference check `md compose` runs before composition is passive
/// discovery: it reports no member warning, so a body expression that fails
/// there stops the run with its error alone. Composition never observed the
/// read, so there is no earlier member warning to keep.
#[test]
fn a_reference_check_failure_reports_no_member_warning() {
    let fixture = CliProcessFixture::named("compose_member_warnings_reference_check");
    let document = fixture.write_file(
        "cwd/doc.md",
        &DOCUMENT.replace(
            "x {{ server.nmae }}",
            "x {{ [server.nmae, load_data('absent.yaml', 'string[]')] }}",
        ),
    );

    let output = fixture.command().args(["compose", "--output", "json"]).arg(&document).output().unwrap();

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let diagnostics = report["diagnostics"].as_array().unwrap();
    assert!(!diagnostics.iter().any(|diagnostic| diagnostic["code"] == CODE), "{report}");
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["severity"] == "error"
            && diagnostic["code"] == "transclude/missing-file"
            && diagnostic["detail"]["reference"] == "absent.yaml"),
        "the reference check's error names the absent file: {report}"
    );
}
