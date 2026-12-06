//! End-to-end `md compose` coverage for the schema-enhancements function
//! migration: calls whose arguments the coercion engine converts compose to
//! their converted results, a call that cannot bind fails the command with
//! the binder's type error, and a call proven wrong at design time rejects
//! the document before anything is evaluated.

use crate::common;

use common::CliProcessFixture;

/// Numeric text converts for `min`, a number converts to text for `upper`,
/// `number` recovers through its fallback, and `keys` keeps the frontmatter
/// map's written key order.
#[test]
fn converted_calls_compose_to_their_results() {
    let fixture = CliProcessFixture::named("converted_calls_compose_to_their_results");
    let document = fixture.write_file(
        "cwd/doc.md",
        "---\nmeta:\n  b: 1\n  a: 2\n---\n{{ min(\"4\", 5) }}\n\n{{ upper(2026) }}\n\n{{ number(\"pear\", 7) }}\n\n{{ keys(meta) }}\n",
    );

    let output = fixture.command().arg("compose").arg(&document).output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "4\n\n2026\n\n7\n\n[\"b\",\"a\"]\n");
}

/// `number("pear")` has no fallback, so the call does not bind: the command
/// fails with the call check's type error, as its data output reports it,
/// and writes no document.
#[test]
fn an_unbindable_call_fails_compose_with_the_type_error() {
    let fixture = CliProcessFixture::named("an_unbindable_call_fails_compose_with_the_type_error");
    let document = fixture.write_file("cwd/doc.md", "---\ntitle: Pear\n---\n{{ number(\"pear\") }}\n");

    let output = fixture.command().arg("compose").arg(&document).output().unwrap();

    let stderr = biscuit_test_harness::strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "no document on stdout: {}", String::from_utf8_lossy(&output.stdout));
    for part in [
        "(expression/arguments/invalid-type)",
        "Wrong Argument Type: number",
        "argument 1 (`x`) expects numberlike but is text; the value does not convert",
        "┃ doc.md:4:",
        "┃ 4 │ {{ number(\"pear\") }}",
    ] {
        assert!(stderr.contains(part), "{part:?} missing from:\n{stderr}");
    }
}

/// A call the design-time check proves wrong rejects the document even in a
/// branch that never runs, before anything else of it is evaluated: the
/// approved frontmatter command never runs and no document is written.
#[test]
fn a_proven_bad_call_in_a_dead_branch_rejects_before_any_evaluation() {
    let fixture = CliProcessFixture::named("a_proven_bad_call_in_a_dead_branch_rejects_before_any_evaluation");
    let sentinel = fixture.workspace_path().join("precheck-ran");
    let document = fixture.write_file(
        "cwd/doc.md",
        &format!(
            "---\n$schema:\n  flag: boolean(required)\nflag: true\nstamp: \"$(touch {})\"\n---\n\
             {{{{ true ? 'ok' : min(flag, 5) }}}}\n",
            sentinel.display()
        ),
    );
    fixture.shell_permissions(&["prefix touch"]);

    // `touch` is the approved side effect that must not run.
    let output = fixture.command_builder().host_path().build().arg("compose").arg(&document).output().unwrap();

    let stderr = biscuit_test_harness::strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "no document on stdout: {}", String::from_utf8_lossy(&output.stdout));
    for part in ["Wrong Argument Type: min", "argument 1 (`a`) expects number but is boolean", "true ? 'ok' : min(flag, 5)", "┃ doc.md:7:"] {
        assert!(stderr.contains(part), "{part:?} missing from:\n{stderr}");
    }
    assert!(!sentinel.exists(), "the frontmatter command ran before the rejection");
}
