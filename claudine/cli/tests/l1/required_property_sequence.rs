//! F3/L1: the sequence-wide required-property barrier and the per-task
//! admission check through the real `sequence` entry point, against the
//! compiled fake Goose provider.

use std::fs;
use std::path::PathBuf;

use crate::common::{CliProcessFixture, marks, strip_ansi};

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
        self.run_with(root, &[])
    }

    /// [`Self::run`] with `env` added to the child's environment.
    fn run_with(&self, root: &str, env: &[(&str, PathBuf)]) -> Run {
        let output = self
            .fixture
            .command()
            .env("FAKE_DIR", self.path("launches"))
            .envs(env.iter().map(|(name, value)| (*name, value)))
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

/// A nested sequence's `start` that calls a prompt with `prep` runs it
/// whenever the sequence is reached: a provably failing target refuses the
/// run before the earlier task launches.
#[test]
fn required_property_sequence_entry_prep_target_refused_before_any_launch() {
    let tasks = concat!(
        "  - name: one\n    prompt: ./plain.md\n",
        "  - name: inner\n    sequence:\n      - name: two\n        prompt: ./plain.md\n    start:\n      - prep: ./needs.md\n",
    );
    let stage = Stage::new(
        "required-property-sequence-entry-prep",
        &[("seq.yaml", &sequence(tasks)), ("plain.md", PLAIN), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "no task runs before the refusal: {}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "{}", run.stderr);
}

/// The barrier's refusal is placed at the declaration in the prompt it
/// names, shown with that line marked.
#[test]
fn required_property_sequence_barrier_refusal_is_placed_at_its_declaration() {
    let stage = Stage::new(
        "required-property-sequence-located",
        &[("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert!(marks(&run.stderr, "needs.md:3", NEEDS) == 1, "at the declaration: {}", run.stderr);
    assert!(run.stderr.lines().any(|shown| shown.trim_end().ends_with("summary: string(required)")), "{}", run.stderr);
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

/// A prompt requiring `revision` that it does not supply.
const REVISION: &str = "---\nagent: goose\n$schema:\n    revision: string(required)\n---\nRevision {{ revision }}.\n";
/// The same prompt once the command has published `revision`.
const PUBLISHED: &str = "---\nagent: goose\n$schema:\n    revision: string(required)\nrevision: ready\n---\nRevision {{ revision }}.\n";

/// A stage whose `publish <file>` command (the native fake editor) copies
/// `published.md` over `<file>`: a writer whose effects the run cannot
/// declare.
fn publishing_stage(name: &str, root: &str) -> Stage {
    let stage = Stage::new(name, &[("seq.yaml", root), ("doc.md", REVISION), ("published.md", PUBLISHED)]);
    stage.fixture.install_fixture_executable(&biscuit_test_harness::bin_exe!("claudine-fake-editor"), "publish");
    crate::common::write_shell_permissions(stage.fixture.home(), "prefix publish\n");
    stage
}

fn assert_published_then_read(stage: &Stage) {
    let run = stage.run_with("seq.yaml", &[(test_toolkit::fake_editor::FAKE_EDITOR_WRITE, stage.path("published.md"))]);

    assert!(run.success, "{}", run.stderr);
    assert_eq!(fs::read_to_string(stage.path("doc.md")).unwrap(), PUBLISHED, "the command ran: {}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Revision ready.", "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "{}", run.stderr);
}

/// An earlier `shell:` task may write anything, so the barrier leaves the
/// reader to its turn, which reads the file the command rewrote.
#[test]
fn required_property_sequence_earlier_shell_task_leaves_the_reader_to_its_turn() {
    let tasks = "  - name: publish\n    shell: \"publish ./doc.md\"\n  - name: read\n    prompt: ./doc.md\n";
    let stage = publishing_stage("required-property-sequence-shell-task", &sequence(tasks));

    assert_published_then_read(&stage);
}

/// The same command in the root's `start`, which runs before the first task.
#[test]
fn required_property_sequence_root_start_command_leaves_the_reader_to_its_turn() {
    let root = format!("{}start:\n    - shell: \"publish ./doc.md\"\n", sequence("  - name: read\n    prompt: ./doc.md\n"));
    let stage = publishing_stage("required-property-sequence-start-command", &root);

    assert_published_then_read(&stage);
}

/// A prompt whose own expression wins over the sequence's `revision` and
/// renders `null`: the document's launch placeholder, which `start` fills.
/// `extra` adds frontmatter lines (an inline `prompt`).
fn expression_placeholder(extra: &str) -> String {
    format!(
        "---\nagent: goose\n$schema:\n    revision: string(required)\nrevision: \"{{{{ null }}}}\"\n{extra}start:\n    - set: {{revision: ready}}\n---\nThe page.\n"
    )
}

/// A `kind: sequence` root whose own `revision` its prompt inherits.
fn inheriting_root(task: &str) -> String {
    format!("kind: sequence\nagent: goose\nrevision: parent-value\nsequence:\n  - name: one\n    {task}\n{ROOT_RECORDERS}")
}

fn inherited_stage(label: &str, task: &str, extra: &str) -> (Stage, Run) {
    let stage = Stage::new(
        &format!("required-property-sequence-inherited-{label}"),
        &[("seq.yaml", &inheriting_root(task)), ("child.md", &expression_placeholder(extra))],
    );
    let run = stage.run("seq.yaml");
    assert!(!run.stderr.contains("parameters/invalid-type"), "{label}: {}", run.stderr);
    assert_eq!(stage.launches(), 1, "{label}: {}", run.stderr);
    (stage, run)
}

#[test]
fn required_property_sequence_compose_expression_over_inherited_state_is_a_placeholder() {
    let (stage, run) = inherited_stage("compose", "compose: ./child.md", "");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "`start` supplies the value completion requires: {}", run.stderr);
}

/// The inline run launches; the fake provider leaves the body unchanged, so
/// the inline closure (not the placeholder) is what ends it.
#[test]
fn required_property_sequence_inline_expression_over_inherited_state_is_a_placeholder() {
    let (_, run) = inherited_stage("inline-compose", "inline-compose: ./child.md", "prompt: \"Revise the page.\"\n");

    assert!(run.stderr.contains("output/unchanged"), "{}", run.stderr);
    assert!(!run.stderr.contains("output/required-property"), "{}", run.stderr);
}

/// Control: the same prompt composed directly, with no inherited value.
#[test]
fn required_property_direct_compose_expression_placeholder_runs() {
    let stage = Stage::new("required-property-direct-expression", &[("child.md", &expression_placeholder(""))]);

    let output = stage.fixture.command().env("FAKE_DIR", stage.path("launches")).args(["compose", "child.md"]).output().unwrap();

    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    assert_eq!(stage.launches(), 1, "{stderr}");
}

/// A Markdown document requiring `summary` whose `rows` are one body row.
const ROWS_OWNER: &str = "---\n$schema:\n    summary: string(required)\nrows:\n  - name: inner\n---\nChild: {{ summary || '(pending)' }}\n";

/// A selected nested body composes its own document with nothing able to
/// supply `summary`: refused before the earlier plain prompt launches.
#[test]
fn required_property_sequence_selected_nested_body_refused_before_any_launch() {
    let tasks = concat!(
        "  - name: first\n    prompt: ./plain.md\n",
        "  - name: nested\n    sequence: './child.md -> rows'\n",
    );
    let stage = Stage::new(
        "required-property-sequence-nested-body",
        &[("seq.yaml", &sequence(tasks)), ("plain.md", PLAIN), ("child.md", ROWS_OWNER)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "{}", run.stderr);
}

/// The plain prompt, then the prompt that needs `summary`.
const PLAIN_THEN_NEEDS: &str = "  - name: one\n    prompt: ./plain.md\n  - name: two\n    prompt: ./needs.md\n";

/// Runs `root` beside `rows.yaml` holding `rows` and asserts it is refused
/// before any launch, through the root's `blocked`.
fn assert_rows_refused_before_any_launch(form: &str, root: &str, rows: &str) {
    let stage = Stage::new(
        &format!("required-property-sequence-reference-{form}"),
        &[("seq.yaml", root), ("rows.yaml", rows), ("plain.md", PLAIN), ("needs.md", NEEDS)],
    );

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{form}: {}", run.stderr);
    assert_eq!(stage.launches(), 0, "{form}: {}", run.stderr);
    assert_eq!(stage.events(), [ROOT_REFUSED], "{form}: {}", run.stderr);
}

/// Control: the rows inline.
#[test]
fn required_property_sequence_inline_rows_refused_before_any_launch() {
    assert_rows_refused_before_any_launch("inline", &sequence(PLAIN_THEN_NEEDS), "");
}

/// The same rows in a whole referenced sequence document are refused as
/// the inline rows are.
#[test]
fn required_property_sequence_root_reference_rows_refused_before_any_launch() {
    assert_rows_refused_before_any_launch(
        "whole",
        &format!("kind: sequence\nagent: goose\nsequence: ./rows.yaml\n{ROOT_RECORDERS}"),
        &format!("kind: sequence\nsequence:\n{PLAIN_THEN_NEEDS}"),
    );
}

/// And selected out of a file.
#[test]
fn required_property_sequence_root_selected_rows_refused_before_any_launch() {
    assert_rows_refused_before_any_launch(
        "selected",
        &format!("kind: sequence\nagent: goose\nsequence: ./rows.yaml -> sequence\n{ROOT_RECORDERS}"),
        &format!("sequence:\n{PLAIN_THEN_NEEDS}"),
    );
}

/// The root's `start` stops before its `prep`, so the call never runs: the
/// barrier does not judge its target, and the plain task runs.
#[test]
fn required_property_sequence_root_prep_after_a_stop_never_refuses() {
    let root = format!(
        "{}start:\n    - when: \"true\"\n      then: [stop]\n    - prep: ./needs.md\n",
        sequence("  - name: plain\n    prompt: ./plain.md\n"),
    );
    let stage = Stage::new("required-property-sequence-stopped-prep", &[("seq.yaml", &root), ("plain.md", PLAIN), ("needs.md", NEEDS)]);

    let run = stage.run("seq.yaml");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Plain.", "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "{}", run.stderr);
}

/// A prompt requiring `summary` whose own `initialize` is `initialize`.
fn leaving(initialize: &str) -> String {
    format!("---\n$schema:\n    summary: string(required)\ninitialize:\n{initialize}---\nSummary.\n")
}

/// `claudine sequence` of one task running a prompt whose own `initialize`
/// is `initialize`, and the stage it ran in.
fn leaving_run(label: &str, initialize: &str) -> (Stage, Run) {
    let stage = Stage::new(&format!("required-property-sequence-initialize-{label}"), &[
        ("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")),
        ("needs.md", &leaving(initialize)),
        ("target.md", "---\nagent: goose\n---\nTarget.\n"),
    ]);
    let run = stage.run("seq.yaml");
    (stage, run)
}

/// A prompt whose own `initialize` skips never reaches its completion
/// check: the barrier leaves it to its turn, where nothing launches.
#[test]
fn required_property_sequence_prompt_whose_initialize_skips_runs() {
    let (stage, run) = leaving_run("skip", "    - skip\n");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "{}", run.stderr);
}

/// A prompt whose own `initialize` proxies hands its turn to the target,
/// which launches; the abandoned prompt's requirement is never judged.
#[test]
fn required_property_sequence_prompt_whose_initialize_proxies_runs() {
    let (stage, run) = leaving_run("proxy", "    - proxy: ./target.md\n");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Target.", "{}", run.stderr);
    assert_eq!(stage.events(), ["root success"], "{}", run.stderr);
}

/// A prompt requiring `summary` that records its own `blocked`, whose own
/// `initialize` is `initialize`, and whose body reads `summary` and a
/// caller's `note`.
fn initializing(initialize: &str) -> String {
    format!(
        "---\n$schema:\n    summary: string(required)\ninitialize:\n{initialize}blocked:\n    - append_line: [\"./events.log\", \"needs blocked code={{{{ err.code }}}}\"]\n---\nSummary: {{{{ summary || '(pending)' }}}} note={{{{ note || 'none' }}}}\n"
    )
}

/// `needs.md`'s own `initialize`: it records that it ran, then rewrites the
/// document's own `summary` on disk.
const REWRITES_ITSELF: &str = concat!(
    "    - append_line: [\"./events.log\", \"needs initialize\"]\n",
    "    - set_frontmatter: [\"./needs.md\", \"summary\", \"ready\"]\n",
);

/// Runs a task (`guard` adds its own keys) whose prompt's own `initialize`
/// rewrites the prompt's file: it is composed and admitted from the reread
/// that follows that event, so the file holds the value, the delivered
/// prompt reads it beside the task's `with:` value, `initialize` ran once,
/// and the one launch completes.
fn assert_self_rewrite_runs(label: &str, guard: &str) {
    let stage = Stage::new(&format!("required-property-sequence-self-rewrite-{label}"), &[
        ("seq.yaml", &sequence(&format!("  - name: one\n    prompt: ./needs.md\n    with:\n      note: given\n{guard}"))),
        ("needs.md", &initializing(REWRITES_ITSELF)),
    ]);

    let run = stage.run("seq.yaml");

    assert!(run.success, "{}", run.stderr);
    assert!(fs::read_to_string(stage.path("needs.md")).unwrap().contains("summary: ready"));
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Summary: ready note=given", "{}", run.stderr);
    assert_eq!(stage.events(), ["needs initialize", "root success"], "{}", run.stderr);
}

#[test]
fn required_property_sequence_prompt_whose_initialize_rewrites_it_runs() {
    assert_self_rewrite_runs("plain", "");
}

/// The same with a task guard, which also leaves the barrier to the turn.
#[test]
fn required_property_sequence_guarded_prompt_whose_initialize_rewrites_it_runs() {
    assert_self_rewrite_runs("guarded", "    when: \"true\"\n");
}

/// Control: an `initialize` `set` is the event's own state and never reaches
/// the reread, so the task's admission still refuses at its turn.
#[test]
fn required_property_sequence_prompt_whose_initialize_sets_is_refused_at_its_turn() {
    let stage = Stage::new("required-property-sequence-initialize-set", &[
        ("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n    when: \"true\"\n")),
        ("needs.md", &initializing("    - set:\n          summary: ready\n")),
    ]);

    let run = stage.run("seq.yaml");

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(stage.events(), ["needs blocked code=output/required-property", "root failure"], "{}", run.stderr);
}

/// An eager property the task prompt's own `initialize` writes into its file
/// is judged on the reread too: the task launches with it.
#[test]
fn required_property_sequence_eager_value_its_own_initialize_writes_runs() {
    let stage = Stage::new("required-property-sequence-eager-self-rewrite", &[
        ("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")),
        ("needs.md", &initializing(REWRITES_ITSELF).replace("string(required)", "string(required; eager)")),
    ]);

    let run = stage.run("seq.yaml");

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.prompt(1).trim(), "Summary: ready note=none", "{}", run.stderr);
    assert_eq!(stage.events(), ["needs initialize", "root success"], "{}", run.stderr);
}
