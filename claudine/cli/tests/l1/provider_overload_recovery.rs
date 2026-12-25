//! L1: Claude's terminal overload recovered through the shared recovery wait.
//!
//! The provider is the compiled fake in its Claude stream mode
//! (`common::fake_claude`). Launch 1 reports the overload and still exits 0;
//! the document's `failure` handler matches it as
//! `system/network/error-response` with `detail.reason == 'provider_overloaded'`.
//! The recovery wait is replaced by the `test-fixtures` seam
//! `CLAUDINE_TEST_RECOVERY_WAITS`, which records each requested delay and
//! returns at once, and can edit a file or interrupt the run mid-wait.

use std::fs;
use std::path::PathBuf;

use crate::common::fake_claude::{self, FakeClaude};
use crate::common::{CliProcessFixture, strip_ansi};

/// The overload guard the spec recommends.
const OVERLOADED: &str = "err.code == 'system/network/error-response' && err.detail.reason == 'provider_overloaded'";

const FOLLOW_UP: &str = "The provider was overloaded; please continue.";

/// A Claude document that logs each event to `events.log`, recovering an
/// overload with `recovery`; `start` logs `start_label`.
fn document(start_label: &str, recovery: &str) -> String {
    format!(
        "---\nagent: claude\nmodel: haiku\n\
         start:\n    - append_line: [events.log, \"start {start_label}\"]\n\
         failure:\n    - append_line: [events.log, \"failure {{{{ err.code }}}} {{{{ err.detail.reason }}}} {{{{ err.disposition }}}}\"]\n\
         \x20   - when: \"{OVERLOADED}\"\n      then:\n          - {recovery}\n\
         success:\n    - append_line: [events.log, success]\n\
         cancelled:\n    - append_line: [events.log, cancelled]\n\
         finalize:\n    - append_line: [events.log, finalize]\n\
         ---\nDo the work.\n"
    )
}

fn resume_after_two_minutes() -> String {
    format!("resume: {{ message: \"{FOLLOW_UP}\", delay: \"2 min\" }}")
}

/// Claude's terminal overload: the assistant error discriminator, then an
/// error `result` carrying the API's 529 text. With `session` absent, no
/// frame names a session.
fn overload(session: Option<&str>) -> Vec<String> {
    let mut assistant = serde_json::json!({"type": "assistant", "error": "overloaded",
        "message": {"content": [{"type": "text", "text": "API Error: 529 Overloaded"}]}});
    let mut result = serde_json::json!({"type": "result", "subtype": "success", "is_error": true,
        "result": "API Error: Repeated 529 Overloaded errors"});
    let mut lines = Vec::new();
    if let Some(session) = session {
        lines.push(fake_claude::init(session));
        assistant["session_id"] = session.into();
        result["session_id"] = session.into();
    }
    lines.push(assistant.to_string());
    lines.push(result.to_string());
    lines
}

struct Scenario {
    fixture: CliProcessFixture,
    claude: FakeClaude,
    waits: PathBuf,
}

struct Run {
    status: Option<i32>,
    stderr: String,
}

impl Scenario {
    fn new(name: &str) -> Self {
        let fixture = CliProcessFixture::named(name);
        fixture.seed_user_config();
        let claude = FakeClaude::install(&fixture);
        let waits = fixture.home().join("recovery-waits");
        fs::create_dir_all(&waits).unwrap();
        Self { fixture, claude, waits }
    }

    fn doc_path(&self) -> PathBuf {
        self.fixture.cwd().join("doc.md")
    }

    /// What the `n`th recovery wait does before it returns.
    fn during_wait(&self, n: usize, script: serde_json::Value) {
        fs::write(self.waits.join(format!("wait-{n}.json")), script.to_string()).unwrap();
    }

    fn run(&self, plan: &str) -> Run {
        let output = self.fixture.command()
            .envs(self.claude.env(plan))
            .env("CLAUDINE_WATCHDOG_INTERVAL", "0.1s")
            .env("CLAUDINE_TEST_RECOVERY_WAITS", &self.waits)
            .args(["compose", "doc.md", "--yolo"])
            .output()
            .unwrap();
        Run { status: output.status.code(), stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)) }
    }

    /// Each recovery wait's requested delay, in milliseconds.
    fn waits(&self) -> Vec<u128> {
        lines(&self.waits.join("waits.txt")).iter().map(|line| line.parse().unwrap()).collect()
    }

    fn events(&self) -> Vec<String> {
        lines(&self.fixture.cwd().join("events.log"))
    }
}

fn lines(path: &std::path::Path) -> Vec<String> {
    fs::read_to_string(path).map(|text| text.lines().map(str::to_owned).collect()).unwrap_or_default()
}

/// The session a launch resumed: the value after Claude's `-r`/`--resume`.
fn resumed_session(argv: &[String]) -> Option<&str> {
    argv.iter().position(|arg| arg == "-r" || arg == "--resume").and_then(|at| argv.get(at + 1)).map(String::as_str)
}

const FAILURE_LINE: &str = "failure system/network/error-response provider_overloaded transient";

/// The waiter edits the document's `start` while the wait is pending, so the
/// resumed attempt's `start` proves the reread followed the wait.
#[test]
fn an_overloaded_session_resumes_with_its_id_after_the_requested_wait() {
    let scenario = Scenario::new("overload-resume-wait");
    scenario.claude.script(1, &overload(Some("session-1")));
    scenario.claude.script(2, &[fake_claude::init("session-1"), fake_claude::success("session-1", "done")]);
    fs::write(scenario.doc_path(), document("before-wait", &resume_after_two_minutes())).unwrap();
    scenario.during_wait(1, serde_json::json!({"write": [[
        scenario.doc_path().to_str().unwrap(),
        document("after-wait", &resume_after_two_minutes()),
    ]]}));

    let run = scenario.run("ok,ok");

    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(scenario.waits(), [120_000], "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 2, "{}", run.stderr);
    assert_eq!(resumed_session(&scenario.claude.argv(2)), Some("session-1"), "{:?}", scenario.claude.argv(2));
    assert_eq!(resumed_session(&scenario.claude.argv(1)), None);
    assert_eq!(scenario.claude.prompt(2).trim(), FOLLOW_UP);
    assert_eq!(
        scenario.events(),
        ["start before-wait", FAILURE_LINE, "start after-wait", "success", "finalize"],
        "{}", run.stderr,
    );
}

#[test]
fn an_interrupt_during_the_overload_wait_starts_no_new_attempt() {
    let scenario = Scenario::new("overload-resume-cancelled");
    scenario.claude.script(1, &overload(Some("session-1")));
    fs::write(scenario.doc_path(), document("opening", &resume_after_two_minutes())).unwrap();
    scenario.during_wait(1, serde_json::json!({"interrupt": true}));

    let run = scenario.run("ok,ok");

    assert_eq!(run.status, Some(130), "{}", run.stderr);
    assert_eq!(scenario.waits(), [120_000]);
    assert_eq!(scenario.claude.launches(), 1, "{}", run.stderr);
    assert_eq!(scenario.events(), ["start opening", FAILURE_LINE, "cancelled", "finalize"], "{}", run.stderr);
}

/// A malformed computed delay fails the recovery when its handler runs: no
/// wait, no second launch, and the registered duration refusal.
#[test]
fn a_malformed_computed_delay_spends_no_recovery_on_either_control() {
    // `err.detail.reason` is `provider_overloaded`, known only when the
    // handler runs and no duration.
    for (name, control) in [
        ("overload-bad-resume-delay", format!("resume: {{ message: \"{FOLLOW_UP}\", delay: \"{{{{ err.detail.reason }}}}\" }}")),
        ("overload-bad-retry-delay", "retry: { max_attempts: 2, delay: \"{{ err.detail.reason }}\" }".to_string()),
    ] {
        let scenario = Scenario::new(name);
        scenario.claude.script(1, &overload(Some("session-1")));
        fs::write(scenario.doc_path(), document("opening", &control)).unwrap();

        let run = scenario.run("ok,ok");

        assert_ne!(run.status, Some(0), "{name}: {}", run.stderr);
        assert!(scenario.waits().is_empty(), "{name}: {:?}", scenario.waits());
        assert_eq!(scenario.claude.launches(), 1, "{name}: {}", run.stderr);
        assert!(run.stderr.contains("lifecycle/invalid-value/duration"), "{name}: {}", run.stderr);
    }
}

/// An overload before any session opened has nothing to resume, but reaches
/// the same classification, so a guarded `retry` opens a fresh session.
#[test]
fn a_terminal_overload_without_a_session_retries_a_fresh_session() {
    let scenario = Scenario::new("overload-retry-fresh");
    scenario.claude.script(1, &overload(None));
    scenario.claude.script(2, &[fake_claude::init("session-2"), fake_claude::success("session-2", "done")]);
    fs::write(scenario.doc_path(), document("attempt", "retry: { max_attempts: 1, delay: \"30s\" }")).unwrap();

    let run = scenario.run("ok,ok");

    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(scenario.waits(), [30_000]);
    assert_eq!(scenario.claude.launches(), 2, "{}", run.stderr);
    assert_eq!(resumed_session(&scenario.claude.argv(2)), None, "{:?}", scenario.claude.argv(2));
    assert_eq!(
        scenario.events(),
        ["start attempt", FAILURE_LINE, "start attempt", "success", "finalize"],
        "{}", run.stderr,
    );
}

/// A malformed literal delay is refused while the document is prepared, so
/// no provider launches and no recovery waits.
#[test]
fn a_malformed_literal_delay_refuses_the_document_before_any_launch() {
    let scenario = Scenario::new("overload-literal-delay");
    scenario.claude.script(1, &overload(Some("session-1")));
    let control = format!("resume: {{ message: \"{FOLLOW_UP}\", delay: \"2 mins\" }}");
    fs::write(scenario.doc_path(), document("opening", &control)).unwrap();

    let run = scenario.run("ok,ok");

    assert_ne!(run.status, Some(0), "{}", run.stderr);
    assert!(run.stderr.contains("lifecycle/invalid-value/duration"), "{}", run.stderr);
    assert_eq!(scenario.claude.launches(), 0, "{}", run.stderr);
    assert!(scenario.waits().is_empty());
}
