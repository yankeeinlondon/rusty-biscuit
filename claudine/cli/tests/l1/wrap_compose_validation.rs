//! Integration tests: compose argument validation, retired-flag rejection, and dry-run stdout/stderr separation.
//!
//! Split out of the `wrap_commands.rs` god file; shared fixtures live in
//! `common::wrap`.

#[cfg(unix)]
use predicates::str::contains;
use std::fs;
use crate::common;
use common::{CliProcessFixture, strip_ansi, write_dry_run_provider_stub};
#[cfg(unix)]
use common::write_executable;

fn assert_retired_wrapper_flag(flag: &str, replacement: &str) {
    let fixture = CliProcessFixture::named("wrap-retired-flag");
    fixture.seed_user_config();
    write_dry_run_provider_stub(fixture.bin_dir(), "claude");

    let assertion = fixture
        .command()
        .args(["claude", flag, "file.md"])
        .assert()
        .failure()
        .stdout(predicates::str::is_empty());
    let stderr = common::report_words(&String::from_utf8_lossy(&assertion.get_output().stderr));
    assert!(stderr.contains("parameters/removed"), "{stderr}");
    assert!(stderr.contains(&format!("{flag}` has been removed")), "{stderr}");
    assert!(stderr.split_whitespace().collect::<String>().contains(&replacement.split_whitespace().collect::<String>()), "{stderr}");
}

#[test]
fn compose_requires_positional_arg() {
    let fixture = CliProcessFixture::named("compose-requires-positional");
    let assert = fixture
        .command()
        .args(["compose"])
        .assert()
        .code(2);

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(plain.contains("ARG"), "usage should show ARG positional");
}

#[test]
fn compose_missing_file_with_setter_only() {
    let fixture = CliProcessFixture::named("compose-setter-only");
    let assert = fixture
        .command()
        .args(["compose", "key=val"])
        .assert()
        .code(1);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("missing file reference"),
        "expected missing-file error, got: {plain}"
    );
}

#[test]
fn compose_empty_key_setter_errors() {
    let fixture = CliProcessFixture::named("compose-empty-key-setter");
    let assert = fixture
        .command()
        .args(["compose", "=foo"])
        .assert()
        .code(1);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("setter key must not be empty"),
        "expected empty-key setter error, got: {plain}"
    );
}

/// A second bare word is a positional argument in `argv`, not a second file.
#[test]
fn compose_second_bare_word_is_a_positional_not_a_file() {
    let fixture = CliProcessFixture::named("compose-second-bare-word");
    let a = fixture.cwd().join("a.md");
    let b = fixture.cwd().join("b.md");
    fs::write(&a, "---\ntitle: a\n---\nArgs: {{ argv }}\n").unwrap();
    fs::write(&b, "---\n---\nbody\n").unwrap();
    // A clean check needs the chosen provider on `PATH`; it never runs it.
    write_dry_run_provider_stub(fixture.bin_dir(), "claude");

    let output = fixture
        .command()
        .args(["compose", "--claude", "--dry-run", a.to_str().unwrap(), b.to_str().unwrap()])
        .output()
        .unwrap();
    let plain = strip_ansi(&format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ));
    assert!(output.status.success(), "{plain}");
    assert!(!plain.contains("multiple"), "no multiple-file error: {plain}");
    let expected = format!("Args: [{}]", serde_json::json!(b.to_str().unwrap()));
    assert!(plain.contains(&expected), "expected {expected}: {plain}");
}

#[test]
fn compose_rejects_nonexistent_file() {
    let fixture = CliProcessFixture::named("compose-nonexistent-file");
    fixture
        .command()
        .args(["compose", "/nonexistent/path/to/file.md"])
        .assert()
        .code(1);
}

#[test]
fn compose_rejects_non_markdown_file() {
    let fixture = CliProcessFixture::named("compose-non-markdown-file");
    let txt_file = fixture.cwd().join("file.txt");
    fs::write(&txt_file, "hello").unwrap();

    fixture
        .command()
        .args(["compose", txt_file.to_str().unwrap()])
        .assert()
        .code(1);
}

#[cfg(unix)]
#[test]
fn compose_missing_explicit_system_prompt_fails_visibly() {
    let fixture = CliProcessFixture::named("compose-missing-system-prompt");
    let md_file = fixture.cwd().join("prompt.md");
    let missing_prompt = fixture.cwd().join("missing-system-prompt.md");
    fixture.seed_user_config();
    fs::write(&md_file, "---\ntitle: test\n---\nHello compose\n").unwrap();

    write_executable(&fixture.bin_dir().join("codex"), "#!/bin/sh\nexit 0\n");

    fixture
        .command()
        .args([
            "compose",
            "--codex",
            "--append-system-prompt",
            missing_prompt.to_str().unwrap(),
            md_file.to_str().unwrap(),
        ])
        .assert()
        .code(1)
        // The path is named, but the entry word-wraps it at the terminal
        // width, so match the file name's tail rather than the whole path — the
        // assertion is "the operator is told which file", not "the path is on
        // one line".
        .stderr(contains("The system prompt file"))
        .stderr(contains("system-prompt.md"))
        .stderr(contains("parameters/missing-file"));
}

#[cfg(unix)]
#[test]
fn no_cross_provider_retry_after_launch() {
    // Verifies that after a provider is launched and fails, Claudine
    // does NOT automatically retry with another provider. The exit code
    // from the single provider invocation is returned directly.
    let fixture = CliProcessFixture::named("compose-no-cross-provider-retry");
    let codex_marker = fixture.cwd().join("codex-launched");
    let claude_marker = fixture.cwd().join("claude-launched");
    fixture.seed_user_config();

    let md_file = fixture.cwd().join("test.md");
    fs::write(&md_file, "---\ntitle: test\n---\nPrompt body\n").unwrap();

    // Provider that exits with error code 42
    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
: > "$CODEX_MARKER"
exit 42
"#,
    );

    // Also install a "claude" that succeeds -- if retry happened, we'd see code 0
    write_executable(
        &fixture.bin_dir().join("claude"),
        r#"#!/bin/sh
: > "$CLAUDE_MARKER"
exit 0
"#,
    );

    // Explicitly select codex. It exits 42. No fallback to claude.
    fixture
        .command()
        .env("CODEX_MARKER", &codex_marker)
        .env("CLAUDE_MARKER", &claude_marker)
        .args(["compose", "--codex", md_file.to_str().unwrap()])
        .assert()
        .code(42);

    assert!(codex_marker.exists(), "the selected Codex shim must launch");
    assert!(
        !claude_marker.exists(),
        "Claudine must not launch a fallback Claude provider"
    );
}

#[test]
fn old_compose_inline_command_is_unknown() {
    // Verify that the old `compose-inline` command no longer exists
    let fixture = CliProcessFixture::named("compose-inline-retired-subcommand");
    fixture
        .command()
        .args(["compose-inline", "file.md"])
        .assert()
        .code(2); // clap returns 2 for unrecognized subcommands
}

#[test]
fn retired_compose_flag_rejected_in_wrapper() {
    assert_retired_wrapper_flag(
        "--compose",
        "Run claudine compose with the provider switch and the file instead.",
    );
}

#[test]
fn retired_frontmatter_prompt_flag_rejected_in_wrapper() {
    assert_retired_wrapper_flag(
        "--frontmatter-prompt",
        "Run claudine inline-compose with the provider switch and the file instead.",
    );
}

#[test]
fn retired_prompt_file_flag_rejected_in_wrapper() {
    assert_retired_wrapper_flag(
        "--prompt-file",
        "Run the provider's own CLI directly; claudine compose has different semantics.",
    );
}

/// Data/status discipline: under `compose --dry-run` the composed body is the
/// *only* thing on **stdout**; the check's report lands on **stderr**.
/// Verifies the two streams never cross.
#[cfg(unix)]
#[test]
fn compose_dry_run_body_only_on_stdout_metadata_on_stderr() {
    let fixture = CliProcessFixture::named("compose-dry-run-stream-discipline");
    fixture.seed_user_config();

    let md_file = fixture.cwd().join("doc.md");
    fs::write(
        &md_file,
        "---\nname: disc-doc\ndescription: a discipline doc\nagent: goose\n---\nBODY_MARKER_QQQ\n",
    )
    .unwrap();

    write_executable(&fixture.bin_dir().join("goose"), "#!/bin/sh\nexit 0\n");

    let output = fixture
        .command()
        .args(["compose", "--goose", "--dry-run", md_file.to_str().unwrap()])
        .output()
        .unwrap();

    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stderr:\n{stderr}");
    assert_eq!(stdout.trim(), "BODY_MARKER_QQQ", "stdout carries the composed body alone");
    assert!(
        stderr.contains("Dry run of doc.md (no commands run)") && stderr.contains("Previewed 1 of 1 task."),
        "stderr should carry the report; stderr was:\n{stderr}"
    );
    assert!(!stderr.contains("BODY_MARKER_QQQ"), "the body never reaches stderr:\n{stderr}");
}

/// `--quiet` and `--silent` have no effect on `compose --dry-run` output:
/// the body still lands on stdout and the report on stderr.
#[cfg(unix)]
#[test]
fn compose_dry_run_quiet_and_silent_are_no_op() {
    for flag in ["--quiet", "--silent"] {
        let fixture = CliProcessFixture::named("compose-dry-run-quiet-silent");
        fixture.seed_user_config();

        let md_file = fixture.cwd().join("doc.md");
        fs::write(
            &md_file,
            "---\nname: qs-doc\nagent: goose\n---\nBODY_MARKER_QQQ\n",
        )
        .unwrap();

        write_executable(&fixture.bin_dir().join("goose"), "#!/bin/sh\nexit 0\n");

        let output = fixture
            .command()
            .args([
                "compose",
                "--goose",
                "--dry-run",
                flag,
                md_file.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.status.code(), Some(0), "compose dry-run {flag} should succeed; stderr:\n{stderr}");
        assert!(
            stdout.contains("BODY_MARKER_QQQ"),
            "{flag} must not suppress the composed body on stdout; stdout was:\n{stdout}"
        );
        assert!(
            stderr.contains("Dry run of doc.md") && stderr.contains("Previewed 1 of 1 task."),
            "{flag} must not suppress the report on stderr; stderr was:\n{stderr}"
        );
    }
}

/// Late-binding lifecycle evaluation error (process-level, non-interactive):
/// an `initialize` stack whose `when:` guard calls an unknown function
/// *raises* at event time. Under DM2 this is a crashed expression,
/// not a clean `false` guard, so the run must surface a styled
/// `lifecycle evaluation error` to **stderr** and exit **non-zero** — never a
/// silent success. This is the setup-phase end-to-end proof for the
/// late-binding-error fix (the terminal-phase paths need a real provider run
/// and are covered by the L1 orchestration tests).
#[cfg(unix)]
#[test]
fn compose_initialize_when_evaluation_error_exits_non_zero() {
    let fixture = CliProcessFixture::named("compose-initialize-when-raise");
    fixture.seed_user_config();

    let md_file = fixture.cwd().join("prompt.md");
    fs::write(
        &md_file,
        "---\nname: late-bind\nagent: goose\ninitialize:\n  \
         - when: \"missing_root() == true\"\n    then: {stderr: \"ready\"}\n---\nBODY_MARKER_QQQ\n",
    )
    .unwrap();

    // A stub provider must exist on PATH for preflight, but the initialize
    // raise halts the run before it is ever launched.
    write_executable(&fixture.bin_dir().join("goose"), "#!/bin/sh\nexit 0\n");

    let output = fixture
        .command()
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(
        !output.status.success(),
        "a late-binding evaluation error must exit non-zero; stderr was:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(
        stderr.contains("(expression/unknown)") && stderr.contains("initialize"),
        "stderr must name the lifecycle evaluation error and the event; stderr was:\n{stderr}"
    );
    // Distinguishes a crashed guard from a clean `false` — the user must not
    // confuse a swallowed raise with a deliberately-skipped branch.
    assert!(
        stderr.contains("missing_root"),
        "stderr must distinguish a crashed guard from a clean false; stderr was:\n{stderr}"
    );
    // The provider was never launched: the composed body never reached stdout.
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("BODY_MARKER_QQQ"),
        "the body must not be sent after an initialize raise; stdout was:\n{stdout}"
    );
}

/// Late-binding lifecycle evaluation error swallowing — regression for the
/// previously-broken explicit-`error(...)` catch path. When `initialize.error`
/// routes the run to `failure` and the catch `failure.when:` guard calls an
/// unknown function, the run must surface the FAILURE evaluation error (the
/// latest lifecycle crash) to stderr and exit non-zero — not swallow it and
/// return only the original `error(...)` reason. This is the explicit-control
/// counterpart to `compose_initialize_when_evaluation_error_exits_non_zero`
/// (which covers the evaluation-error-triggered path).
#[cfg(unix)]
#[test]
fn compose_initialize_error_with_failure_raise_surfaces_failure_evaluation_error() {
    let fixture = CliProcessFixture::named("compose-initialize-error-failure-raise");
    fixture.seed_user_config();

    let md_file = fixture.cwd().join("prompt.md");
    fs::write(
        &md_file,
        "---\nname: explicit-error\nagent: goose\ninitialize:\n  \
         - {error: \"preflight refused\"}\nfailure:\n  - stderr: \"fail\"\n  \
         - when: \"missing_root() == true\"\n    then: {stderr: \"unreachable\"}\n---\nBODY_MARKER_QQQ\n",
    )
    .unwrap();

    // A stub provider must exist on PATH for preflight, but the initialize
    // error + failure raise halts the run before it is ever launched.
    write_executable(&fixture.bin_dir().join("goose"), "#!/bin/sh\nexit 0\n");

    let output = fixture
        .command()
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(
        !output.status.success(),
        "an evaluation error in the failure catch event must exit non-zero; stderr was:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(
        stderr.contains("(expression/unknown)"),
        "stderr must mention the lifecycle evaluation error; stderr was:\n{stderr}"
    );
    assert!(
        stderr.contains("failure"),
        "stderr must name the failure event (the catch event that raised); stderr was:\n{stderr}"
    );
    // The original `error(...)` reason alone must NOT be the only thing on
    // stderr — the catch-event raise replaces it as the surfaced error.
    assert!(
        stderr.contains("missing_root"),
        "stderr must distinguish the crashed guard from a clean false; stderr was:\n{stderr}"
    );
    // The provider was never launched: the composed body never reached stdout.
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("BODY_MARKER_QQQ"),
        "the body must not be sent after an initialize error + failure raise; stdout was:\n{stdout}"
    );
}

/// Decision #2 ordering proof (process-level): a terminal-phase `success.when`
/// that *raises* must surface its styled `lifecycle evaluation error` to stderr
/// **at the point of error — before the catch `finalize` event fires** — and
/// exactly **once**. The provider runs and exits 0 (so `success` fires), the
/// first `success` guard calls an unknown function (a crashed expression),
/// and `finalize.stderr` writes a recognizable marker. The assertion is a byte
/// offset ordering: the evaluation-error text must appear earlier in captured
/// stderr than the `finalize` marker, proving the original crash is visible
/// before any `finalize` output. Also asserts a non-zero exit and a single
/// emission (count == 1), proving the outer renderer does not double-emit.
#[cfg(unix)]
#[test]
fn compose_success_when_evaluation_error_surfaces_before_finalize_marker() {
    let fixture = CliProcessFixture::named("compose-success-when-raise");
    fixture.seed_user_config();

    let md_file = fixture.cwd().join("prompt.md");
    // `success` first guard raises (an unknown function);
    // `finalize.stderr` emits a marker the catch event prints to stderr.
    fs::write(
        &md_file,
        "---\nname: late-bind-success\nagent: goose\nsuccess:\n  \
         - when: \"missing_root() == true\"\n    then: {stderr: \"unreachable\"}\n\
         finalize:\n  stderr: \"FINALIZE_MARKER_ZZZ\"\n---\nBODY_MARKER_QQQ\n",
    )
    .unwrap();

    // The provider runs and exits 0, so the terminal `success` event fires and
    // its first `when:` guard raises.
    write_executable(&fixture.bin_dir().join("goose"), "#!/bin/sh\nexit 0\n");

    let output = fixture
        .command()
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(
        !output.status.success(),
        "a terminal-phase evaluation error must exit non-zero; stderr was:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    // The styled evaluation-error block names the event and the surface.
    let eval_offset = stderr.find("(expression/unknown)").unwrap_or_else(|| {
        panic!("stderr must carry the lifecycle evaluation error; stderr was:\n{stderr}")
    });
    let marker_offset = stderr.find("FINALIZE_MARKER_ZZZ").unwrap_or_else(|| {
        panic!("the finalize catch event must run and write its marker; stderr was:\n{stderr}")
    });

    // Decision #2: the crash is emitted at the point of error, ahead of any
    // `finalize` output — earlier byte offset proves the ordering.
    assert!(
        eval_offset < marker_offset,
        "the lifecycle evaluation error must be emitted BEFORE the finalize marker \
         (eval@{eval_offset}, finalize@{marker_offset}); stderr was:\n{stderr}"
    );

    // Exactly one styled emission — the early emit suppresses the outer
    // renderer's duplicate.
    let header_count = stderr.matches("(expression/unknown)").count();
    assert_eq!(
        header_count, 1,
        "the lifecycle evaluation error must be emitted exactly once; got {header_count}; \
         stderr was:\n{stderr}"
    );
}

/// Error surface (compose): a missing source file under `--dry-run` is a
/// finding on **stderr** (`parameters/missing-file` in the JSON
/// report), exits 2, and leaves stdout clean. The check never falls back to
/// the interactive autocomplete a real run offers on a TTY.
#[cfg(unix)]
#[test]
fn compose_dry_run_missing_file_errors_to_stderr_with_clean_stdout() {
    let fixture = CliProcessFixture::named("compose-dry-run-missing-file");
    fixture.seed_user_config();

    write_executable(&fixture.bin_dir().join("goose"), "#!/bin/sh\nexit 0\n");

    let output = fixture
        .command()
        .args(["compose", "--goose", "--dry-run", "does-not-exist.md"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2), "missing-file dry-run must exit 2");
    assert!(
        output.stdout.is_empty(),
        "stdout must stay clean on error; stdout was:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(
        stderr.contains("(parameters/missing-file)") && stderr.contains("does-not-exist.md` does not exist"),
        "the report names the missing document; stderr was:\n{stderr}"
    );

    let json = fixture
        .command()
        .args(["compose", "--goose", "--dry-run", "--json", "does-not-exist.md"])
        .output()
        .unwrap();
    let envelope: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(envelope["diagnostics"][0]["code"], "parameters/missing-file", "{envelope}");
}

/// The nested-span regression fixtures are byte-identical copies of
/// `prompts/_reviews/review-spec-inline.md` and `prompts/commit.md` at
/// `cd6e036c4^`, before the prompt-only repair. Later tests prove validation
/// rejects exactly these defects, so a "repaired" fixture would make them
/// vacuous; this pins the defect bytes that must survive.
#[test]
fn nested_span_regression_fixtures_preserve_pre_fix_defects() {
    let review = include_str!("../fixtures/nested_span_regression/review-spec-inline.md");
    for defect in [
        r#"? "The review of the draft specification file in {{ctx.area}} has completed""#,
        r#": "The review of the draft specification file in the {{ctx.repo_name}} repo has completed""#,
        r#"? "The inline review of the draft specification {{ title_case(without_date(parent_dir(spec))) }} in the {{ctx.area}} package area failed to complete!""#,
        r#": "The inline review {{ title_case(without_date(parent_dir(spec))) }} in the {{ctx.repo_name}} repo failed to complete!""#,
    ] {
        assert!(review.contains(defect), "review fixture lost: {defect}");
    }
    assert_eq!(review.matches("say: |-").count(), 2);

    let commit = include_str!("../fixtures/nested_span_regression/commit.md");
    for defect in [
        "? 'are all part of the {{ctx.dirty_package_areas}} package area'",
        r": 'are spread across {{length(ctx.dirty_package_areas)}}:\n {{as_unordered_list(ctx.dirty_package_areas)}}'",
    ] {
        assert!(commit.contains(defect), "commit fixture lost: {defect}");
    }
    assert!(commit.contains("resides_in: |-"));
}

// -- nested spans in single-pass lifecycle literals (spec D2/D4) ------------

const INCIDENT: &str = include_str!("../fixtures/nested_span_regression/review-spec-inline.md");

/// A lifecycle whose `success.say` nests a span inside a quoted literal.
const DEFECT_LIFECYCLE: &str =
    "success:\n    say: \"{{ ok ? 'done in {{area}}' : 'failed' }}\"\n";

/// Install a `goose` stub that appends one line to `$PROVIDER_MARKER` per run.
fn install_marker_provider(fixture: &CliProcessFixture) -> std::path::PathBuf {
    #[cfg(unix)]
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\necho run >> \"$PROVIDER_MARKER\"\necho done\nexit 0\n",
    );
    // A built binary rather than the `.cmd` shim this used to write: Rust
    // refuses to pass arguments it cannot safely escape to a batch file, so
    // Claudine's prompt argument failed with "batch file arguments are
    // invalid" before the shim ran. The fixture honors `PROVIDER_MARKER` the
    // same way the shim did.
    #[cfg(windows)]
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join("goose.exe"),
    )
    .unwrap();
    fixture.cwd().join("provider-runs.log")
}

fn provider_runs(marker: &std::path::Path) -> usize {
    fs::read_to_string(marker).map_or(0, |log| log.lines().count())
}

/// Run `claudine` with `args` and the marker env, returning `(success, stderr)`
/// with block gutters removed and wrapped lines rejoined by single spaces.
fn run_with_marker(
    fixture: &CliProcessFixture,
    marker: &std::path::Path,
    args: &[&str],
) -> (bool, String) {
    let output = fixture
        .command()
        .env("PROVIDER_MARKER", marker)
        .args(args)
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr))
        .replace('┃', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        fixture.audio_spool().read_dir().map_or(true, |mut d| d.next().is_none()),
        "no lifecycle audio may be queued"
    );
    (output.status.success(), stderr)
}

fn assert_nested_span_rejection(stderr: &str, property: &str) {
    // A sequence that stops at preflight shows the report's row instead of
    // the error block's title.
    assert!(
        stderr.contains("nested interpolation inside a string literal")
            || (stderr.contains(" nests ") && stderr.contains("inside the string literal")),
        "stderr must carry the nested-span error; stderr was:\n{stderr}"
    );
    assert!(stderr.contains(property), "stderr must name `{property}`:\n{stderr}");
}

fn write_incident(fixture: &CliProcessFixture) -> std::path::PathBuf {
    let incident = fixture.cwd().join("review-spec-inline.md");
    fs::write(&incident, INCIDENT).unwrap();
    fs::write(fixture.cwd().join("draft-spec.md"), "# Draft\n").unwrap();
    incident
}

/// Acceptance 1: the pre-fix incident is refused at prepare time with the
/// property, the literal, and the `+` rewrite, and no provider starts. The
/// dry run reports the same property and literal and starts nothing either.
#[test]
fn compose_rejects_the_pre_fix_incident_before_any_provider_starts() {
    let fixture = CliProcessFixture::named("nested-span-compose");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let incident = write_incident(&fixture);
    let incident = incident.to_str().unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["compose", "--goose", incident, "spec=draft-spec.md"]);
    assert!(!success, "the incident must be refused:\n{stderr}");
    assert_nested_span_rejection(&stderr, "success.say");
    assert!(
        stderr.contains("The review of the draft specification file in {{ctx.area}} has completed"),
        "stderr must quote the literal:\n{stderr}"
    );
    assert!(stderr.contains(r#"" + ctx.area + ""#), "stderr must print the `+` rewrite:\n{stderr}");
    assert!(!stderr.contains("resolve the missing"), "{stderr}");
    assert_eq!(provider_runs(&marker), 0, "no provider may start");

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["compose", "--goose", "--dry-run", incident, "spec=draft-spec.md"]);
    assert!(!success, "the dry run reports the incident:\n{stderr}");
    assert_dry_run_nested_span(&stderr, "success.say", "{{ctx.area}}");
    assert!(
        stderr.contains("The review of the draft specification file in {{ctx.area}} has completed"),
        "the dry run quotes the literal:\n{stderr}"
    );
    assert_eq!(provider_runs(&marker), 0, "the dry run starts no provider");
}

/// The dry run's nested-span finding: it names the property and the nested
/// span rather than the run's error text.
fn assert_dry_run_nested_span(stderr: &str, property: &str, span: &str) {
    assert!(
        stderr.contains(&format!("lifecycle property `{property}")) && stderr.contains(&format!("nests `{span}` inside the string literal")),
        "stderr must carry the nested-span finding; stderr was:\n{stderr}"
    );
}

#[test]
fn inline_compose_rejects_a_nested_span_before_any_provider_starts() {
    let fixture = CliProcessFixture::named("nested-span-inline");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let doc = fixture.cwd().join("inline.md");
    let original = format!("---\nprompt: Write the summary.\n{DEFECT_LIFECYCLE}---\nBody\n");
    fs::write(&doc, &original).unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["inline-compose", "--goose", doc.to_str().unwrap()]);
    assert!(!success, "{stderr}");
    assert_nested_span_rejection(&stderr, "success.say");
    assert_eq!(provider_runs(&marker), 0);
    assert_eq!(fs::read_to_string(&doc).unwrap(), original, "the document is untouched");
}

/// Acceptance 2: a `proxy` handoff prepares its target before launch, so the
/// incident is refused when the entry document proxies to it.
#[test]
fn proxy_to_the_incident_is_rejected_before_any_provider_starts() {
    let fixture = CliProcessFixture::named("nested-span-proxy");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    write_incident(&fixture);
    let entry = fixture.cwd().join("entry.md");
    fs::write(
        &entry,
        "---\ninitialize:\n    proxy: ./review-spec-inline.md\n---\nEntry body\n",
    )
    .unwrap();

    let (success, stderr) = run_with_marker(
        &fixture,
        &marker,
        &["compose", "--goose", entry.to_str().unwrap(), "spec=draft-spec.md"],
    );
    assert!(!success, "{stderr}");
    assert_nested_span_rejection(&stderr, "success.say");
    assert_eq!(provider_runs(&marker), 0);
}

/// Acceptance 2: a statically referenced step document is pre-scanned, so
/// neither step one nor step two ever starts.
#[test]
fn sequence_referencing_the_incident_in_step_two_starts_no_step() {
    let fixture = CliProcessFixture::named("nested-span-sequence-ref");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    fs::write(fixture.cwd().join("first.md"), "---\nagent: goose\n---\nFirst step\n").unwrap();
    fs::write(
        fixture.cwd().join("second.md"),
        format!("---\nagent: goose\n{DEFECT_LIFECYCLE}---\nSecond step\n"),
    )
    .unwrap();
    let sequence = fixture.cwd().join("sequence.yaml");
    fs::write(
        &sequence,
        "kind: sequence\nagent: goose\nsequence:\n    - name: first\n      prompt: ./first.md\n    - name: second\n      prompt: second.md\n",
    )
    .unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["sequence", "--goose", sequence.to_str().unwrap()]);
    assert!(!success, "{stderr}");
    assert_nested_span_rejection(&stderr, "success.say");
    assert!(stderr.contains("second.md"), "the referenced document is named:\n{stderr}");
    assert_eq!(provider_runs(&marker), 0, "no step may start");

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["sequence", "--goose", "--dry-run", sequence.to_str().unwrap()]);
    assert!(!success, "{stderr}");
    assert_dry_run_nested_span(&stderr, "success.say", "{{area}}");
    assert!(
        stderr.contains("task second (sequence[1])") && stderr.contains("second.md"),
        "the finding is the second task's, naming its document:\n{stderr}"
    );
    assert_eq!(provider_runs(&marker), 0, "the dry run starts no step");
}

/// Phase 1c prepares every step of the sequence document through the shared
/// validator, so a defect in the sequence's own lifecycle starts no step.
#[test]
fn sequence_document_with_a_nested_span_starts_no_step() {
    let fixture = CliProcessFixture::named("nested-span-sequence-self");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let sequence = fixture.cwd().join("sequence.md");
    fs::write(
        &sequence,
        format!(
            "---\nagent: goose\n{DEFECT_LIFECYCLE}sequence:\n    - one\n    - two\n---\nStep {{{{ seq }}}}\n"
        ),
    )
    .unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["sequence", "--goose", sequence.to_str().unwrap()]);
    assert!(!success, "{stderr}");
    assert_nested_span_rejection(&stderr, "success.say");
    assert_eq!(provider_runs(&marker), 0);
}

/// Predicates, action operands, and `proxy … with` values are single-pass
/// surfaces too.
#[test]
fn predicates_operands_and_proxy_with_values_are_rejected_before_launch() {
    let fixture = CliProcessFixture::named("nested-span-surfaces");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let cases = [
        (
            "start:\n    - when: \"label == 'in {{area}}'\"\n      then: [stop]\n",
            "start[0].when",
        ),
        (
            "start:\n    info: \"{{ ok ? 'in {{area}}' : 'x' }}\"\n",
            "start.info",
        ),
        (
            "failure:\n    proxy:\n        target: ./next.md\n        with:\n            note: \"{{ 'in {{area}}' }}\"\n",
            "failure.proxy.with.note",
        ),
        (
            "loop:\n    while: \"status != 'at {{seq.index}}'\"\n    max: 2\n",
            "loop.while",
        ),
    ];
    for (index, (lifecycle, property)) in cases.into_iter().enumerate() {
        let doc = fixture.cwd().join(format!("surface-{index}.md"));
        fs::write(&doc, format!("---\n{lifecycle}---\nBody\n")).unwrap();
        let (success, stderr) =
            run_with_marker(&fixture, &marker, &["compose", "--goose", doc.to_str().unwrap()]);
        assert!(!success, "{property}: {stderr}");
        assert_nested_span_rejection(&stderr, property);
        assert_eq!(provider_runs(&marker), 0, "{property}: no provider may start");
    }
}

#[test]
fn colliding_proxy_overlay_paths_are_rejected_before_launch() {
    let fixture = CliProcessFixture::named("nested-span-proxy-path-collision");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let doc = fixture.cwd().join("collision.md");
    fs::write(
        &doc,
        "---\nfailure:\n    proxy:\n        target: ./next.md\n        with:\n            a:\n                b: \"{{ ok ? 'bad {{ x }}' : 'fine' }}\"\n            \"a.b\": fine\n---\nBody\n",
    )
    .unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["compose", "--goose", doc.to_str().unwrap()]);
    assert!(!success, "the colliding nested defect must be refused: {stderr}");
    assert_nested_span_rejection(&stderr, "failure.proxy.with.a.b");
    assert_eq!(provider_runs(&marker), 0, "no provider may start");
}

/// Acceptance 4: synthesized action bodies, mixed strings, ordinary
/// whole-value frontmatter, and the valid `+` form still launch the provider.
///
/// Darkmatter scans each authored span once, so the ordinary whole-value
/// `resides_in` renders its nested `{{area}}` as literal text in the prompt,
/// and the mixed `success.info` composes its branch with `+`
/// (`2026-09-27-agent-text-is-data`).
#[test]
fn synthesized_mixed_and_ordinary_frontmatter_values_still_launch() {
    let fixture = CliProcessFixture::named("nested-span-negative-controls");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let doc = fixture.cwd().join("controls.md");
    fs::write(
        &doc,
        "---\narea: claudine\nresides_in: \"{{ area ? 'in {{area}}' : 'nowhere' }}\"\nstart:\n    - info: \"starting in {{area}}\"\n    - info: \"running {{area}}\"\n    - info: { text: \"Deployed {{area}}\" }\nsuccess:\n    info: \"a {{ area ? 'in ' + area : 'x' }} b\"\n    stdout: \"{{ 'done in ' + area }}\"\n---\nBody {{resides_in}}\n",
    )
    .unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["compose", "--goose", doc.to_str().unwrap()]);
    assert!(success, "valid forms must run:\n{stderr}");
    assert_eq!(provider_runs(&marker), 1, "the provider launches exactly once");
    assert!(!stderr.contains("nested interpolation"), "{stderr}");
    assert!(stderr.contains("Body in {{area}}"), "the prompt keeps the data literal:\n{stderr}");
    assert!(stderr.contains("a in claudine b"), "{stderr}");
}

/// A frontmatter value that holds template text is data at event time (N10):
/// a `{{{ … }}}` escape produced it, so the lifecycle message sends the braces
/// verbatim instead of refusing them or expanding them a second time.
#[test]
fn a_template_text_value_is_sent_verbatim_at_event_time() {
    let fixture = CliProcessFixture::named("nested-span-runtime-backstop");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let doc = fixture.cwd().join("backstop.md");
    fs::write(
        &doc,
        "---\ntmpl: \"{{{ctx.repo_name}}}\"\nstart:\n    info: \"{{ tmpl }}\"\n---\nBody\n",
    )
    .unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["compose", "--goose", doc.to_str().unwrap()]);
    assert!(success, "{stderr}");
    assert!(!stderr.contains("lifecycle evaluation error"), "{stderr}");
    assert!(
        stderr.contains("{{ctx.repo_name}}"),
        "the escape's braces are sent as text:\n{stderr}"
    );
    assert_eq!(provider_runs(&marker), 1);
}

/// `retry` and `resume` re-read the document and run canonical preparation
/// again, so a defect written by the first provider run is refused before a
/// second provider start.
#[cfg(unix)]
#[test]
fn reentry_refuses_a_defect_introduced_by_the_previous_attempt() {
    let fixture = CliProcessFixture::named("nested-span-reentry");
    fixture.seed_user_config();
    let marker = fixture.cwd().join("provider-runs.log");
    // `resume` needs a captured session, so its provider is a Claude stub that
    // reports one on the stream before failing.
    let claude_init = "echo '{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s-1\",\"model\":\"m\",\"tools\":[]}'\n";
    let cases = [
        ("retry", "goose", "", "failure:\n    retry: 2\n", 1),
        ("resume", "claude", claude_init, "failure:\n    resume: continue\n", 1),
    ];
    for (label, provider, stream, recovery, exit_code) in cases {
        let _ = fs::remove_file(&marker);
        let doc = fixture.cwd().join(format!("{label}.md"));
        let defect_doc = fixture.cwd().join(format!("{label}-defect.md"));
        fs::write(&doc, format!("---\n{recovery}---\nBody\n")).unwrap();
        fs::write(&defect_doc, format!("---\n{recovery}{DEFECT_LIFECYCLE}---\nBody\n")).unwrap();
        // The first run swaps in the defective lifecycle, then fails (or, for
        // the loop, succeeds) so the recovery path re-enters preparation.
        write_executable(
            &fixture.bin_dir().join(provider),
            &format!(
                "#!/bin/sh\necho run >> \"$PROVIDER_MARKER\"\ncp '{}' '{}'\n{stream}echo done\nexit {exit_code}\n",
                defect_doc.display(),
                doc.display()
            ),
        );

        let flag = format!("--{provider}");
        let (success, stderr) =
            run_with_marker(&fixture, &marker, &["compose", &flag, doc.to_str().unwrap()]);
        assert!(!success, "{label}: {stderr}");
        assert_nested_span_rejection(&stderr, "success.say");
        assert_eq!(
            provider_runs(&marker),
            1,
            "{label}: the re-entry must be refused before a second provider start:\n{stderr}"
        );
    }
}

/// A document loop parses its lifecycle once, in the seed preparation, and
/// every iteration reuses that stamped config; the seed preparation is
/// therefore where a loop document's defect is refused, before iteration 1.
#[test]
fn loop_document_with_a_nested_span_starts_no_iteration() {
    let fixture = CliProcessFixture::named("nested-span-loop");
    fixture.seed_user_config();
    let marker = install_marker_provider(&fixture);
    let doc = fixture.cwd().join("loop.md");
    fs::write(
        &doc,
        format!("---\nloop:\n    while: \"true\"\n    max: 3\n{DEFECT_LIFECYCLE}---\nBody\n"),
    )
    .unwrap();

    let (success, stderr) =
        run_with_marker(&fixture, &marker, &["compose", "--goose", doc.to_str().unwrap()]);
    assert!(!success, "{stderr}");
    assert_nested_span_rejection(&stderr, "success.say");
    assert_eq!(provider_runs(&marker), 0);
}
