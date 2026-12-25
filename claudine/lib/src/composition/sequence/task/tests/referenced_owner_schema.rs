//! A whole referenced sequence document is prepared where it runs: its events
//! and children read its prepared values (its own properties over the
//! calling scope's live values, runtime writes so far included, coerced and
//! defaulted by its `$schema`, under the setters), and its schema judges them
//! each time the container starts, after its own `initialize`. A refusal
//! fails the task before any child runs.

use super::*;

/// An outer container whose children are `children`.
fn outer(children: Value) -> Value {
    json!({ "name": "outer", "sequence": children })
}

fn write_rank(value: Value) -> Value {
    json!({ "name": "write", "side_effect": { "set": { "rank": value } } })
}

/// The referenced document: a required numeric `rank`, authored valid, and
/// one shell child; `extra` adds root keys.
fn ranked(extra: Value) -> Value {
    let mut document = json!({
        "kind": "sequence",
        "$schema": { "rank": "number(required)" },
        "rank": 1,
        "sequence": [{ "name": "observe", "shell": "echo observed" }],
    });
    document.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
    document
}

fn run(child: &Value, step: Value, setters: Option<&Value>) -> (TaskOutcome, Vec<String>, Vec<String>) {
    let dir = TempDir::new().unwrap();
    write_yaml(dir.path(), "child.yaml", child);
    let source = one_step_source(dir.path(), step);
    let fixture = Fixture::build(dir, &source).unwrap();
    let recorder = Recorder::default();
    let shell = FakeTaskShell::default();
    let runtime = Arc::new(RuntimeState::new_sequence());
    let wiring = Wiring { runtime: Some(&runtime), user_setters: setters, ..Wiring::new(&recorder, &shell) };
    let outcome = fixture.execute(&wiring);
    (outcome, recorder.events(), shell.commands())
}

/// [`ranked`] leaving `rank` unset, so the calling scope's value fills it.
fn unranked(extra: Value) -> Value {
    let mut document = ranked(extra);
    document.as_object_mut().unwrap().remove("rank");
    document
}

/// The document's own `rank` outranks the calling scope's live value, an
/// invalid runtime write included.
#[test]
fn the_documents_own_value_outranks_an_earlier_invalid_write() {
    let (outcome, _, commands) = run(
        &ranked(json!({})), outer(json!([write_rank(json!("bad")), { "name": "nested", "sequence": "child.yaml" }])), None,
    );
    assert!(outcome.succeeded(), "{}", failure_message(&outcome));
    assert_eq!(commands, vec!["echo observed".to_string()]);
}

/// A value the document inherits is judged by the document's own schema.
#[test]
fn an_earlier_invalid_write_fails_the_referenced_document_before_its_child_runs() {
    let child = unranked(json!({ "finalize": [{ "notify": "child-finalize" }] }));
    let (outcome, events, commands) = run(
        &child, outer(json!([write_rank(json!("bad")), { "name": "nested", "sequence": "child.yaml" }])), None,
    );
    assert_eq!(outcome.status, TaskStatus::Failed);
    let message = failure_message(&outcome);
    assert!(message.contains("/rank") && message.contains("child.yaml"), "{message}");
    assert!(commands.is_empty(), "{commands:?}");
    // The container had started: its cleanup still runs.
    assert!(events.contains(&"notify:child-finalize".to_string()), "{events:?}");
}

#[test]
fn a_valid_write_runs_the_referenced_document() {
    for child in [ranked(json!({})), unranked(json!({}))] {
        let (outcome, _, commands) = run(
            &child, outer(json!([write_rank(json!(2)), { "name": "nested", "sequence": "child.yaml" }])), None,
        );
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(commands, vec!["echo observed".to_string()]);
    }
}

#[test]
fn an_invalid_setter_fails_the_referenced_document() {
    let setters = json!({ "rank": "bad" });
    let (outcome, _, commands) = run(&ranked(json!({})), outer(json!([{ "name": "nested", "sequence": "child.yaml" }])), Some(&setters));
    assert_eq!(outcome.status, TaskStatus::Failed);
    assert!(failure_message(&outcome).contains("/rank"), "{}", failure_message(&outcome));
    assert!(commands.is_empty());
}

#[test]
fn the_documents_initialize_runs_before_the_verdict_and_may_correct_a_value() {
    let child = unranked(json!({ "initialize": [{ "set": { "rank": 2 } }] }));
    let (outcome, _, commands) = run(
        &child, outer(json!([write_rank(json!("bad")), { "name": "nested", "sequence": "child.yaml" }])), None,
    );
    assert!(outcome.succeeded(), "{}", failure_message(&outcome));
    assert_eq!(commands.len(), 1);
}

#[test]
fn events_and_children_read_the_documents_prepared_values() {
    let child = json!({
        "kind": "sequence",
        "$schema": { "who": "string(default(ada))", "rank": "number" },
        "rank": "3",
        "initialize": [{ "notify": "initialize {{ who }} {{ rank + 1 }}" }],
        "start": [{ "notify": "start {{ who }} {{ rank + 1 }}" }],
        "sequence": [{ "name": "inner", "sequence": [], "start": [{ "notify": "child {{ who }} {{ rank + 1 }}" }] }],
    });
    let (outcome, events, _) = run(&child, outer(json!([{ "name": "nested", "sequence": "child.yaml" }])), None);
    assert!(outcome.succeeded(), "{}", failure_message(&outcome));
    assert_eq!(events, vec!["notify:initialize ada 4", "notify:start ada 4", "notify:child ada 4"]);
}

/// A container proxy's target is a whole document: at its `start` its root
/// `$schema` is its document schema (defaults fill, values convert, and the
/// verdict judges its own authored `rank`), never an inline container's
/// check against the proxying caller's values.
fn proxied_target(rank: Value) -> (TaskOutcome, Vec<String>, Vec<String>) {
    let dir = TempDir::new().unwrap();
    write_yaml(dir.path(), "target.yaml", &json!({
        "kind": "sequence",
        "$schema": { "rank": "number(required)", "who": "string(default(ada))" },
        "rank": rank,
        "start": [{ "info": "target {{ who }} {{ rank + 1 }}" }],
        "sequence": [{ "name": "target", "shell": "target" }],
    }));
    let source = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
        { "name": "source", "sequence": [{ "name": "bad", "shell": "bad" }], "failure": [{ "proxy": "target.yaml" }] },
        { "name": "preapproved-target", "sequence": "target.yaml" },
    ]))]);
    let fixture = Fixture::build(dir, &source).unwrap();
    let recorder = Recorder::default();
    let shell = FakeTaskShell::default().stdout_for("bad", "partial").failing("bad");
    let runtime = Arc::new(RuntimeState::new_sequence());
    let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
    (outcome, recorder.events(), shell.commands())
}

#[test]
fn a_proxy_target_starts_as_a_whole_document_with_its_prepared_values() {
    let (outcome, events, commands) = proxied_target(json!("3"));
    assert!(outcome.succeeded(), "{}", failure_message(&outcome));
    assert_eq!(events, vec!["info:target ada 4"]);
    assert_eq!(commands, vec!["bad".to_string(), "target".to_string()]);
}

#[test]
fn a_proxy_targets_document_schema_judges_its_own_values_at_start() {
    let (outcome, _, commands) = proxied_target(json!("bad"));
    assert_eq!(outcome.status, TaskStatus::Failed);
    let message = failure_message(&outcome);
    assert!(message.contains("/rank") && message.contains("target.yaml"), "{message}");
    assert_eq!(commands, vec!["bad".to_string()]);
}

/// The shell template an inline list inside the referenced document authors.
const INNER: &str = "echo inner {{ input }}";
/// The root's first task; its runner rewrites the referenced document.
const FIRST: &str = "echo first";

/// `nested.yaml`: declares `input` as `declared`, and holds an inline
/// container whose own list authors `command`. Both containers announce
/// themselves at `start`.
fn shell_owner_document(declared: &str, command: &str) -> Value {
    json!({
        "kind": "sequence",
        "$schema": { "input": declared },
        "start": [{ "info": "nested-start" }],
        "sequence": [{
            "name": "inline",
            "start": [{ "info": "inline-start" }],
            "sequence": [{ "name": "inner", "shell": command }],
        }],
    })
}

/// Runs every command successfully; on [`FIRST`], writes `replacement` over
/// `path` before returning.
struct OwnerRewritingShell {
    path: PathBuf,
    replacement: Option<String>,
    seen: Mutex<Vec<String>>,
}

impl TaskShellRunner for OwnerRewritingShell {
    fn run(&self, command: &str, _timeout: Duration, _interrupt: Option<&AtomicBool>,
        _live: Option<&Arc<TaskLiveOutput>>) -> Result<ShellCommandOutput, TaskShellError>
    {
        self.seen.lock().unwrap().push(command.to_string());
        if let Some(replacement) = self.replacement.as_ref().filter(|_| command == FIRST) {
            fs::write(&self.path, replacement).unwrap();
        }
        Ok(ShellCommandOutput { stdout: command.into(), exit_code: 0, timed_out: false, interrupted: false, runaway: None })
    }
}

struct ShellOwnerRun {
    /// The second root step: the reference to `nested.yaml`.
    outcome: TaskOutcome,
    events: Vec<String>,
    /// What reached the runner during the second step.
    commands: Vec<String>,
    /// The absolute file `input` names.
    input: PathBuf,
    /// `seq.outputs` before and after the second step.
    outputs: (Value, Value),
    /// Owns the workspace, so `input` still exists when a test reads it.
    _fixture: Fixture,
}

/// Approve the spec's two-file graph with `input: file(required)` in both
/// documents, run the root's first task (whose runner writes `rewrite` over
/// `nested.yaml`, when given), then run the reference to `nested.yaml` on the
/// same runtime.
fn shell_owner_run(rewrite: Option<Value>) -> ShellOwnerRun {
    let dir = TempDir::new().unwrap();
    let input = biscuit_file::canonicalize_simplified(dir.path()).unwrap().join("input.md");
    fs::write(&input, "input\n").unwrap();
    let approved = shell_owner_document("file(required)", INNER);
    write_yaml(dir.path(), "nested.yaml", &approved);
    let source = write_sequence_fixture(dir.path(), "root.yaml", &[
        ("$schema", json!({ "input": "file(required)" })),
        ("input", json!(input.display().to_string())),
        ("sequence", json!([
            { "name": "first", "shell": FIRST },
            { "name": "nested", "sequence": "./nested.yaml" },
        ])),
    ]);
    let nested = dir.path().join("nested.yaml");
    let fixture = Fixture::build(dir, &source).unwrap();
    let runtime = Arc::new(RuntimeState::new_sequence());

    let rewriter = OwnerRewritingShell {
        path: nested.clone(),
        replacement: rewrite.as_ref().map(|value| serde_json::to_string_pretty(value).unwrap()),
        seen: Mutex::default(),
    };
    let first_recorder = Recorder::default();
    let unused = FakeTaskShell::default();
    let mut wiring = Wiring { runtime: Some(&runtime), ..Wiring::new(&first_recorder, &unused) };
    wiring.shell = &rewriter;
    let first = fixture.execute_step(0, &wiring);
    assert!(first.succeeded(), "{}", failure_message(&first));
    assert_eq!(*rewriter.seen.lock().unwrap(), vec![FIRST.to_string()]);
    let on_disk: Value = serde_json::from_str(&fs::read_to_string(&nested).unwrap()).unwrap();
    assert_eq!(on_disk, rewrite.unwrap_or(approved), "the referenced document as the second step finds it");
    let before = runtime.outputs_value();

    let recorder = Recorder::default();
    let shell = FakeTaskShell::default();
    let outcome = fixture.execute_step(1, &Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
    ShellOwnerRun { outcome, events: recorder.events(), commands: shell.commands(), input, outputs: (before, runtime.outputs_value()), _fixture: fixture }
}

/// The reread refused `command` as unapproved before the referenced
/// document's container, or the inline one inside it, started.
fn assert_approval_closed(run: &ShellOwnerRun, command: &str) {
    assert_eq!(run.outcome.status, TaskStatus::Failed, "commands: {:?}, events: {:?}", run.commands, run.events);
    let error = run.outcome.error.as_ref().expect("a failed task reports its error").info.to_value();
    assert_eq!(error["code"], json!("shell/failed"), "{error:#}");
    assert_eq!(error["detail"]["reason"], json!("approval_closed"), "{error:#}");
    assert_eq!(error["detail"]["command"], json!(command), "{error:#}");
    assert!(run.commands.is_empty(), "{:?}", run.commands);
    assert!(!run.events.contains(&"info:nested-start".to_string()), "{:?}", run.events);
    assert!(!run.events.contains(&"info:inline-start".to_string()), "{:?}", run.events);
    assert!(!run.outcome.output_committed);
    assert_eq!(run.outputs.1, run.outputs.0, "the refused step published nothing");
}

/// The control for the two refusals below: with nothing rewritten, the
/// approval recorded for the inline list's template covers every reread.
#[test]
fn shell_schema_owner_unchanged_source_runs() {
    let run = shell_owner_run(None);

    assert!(run.outcome.succeeded(), "{}", failure_message(&run.outcome));
    assert_eq!(run.events, vec!["info:nested-start", "info:inline-start"]);
    let [command] = run.commands.as_slice() else { panic!("one inner command: {:?}", run.commands) };
    let argument = command.strip_prefix("echo inner ").unwrap_or_else(|| panic!("{command}"));
    assert!(Path::new(argument).is_absolute(), "{command}");
    assert_eq!(biscuit_file::canonicalize_simplified(Path::new(argument)).unwrap(), run.input, "{command}");
    assert!(run.outcome.output_committed);
}

#[test]
fn shell_schema_owner_new_template_is_refused() {
    let added = "echo added {{ input }}";
    let run = shell_owner_run(Some(shell_owner_document("file(required)", added)));

    assert_approval_closed(&run, added);
}

/// The authored text is the approved one, but its hole was approved as the
/// declared `file`; the edited declaration makes it a `string` hole, a shape
/// the run never approved.
#[test]
fn shell_schema_owner_changed_declaration_is_refused() {
    let run = shell_owner_run(Some(shell_owner_document("string(required)", INNER)));

    assert_approval_closed(&run, INNER);
}
