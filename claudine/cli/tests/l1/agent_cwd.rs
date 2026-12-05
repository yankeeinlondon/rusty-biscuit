use std::fs;
use std::path::{Path, PathBuf};

use crate::common;
use common::CliProcessFixture;

const CLAUDE_BEFORE_PROMPT: &str =
    r#"{"hook_event_name":"UserPromptSubmit","prompt":"hi","session_id":"agent-cwd-test"}"#;

#[test]
fn handle_rejects_present_non_absolute_agent_cwd() {
    let fixture = CliProcessFixture::named("agent-cwd");
    let home = fixture.home();
    write_config(home, None);
    let output = fixture.command()
        .env("AGENT_CWD", "relative/path")
        .args(["handle", "before_prompt", "--provider", "claude"])
        .write_stdin(CLAUDE_BEFORE_PROMPT)
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = common::strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let prose = stderr.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(prose.contains("AGENT_CWD must be an absolute path for `claudine handle`; got `relative/path`"), "{stderr}");
    assert!(stderr.contains("(parameters/malformed-path)"), "{stderr}");
    assert!(!stderr.contains("(internal/bug)"), "a caller's path is a typed argument refusal: {stderr}");
}

#[test]
fn handle_without_agent_cwd_passes_its_absolute_entry_cwd_to_hook_action() {
    let fixture = CliProcessFixture::named("agent-cwd");
    let home = fixture.home();
    let entry = fixture.cwd();
    let observed = home.join("observed.txt");
    let (command, params) = recording_action(&observed);
    write_config(home, Some((&command, &params)));

    fixture.command()
        .env_remove("AGENT_CWD")
        .args(["handle", "before_prompt", "--provider", "claude"])
        .write_stdin(CLAUDE_BEFORE_PROMPT)
        .assert()
        .success();

    assert_same_path(&read_path(&observed), entry);
}

#[test]
fn handle_retains_wrapper_launch_directory_across_provider_cwd() {
    let fixture = CliProcessFixture::named("agent-cwd");
    let home = fixture.home();
    let wrapper_launch = fixture.workspace_path().join("wrapper-launch");
    fs::create_dir(&wrapper_launch).unwrap();
    let provider_cwd = fixture.cwd();
    let observed = home.join("observed.txt");
    let (command, params) = recording_action(&observed);
    write_config(home, Some((&command, &params)));

    fixture.command()
        .env("AGENT_CWD", &wrapper_launch)
        .args(["handle", "before_prompt", "--provider", "claude"])
        .write_stdin(CLAUDE_BEFORE_PROMPT)
        .assert()
        .success();

    assert_same_path(&read_path(&observed), &wrapper_launch);
    assert_ne!(
        fs::canonicalize(read_path(&observed)).unwrap(),
        fs::canonicalize(provider_cwd).unwrap()
    );
}

#[cfg(unix)]
#[test]
fn ordinary_nested_cli_overwrites_stale_agent_cwd_for_provider_child() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = CliProcessFixture::named("agent-cwd");
    let home = fixture.home();
    let entry = fixture.cwd();
    let tools = fixture.bin_dir();
    let observed = home.join("provider-observed.txt");
    write_config(home, None);
    let provider = tools.join("codex");
    fs::write(
        &provider,
        "#!/bin/sh\nprintf %s \"$AGENT_CWD\" > \"$CLAUDINE_OBSERVED\"\nexit 0\n",
    )
    .unwrap();
    let mut permissions = fs::metadata(&provider).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&provider, permissions)
    .unwrap();

    fixture.command()
        .env("CLAUDINE_OBSERVED", &observed)
        .env("AGENT_CWD", "/stale/parent")
        .args(["codex", "say hi"])
        .assert()
        .success();

    assert_same_path(&read_path(&observed), entry);
}

fn write_config(home: &Path, action: Option<(&str, &str)>) {
    let directory = home.join(".claudine");
    fs::create_dir_all(&directory).unwrap();
    let actions = action.map_or_else(
        || serde_json::json!({}),
        |(command, params)| {
            serde_json::json!({
                "before_prompt": [{
                    "bash": {
                        "command": command,
                        "params": params
                    }
                }]
            })
        },
    );
    fs::write(
        directory.join("config.yaml"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "tts": false,
            "logging": false,
            "protect": false,
            "actions": actions
        }))
        .unwrap(),
    )
    .unwrap();
}

#[cfg(unix)]
fn recording_action(observed: &Path) -> (String, String) {
    (
        "sh".to_string(),
        format!("-c 'printf %s \"$AGENT_CWD\" > \"{}\"'", observed.display()),
    )
}

#[cfg(windows)]
fn recording_action(observed: &Path) -> (String, String) {
    (
        "cmd.exe".to_string(),
        // Params are shell_words-split into argv. Single quotes keep the
        // backslashed path intact and vanish in the split; an embedded `"`
        // would instead be re-escaped as `\"` for CreateProcess, which
        // cmd.exe does not un-escape. Fixture paths contain no spaces.
        format!("/D /C echo %AGENT_CWD%>'{}'", observed.display()),
    )
}

fn read_path(path: &Path) -> PathBuf {
    PathBuf::from(fs::read_to_string(path).unwrap().trim())
}

fn assert_same_path(actual: &Path, expected: &Path) {
    assert_eq!(
        fs::canonicalize(actual).unwrap_or_else(|_| actual.to_path_buf()),
        fs::canonicalize(expected).unwrap_or_else(|_| expected.to_path_buf())
    );
}
