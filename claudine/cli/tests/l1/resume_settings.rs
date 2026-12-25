//! A resumed session keeps the launch settings its opener applied, and a
//! resume that cannot keep them is refused before a second provider starts.
//!
//! Each test runs `claudine compose` against a `launch_recorder` stub whose
//! first launch opens `session-1` (or OpenCode's `ses_1`) and fails, so the
//! document's `failure` handler resumes it. The recorded argv of every launch
//! is the evidence; `trace.log` orders the lifecycle events, and
//! `failures.log` holds each failure's `[err.code, err.detail, err.message]`.
//!
//! Unix-only: the providers are `/bin/sh` stubs.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, sh_quote};

const CLAUDE_INIT: &str =
    r#"{"type":"system","subtype":"init","session_id":"session-1","model":"claude-test"}"#;
const CLAUDE_RESULT: &str =
    r#"{"type":"result","subtype":"success","result":"done","session_id":"session-1","is_error":false}"#;
const OPENCODE_STEP: &str = r#"{"type":"step_start","sessionID":"ses_1"}"#;

/// The shared lifecycle stacks: trace every terminal event, record each
/// failure, and resume once.
const STACKS: &str = r#"start:
  - append_line: ["trace.log", "event start"]
failure:
  - append_line: ["trace.log", "event failure"]
  - append_line: ["failures.log", "{{ as_json([err.code, err.detail, err.message]) }}"]
@EDIT@  - resume: "continue"
finalize:
  - append_line: ["trace.log", "event finalize"]
"#;

/// Launch 0 opens the session and exits 1; later launches succeed.
fn claude_behavior() -> String {
    format!(
        "printf '%s\\n' {init}\n\
         if [ \"$n\" -eq 0 ]; then exit 1; fi\n\
         printf '%s\\n' {result}\n\
         exit 0",
        init = sh_quote(CLAUDE_INIT),
        result = sh_quote(CLAUDE_RESULT),
    )
}

fn document(frontmatter: &str, edit: &str) -> String {
    format!("---\n{frontmatter}{}---\nHello\n", STACKS.replace("@EDIT@", edit))
}

struct Run {
    fixture: CliProcessFixture,
    launches: Vec<Vec<String>>,
    stderr: String,
    code: Option<i32>,
}

impl Run {
    fn failures(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.fixture.cwd().join("failures.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn trace(&self) -> Vec<String> {
        fs::read_to_string(self.fixture.cwd().join("trace.log")).unwrap().lines().map(str::to_owned).collect()
    }
}

fn run(provider: &str, behavior: &str, document: &str, args: &[&str], files: &[(&str, &str)]) -> Run {
    let fixture = CliProcessFixture::named("resume-settings");
    fixture.seed_user_config();
    fs::write(fixture.cwd().join("doc.md"), document).unwrap();
    for (name, content) in files {
        fs::write(fixture.cwd().join(name), content).unwrap();
    }
    let dir = launch_recorder::install(&fixture, provider, behavior);
    let output = fixture.command().arg("compose").args(args).arg("doc.md").output().unwrap();
    Run {
        launches: launch_recorder::launches(&dir),
        stderr: crate::common::strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        code: output.status.code(),
        fixture,
    }
}

fn assert_resumed_with_bypass(run: &Run, bypass: bool) {
    assert_eq!(run.launches.len(), 2, "{}", run.stderr);
    let resumed = &run.launches[1];
    assert_eq!(launch_recorder::occurrences(resumed, &["-r", "session-1"]), 1, "{resumed:?}");
    assert_eq!(
        launch_recorder::occurrences(resumed, &["--dangerously-skip-permissions"]),
        usize::from(bypass),
        "{resumed:?}"
    );
    assert_eq!(
        launch_recorder::occurrences(&run.launches[0], &["--dangerously-skip-permissions"]),
        usize::from(bypass)
    );
    assert_eq!(run.code, Some(0), "{}", run.stderr);
}

/// The reported defect: `--yolo` reached the opener but not the resume.
#[test]
fn a_resumed_claude_session_keeps_the_cli_bypass() {
    let run = run("claude", &claude_behavior(), &document("", ""), &["--claude", "--yolo"], &[]);
    assert_resumed_with_bypass(&run, true);
}

#[test]
fn a_resumed_claude_session_keeps_the_document_bypass() {
    let run = run("claude", &claude_behavior(), &document("yolo: true\n", ""), &["--claude"], &[]);
    assert_resumed_with_bypass(&run, true);
}

#[test]
fn a_resumed_claude_session_keeps_ordinary_permissions() {
    let run = run("claude", &claude_behavior(), &document("", ""), &["--claude"], &[]);
    assert_resumed_with_bypass(&run, false);
}

/// Editing `yolo:` before the resume changes the effective permission mode,
/// which the session cannot adopt: the resume is refused as incompatible.
#[test]
fn a_yolo_edit_that_changes_the_permission_mode_refuses_the_resume() {
    let edit = "  - set_frontmatter: [\"doc.md\", \"yolo\", false]\n";
    let run = run("claude", &claude_behavior(), &document("yolo: true\n", edit), &["--claude"], &[]);

    assert_eq!(run.launches.len(), 1, "the refused resume launched no provider: {}", run.stderr);
    let failures = run.failures();
    assert_eq!(failures.len(), 2, "{failures:?}");
    assert_eq!(failures[1][0], "lifecycle/not-allowed/resume", "{failures:?}");
    let changed: Vec<&str> = failures[1][1]["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["property"].as_str().unwrap())
        .collect();
    assert_eq!(changed, ["permission_mode"], "{failures:?}");
    assert_eq!(
        run.trace(),
        ["event start", "event failure", "event start", "event failure", "event finalize"],
        "`failure` then exactly one `finalize`"
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
}

/// OpenCode's `run --session` cannot replace the system prompt, so a session
/// opened with one is not resumed. The refusal names the setting and never
/// the prompt's text or its file.
#[test]
fn an_opencode_replacement_prompt_refuses_the_resume_by_setting_name() {
    const SENTINEL: &str = "SENTINEL-c41d-replacement-prompt";
    let behavior = format!("printf '%s\\n' {}\nexit 1", sh_quote(OPENCODE_STEP));
    let run = run(
        "opencode",
        &behavior,
        &document("", ""),
        &["--opencode", "--model", "vendor/test-model", "--rsp", "system.md"],
        &[("system.md", SENTINEL)],
    );

    assert_eq!(run.launches.len(), 1, "the refused resume launched no provider: {}", run.stderr);
    let opener = &run.launches[0];
    let prompt_file = opener
        .iter()
        .position(|arg| arg == "--system")
        .and_then(|at| opener.get(at + 1))
        .unwrap_or_else(|| panic!("the opener received the replacement prompt: {opener:?}"))
        .clone();
    let failures = run.failures();
    assert_eq!(failures.len(), 2, "{failures:?}");
    assert_eq!(failures[1][0], "lifecycle/not-allowed/resume-setting", "{failures:?}");
    assert_eq!(failures[1][1]["provider"], "opencode", "{failures:?}");
    assert_eq!(failures[1][1]["settings"], serde_json::json!(["system_prompt"]), "{failures:?}");
    let recorded = fs::read_to_string(run.fixture.cwd().join("failures.log")).unwrap();
    // The pre-flight header shows the composed prompt by design; the refusal
    // block is everything after its title.
    let refusal = run
        .stderr
        .find("Resume Refused for an Unsupported Launch Setting")
        .map(|at| &run.stderr[at..])
        .unwrap_or_else(|| panic!("the refusal is reported: {}", run.stderr));
    assert_eq!(run.stderr.matches("(lifecycle/not-allowed/resume-setting)").count(), 1, "{}", run.stderr);
    for leaked in [SENTINEL, prompt_file.as_str()] {
        assert!(!recorded.contains(leaked), "`err` discloses {leaked}: {recorded}");
        assert!(!refusal.contains(leaked), "the refusal discloses {leaked}: {refusal}");
    }
    assert_eq!(
        run.trace(),
        ["event start", "event failure", "event start", "event failure", "event finalize"],
        "`failure` then exactly one `finalize`"
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
}
