//! Integration tests for `claudine compose` and `claudine inline-compose` with
//! looping frontmatter.
//!
//! Exercises the loop engine end-to-end through the CLI: iteration counting,
//! max-iterations overrides, and a failed pass ending the loop.

use std::fs;
use crate::common;
use common::{CliProcessFixture, strip_ansi, write_executable};

// ============================================================================
// Basic loop execution
// ============================================================================

#[cfg(unix)]
#[test]
fn compose_loop_runs_iterations() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "counter < 2"
  actions:
    - "increment(counter)"
---
Count is {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .success();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(calls.trim(), "3", "loop should run 3 iterations");
}

#[cfg(unix)]
#[test]
fn inline_compose_loop_runs_iterations() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
prompt: "Generate a number"
loop:
  while: "counter < 1"
  actions:
    - "increment(counter)"
---
Body
"#,
    )
    .unwrap();

    // Each iteration is a complete inline composition, so the agent must edit
    // the document every time — a body that repeats would be refused.
    common::InlineAgentStub::new(&md_file)
        .prelude(
            "count=0\n\
             if [ -f \"$CLAUDINE_COUNT_FILE\" ]; then\n\
             IFS= read -r count < \"$CLAUDINE_COUNT_FILE\"\n\
             fi\n\
             count=$((count + 1))\n\
             printf '%s' \"$count\" > \"$CLAUDINE_COUNT_FILE\"\n",
        )
        .body_expression("\"Generated body $count\n\"")
        .install(fixture.bin_dir(), "goose");

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args(["inline-compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .success();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(calls.trim(), "2", "inline loop should run 2 iterations");
}

/// A later inline pass compares the provider's result with the deliverable as
/// that pass found it. Pass 1 writes a body; pass 2 succeeds without writing
/// anything, so its result equals its own baseline: the unchanged-body
/// verdict fires and pass 1's deliverable stays exactly as it was written.
/// Pass 1's edit must never count as pass 2's.
#[cfg(unix)]
#[test]
fn inline_compose_loop_refuses_a_later_pass_that_leaves_the_deliverable_unchanged() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");
    let snapshot_path = fixture.cwd().join("pass-2-baseline.md");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
prompt: "Generate a number"
failure:
  info: 'FAILURE code={{ err.code }} reason={{ err.subtype }}'
loop:
  while: "counter < 1"
  actions:
    - "increment(counter)"
---
Body
"#,
    )
    .unwrap();

    common::InlineAgentStub::new(&md_file)
        .prelude(
            "count=0\n\
             if [ -f \"$CLAUDINE_COUNT_FILE\" ]; then\n\
             IFS= read -r count < \"$CLAUDINE_COUNT_FILE\"\n\
             fi\n\
             count=$((count + 1))\n\
             printf '%s' \"$count\" > \"$CLAUDINE_COUNT_FILE\"\n\
             if [ \"$count\" -ge 2 ]; then\n\
             cp \"$CLAUDINE_DOCUMENT\" \"$CLAUDINE_SNAPSHOT\"\n\
             printf 'Nothing left to change.\\n'\n\
             exit 0\n\
             fi\n",
        )
        .body("Generated body 1\n")
        .install(fixture.bin_dir(), "goose");

    let output = fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .env("CLAUDINE_DOCUMENT", &md_file)
        .env("CLAUDINE_SNAPSHOT", &snapshot_path)
        .args(["inline-compose", "--goose", md_file.to_str().unwrap()])
        .output()
        .unwrap();
    let text = strip_ansi(&format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ));

    assert_eq!(fs::read_to_string(&count_path).unwrap().trim(), "2", "{text}");
    assert!(!output.status.success(), "pass 2 changed nothing and must fail:\n{text}");
    assert!(
        text.contains("FAILURE code=output/unchanged reason=unchanged"),
        "pass 2 reports the unchanged-body verdict:\n{text}"
    );
    let pass_one = fs::read(&snapshot_path).expect("pass 2 snapshotted its baseline");
    assert!(
        String::from_utf8_lossy(&pass_one).contains("Generated body 1"),
        "pass 2's baseline is pass 1's deliverable:\n{}",
        String::from_utf8_lossy(&pass_one)
    );
    assert_eq!(
        fs::read(&md_file).unwrap(),
        pass_one,
        "the refused pass leaves pass 1's deliverable byte for byte:\n{text}"
    );
}

/// Regression: an `inline-compose` document whose prompt lives in the
/// `prompt:` frontmatter key and whose body is empty must still seed and run.
/// Before the seed path was parameterized by composition mode, seeding called
/// `prepare_direct`, which composes the (empty) body and failed with
/// `ComposedBodyEmpty` before iteration 1 — even though the iteration
/// executor composes the `prompt:` frontmatter value.
#[cfg(unix)]
#[test]
fn inline_compose_loop_with_prompt_frontmatter_and_empty_body_runs() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
prompt: "Generate a number"
loop:
  while: "counter < 1"
  actions:
    - "increment(counter)"
---
"#,
    )
    .unwrap();

    // Each iteration is a complete inline composition, so the agent must edit
    // the document every time — a body that repeats would be refused.
    common::InlineAgentStub::new(&md_file)
        .prelude(
            "count=0\n\
             if [ -f \"$CLAUDINE_COUNT_FILE\" ]; then\n\
             IFS= read -r count < \"$CLAUDINE_COUNT_FILE\"\n\
             fi\n\
             count=$((count + 1))\n\
             printf '%s' \"$count\" > \"$CLAUDINE_COUNT_FILE\"\n",
        )
        .body_expression("\"Generated body $count\n\"")
        .install(fixture.bin_dir(), "goose");

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args(["inline-compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .success();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(
        calls.trim(),
        "2",
        "inline loop with prompt frontmatter and empty body should run 2 iterations"
    );
}

// ============================================================================
// max-iterations override
// ============================================================================

#[cfg(unix)]
#[test]
fn compose_max_iterations_flag_overrides_frontmatter() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "counter < 100"
  actions:
    - "increment(counter)"
---
Count is {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args([
            "compose",
            "--goose",
            "--max-iterations",
            "2",
            md_file.to_str().unwrap(),
        ])
        .assert()
        .failure();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(calls.trim(), "2", "--max-iterations should cap at 2");
}

#[cfg(unix)]
#[test]
fn compose_max_iterations_env_overrides_default() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "counter < 100"
  actions:
    - "increment(counter)"
---
Count is {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .env("CLAUDINE_MAX_ITERATIONS", "2")
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(calls.trim(), "2", "CLAUDINE_MAX_ITERATIONS should cap at 2");
}

// ============================================================================
// Sequence CLAUDINE_FAIL_FAST propagation
// ============================================================================

#[cfg(unix)]
#[test]
fn sequence_does_not_publish_a_fail_fast_env() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");
    let env_path = fixture.cwd().join("child-env.txt");

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
sequence:
  - alpha
  - beta
  - gamma
---
Run step {{seq}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
printf 'CLAUDINE_FAIL_FAST=%s\n' "$CLAUDINE_FAIL_FAST" > "$CLAUDINE_ENV_FILE"
cat > /dev/null
exit 0
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .env("CLAUDINE_ENV_FILE", &env_path)
        .env_remove("FAIL_FAST")
        .env_remove("CLAUDINE_FAIL_FAST")
        .args([
            "sequence",
            "--goose",
            md_file.to_str().unwrap(),
        ])
        .assert()
        .success();

    let child_env = fs::read_to_string(&env_path).unwrap();
    assert!(
        child_env.trim() == "CLAUDINE_FAIL_FAST=",
        "child env must not receive an injected policy; env_file: {child_env}"
    );
}

// ============================================================================
// A failed pass ends the loop; no environment variable continues past it
// ============================================================================

#[cfg(unix)]
#[test]
fn compose_loop_stops_on_a_failed_pass_even_with_claudine_fail_fast_false() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "counter < 2"
  actions:
    - "increment(counter)"
---
Count is {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
if [ "$count" = "1" ]; then
  exit 5
fi
exit 0
"#,
    );

    // Loop-level fail-fast is gone: the variable that once selected
    // continuation is not read, and the failed first pass ends the loop.
    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .env("CLAUDINE_FAIL_FAST", "false")
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(calls.trim(), "1", "the failed first pass ends the loop");
}

// ============================================================================
// Loop with failing iteration, by default
// ============================================================================

#[cfg(unix)]
#[test]
fn compose_loop_stops_on_first_failure_by_default() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "counter < 3"
  actions:
    - "increment(counter)"
---
Count is {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
exit 7
"#,
    );

    fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(
        calls.trim(),
        "1",
        "a loop stops after its first failing iteration"
    );
}

// ============================================================================
// Loop cap exceeded
// ============================================================================

#[cfg(unix)]
#[test]
fn compose_loop_max_iterations_cap_exceeded() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "true"
  actions:
    - "increment(counter)"
  max: 2
---
Count is {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
exit 0
"#,
    );

    let assert = fixture
        .command()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args(["compose", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(
        calls.trim(),
        "2",
        "loop should run exactly 2 iterations before cap exceeded"
    );

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("(loop/never-ends)") && plain.contains("its limit of 2"),
        "should report loop limit exceeded; stderr: {plain}"
    );
}

// ============================================================================
// Honest error classification (LoopIterationFailed, not LoopInvalid)
// ============================================================================

/// Regression for the "invalid loop definition: provider exited with code 1"
/// mislabeling. When a loop iteration's child is killed by `step_timeout`,
/// the top-level error must surface `step_timeout` — never the
/// `LoopInvalid` overload that used to wrap all non-zero child exits.
#[cfg(unix)]
#[test]
fn compose_loop_step_timeout_surfaces_as_iteration_failure() {
    let fixture = CliProcessFixture::named("loop-cli");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  until: "done"
  actions:
    - "increment(counter)"
  max: 3
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    // Fake opencode that emits a session header (so the structured stream
    // engages) and then hangs silently — triggers the step_timeout
    // watchdog kill on the very first iteration.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
printf '%s\n' '{"type":"init","session_id":"loop-timeout","model":"test-model"}'
printf '%s\n' '{"type":"step_start","sessionID":"loop-timeout"}'
while :; do /bin/sleep 1; done
"#,
    );

    let assert = fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        // The subject is how the kill is classified, not when it lands, so
        // the budgets are as short as the stub's startup allows.
        .env("CLAUDINE_STEP_TIMEOUT", "1s")
        .env("CLAUDINE_WATCHDOG_INTERVAL", "0.2s")
        .env("CLAUDINE_KILL_GRACE", "0.5s")
        .args(["compose", "--opencode", md_file.to_str().unwrap()])
        .timeout(std::time::Duration::from_secs(60))
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);

    // The watchdog detail message must still appear as before.
    assert!(
        plain.contains("no stream activity"),
        "stderr must carry the watchdog detail; got: {plain}"
    );

    // The composition-level error must NOT be the legacy `LoopInvalid`
    // overload that reused the "invalid loop definition" phrase for
    // runtime failures.
    assert!(
        !plain.contains("invalid loop definition"),
        "step_timeout must not be mislabeled as `invalid loop definition`; got: {plain}"
    );

    // It MUST surface as a loop iteration failure with the structured
    // exit_reason in the header.
    assert!(
        plain.contains("loop iteration") || plain.contains("step_timeout"),
        "stderr must surface the iteration / step_timeout cause; got: {plain}"
    );
}

// ============================================================================
// Rate-limit-aware iteration policy
// ============================================================================

/// `--on-rate-limit abort` halts the loop with exit code 75 (EX_TEMPFAIL)
/// when an iteration emits a rate-limit trailer, even if that iteration's
/// own exit code was 0.
#[cfg(unix)]
#[test]
fn compose_loop_rate_limit_abort_exits_75() {
    let fixture = CliProcessFixture::named("loop-cli");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "true"
  actions:
    - "increment(counter)"
  max: 3
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    // Fake opencode that emits a rate-limit stderr trailer with a far-future
    // reset clock, then exits 0. The stderr classifier converts this into
    // `summary.rate_limit.is_throttled = true` for the iteration. With
    // `--on-rate-limit abort`, the loop must halt and return exit code 75.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
printf '%s\n' '{"type":"init","session_id":"loop-rate","model":"test-model"}'
printf '%s\n' '{"type":"finish","sessionID":"loop-rate"}'
printf '%s\n' 'ERROR 2026-04-15T19:26:02 +3054ms service=llm providerID=zai-coding-plan modelID=glm-5.1 error={"error":{"name":"AI_RetryError","reason":"maxRetriesExceeded","errors":[{"name":"AI_APICallError","statusCode":429,"responseBody":"{\"error\":{\"code\":\"1308\",\"message\":\"Usage limit reached. Your limit will reset at 2099-01-01 00:00:00\"}}"}]}}' >&2
exit 0
"#,
    );

    let assert = fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args([
            "compose",
            "--opencode",
            "--on-rate-limit",
            "abort",
            md_file.to_str().unwrap(),
        ])
        .timeout(std::time::Duration::from_secs(60))
        .assert()
        .failure();

    let exit_code = assert.get_output().status.code().unwrap_or(-1);
    assert_eq!(
        exit_code,
        75,
        "rate-limit abort must exit with EX_TEMPFAIL (75); got {exit_code}, stderr: {}",
        String::from_utf8_lossy(&assert.get_output().stderr)
    );

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(plain.contains("(agent/rate-limited)"), "{plain}");
    assert!(!plain.contains("CompositionError:"), "{plain}");
    assert!(
        plain.contains("is throttling requests") && plain.contains("The loop stopped at pass 1."),
        "stderr must surface the rate-limit halt; got: {plain}"
    );
    assert!(
        !plain.contains("invalid loop definition"),
        "rate-limit halt must not be mislabeled; got: {plain}"
    );
}

/// Sibling to `compose_loop_rate_limit_abort_exits_75`, exercising the same
/// rate-limit abort contract on a document with minimal harness frontmatter.
/// The always-harness unification routes parsed-harness documents through
/// Rate-limit abort on a loop document.
///
/// Prior to the lifecycle refactor this test used `post_checks: []` to force
/// the parsed-harness plan path; that key is now rejected, so the loop itself
/// drives the iteration path.
#[cfg(unix)]
#[test]
fn compose_loop_rate_limit_abort_exits_75_on_loop_doc() {
    let fixture = CliProcessFixture::named("loop-cli");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "true"
  actions:
    - "increment(counter)"
  max: 3
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
printf '%s\n' '{"type":"init","session_id":"loop-rate","model":"test-model"}'
printf '%s\n' '{"type":"finish","sessionID":"loop-rate"}'
printf '%s\n' 'ERROR 2026-04-15T19:26:02 +3054ms service=llm providerID=zai-coding-plan modelID=glm-5.1 error={"error":{"name":"AI_RetryError","reason":"maxRetriesExceeded","errors":[{"name":"AI_APICallError","statusCode":429,"responseBody":"{\"error\":{\"code\":\"1308\",\"message\":\"Usage limit reached. Your limit will reset at 2099-01-01 00:00:00\"}}"}]}}' >&2
exit 0
"#,
    );

    let assert = fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args([
            "compose",
            "--opencode",
            "--on-rate-limit",
            "abort",
            md_file.to_str().unwrap(),
        ])
        .timeout(std::time::Duration::from_secs(60))
        .assert()
        .failure();

    let exit_code = assert.get_output().status.code().unwrap_or(-1);
    assert_eq!(
        exit_code,
        75,
        "parsed-harness rate-limit abort must exit with EX_TEMPFAIL (75); got {exit_code}, stderr: {}",
        String::from_utf8_lossy(&assert.get_output().stderr)
    );

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(plain.contains("(agent/rate-limited)"), "{plain}");
    assert!(!plain.contains("CompositionError:"), "{plain}");
    assert!(
        plain.contains("is throttling requests") && plain.contains("The loop stopped at pass 1."),
        "stderr must surface the rate-limit halt; got: {plain}"
    );
    assert!(
        !plain.contains("invalid loop definition"),
        "rate-limit halt must not be mislabeled; got: {plain}"
    );
}

/// `--on-rate-limit pause` waits out a usable reset clock and then runs
/// the next iteration: the second provider call reads its own clock at or
/// after the reset the first call advertised, which a policy that did not
/// wait would reach before it.
#[cfg(unix)]
#[test]
fn compose_loop_rate_limit_pause_waits_then_continues() {
    let fixture = CliProcessFixture::named("loop-cli");
    let count_path = fixture.cwd().join("call-count.txt");
    let reset_path = fixture.cwd().join("reset-epoch.txt");
    let second_call_path = fixture.cwd().join("second-call-epoch.txt");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "counter < 1"
  actions:
    - "increment(counter)"
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    // First call: emit a 429 with a reset clock 2s ahead (on a whole-second
    // clock, so 1–2s away) and record it. Second call: record when it ran,
    // then succeed. The engine should pause between iterations and both
    // calls should land. `CLAUDINE_PAUSE_RESET_MARGIN` (set below) trims the
    // production 5s safety margin to 0.1s so the test exercises the real
    // pause-then-continue path without the full wall-clock wait.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi

count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"

printf '%s\n' '{"type":"init","session_id":"loop-pause","model":"test-model"}'
printf '%s\n' '{"type":"finish","sessionID":"loop-pause"}'

if [ "$count" = "1" ]; then
  # At least 1s ahead: comfortably past the tail of iteration 1 (stream
  # parse + teardown, well under 1s) so the engine still sees a future
  # reset, but short enough to keep the test fast.
  reset_epoch=$(( $(/bin/date -u +%s) + 2 ))
  printf '%s' "$reset_epoch" > "$CLAUDINE_RESET_FILE"
  reset_at=$(/bin/date -u -r "$reset_epoch" '+%Y-%m-%d %H:%M:%S' 2>/dev/null || /bin/date -u -d "@$reset_epoch" '+%Y-%m-%d %H:%M:%S')
  printf '%s\n' "ERROR 2026-04-15T19:26:02 +3054ms service=llm providerID=zai-coding-plan modelID=glm-5.1 error={\"error\":{\"name\":\"AI_RetryError\",\"reason\":\"maxRetriesExceeded\",\"errors\":[{\"name\":\"AI_APICallError\",\"statusCode\":429,\"responseBody\":\"{\\\"error\\\":{\\\"code\\\":\\\"1308\\\",\\\"message\\\":\\\"Usage limit reached. Your limit will reset at $reset_at\\\"}}\"}]}}" >&2
else
  /bin/date -u +%s > "$CLAUDINE_SECOND_CALL_FILE"
fi
exit 0
"#,
    );

    fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .env("CLAUDINE_RESET_FILE", &reset_path)
        .env("CLAUDINE_SECOND_CALL_FILE", &second_call_path)
        .env("CLAUDINE_PAUSE_RESET_MARGIN", "0.1s")
        .args([
            "compose",
            "--opencode",
            "--on-rate-limit",
            "pause",
            md_file.to_str().unwrap(),
        ])
        .timeout(std::time::Duration::from_secs(60))
        .assert()
        .success();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(
        calls.trim(),
        "2",
        "pause policy must let the second iteration run; got {} calls",
        calls.trim()
    );
    let epoch = |path: &std::path::Path| -> u64 {
        fs::read_to_string(path).unwrap().trim().parse().unwrap()
    };
    let (reset, second_call) = (epoch(&reset_path), epoch(&second_call_path));
    assert!(
        second_call >= reset,
        "the second iteration must wait for the advertised reset; \
         reset at {reset}, second call at {second_call}"
    );
}

/// Default policy is `pause` — but if `reset_at` is absent or already past,
/// the engine falls back to `abort` to avoid an unbounded sleep. The exit
/// code must still be 75.
#[cfg(unix)]
#[test]
fn compose_loop_rate_limit_pause_without_reset_aborts() {
    let fixture = CliProcessFixture::named("loop-cli");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "true"
  actions:
    - "increment(counter)"
  max: 3
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    // Rate-limit trailer with no reset_at — the upstream parser will see
    // `is_throttled = true` but no usable wait window. Default `pause`
    // policy must fall through to abort.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
printf '%s\n' '{"type":"init","session_id":"loop-no-reset","model":"test-model"}'
printf '%s\n' '{"type":"finish","sessionID":"loop-no-reset"}'
printf '%s\n' 'ERROR 2026-04-15T19:26:02 +3054ms service=llm providerID=zai-coding-plan modelID=glm-5.1 error={"error":{"name":"AI_RetryError","reason":"maxRetriesExceeded","errors":[{"name":"AI_APICallError","statusCode":429,"responseBody":"{\"error\":{\"code\":\"1308\",\"message\":\"Usage limit reached\"}}"}]}}' >&2
exit 0
"#,
    );

    let assert = fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args(["compose", "--opencode", md_file.to_str().unwrap()])
        .timeout(std::time::Duration::from_secs(30))
        .assert()
        .failure();

    let exit_code = assert.get_output().status.code().unwrap_or(-1);
    assert_eq!(
        exit_code,
        75,
        "no reset_at must still abort cleanly with EX_TEMPFAIL (75); got {exit_code}, stderr: {}",
        String::from_utf8_lossy(&assert.get_output().stderr)
    );
}

// ============================================================================
// CWD preservation across loop iterations
// ============================================================================

/// Regression: a `file(required)` setter that resolves against the user's
/// launch CWD must keep validating across every iteration, not just the
/// first. The wrap layer's `switch_process_cwd` mutates the process-global
/// CWD to the detected repo/git root inside each iteration; without
/// restoring the launch CWD before the next iteration's
/// `prepare_direct_with_schema`, a relative `plan=...` setter that
/// validated on iteration 1 fails iteration 2 as `not a "darkmatter-file"`
/// even though the in-memory state is identical.
#[cfg(unix)]
#[test]
fn compose_loop_file_required_setter_revalidates_against_launch_cwd_each_iteration() {
    let fixture = CliProcessFixture::named("loop-cli");

    // Create a git repo at the workspace so the wrap layer's
    // `detect_repo_root` resolves to a directory ABOVE the launch CWD.
    // Then run from a subdirectory of the repo where the relative
    // `plan=...` path resolves. Without the CWD-restore fix, iteration 2
    // would resolve `plan` against the repo root instead of the subdir
    // and validation would fail.
    fixture.initialize_repository();

    let subdir = fixture.cwd().join("package");
    fs::create_dir_all(&subdir).unwrap();
    let plan_dir = subdir.join("features");
    fs::create_dir_all(&plan_dir).unwrap();
    let plan_file = plan_dir.join("plan.md");
    fs::write(&plan_file, "# plan\n").unwrap();

    // Prompt is at the repo root (not the subdir) so we point at it via
    // `../` from the subdir, matching the real-world layout where the
    // user runs from a package area against a repo-root prompts file.
    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
$schema:
  phase: 'number(required)'
  total_phases: 'number(required)'
  plan: 'file(required)'
phase: 1
total_phases: 0
loop:
  until: "phase >= total_phases"
  action: "increment(phase)"
---
Phase {{phase}} of {{total_phases}}.
"#,
    )
    .unwrap();

    let count_path = fixture.cwd().join("call-count.txt");

    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"
cat > /dev/null
exit 0
"#,
    );

    let assert = fixture
        .command_builder()
        // The launch CWD *is* the subject: `plan=` must keep resolving against
        // the package subdirectory across iterations, not against the repo root
        // this test created above it.
        .ambient_context(&subdir)
        .build()
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .args([
            "compose",
            "--goose",
            "../loop.md",
            "plan=features/plan.md",
            "total_phases=3",
        ])
        .assert()
        .success();

    let calls = fs::read_to_string(&count_path).unwrap_or_default();
    assert_eq!(
        calls.trim(),
        "3",
        "all three iterations must run; loop bailing on iteration 2 \
         with a schema validation error indicates the launch CWD was \
         not restored between iterations. stderr:\n{}",
        strip_ansi(&String::from_utf8_lossy(&assert.get_output().stderr))
    );
}

// ============================================================================
// Phase 1: loop iteration signals from structured stream
// ============================================================================

/// Regression safety net for the always-harness unification work. A loop
/// whose iteration emits a structured `exit_reason` must surface that reason
/// in `LoopIterationFailed` (honest error cause). This variant has no harness
/// frontmatter, so it exercises the current non-harness path and should pass
/// today.
#[cfg(unix)]
#[test]
fn compose_loop_exit_reason_surfaces_on_non_harness_doc() {
    let fixture = CliProcessFixture::named("loop-cli");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "true"
  max: 1
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    // Fake opencode emits an error event with a structured error_kind and
    // exits non-zero. The loop must surface the exit_reason honestly instead
    // of mislabeling it as an invalid loop definition.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
printf '%s\n' '{"type":"init","session_id":"loop-exit","model":"test-model"}'
printf '%s\n' '{"type":"step_start","sessionID":"loop-exit"}'
printf '%s\n' '{"type":"error","error_type":"api_timeout","error_message":"upstream timeout"}'
exit 1
"#,
    );

    let assert = fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args(["compose", "--opencode", md_file.to_str().unwrap()])
        .timeout(std::time::Duration::from_secs(30))
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    let prose = plain.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        plain.contains("(agent/exited)") && prose.contains("iteration 1 failed with exit code 1"),
        "stderr must surface the loop iteration failure; got: {plain}"
    );
    assert!(
        plain.contains("api_timeout"),
        "stderr must carry the structured exit_reason; got: {plain}"
    );
    assert!(
        !plain.contains("invalid loop definition"),
        "honest exit_reason must not be mislabeled as invalid loop definition; got: {plain}"
    );
}

/// Sibling to the above test, exercising the same signal contract on a
/// document with minimal harness frontmatter. Phase 2 of the always-harness
/// plan surfaces terminal-attempt signals from `run_loop`, so this
/// test should now pass without the retired harness frontmatter key.
#[cfg(unix)]
#[test]
fn compose_loop_exit_reason_surfaces_on_loop_doc() {
    let fixture = CliProcessFixture::named("loop-cli");

    let md_file = fixture.cwd().join("loop.md");
    fs::write(
        &md_file,
        r#"---
loop:
  while: "true"
  max: 1
---
Iteration {{counter}}
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf '%s\n' '["test-model"]'
  exit 0
fi
printf '%s\n' '{"type":"init","session_id":"loop-exit","model":"test-model"}'
printf '%s\n' '{"type":"step_start","sessionID":"loop-exit"}'
printf '%s\n' '{"type":"error","error_type":"api_timeout","error_message":"upstream timeout"}'
exit 1
"#,
    );

    let assert = fixture
        .command()
        .env("OPENCODE_MODEL", "test-model")
        .args(["compose", "--opencode", md_file.to_str().unwrap()])
        .timeout(std::time::Duration::from_secs(30))
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    let prose = plain.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        plain.contains("(agent/exited)") && prose.contains("iteration 1 failed with exit code 1"),
        "stderr must surface the loop iteration failure; got: {plain}"
    );
    assert!(
        plain.contains("api_timeout"),
        "stderr must carry the structured exit_reason; got: {plain}"
    );
    assert!(
        !plain.contains("invalid loop definition"),
        "honest exit_reason must not be mislabeled as invalid loop definition; got: {plain}"
    );
}
