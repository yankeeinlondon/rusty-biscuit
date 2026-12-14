//! F3/L1: the sequence-wide required-property barrier and the per-task
//! admission check through the real `sequence` entry point, against the
//! compiled fake Goose provider.

use std::fs;
use std::path::PathBuf;

use crate::common::{CliProcessFixture, strip_ansi};

/// Every lifecycle event a test observes appends one line here.
const EVENTS: &str = "events.log";

/// A prompt that requires `summary` (not `eager`), records its own
/// `blocked`, and supplies nothing itself.
const NEEDS: &str = "---\n$schema:\n    summary: string(required)\nblocked:\n    - append_line: [\"./events.log\", \"needs blocked code={{ err.code }}\"]\n---\nSummary: {{ summary || '(pending)' }}\n";

/// A prompt with nothing to complete.
const PLAIN: &str = "Plain.\n";

struct Run {
    success: bool,
    stderr: String,
}

struct Stage {
    fixture: CliProcessFixture,
}

impl Stage {
    /// A fixture with the compiled fake installed as `goose` and `files`
    /// written into its launch directory.
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let fixture = CliProcessFixture::named(name);
        fixture.install_fake_provider("goose");
        for (name, text) in files {
            fs::write(fixture.cwd().join(name), text).unwrap();
        }
        Self { fixture }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.fixture.cwd().join(name)
    }

    /// `claudine sequence <root>` with the fake in plan mode: each launch
    /// records its prompt under `launches/`.
    fn run(&self, root: &str) -> Run {
        let output = self
            .fixture
            .command()
            .env("FAKE_DIR", self.path("launches"))
            .args(["sequence", root])
            .output()
            .unwrap();
        Run { success: output.status.success(), stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)) }
    }

    fn launches(&self) -> usize {
        (1..).take_while(|n| self.path(&format!("launches/launch-{n}.txt")).exists()).count()
    }

    fn prompt(&self, n: usize) -> String {
        fs::read_to_string(self.path(&format!("launches/launch-{n}.txt"))).unwrap()
    }

    fn events(&self) -> Vec<String> {
        fs::read_to_string(self.path(EVENTS)).map(|text| text.lines().map(str::to_owned).collect()).unwrap_or_default()
    }
}

/// The root's terminal-event recorders, as top-level YAML keys.
const ROOT_RECORDERS: &str = concat!(
    "success:\n",
    "    - append_line: [\"./events.log\", \"root success\"]\n",
    "failure:\n",
    "    - append_line: [\"./events.log\", \"root failure\"]\n",
    "blocked:\n",
    "    - append_line: [\"./events.log\", \"root blocked code={{ err.code }} property={{ err.detail.property }}\"]\n",
);

/// A `kind: sequence` YAML root running `tasks` (authored list items,
/// indented under `sequence:`), with the root recorders.
fn sequence(tasks: &str) -> String {
    format!("kind: sequence\nagent: goose\nsequence:\n{tasks}{ROOT_RECORDERS}")
}

const ROOT_REFUSED: &str = "root blocked code=output/required-property property=summary";

#[test]
fn required_property_sequence_later_prompt_reading_an_earlier_publication_runs() {
    let tasks = concat!(
        "  - name: one\n    prompt: ./plain.md\n",
        "  - name: two\n    prompt: ./needs.md\n    with:\n      summary: \"{{ last(seq.outputs) }}\"\n",
    );
    let stage = Stage::new(
        "required-property-sequence-publication",
        &[("seq.yaml", &sequence(tasks)), ("plain.md", PLAIN), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 2, "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "{}", run.stderr);
}

#[test]
fn required_property_sequence_guard_skipped_prompt_never_launches() {
    let tasks = concat!(
        "  - name: one\n    prompt: ./plain.md\n",
        "  - name: two\n    prompt: ./needs.md\n    when: \"false\"\n",
    );
    let stage = Stage::new(
        "required-property-sequence-guard",
        &[("seq.yaml", &sequence(tasks)), ("plain.md", PLAIN), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "only the unguarded task launches: {}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Plain.", "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "{}", run.stderr);
}

#[test]
fn required_property_sequence_first_task_refused_before_any_launch() {
    let stage = Stage::new(
        "required-property-sequence-first",
        &[("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "the root's blocked owns a pre-task refusal: {}", run.stderr);
}

#[test]
fn required_property_sequence_later_task_refused_before_any_launch() {
    let tasks = concat!(
        "  - name: one\n    prompt: ./plain.md\n",
        "  - name: two\n    prompt: ./plain.md\n",
        "  - name: three\n    prompt: ./needs.md\n",
    );
    let stage = Stage::new(
        "required-property-sequence-later",
        &[("seq.yaml", &sequence(tasks)), ("plain.md", PLAIN), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "no task runs before the refusal: {}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "{}", run.stderr);
}

/// A guard is decided at the task's turn, so the barrier leaves it to the
/// task's own admission check, which refuses through the task's routing:
/// the document's `blocked`, then the root's `failure`.
#[test]
fn required_property_sequence_runtime_selected_refusal_follows_task_failure_routing() {
    let tasks = concat!(
        "  - name: one\n    prompt: ./plain.md\n",
        "  - name: two\n    prompt: ./needs.md\n    when: \"true\"\n",
    );
    let stage = Stage::new(
        "required-property-sequence-runtime",
        &[("seq.yaml", &sequence(tasks)), ("plain.md", PLAIN), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "the earlier task ran and the refused one did not: {}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Plain.", "{}", run.stderr);
    assert_eq!(
        stage.events(),
        ["needs blocked code=output/required-property", "root failure"],
        "{}",
        run.stderr
    );
}

/// A root body step runs with the root's events masked: the root's
/// `failure` would write `summary` and `resume` a prompt attempt, but a
/// container refuses `resume`, so nothing averts the refusal.
#[test]
fn required_property_sequence_root_body_step_is_refused_with_its_hooks_masked() {
    let root = concat!(
        "---\nkind: sequence\nagent: goose\n$schema:\n    summary: string(required)\n",
        "sequence:\n  - name: body\n",
        "failure:\n    - set: {summary: late}\n    - resume: \"again\"\n",
        "blocked:\n    - append_line: [\"./events.log\", \"root blocked code={{ err.code }} property={{ err.detail.property }}\"]\n",
        "---\nBody: {{ summary || '(pending)' }}\n",
    );
    let stage = Stage::new("required-property-sequence-body", &[("seq.md", root)]);

    let run = stage.run("seq.md");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "{}", run.stderr);
}

/// The root's `failure` hands off, so it may replace the failing run: the
/// barrier does not refuse, the task's own check does, and the handoff runs.
#[test]
fn required_property_sequence_enclosing_handoff_prevents_the_pre_task_refusal() {
    let root = concat!(
        "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./needs.md\n",
        "failure:\n    - append_line: [\"./events.log\", \"root failure\"]\n    - proxy: ./fallback.md\n",
        "blocked:\n    - append_line: [\"./events.log\", \"root blocked code={{ err.code }} property={{ err.detail.property }}\"]\n",
    );
    let stage = Stage::new(
        "required-property-sequence-handoff",
        &[("seq.yaml", root), ("needs.md", NEEDS), ("fallback.md", "---\nagent: goose\n---\nFallback.\n")],
    );

    let run = stage.run("seq.yaml");

    assert_eq!(stage.launches(), 1, "only the handoff target launches: {}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Fallback.", "{}", run.stderr);
    assert_eq!(stage.events(), ["needs blocked code=output/required-property", "root failure"], "{}", run.stderr);
}

const WRITER: &str = "---\nstart:\n    - set: {summary: \"from writer\"}\n---\nWrite.\n";

/// One parallel leg's write never establishes another leg's state.
#[test]
fn required_property_sequence_parallel_sibling_write_does_not_satisfy_another_leg() {
    let legs = concat!(
        "  - name: legs\n    group:\n      tasks:\n",
        "        - name: writer\n          prompt: ./writer.md\n",
        "        - name: reader\n          prompt: ./needs.md\n",
    );
    let stage = Stage::new(
        "required-property-sequence-parallel",
        &[("seq.yaml", &sequence(legs)), ("writer.md", WRITER), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "{}", run.stderr);
}

/// The same writer as an earlier task is a possible publisher, so the
/// reader is left to its own turn.
#[test]
fn required_property_sequence_earlier_task_writer_leaves_the_reader_to_its_turn() {
    let tasks = concat!(
        "  - name: writer\n    prompt: ./writer.md\n",
        "  - name: reader\n    prompt: ./needs.md\n",
    );
    let stage = Stage::new(
        "required-property-sequence-serial",
        &[("seq.yaml", &sequence(tasks)), ("writer.md", WRITER), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(stage.launches() >= 1, "{}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Write.", "{}", run.stderr);
    assert!(!stage.events().iter().any(|event| event.starts_with("root blocked")), "{}", run.stderr);
}
