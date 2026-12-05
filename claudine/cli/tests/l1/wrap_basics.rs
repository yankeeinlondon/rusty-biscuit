//! Integration tests: wrapper CLI surface basics: help, flag/argv validation, env sanitization, exit-code propagation, dry-run, model flag, and PID injection.
//!
//! Split out of the `wrap_commands.rs` god file; shared fixtures live in
//! `common::wrap`.

use predicates::str::contains;
// Consumed only by the `#[cfg(unix)]` cases below; ungated, the Windows
// check (`just check-windows`) reports both imports unused.
#[cfg(unix)]
use std::fs;
use crate::common;
#[cfg(unix)]
use common::wrap::*;
#[cfg(unix)]
use common::write_executable;
use common::{CliProcessFixture, strip_ansi, write_dry_run_provider_stub};

#[test]
fn help_lists_wrapper_subcommands() {
    let fixture = CliProcessFixture::named("wrap-basics-help");

    let assert = fixture.command().args(["--help"]).assert().success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    insta::assert_snapshot!(strip_ansi(&stdout));
}

#[test]
fn wrapper_help_includes_expected_flags() {
    let fixture = CliProcessFixture::named("wrap-basics-wrapper-help");

    let assert = fixture
        .command()
        .args(["codex", "--help"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).to_string();
    let plain = strip_ansi(&stdout);
    assert!(
        plain.contains("Usage"),
        "help output should include usage information; stdout was: {plain}"
    );
    assert!(
        plain.contains("--help"),
        "help output should mention the help flag; stdout was: {plain}"
    );
    assert!(
        plain.contains("--model") || plain.contains("model"),
        "help output should describe model selection; stdout was: {plain}"
    );
    assert!(
        plain.contains("--edit"),
        "help output should describe prompt editing; stdout was: {plain}"
    );
    assert!(
        plain.contains("--perf"),
        "help output should describe performance reporting; stdout was: {plain}"
    );
    assert!(
        plain.contains("without requiring or launching the child executable"),
        "dry-run help must state that the provider executable is not required; \
         stdout was: {plain}"
    );
}

/// Install an executable named `name` in `bin_dir` that only creates `marker`.
///
/// Serves as both a provider stub and an `EDITOR`: the marker's absence proves
/// the program never ran.
fn write_marker_executable(bin_dir: &std::path::Path, name: &str, marker: &std::path::Path) {
    #[cfg(unix)]
    common::write_executable(
        &bin_dir.join(name),
        &format!(
            "#!/bin/sh\n: > {}\nexit 0\n",
            common::sh_quote(&marker.display().to_string())
        ),
    );
    #[cfg(windows)]
    common::write(
        &bin_dir.join(format!("{name}.cmd")),
        &format!(
            "@echo off\r\ntype nul > \"{}\"\r\nexit /b 0\r\n",
            marker.display()
        ),
    );
}

fn marker_editor_path(bin_dir: &std::path::Path) -> std::path::PathBuf {
    if cfg!(windows) {
        bin_dir.join("fake-editor.cmd")
    } else {
        bin_dir.join("fake-editor")
    }
}

/// `--edit` with `-i` is no longer a flag conflict. Without a terminal the
/// only refusal left is the editor's own terminal requirement, raised before
/// the editor or the provider runs.
#[test]
fn wrapper_accepts_edit_with_interactive_and_requires_a_terminal() {
    for (label, argv) in [
        ("long", &["codex", "--edit", "--interactive"][..]),
        ("short", &["codex", "--edit", "-i"][..]),
        (
            "after-seed",
            &["codex", "review this repository", "--edit", "--interactive"][..],
        ),
    ] {
        let fixture = CliProcessFixture::named(&format!("wrap-basics-edit-interactive-{label}"));
        fixture.seed_user_config();
        let provider_marker = fixture.cwd().join("provider-ran");
        let editor_marker = fixture.cwd().join("editor-ran");
        write_marker_executable(fixture.bin_dir(), "codex", &provider_marker);
        write_marker_executable(fixture.bin_dir(), "fake-editor", &editor_marker);

        let assert = fixture
            .command()
            .env("EDITOR", marker_editor_path(fixture.bin_dir()))
            .args(argv)
            .assert()
            .failure()
            .stderr(contains("--edit requires an interactive terminal"));

        let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
        assert!(
            !stderr.contains("cannot be used with"),
            "{argv:?} must not report a flag conflict; stderr was: {stderr}"
        );
        assert!(
            !editor_marker.exists(),
            "{argv:?} must not open the editor without a terminal"
        );
        assert!(
            !provider_marker.exists(),
            "{argv:?} must not launch the provider without a terminal"
        );
    }
}

/// `-i` recovered from passthrough after a seed prompt, combined with a
/// timeout, fails on the timeout before the editor would open. Under a non-TTY
/// the timeout diagnostic can only win if it is checked first.
#[test]
fn wrapper_rejects_interactive_timeouts_before_the_editor_opens() {
    for (label, argv, message) in [
        (
            "timeout",
            &["codex", "--timeout", "5m", "seed", "--edit", "-i"][..],
            "--timeout cannot be used with --interactive mode",
        ),
        (
            "step-timeout",
            &["codex", "--step-timeout", "5m", "seed", "--edit", "--interactive"][..],
            "--step-timeout cannot be used with --interactive mode",
        ),
    ] {
        let fixture = CliProcessFixture::named(&format!("wrap-basics-edit-{label}"));
        fixture.seed_user_config();
        let provider_marker = fixture.cwd().join("provider-ran");
        let editor_marker = fixture.cwd().join("editor-ran");
        write_marker_executable(fixture.bin_dir(), "codex", &provider_marker);
        write_marker_executable(fixture.bin_dir(), "fake-editor", &editor_marker);

        let assert = fixture
            .command()
            .env("EDITOR", marker_editor_path(fixture.bin_dir()))
            .args(argv)
            .assert()
            .failure()
            .stderr(contains(message));

        let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
        assert!(
            !stderr.contains("--edit requires an interactive terminal"),
            "{argv:?} must fail on the timeout before the editor precondition; \
             stderr was: {stderr}"
        );
        assert!(!editor_marker.exists(), "{argv:?} must not open the editor");
        assert!(
            !provider_marker.exists(),
            "{argv:?} must not launch the provider"
        );
    }
}

/// The getting-started page advertises `claudine codex --edit -i` as the
/// interactive editor form. The wrapper must accept it: without a terminal the
/// only refusal is the editor's terminal requirement, never a flag conflict.
#[test]
fn getting_started_edit_interactive_form_is_accepted() {
    const GETTING_STARTED: &str = include_str!("../../../docs/getting-started/index.md");
    assert!(
        GETTING_STARTED.contains("`claudine codex --edit -i`"),
        "docs/getting-started/index.md must advertise `claudine codex --edit -i`"
    );

    let fixture = CliProcessFixture::named("wrap-basics-getting-started-edit-interactive");
    fixture.seed_user_config();
    let provider_marker = fixture.cwd().join("provider-ran");
    let editor_marker = fixture.cwd().join("editor-ran");
    write_marker_executable(fixture.bin_dir(), "codex", &provider_marker);
    write_marker_executable(fixture.bin_dir(), "fake-editor", &editor_marker);

    let assert = fixture
        .command()
        .env("EDITOR", marker_editor_path(fixture.bin_dir()))
        .args(["codex", "--edit", "-i"])
        .assert()
        .failure()
        .stderr(contains("--edit requires an interactive terminal"));

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        !stderr.contains("cannot be used with"),
        "the advertised form must not report a flag conflict; stderr was: {stderr}"
    );
    assert!(!editor_marker.exists(), "the editor must not open without a terminal");
    assert!(
        !provider_marker.exists(),
        "the provider must not launch without a terminal"
    );
}

/// A direct prompt with `-i` still selects an interactive launch: Codex
/// receives the prompt without the non-interactive `exec` entrypoint.
#[cfg(unix)]
#[test]
fn wrapper_direct_prompt_with_interactive_launches_interactively() {
    let fixture = CliProcessFixture::named("wrap-basics-direct-prompt-interactive");
    fixture.seed_user_config();
    let args_path = fixture.cwd().join("args.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf '%s\n' "$@" > "$CLAUDINE_ARGS_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ARGS_FILE", &args_path)
        .args(["codex", "summarize repo", "-i"])
        .assert()
        .success();

    let args = fs::read_to_string(&args_path).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert!(
        !args.contains(&"exec"),
        "interactive Codex must not use the exec entrypoint; args were: {args:?}"
    );
    assert!(
        args.contains(&"summarize repo"),
        "the direct prompt must reach Codex as its startup prompt; args were: {args:?}"
    );
    assert!(
        !args.contains(&"-i"),
        "the wrapper-owned -i must not leak to Codex; args were: {args:?}"
    );
}

#[cfg(unix)]
#[test]
fn wrapper_preserves_passthrough_args_and_injects_env() {
    let fixture = CliProcessFixture::named("wrap-basics-passthrough");
    fixture.seed_user_config();
    let args_path = fixture.cwd().join("args.txt");
    let env_path = fixture.cwd().join("env.txt");
    let stdin_path = fixture.cwd().join("stdin.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf '%s\n' "$@" > "$CLAUDINE_ARGS_FILE"
/bin/cat > "$CLAUDINE_STDIN_FILE"
{
  printf 'AGENT=%s\n' "$AGENT"
  printf 'YOLO=%s\n' "$YOLO"
  printf 'INTERACTIVE=%s\n' "$INTERACTIVE"
  printf 'AGENT_PARAMS=%s\n' "$AGENT_PARAMS"
} > "$CLAUDINE_ENV_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ARGS_FILE", &args_path)
        .env("CLAUDINE_ENV_FILE", &env_path)
        .env("CLAUDINE_STDIN_FILE", &stdin_path)
        .args(["codex", "--yolo", "--", "--json", "summarize repo"])
        .assert()
        .success();

    let args = fs::read_to_string(&args_path).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert!(
        args.len() >= 3,
        "expected at least exec + --json + --dangerously-bypass-approvals-and-sandbox, got {args:?}"
    );
    assert_eq!(args[0], "exec");
    assert_eq!(args[1], "--json");
    assert_eq!(args[2], "--dangerously-bypass-approvals-and-sandbox");
    // Non-interactive Codex sessions append the safety appendix via
    // -c developer_instructions="..." argv tokens; accept extra args.

    let stdin = fs::read_to_string(&stdin_path).unwrap();
    assert_eq!(stdin, "summarize repo");

    let env_lines = fs::read_to_string(&env_path).unwrap();
    assert!(env_lines.contains("AGENT=codex"));
    assert!(env_lines.contains("YOLO=true"));
    assert!(env_lines.contains("INTERACTIVE=false"));
    assert!(env_lines.contains("AGENT_PARAMS=["));
}

#[cfg(unix)]
#[test]
fn wrapper_rejects_edit_without_interactive_terminal_before_launch() {
    let fixture = CliProcessFixture::named("wrap-basics-edit-no-tty");
    fixture.seed_user_config();
    let args_path = fixture.cwd().join("args.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf '%s\n' "$@" > "$CLAUDINE_ARGS_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ARGS_FILE", &args_path)
        .args(["codex", "summarize repo", "--edit"])
        .assert()
        .failure()
        .stderr(contains("--edit requires an interactive terminal"));

    assert!(
        !args_path.exists(),
        "provider should not launch when --edit is requested without a TTY"
    );
}

#[cfg(unix)]
#[test]
fn wrapper_preserves_post_boundary_edit_passthrough() {
    let fixture = CliProcessFixture::named("wrap-basics-post-boundary-edit");
    fixture.seed_user_config();
    let args_path = fixture.cwd().join("args.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf '%s\n' "$@" > "$CLAUDINE_ARGS_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ARGS_FILE", &args_path)
        .args(["codex", "--", "--edit", "--version"])
        .assert()
        .success();

    let args = fs::read_to_string(&args_path).unwrap();
    assert!(
        args.lines().any(|line| line == "--edit"),
        "post-boundary --edit should reach the provider; args were: {args}"
    );
}

/// A Codex repository prompt overlay without `--repo` (spec L1 contract 5):
/// the repo prompt reaches Codex through `CODEX_HOME`, `HOME` stays the launch
/// home, and Codex's SQLite state — databases and their sidecars — stays at the
/// pre-overlay `~/.codex`, pinned by `CODEX_SQLITE_HOME`, never in the overlay.
#[cfg(unix)]
#[test]
fn codex_wrapper_uses_a_provider_overlay_for_repo_prompts_without_repo_flag() {
    let fixture = CliProcessFixture::named("wrap-basics-prompt-overlay");
    fixture.seed_user_config();
    let env_path = fixture.cwd().join("env.txt");

    let codex_home = fixture.home().join(".codex");
    fs::create_dir_all(&codex_home).unwrap();
    for state in ["state_5.sqlite", "state_5.sqlite-wal", "logs_2.sqlite-shm"] {
        fs::write(codex_home.join(state), "live").unwrap();
    }
    fs::create_dir_all(fixture.cwd().join(".claude/commands")).unwrap();
    fs::write(
        fixture.cwd().join(".claude/commands/review.md"),
        "---\ndescription: review\n---\n",
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
{
  printf 'HOME=%s\n' "$HOME"
  printf 'CODEX_HOME=%s\n' "$CODEX_HOME"
  printf 'CODEX_SQLITE_HOME=%s\n' "$CODEX_SQLITE_HOME"
  if [ -L "$CODEX_HOME/prompts/review.md" ]; then
    printf 'HAS_REPO_PROMPT=1\n'
  else
    printf 'HAS_REPO_PROMPT=0\n'
  fi
  for state in "$CODEX_HOME"/*.sqlite*; do
    if [ -e "$state" ]; then printf 'OVERLAY_STATE=%s\n' "$(basename "$state")"; fi
  done
} > "$CLAUDINE_ENV_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ENV_FILE", &env_path)
        .args(["codex", "--", "--version"])
        .assert()
        .success();

    let env_lines = fs::read_to_string(&env_path).unwrap();
    assert!(env_lines.contains(&format!("HOME={}\n", fixture.home().display())));
    let launches = fixture.home().join(".claudine").join("overlays").join("codex");
    assert!(
        env_lines.contains(&format!("CODEX_HOME={}{}", launches.display(), std::path::MAIN_SEPARATOR)),
        "{env_lines}"
    );
    assert!(env_lines.contains("HAS_REPO_PROMPT=1"), "{env_lines}");
    assert!(
        env_lines.contains(&format!("CODEX_SQLITE_HOME={}\n", codex_home.display())),
        "{env_lines}"
    );
    assert!(
        !env_lines.contains("OVERLAY_STATE="),
        "SQLite state was placed in the overlay:\n{env_lines}"
    );
}

#[cfg(unix)]
#[test]
fn wrapper_reports_removed_sensitive_env_names() {
    let fixture = CliProcessFixture::named("wrap-basics-sensitive-env");
    fixture.seed_user_config();
    fs::create_dir_all(fixture.home().join(".codex")).unwrap();

    // Seed a deterministic system-prompt.md next to the launch CWD so the
    // pre-flight token count is stable across repo state and machines.
    fixture.write_root_system_prompt("You are a test fixture system prompt.\n");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 0
"#,
    );

    // The snapshot pins the removed/included environment names, which claudine
    // reads from its own inherited environment — a developer machine carrying
    // `GITHUB_TOKEN` would otherwise add a line the snapshot does not have.
    let assert = fixture
        .command_builder()
        .inherit_no_env()
        .build()
        .env("TERM", "dumb")
        // A deliberate render width, not an isolation workaround: the builder
        // already removes an inherited `TERM_WIDTH` and leaves claudine on its
        // 80-column fallback. This snapshot needs 200 because the reported
        // `PWD` is the fixture cwd, whose length varies with the host temp
        // root, and at 80 that path word-wraps and can no longer be redacted to
        // `<workspace>` — the snapshot would then differ between macOS's
        // `/private/var/folders/...` and Linux's `/tmp`.
        .env("TERM_WIDTH", "200")
        .env("OPENAI_API_KEY", "keep")
        .env("INTERNAL_TOKEN", "remove")
        .args(["codex", "--include", "OPENAI_API_KEY", "--", "--version"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let redacted = redact_workspace_paths(
        fixture.workspace_path(),
        &redact_claudine_pid(&redact_temp_home(&redact_session_id(&strip_ansi(&stderr)))),
    );
    insta::assert_snapshot!(redacted);
}

#[cfg(unix)]
#[test]
fn wrapper_propagates_child_exit_code() {
    let fixture = CliProcessFixture::named("wrap-basics-exit-code");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 17
"#,
    );

    fixture
        .command()
        .args(["codex", "--", "--version"])
        .assert()
        .code(17);
}

#[cfg(unix)]
#[test]
fn wrapper_consumes_non_interactive_alias_from_passthrough() {
    let fixture = CliProcessFixture::named("wrap-basics-non-interactive-alias");
    fixture.seed_user_config();
    let args_path = fixture.cwd().join("args.txt");
    let stdin_path = fixture.cwd().join("stdin.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf '%s\n' "$@" > "$CLAUDINE_ARGS_FILE"
/bin/cat > "$CLAUDINE_STDIN_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ARGS_FILE", &args_path)
        .env("CLAUDINE_STDIN_FILE", &stdin_path)
        .args(["codex", "--json", "summarize repo"])
        .assert()
        .success();

    let args = fs::read_to_string(&args_path).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert!(
        args.len() >= 2,
        "expected at least exec + --json, got {args:?}"
    );
    assert_eq!(args[0], "exec");
    assert_eq!(args[1], "--json");
    // Non-interactive Codex sessions append the safety appendix via
    // -c developer_instructions="..." argv tokens; accept extra args.

    let stdin = fs::read_to_string(&stdin_path).unwrap();
    assert_eq!(stdin, "summarize repo");
}

#[cfg(unix)]
#[test]
fn wrapper_logs_are_written_to_stderr_not_stdout() {
    let fixture = CliProcessFixture::named("wrap-basics-stderr-routing");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 0
"#,
    );

    fixture
        .command()
        .args(["codex", "--", "--version"])
        .assert()
        .success()
        .stdout("")
        .stderr(contains("Claudine"))
        .stderr(contains("Environment Variables"));
}

#[cfg(unix)]
#[test]
fn wrapper_rejects_direct_provider_yolo_flag_with_guidance() {
    let fixture = CliProcessFixture::named("wrap-basics-direct-yolo");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("claude"),
        r#"#!/bin/sh
exit 0
"#,
    );

    let assert = fixture
        .command()
        .args(["claude", "--dangerously-skip-permissions", "hi"])
        .assert()
        .code(1)
        .stderr(contains("Error:"))
        .stderr(contains("do not pass"))
        .stderr(contains("--dangerously-skip-permissions"))
        .stderr(contains("command/invalid-value"))
        .stderr(contains("--yolo"))
        .stderr(contains("-y"))
        .stderr(contains("switches instead"));
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let flat = stderr.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("use Claudine's"), "{stderr}");
    assert!(!stderr.contains("internal/bug") && !stderr.contains("<blue>"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn wrapper_sets_interactive_true_by_default() {
    let fixture = CliProcessFixture::named("wrap-basics-interactive-default");
    // Seeded rather than left absent: the wrapper must read a config with no
    // lifecycle actions in it. A config that has them can spawn detached
    // side-effect processes that hold the stdout pipe open — assert_cmd then
    // blocks on the pipe and nextest reports leaked handles.
    fixture.seed_user_config();
    let env_path = fixture.cwd().join("env.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf 'INTERACTIVE=%s\n' "$INTERACTIVE" > "$CLAUDINE_ENV_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ENV_FILE", &env_path)
        .args(["codex", "--", "--version"])
        .assert()
        .success();

    let env_lines = fs::read_to_string(&env_path).unwrap();
    assert!(env_lines.contains("INTERACTIVE=true"));
}

#[cfg(unix)]
#[test]
fn wrapper_header_shows_provider_name() {
    let fixture = CliProcessFixture::named("wrap-basics-header");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 0
"#,
    );

    let assert = fixture
        .command()
        .args(["codex", "--", "--version"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let plain = strip_ansi(&stderr);
    let header_line = plain
        .lines()
        .find(|line| line.contains("Claudine"))
        .unwrap();
    assert!(
        header_line.contains("Codex"),
        "Header should contain 'Codex' but was: {header_line}"
    );
}

// ---------------------------------------------------------------------------
// Gemini wrapper (review 6.2)
// ---------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn wrapper_dry_run_prints_command_and_exits_zero() {
    let fixture = CliProcessFixture::named("wrap-basics-dry-run");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
echo "SHOULD NOT RUN"
exit 1
"#,
    );

    let assert = fixture
        .command()
        .args(["codex", "--dry-run", "--", "--version"])
        .assert()
        .success()
        .stdout(""); // no stdout means child did not run

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let plain = strip_ansi(&stderr);
    assert!(plain.contains("DRY RUN"));
    assert!(plain.contains("Command:"));
    assert!(plain.contains("codex"));
}

/// The user's `--` is Claudine's boundary, not the provider's: the dry-run
/// command of every provider carries the tail as options, without the `--`.
#[test]
fn wrapper_dry_run_forwards_the_tail_after_the_user_separator_without_it() {
    let fixture = CliProcessFixture::named("wrap-basics-dry-run-separator");
    fixture.seed_user_config();

    for provider in claudine::provider::PROVIDERS_DISPLAY_ORDER {
        let assert = fixture
            .command()
            .args([provider.as_slug(), "--dry-run", "-i", "hello", "--", "--offline"])
            .assert()
            .success()
            .stdout("");

        let plain = strip_ansi(&String::from_utf8_lossy(&assert.get_output().stderr));
        let command = plain
            .lines()
            .find(|line| line.trim_start().starts_with("Command:"))
            .unwrap_or_else(|| panic!("{provider:?}: no Command line in:\n{plain}"));
        assert!(command.contains(" --offline"), "{provider:?}: {command}");
        assert!(!command.contains(" -- "), "{provider:?}: {command}");
    }
}

#[test]
fn codex_dry_run_discovered_replace_system_prompt_uses_model_instructions_file() {
    let fixture = CliProcessFixture::named("wrap-basics-replace-delivery");
    fixture.seed_user_config();
    fixture.write_root_system_prompt("---\nmode: replace\n---\n\nUse the replacement prompt.\n");

    write_dry_run_provider_stub(fixture.bin_dir(), "codex");

    let assert = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["codex", "--dry-run", "inspect the repo"])
        .assert()
        .success()
        .stdout("");

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("model_instructions_file="),
        "discovered mode: replace should use Codex replace delivery; stderr was:\n{plain}"
    );
    assert!(
        !plain.contains("developer_instructions="),
        "discovered mode: replace should not use Codex append delivery; stderr was:\n{plain}"
    );
}

#[test]
fn codex_dry_run_discovered_replace_system_prompt_reports_effective_mode() {
    let fixture = CliProcessFixture::named("wrap-basics-replace-mode-report");
    fixture.seed_user_config();
    fixture.write_root_system_prompt("---\nmode: replace\n---\n\nUse the replacement prompt.\n");

    write_dry_run_provider_stub(fixture.bin_dir(), "codex");

    let assert = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["codex", "--dry-run", "inspect the repo"])
        .assert()
        .success()
        .stdout("");

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("System prompt:"),
        "dry-run output should include the system-prompt report; stderr was:\n{plain}"
    );
    assert!(
        plain.contains("mode: replace"),
        "dry-run output should report the effective replace mode; stderr was:\n{plain}"
    );
}

#[cfg(unix)]
#[test]
fn wrapper_quiet_suppresses_summary() {
    let fixture = CliProcessFixture::named("wrap-basics-quiet");
    fixture.seed_user_config();
    let system_prompt = fixture.cwd().join("quiet-prompt.md");
    fs::write(&system_prompt, "Quiet mode prompt").unwrap();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 0
"#,
    );

    // --quiet shows header but suppresses env details and info
    let assert = fixture
        .command()
        .args([
            "codex",
            "--quiet",
            "--append-system-prompt",
            system_prompt.to_str().unwrap(),
            "--",
            "--version",
        ])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let stderr_plain = strip_ansi(&stderr);
    assert!(
        stderr_plain.contains("Claudine"),
        "Quiet mode should show header but stderr was: {stderr}"
    );
    assert!(
        !stderr_plain.contains("Environment Variables"),
        "Quiet mode should suppress env details but stderr was: {stderr}"
    );
    assert!(
        stderr_plain.contains("System Prompt (appended)"),
        "Quiet mode should still show the system prompt when set but stderr was: {stderr}"
    );

    // --silent suppresses everything
    let assert = fixture
        .command()
        .args(["codex", "--silent", "--", "--version"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    assert!(
        !stderr.contains("Claudine"),
        "Silent mode should suppress all output but stderr was: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn wrapper_missing_explicit_system_prompt_fails_visibly() {
    let fixture = CliProcessFixture::named("wrap-basics-missing-prompt");
    fixture.seed_user_config();
    let missing_prompt = fixture.cwd().join("missing-prompt.md");

    write_executable(&fixture.bin_dir().join("codex"), "#!/bin/sh\nexit 0\n");

    fixture
        .command()
        .args([
            "codex",
            "--append-system-prompt",
            missing_prompt.to_str().unwrap(),
            "--",
            "--version",
        ])
        .assert()
        .code(1)
        // The path is named, but a `StatusBlock` word-wraps it at the terminal
        // width, so match the file name's tail rather than the whole path — the
        // assertion is "the operator is told which file", not "the path is on
        // one line".
        .stderr(contains("system prompt file not found"))
        .stderr(contains("prompt.md"))
        // `ClaudineError` reaches the walker through the diagnostic registry,
        // so this renders a coded block rather than the generic `Error:` line.
        .stderr(contains("parameters/missing-file"));
}

#[cfg(unix)]
#[test]
fn wrapper_universal_model_flag_passes_to_provider() {
    let fixture = CliProcessFixture::named("wrap-basics-model-flag");
    fixture.seed_user_config();
    let args_path = fixture.cwd().join("args.txt");

    write_executable(
        &fixture.bin_dir().join("claude"),
        r#"#!/bin/sh
printf '%s\n' "$@" > "$CLAUDINE_ARGS_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ARGS_FILE", &args_path)
        .args(["claude", "--model", "claude-sonnet-4-6", "hi"])
        .assert()
        .success();

    let args = fs::read_to_string(&args_path).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert!(args.contains(&"--model"));
    assert!(args.contains(&"claude-sonnet-4-6"));
}

// ---------------------------------------------------------------------------
// Security: sensitive pattern expansion (review 4.2)
// ---------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn wrapper_removes_new_sensitive_env_patterns() {
    let fixture = CliProcessFixture::named("wrap-basics-sensitive-patterns");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 0
"#,
    );

    let assert = fixture
        .command()
        .env("SSH_PRIVATE_KEY", "secret")
        .env("AWS_ACCESS_KEY_ID", "secret")
        .env("DB_CREDENTIAL", "secret")
        .args(["codex", "--", "--version"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let plain = strip_ansi(&stderr);
    assert!(plain.contains("SSH_PRIVATE_KEY"));
    assert!(plain.contains("AWS_ACCESS_KEY_ID"));
    assert!(plain.contains("DB_CREDENTIAL"));
}

// ---------------------------------------------------------------------------
// Timeout requires non-interactive (review 3.2)
// ---------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn wrapper_timeout_rejects_in_interactive_mode() {
    let fixture = CliProcessFixture::named("wrap-basics-timeout-interactive");
    fixture.seed_user_config();

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
exit 0
"#,
    );

    // No prompt → interactive by default → --timeout should fail
    fixture
        .command()
        .args(["codex", "--timeout", "30s"])
        .assert()
        .code(1)
        .stderr(contains(
            "--timeout can only be used in non-interactive mode",
        ));

    // --interactive + --timeout → explicit conflict
    fixture
        .command()
        .args(["codex", "--timeout", "30s", "-i", "--", "hello"])
        .assert()
        .code(1)
        .stderr(contains("--timeout cannot be used with --interactive mode"));
}

// ---------------------------------------------------------------------------
// AGENT_PARAMS redaction (review 4.6)
// ---------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn wrapper_redacts_sensitive_args_in_agent_params() {
    let fixture = CliProcessFixture::named("wrap-basics-agent-params-redaction");
    fixture.seed_user_config();
    let env_path = fixture.cwd().join("env.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
printf 'AGENT_PARAMS=%s\n' "$AGENT_PARAMS" > "$CLAUDINE_ENV_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ENV_FILE", &env_path)
        .args([
            "codex",
            "--",
            "--api-key=sk-secret-key",
            "--token",
            "bearer-xyz",
            "--json",
            "task",
        ])
        .assert()
        .success();

    let env_lines = fs::read_to_string(&env_path).unwrap();
    // Secrets should be redacted
    assert!(!env_lines.contains("sk-secret-key"));
    assert!(!env_lines.contains("bearer-xyz"));
    // Non-secret args should be present
    assert!(env_lines.contains("--json"));
    assert!(env_lines.contains("task"));
    // Redacted markers should be present
    assert!(env_lines.contains("****"));
}

#[cfg(unix)]
#[test]
fn wrapper_injects_claudine_pid_into_provider_env() {
    let fixture = CliProcessFixture::named("wrap-basics-pid-injection");
    fixture.seed_user_config();
    let env_path = fixture.cwd().join("env.txt");

    write_executable(
        &fixture.bin_dir().join("codex"),
        r#"#!/bin/sh
{
  printf 'CLAUDINE_PID=%s\n' "$CLAUDINE_PID"
  if [ -n "${AGENT_PID:-}" ]; then
    printf 'HAS_AGENT_PID=1\n'
  else
    printf 'HAS_AGENT_PID=0\n'
  fi
} > "$CLAUDINE_ENV_FILE"
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_ENV_FILE", &env_path)
        .args(["codex", "--", "--version"])
        .assert()
        .success();

    let env_lines = fs::read_to_string(&env_path).unwrap();
    assert!(
        env_lines.contains("CLAUDINE_PID="),
        "provider must receive CLAUDINE_PID; got: {env_lines}"
    );
    let claudine_pid_value = env_lines
        .lines()
        .find(|l| l.starts_with("CLAUDINE_PID="))
        .and_then(|l| l.strip_prefix("CLAUDINE_PID="))
        .unwrap_or("");
    assert!(
        !claudine_pid_value.is_empty(),
        "CLAUDINE_PID must not be empty; got: {env_lines}"
    );
    assert!(
        claudine_pid_value.parse::<u32>().is_ok(),
        "CLAUDINE_PID must be a valid PID; got: {env_lines}"
    );
    assert!(
        env_lines.contains("HAS_AGENT_PID=0"),
        "provider must not receive AGENT_PID in its environment; got: {env_lines}"
    );
}
