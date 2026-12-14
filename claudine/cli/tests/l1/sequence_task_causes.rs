//! L1: a sequence task whose prompt document exits unsuccessfully reports the
//! outer `agent/exited` verdict, with the document's classified failure as
//! `err.cause`.
//!
//! The provider is the compiled fake in its Claude stream mode
//! (`common::fake_claude`): a launch that holds its session open is ended by
//! the document's one-second `timeout:`, which the shortened watchdog
//! interval observes promptly. Typed errors keep their own code, and a plain
//! exit, a recovered task, and a cancellation carry no cause.

use std::fs;
use std::path::Path;

use crate::common::fake_claude::{self, FakeClaude};
use crate::common::{CliProcessFixture, strip_ansi};

/// What the container's `failure` handler records, one line per failure.
const SEQUENCE_LOG: &str = "sequence.log";

/// The sequence's `failure` handler: the outer verdict, then its cause.
const RECORD_FAILURE: &str = "failure:\n    - append_line: [sequence.log, \"{{ err.code }}|{{ err.disposition }}|{{ err.detail.task }}|{{ err.detail.target }}|{{ err.detail.exit_code }}|{{ err.cause ? 'cause' : 'none' }}|{{ err.cause.code }}|{{ err.cause.disposition }}|{{ err.cause.detail.reason }}|{{ err.cause.detail.provider }}|{{ err.cause.detail.session_id }}|{{ err.trail }}\"]\n";

/// The spec's example container recovery, bounded to one more attempt.
const GUARDED_RETRY: &str = "    - when: \"err.code == 'agent/exited' && err.cause && err.cause.disposition == 'transient'\"\n      then:\n          - retry: { max_attempts: 2 }\n";

/// A task-local retry for a transient failure.
const LOCAL_RETRY: &str = "failure:\n    - when: \"err.disposition == 'transient'\"\n      then:\n          - retry: 1\n";

/// A prompt document that a held-open session times out of after one second.
fn timed_document(failure: &str) -> String {
    format!("---\nagent: claude\nmodel: haiku\ntimeout: 1s\n{failure}---\nWait for the background job.\n")
}

struct Run {
    status: Option<i32>,
    stderr: String,
}

struct Scenario {
    fixture: CliProcessFixture,
    claude: FakeClaude,
}

impl Scenario {
    fn new() -> Self {
        let fixture = CliProcessFixture::named("sequence-task-causes");
        fixture.seed_user_config();
        let claude = FakeClaude::install(&fixture);
        Self { fixture, claude }
    }

    fn write(&self, name: &str, content: &str) {
        fs::write(self.fixture.cwd().join(name), content).unwrap();
    }

    /// A one-task sequence whose task line is `task` (for example
    /// `compose: ./task.md`), recording each failure it sees.
    fn sequence(&self, task: &str) {
        self.write("sequence.yaml", &format!("kind: sequence\nsequence:\n    - name: agent-task\n      {task}\n{RECORD_FAILURE}"));
    }

    fn run(&self, plan: &str) -> Run {
        let output = self.fixture.command()
            .envs(self.claude.env(plan))
            .env("CLAUDINE_WATCHDOG_INTERVAL", "0.1s")
            .args(["sequence", "sequence.yaml", "--yolo"])
            .output()
            .unwrap();
        Run { status: output.status.code(), stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)) }
    }

    /// The container `failure` records, split into their fields.
    fn failures(&self) -> Vec<Vec<String>> {
        read_lines(&self.fixture.cwd().join(SEQUENCE_LOG))
            .iter().map(|line| line.split('|').map(str::to_owned).collect()).collect()
    }

    fn markers(&self) -> usize {
        read_lines(&self.fixture.cwd().join("marker.txt")).len()
    }
}

fn read_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path).map(|text| text.lines().map(str::to_owned).collect()).unwrap_or_default()
}

/// The record fields, by position in [`RECORD_FAILURE`].
const CODE: usize = 0;
const DISPOSITION: usize = 1;
const TASK: usize = 2;
const TARGET: usize = 3;
const EXIT: usize = 4;
const HAS_CAUSE: usize = 5;
const CAUSE_CODE: usize = 6;
const CAUSE_DISPOSITION: usize = 7;
const CAUSE_REASON: usize = 8;
const CAUSE_PROVIDER: usize = 9;
const CAUSE_SESSION: usize = 10;
const TRAIL: usize = 11;

/// Assert one container failure wrapping a wall-clock timeout of `target`,
/// whose child diagnostic was delivered exactly once.
fn assert_timeout_cause(scenario: &Scenario, run: &Run, target: &str) {
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 1, "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}\n{}", run.stderr);
    let failure = &failures[0];
    assert_eq!(failure[CODE], "agent/exited", "{failure:?}");
    assert_eq!(failure[DISPOSITION], "correctable", "the outer verdict keeps its own disposition: {failure:?}");
    assert!(failure[TASK].contains("agent-task"), "{failure:?}");
    assert!(failure[TARGET].ends_with(target), "{failure:?}");
    assert_eq!(failure[EXIT], "1", "{failure:?}");
    assert_eq!(failure[HAS_CAUSE], "cause", "{failure:?}");
    assert_eq!(failure[CAUSE_CODE], "session/timed-out/wall-clock", "{failure:?}");
    assert_eq!(failure[CAUSE_DISPOSITION], "transient", "{failure:?}");
    assert_eq!(failure[CAUSE_REASON], "timeout", "the cause keeps its typed detail: {failure:?}");
    assert_eq!(failure[CAUSE_PROVIDER], "claude", "{failure:?}");
    assert_eq!(run.stderr.matches("(session/timed-out/wall-clock)").count(), 1, "the child failure prints once:\n{}", run.stderr);
    assert_eq!(run.stderr.matches("(agent/exited)").count(), 1, "the task verdict prints once:\n{}", run.stderr);
}

#[test]
fn a_direct_task_timeout_reaches_the_sequence_as_the_cause() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.write("task.md", &timed_document(""));
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("hang");

    assert_timeout_cause(&scenario, &run, "task.md");
}

#[test]
fn an_inline_task_timeout_reaches_the_sequence_as_the_cause() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.write("inline.md", "---\nagent: claude\nmodel: haiku\ntimeout: 1s\nprompt: \"Rewrite this document's body.\"\n---\nThe body to rewrite.\n");
    scenario.sequence("inline-compose: ./inline.md");

    let run = scenario.run("hang");

    assert_timeout_cause(&scenario, &run, "inline.md");
}

#[test]
fn a_prompt_alias_task_timeout_reaches_the_sequence_as_the_cause() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.write("task.md", &timed_document(""));
    scenario.sequence("prompt: ./task.md");

    let run = scenario.run("hang");

    assert_timeout_cause(&scenario, &run, "task.md");
}

/// The task handler sees the timeout; the retry then fails authorization,
/// and that last attempt's verdict is the cause the sequence receives.
#[test]
fn the_cause_is_the_final_attempt_after_local_recovery() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.claude.script(2, &[fake_claude::init("session-2"), fake_claude::error("authentication_error", "Invalid bearer token")]);
    scenario.write("task.md", &timed_document(LOCAL_RETRY));
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("hang,fail");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 2, "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0][CODE], "agent/exited", "{failures:?}");
    assert!(failures[0][CAUSE_CODE].starts_with("agent/not-authorized"), "{failures:?}");
    assert_eq!(failures[0][CAUSE_SESSION], "session-2", "{failures:?}");
}

/// A `proxy` hands the task to another document; that document's failure is
/// the cause, while the outer verdict still names the authored task target.
#[test]
fn the_cause_is_the_final_document_after_a_proxy() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.claude.script(2, &[fake_claude::init("session-2"), fake_claude::error("authentication_error", "Invalid bearer token")]);
    scenario.write("task.md", &timed_document("failure:\n    - when: \"err.code == 'session/timed-out/wall-clock'\"\n      then:\n          - proxy: ./fallback.md\n"));
    scenario.write("fallback.md", "---\nagent: claude\nmodel: haiku\n---\nTake over.\n");
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("hang,fail");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 2, "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0][CODE], "agent/exited", "{failures:?}");
    assert!(failures[0][TARGET].ends_with("task.md"), "{failures:?}");
    assert!(failures[0][CAUSE_CODE].starts_with("agent/not-authorized"), "{failures:?}");
    assert_eq!(failures[0][CAUSE_SESSION], "session-2", "{failures:?}");
}

#[test]
fn a_plain_process_exit_has_no_cause() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.write("task.md", "---\nagent: claude\nmodel: haiku\n---\nWork.\n");
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("fail");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0][CODE], "agent/exited", "{failures:?}");
    assert_eq!(failures[0][EXIT], "7", "{failures:?}");
    assert_eq!(failures[0][HAS_CAUSE], "none", "{failures:?}");
    assert_eq!(failures[0][CAUSE_CODE], "", "{failures:?}");
}

#[test]
fn a_recovered_task_reports_no_failure() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.claude.script(2, &[fake_claude::init("session-2"), fake_claude::success("session-2", "done")]);
    scenario.write("task.md", &timed_document(LOCAL_RETRY));
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("hang,ok");

    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 2, "{}", run.stderr);
    assert!(scenario.failures().is_empty(), "{:?}", scenario.failures());
    assert!(!run.stderr.contains("(agent/exited)"), "{}", run.stderr);
}

/// A looping prompt document that halts on a rate limit exits 75; the halt's
/// occurrence is the cause, delivered once.
#[test]
fn a_looping_task_rate_limit_halt_is_the_cause() {
    let scenario = Scenario::new();
    let throttled = serde_json::json!({"type": "rate_limit_event", "is_throttled": true,
        "resetsAt": 4_070_908_800_i64, "message": "Usage limit reached"}).to_string();
    scenario.claude.script(1, &[fake_claude::init("session-1"), throttled, fake_claude::success("session-1", "done")]);
    scenario.write("loop.md", "---\nagent: claude\nmodel: haiku\nloop:\n    while: \"true\"\n    max: 2\n    on_rate_limit: abort\n---\nIterate.\n");
    scenario.sequence("compose: ./loop.md");

    let run = scenario.run("ok");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 1, "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}\n{}", run.stderr);
    assert_eq!(failures[0][CODE], "agent/exited", "{failures:?}");
    assert_eq!(failures[0][EXIT], "75", "{failures:?}");
    assert_eq!(failures[0][CAUSE_CODE], "agent/rate-limited", "{failures:?}");
    assert_eq!(run.stderr.matches("(agent/rate-limited)").count(), 1, "the halt prints once:\n{}", run.stderr);
}

#[cfg(unix)]
#[test]
fn a_cancelled_task_reports_no_failed_exit() {
    use crate::common::signal::SignalledRun;
    use std::time::Duration;

    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.write("task.md", "---\nagent: claude\nmodel: haiku\n---\nWait.\n");
    scenario.sequence("compose: ./task.md");
    let mut command = scenario.fixture.command_std();
    command.envs(scenario.claude.env("hang")).args(["sequence", "sequence.yaml", "--yolo"]);
    let mut run = SignalledRun::spawn(command, scenario.fixture.home());

    run.wait_for_path(&scenario.claude.pid_file(1), Duration::from_secs(20));
    run.interrupt();
    let exit = run.wait_for_exit(Duration::from_secs(15));

    assert_eq!(exit.status.code(), Some(130), "{}", exit.stderr);
    assert!(!exit.stderr.contains("(agent/exited)"), "{}", exit.stderr);
    assert!(scenario.failures().iter().all(|failure| failure[CODE] != "agent/exited"), "{:?}", scenario.failures());
}

/// A sequence that marks its first, successful task's runs before the prompt
/// task, with the spec's guarded container retry.
fn replay_sequence(scenario: &Scenario) {
    scenario.write("sequence.yaml", &format!(
        "kind: sequence\nsequence:\n    - name: mark\n      side_effect: {{ append_line: [marker.txt, ran] }}\n    - name: agent-task\n      compose: ./task.md\n{RECORD_FAILURE}{GUARDED_RETRY}",
    ));
}

/// The container retry replays the earlier task, whose effect survives: the
/// marker is written twice, and the second attempt's prompt succeeds.
#[test]
fn a_transient_cause_retries_the_sequence_and_replays_earlier_tasks() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.claude.script(2, &[fake_claude::init("session-2"), fake_claude::success("session-2", "done")]);
    scenario.write("task.md", &timed_document(""));
    replay_sequence(&scenario);

    let run = scenario.run("hang,ok");

    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 2, "{}", run.stderr);
    assert_eq!(scenario.markers(), 2, "the retried attempt ran the earlier task again:\n{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0][CAUSE_CODE], "session/timed-out/wall-clock", "{failures:?}");
}

/// An authored `error` keeps its own classification, so the guarded retry
/// never matches it.
#[test]
fn an_authored_error_keeps_its_code_and_never_matches_the_guarded_retry() {
    let scenario = Scenario::new();
    scenario.claude.script(1, &[fake_claude::init("session-1")]);
    scenario.write("task.md", &timed_document("failure:\n    - error: \"the agent gave up\"\n"));
    replay_sequence(&scenario);

    let run = scenario.run("hang");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 1, "{}", run.stderr);
    assert_eq!(scenario.markers(), 1, "no container retry ran:\n{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0][CODE], "lifecycle/failed", "{failures:?}");
    assert_eq!(failures[0][HAS_CAUSE], "none", "{failures:?}");
    assert!(failures[0][TRAIL].contains("agent-task"), "the task frame is on the trail: {failures:?}");
}

/// A task that cannot launch fails with its own code and the task frame.
#[test]
fn a_launch_error_keeps_its_code_and_task_trail() {
    let scenario = Scenario::new();
    scenario.write("task.md", "---\nagent: claude\nmodel: haiku\ninteractive: true\ntimeout: 1s\n---\nWork.\n");
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("ok");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 0, "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}\n{}", run.stderr);
    assert_eq!(failures[0][CODE], "session/conflict", "{failures:?}");
    assert_eq!(failures[0][HAS_CAUSE], "none", "{failures:?}");
    assert!(failures[0][TRAIL].contains("agent-task"), "{failures:?}");
}

/// A task whose document cannot be prepared fails with its own code.
#[test]
fn a_preparation_error_keeps_its_code_and_task_trail() {
    let scenario = Scenario::new();
    scenario.write("task.md", "---\nagent: claude\nmodel: haiku\n$schema:\n    title: string(required; eager)\n---\nWork on {{ title }}.\n");
    scenario.sequence("compose: ./task.md");

    let run = scenario.run("ok");

    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 0, "{}", run.stderr);
    let failures = scenario.failures();
    assert_eq!(failures.len(), 1, "{failures:?}\n{}", run.stderr);
    assert_eq!(failures[0][CODE], "parameters/missing", "{failures:?}");
    assert_eq!(failures[0][HAS_CAUSE], "none", "{failures:?}");
    assert!(failures[0][TRAIL].contains("agent-task"), "{failures:?}");
}
