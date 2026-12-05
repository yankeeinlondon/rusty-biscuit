use crate::common;
use common::CliProcessFixture;

/// Strips ANSI CSI escape sequences so a captured heading line compares as plain
/// text even if a trailing reset survives under `NO_COLOR`.
fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[test]
fn errors_default_exits_zero_and_lists_representative_codes() {
    let assert = CliProcessFixture::named("errors-command")
        .command()
        .env("COLUMNS", "200")
        .args(["errors"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(!stdout.is_empty(), "errors report should produce stdout");

    // Representative codes from across the registry.
    for code in [
        "agent/plan-capped",
        "parameters/missing-file",
        "system/file/not-readable",
    ] {
        assert!(
            stdout.contains(code),
            "errors report should list `{code}`; got:\n{stdout}"
        );
    }

    // Column headers mirror the documented contract.
    for header in ["Code", "Severity", "Detail"] {
        assert!(
            stdout.contains(header),
            "errors report should have `{header}` column; got:\n{stdout}"
        );
    }

    // At least one detail field name is surfaced (the `err.detail.*` keys).
    assert!(
        stdout.contains("provider"),
        "errors report should show the `provider` detail field; got:\n{stdout}"
    );
    assert!(
        stdout.contains("reference"),
        "errors report should show the `reference` detail field; got:\n{stdout}"
    );
}

#[test]
fn errors_default_lists_every_code_contiguously() {
    // Each `err.code` is the copyable string an author pastes into a `when:`
    // clause, so the human report must contain it as one unbroken substring —
    // never wrapped across the `Code` cell. Guards against any future code being
    // silently split out of the introspection surface.
    let assert = CliProcessFixture::named("errors-command")
        .command()
        .env("COLUMNS", "200")
        .args(["errors"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    for code in darkmatter::lifecycle::host_profile::builtin_error_codes("claudine").keys() {
        assert!(
            stdout.contains(code),
            "errors report must list `{code}` as a contiguous string; got:\n{stdout}"
        );
    }
}

#[test]
fn errors_default_groups_by_category() {
    let assert = CliProcessFixture::named("errors-command")
        .command()
        .env("COLUMNS", "200")
        .args(["errors"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    // Category headings render as standalone lines (not just code prefixes).
    for category in ["agent", "parameters", "system", "internal"] {
        assert!(
            stdout
                .lines()
                .any(|line| strip_ansi(line).trim() == category),
            "errors report should have a `{category}` category heading; got:\n{stdout}"
        );
    }
}

#[test]
fn errors_json_emits_valid_array_with_known_code() {
    let assert = CliProcessFixture::named("errors-command")
        .command()
        .args(["errors", "--json"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("errors --json must emit valid JSON");

    let array = parsed.as_array().expect("errors --json must be an array");
    assert!(!array.is_empty(), "errors --json array must not be empty");

    let plan_limit = array
        .iter()
        .find(|entry| entry["code"] == "agent/plan-capped")
        .expect("errors --json must contain agent/plan-capped");
    assert_eq!(plan_limit["type"], "agent");
    assert_eq!(plan_limit["subtype"], "plan-capped");
    assert!(
        plan_limit["detail"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "provider"),
        "agent/plan-capped detail must carry provider; got: {plan_limit}"
    );
}

#[test]
fn errors_json_covers_every_registered_code() {
    let assert = CliProcessFixture::named("errors-command")
        .command()
        .args(["errors", "--json"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let count = parsed.as_array().unwrap().len();
    assert_eq!(
        count,
        darkmatter::lifecycle::host_profile::builtin_error_codes("claudine").len(),
        "errors --json must surface every code in the registry"
    );
}
