//! End-to-end `md compose` coverage for Requirement 4 of the
//! dasherized-identifiers spec
//! (`darkmatter/features/2026-09-15-dasherized-identifiers`): an undeclared
//! property is reported once on stderr with its file and line, the command
//! still succeeds with the value rendered empty, and stdout carries only the
//! document.

use crate::common;

use common::CliProcessFixture;

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn compose(name: &str, relative: &str, content: &str, extra: &[&str]) -> Run {
    let fixture = CliProcessFixture::named(name);
    let document = fixture.write_file(format!("cwd/{relative}"), content);

    let output = fixture
        .command()
        .arg("compose")
        .arg(&document)
        .args(extra)
        .output()
        .unwrap();

    Run {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

const UNDECLARED: &str = "---\ntitle: T\n---\n[{{ iteration-1 }}]\n\n[{{ iteration-1 }}]\n";

#[test]
fn compose_reports_an_undeclared_property_once_and_still_succeeds() {
    let run = compose(
        "compose_reports_once_and_still_succeeds",
        "doc.md",
        UNDECLARED,
        &[],
    );

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    assert_eq!(run.stdout.trim_end(), "[]\n\n[]", "the value renders empty");
    assert_eq!(run.stderr.matches("■ Warning: Undefined Variable: iteration-1 (interpolate/undefined-untyped)").count(), 1, "{}", run.stderr);
    assert_eq!(run.stderr.matches("■ ").count(), 1, "{}", run.stderr);
    assert!(run.stderr.contains("Undefined Variable: iteration-1"), "{}", run.stderr);
    assert!(
        run.stderr.contains("┃ ▶ [{{ iteration-1 }}]\n┃   ^^^^^^^^^^^^^^^^^^^\n┃\n┃   [{{ iteration-1 }}]\n"),
        "the first read is marked, with the second below it: {}",
        run.stderr
    );
    assert!(!run.stdout.contains("undeclared"), "warnings stay on stderr: {}", run.stdout);
}

#[test]
fn compose_is_silent_for_a_root_supplied_with_set_even_when_null() {
    let run = compose(
        "compose_is_silent_for_a_root_supplied_with_set_even_when_null",
        "doc.md",
        UNDECLARED,
        &["--set", r#"{"iteration-1": null}"#],
    );

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    assert!(!run.stderr.contains("undeclared"), "{}", run.stderr);
}

#[test]
fn compose_reports_only_the_schema_failure_for_an_unset_required_root() {
    let run = compose(
        "compose_reports_only_the_schema_failure_for_an_unset_required_root",
        "doc.md",
        "---\n$schema:\n  iteration-1: number(required)\n---\n[{{ iteration-1 }}]\n",
        &[],
    );

    assert_eq!(run.code, Some(1), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "{}", run.stdout);
    assert!(run.stderr.contains("iteration-1"), "{}", run.stderr);
    assert!(!run.stderr.contains("undeclared"), "one issue, one message: {}", run.stderr);
}

/// `--output json` carries the warning as one diagnostic; stderr stays empty.
#[test]
fn compose_json_output_carries_the_warning_as_one_diagnostic() {
    let run = compose(
        "compose_json_output_carries_the_warning_as_one_diagnostic",
        "doc.md",
        UNDECLARED,
        &["--output", "json"],
    );

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    let envelope: serde_json::Value = serde_json::from_str(&run.stdout).expect("stdout is one JSON document");
    let diagnostics = envelope["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(diagnostics.len(), 1, "{envelope:#}");
    assert_eq!(diagnostics[0]["code"], "interpolate/undefined-untyped", "{envelope:#}");
    assert!(run.stderr.is_empty(), "{}", run.stderr);
}

/// The entry displays the prepared warning and the authored location.
#[test]
fn compose_renders_an_underscored_path_literally() {
    let run = compose(
        "compose_renders_an_underscored_path_literally",
        "_partials/_part.md",
        "{{ some_root }}\n",
        &[],
    );

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    assert!(run.stderr.contains("Undefined Variable: some_root"), "{}", run.stderr);
    assert!(common::unwrapped(&run.stderr).contains("A substitution reads `some_root`, which has no value at run time"), "{}", run.stderr);
    assert!(run.stderr.lines().any(|line| line.ends_with("_part.md") && !line.contains(r"\_part.md")), "{}", run.stderr);
}

/// A direct argument to a `string | null` parameter handles its absence
/// whatever the function returns, so `--deny all` does not block it; the
/// same call nested in another call's argument still warns and is blocked.
#[test]
fn deny_all_accepts_a_direct_nullable_argument_and_blocks_a_nested_one() {
    let handled = compose(
        "deny_all_accepts_a_direct_nullable_argument",
        "doc.md",
        "---\ntitle: T\n---\n[{{ trim(x) }}] [{{ lower(y) }}] {{ is_null(z) }}\n",
        &["--deny", "all"],
    );
    assert_eq!(handled.code, Some(0), "stderr: {}", handled.stderr);
    assert_eq!(handled.stdout.trim_end(), "[] [] true");
    assert!(!handled.stderr.contains("undeclared"), "{}", handled.stderr);

    let nested = compose(
        "deny_all_blocks_a_nested_nullable_argument",
        "doc.md",
        "---\ntitle: T\n---\n{{ is_empty(trim(w)) }}\n",
        &["--deny", "all"],
    );
    assert_ne!(nested.code, Some(0), "stdout: {}", nested.stdout);
    let stderr = common::unwrapped(&nested.stderr);
    assert!(stderr.contains("interpolate/undefined-untyped"), "{stderr}");
    assert!(stderr.contains("Undefined Variable: w"), "the nested read names `w`: {stderr}");
}
