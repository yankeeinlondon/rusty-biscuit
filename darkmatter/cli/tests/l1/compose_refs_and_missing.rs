use crate::common;

use common::CliProcessFixture;
use predicates::prelude::*;

#[test]
fn test_compose_scalar_ctx_without_allow_override_fails() {
    let fixture = CliProcessFixture::named("test_compose_scalar_ctx_without_allow_override_fails");
    fixture
        .command()
        .args(["compose", "-", "--disable", "baseline-schema"])
        .write_stdin("---\nctx: hello\n---\n# Test {{ ctx.today }}")
        .assert()
        .failure()
        .stderr(predicate::str::is_match(r"(?m)^■ Error: [^\n]+ \(parameters/invalid-type\)$").unwrap())
        .stderr(predicate::str::contains("must be a mapping (object), but it is string"));
}

#[test]
fn test_compose_scalar_ctx_with_allow_override_succeeds() {
    let fixture = CliProcessFixture::named("test_compose_scalar_ctx_with_allow_override_succeeds");
    // `--allow ctx-override` downgrades the error to a warning
    fixture
        .command()
        .args([
            "compose",
            "-",
            "--allow", "ctx-override",
            "--disable", "baseline-schema",
        ])
        .write_stdin("---\nctx: hello\n---\n# Test")
        .assert()
        .success()
        .stderr(predicate::str::contains("is not a mapping, so it replaced the built-in context"));
}

#[test]
fn test_compose_object_ctx_collision_emits_warning() {
    let fixture = CliProcessFixture::named("test_compose_object_ctx_collision_emits_warning");
    // A document with an object ctx that collides with runtime keys should
    // succeed but emit a collision warning on stderr.
    fixture
        .command()
        .args(["compose", "-", "--disable", "baseline-schema"])
        .write_stdin("---\nctx:\n  today: custom-value\n---\n# Test")
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "conflict with those provided by Darkmatter",
        ));
}

/// - emits the error code (`transclude/cycle`) on stderr,
/// - emits a human-readable summary (`cycle detected`),
/// - emits the hint of its log entry.
#[test]
fn test_block_rendering_transclusion_cycle_tty() {
    let fixture = CliProcessFixture::named("test_block_rendering_transclusion_cycle_tty");
    assert!(fixture.initialize_repository());
    let a = fixture.write_file("cwd/a.md", "# A\n\n::file ./b.md\n");
    fixture.write_file("cwd/b.md", "# B\n\n::file ./a.md\n");

    fixture
        .command()
        .arg("compose")
        .arg(&a)
        .assert()
        .failure()
        .stderr(predicate::str::is_match(r"(?m)^■ Error: [^\n]+ \(transclude/cycle\)$").unwrap())
        .stderr(predicate::str::contains("already being included"))
        .stderr(predicate::str::contains("Remove one of these inclusions"));
}

/// Non-TTY block rendering: the same cycle error must still produce
/// readable plain text (optimistic 80-column render) when stderr is
/// piped. `assert_cmd` runs commands with piped stdio by default, so
/// this test naturally exercises the non-TTY branch in `main.rs`.
#[test]
fn test_block_rendering_transclusion_cycle_non_tty() {
    let fixture = CliProcessFixture::named("test_block_rendering_transclusion_cycle_non_tty");
    assert!(fixture.initialize_repository());
    let a = fixture.write_file("cwd/a.md", "# A\n\n::file ./b.md\n");
    fixture.write_file("cwd/b.md", "# B\n\n::file ./a.md\n");

    let output = fixture.command().arg("compose").arg(&a).output().unwrap();

    assert!(!output.status.success(), "expected non-zero exit code");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("already being included"),
        "stderr should contain human-readable summary in non-TTY mode\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains("Remove one of these inclusions"),
        "stderr should contain the entry's remedy in non-TTY mode\nstderr:\n{stderr}"
    );
}
