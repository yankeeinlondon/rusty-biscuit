//! F2/L1: a structured provider error crosses the subprocess and lifecycle
//! boundaries with its original text. Failure and finalize observe the same
//! complete prepared message, including paragraph breaks.

use std::fs;
use std::time::Duration;

use crate::common;
use common::{CliProcessFixture, write_executable};

/// The provider-authored error text. Deliberately a phrase a provider stream
/// would emit — and one that shares no substring with the generic exit-code
/// fallback (`agent exited with error code N`), so an assertion on this string
/// can only pass when the structured `error_message` actually propagated.
const PROVIDER_ERROR: &str = "upstream timeout";

/// A real provider subprocess emitting a structured stream error must land its
/// own `error_message` in both `failure.err.message` and `finalize.err.message`.
///
/// The fake `opencode`:
/// - answers the `models` probe (so provider preflight passes), then
/// - emits `{"type":"error","error_type":"api_timeout","error_message":"upstream timeout"}`
///   and exits non-zero.
///
/// The compose document declares a `failure` stack (unconditionally appending
/// `failure-err-msg={{ err.message }}`) and a `when: "err"`-guarded `finalize` stack
/// (appending `finalize-err-msg={{ err.message }}`). Both markers must carry the
/// provider text — proving the structured `error_message` reached each event —
/// and neither may fall back to the generic exit-code message.
#[test]
fn structured_provider_error_message_reaches_failure_and_finalize_err_msg() {
    let fixture = CliProcessFixture::named("level1-structured-error-message");
    fixture.seed_user_config();
    // Git repo so the effect engine's mutation root resolves to the workspace
    // root; `append_line "events.log"` then lands at `<workspace>/events.log`.
    fixture.initialize_repository();

    let events_log = fixture.cwd().join("events.log");

    let md_file = fixture.cwd().join("doc.md");
    fs::write(
        &md_file,
        r#"---
title: structured provider error propagation
failure:
  - {append_line: ["events.log", "{{ 'failure-err-msg=' + err.message }}"]}
finalize:
  - when: "err"
    then: {append_line: ["events.log", "{{ 'finalize-err-msg=' + err.message }}"]}
  - {append_line: ["events.log", "finalize"]}
---
Structured error seam probe.
"#,
    )
    .unwrap();

    // Fake opencode: pass the `models` preflight, drain the composed prompt off
    // stdin, then emit a structured error carrying `error_message` and exit 1.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        &format!(
            r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
cat > /dev/null
printf '%s\n' '{{"type":"init","session_id":"err-seam","model":"test-model"}}'
printf '%s\n' '{{"type":"step_start","sessionID":"err-seam"}}'
printf '%s\n' '{{"type":"error","error_type":"api_timeout","error_message":"{msg}"}}'
exit 1
"#,
            msg = PROVIDER_ERROR,
        ),
    );

    fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args(["compose", "--opencode", md_file.to_str().unwrap()])
        .timeout(Duration::from_secs(30))
        .assert()
        .failure();

    let log = fs::read_to_string(&events_log).expect("lifecycle event messages").replace("\r\n", "\n");
    let messages = log.strip_prefix("failure-err-msg=").expect("failure runs first");
    let (failure_message, finalize) = messages.split_once("\nfinalize-err-msg=").expect("finalize observes the same failure");
    let finalize_message = finalize.strip_suffix("\nfinalize\n").expect("finalize completes exactly once");
    assert_eq!(failure_message, finalize_message, "both handlers reuse the complete occurrence message: {log}");
    for message in [failure_message, finalize_message] {
        assert!(message.contains(PROVIDER_ERROR), "the provider's original reason survives: {log}");
        assert!(!message.contains("agent exited with error code"), "the exit-code fallback must not replace structured evidence: {log}");
    }
}

/// A provider that exits non-zero without a structured stream error has only
/// its exit code to report. The failure handler must reach it as a typed fact
/// and the prepared message must state it.
#[test]
fn an_unstructured_provider_exit_keeps_its_exit_code_for_the_failure_handler() {
    let fixture = CliProcessFixture::named("level1-unstructured-exit-code");
    fixture.seed_user_config();
    fixture.initialize_repository();

    let md_file = fixture.cwd().join("doc.md");
    fs::write(
        &md_file,
        r#"---
title: unstructured provider exit
failure:
  - {append_line: ["events.log", "{{ 'code=' + err.code + ' reason=' + err.detail.reason + ' provider=' + err.detail.provider + ' exit=' + err.detail.exit_code }}"]}
  - {append_line: ["events.log", "{{ 'message=' + err.message }}"]}
---
Exit code probe.
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("opencode"),
        "#!/bin/sh\nif [ \"$1\" = \"models\" ]; then\n  printf '%s\\n' '[\"test-model\"]'\n  exit 0\nfi\ncat > /dev/null\nexit 99\n",
    );

    fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args(["compose", "--opencode", md_file.to_str().unwrap()])
        .timeout(Duration::from_secs(30))
        .assert()
        .failure();

    let log = fs::read_to_string(fixture.cwd().join("events.log")).expect("the failure handler ran").replace("\r\n", "\n");
    assert!(log.starts_with("code=agent/exited reason=agent_failure provider=opencode exit=99\n"), "{log}");
    assert!(log.contains("Its exit code was 99."), "the message states the exit code: {log}");
}
