//! Each sequence task runs on its own provider, through the shipped binary.
//!
//! Preflight predicts every `prompt:` task's provider from its own `agent`
//! and gates the run only on a task with none; the launch then runs each
//! task on its own provider and the step status line names the provider that
//! spawned. Every provider here is a recording stub (`common::launch_recorder`),
//! so the tests are Unix-only; nothing reaches a real agent. The launching
//! stubs are Claude and Goose, whose plain-text stdin protocol the recorder
//! speaks; Gemini stands for a provider that is not installed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

/// The stub behavior: record `AGENT` and `MODEL` as the child saw them, then
/// answer with a line naming the launch.
const RECORD_ENV: &str = "printf '%s|%s' \"$AGENT\" \"${MODEL-unset}\" > \"$dir/env-$n\"; printf 'answer %s\\n' \"$n\"";

struct Run {
    code: Option<i32>,
    stderr: String,
    /// `(binary, AGENT|MODEL, argv and stdin)` per launch, in launch order.
    launches: Vec<(String, String, String)>,
}

fn stage(name: &str, files: &[(&str, &str)], stubs: &[&str]) -> (CliProcessFixture, PathBuf) {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    // The staged producers are `echo` commands (and one `cp` that rewrites a
    // prompt); `--yolo` does not approve them. A test running other commands
    // replaces these rules with its own.
    crate::common::write_shell_permissions(fixture.home(), "prefix echo\nexact cp goose.md task.md\n");
    let mut record = PathBuf::new();
    for stub in stubs {
        record = launch_recorder::install(&fixture, stub, RECORD_ENV);
    }
    for (file, text) in files {
        let path = fixture.cwd().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    (fixture, record)
}

fn run(fixture: &CliProcessFixture, record: &Path, args: &[&str]) -> Run {
    run_document(fixture, record, "seq.yaml", args)
}

fn run_document(fixture: &CliProcessFixture, record: &Path, document: &str, args: &[&str]) -> Run {
    // The default PATH is the fixture's stubs plus the system set, which
    // installs no provider of its own.
    let output = fixture
        .command()
        .args(["sequence", document, "--yolo"])
        .args(args)
        .output()
        .unwrap();
    let envs: Vec<String> = (0..)
        .map_while(|n| fs::read_to_string(record.join(format!("env-{n}"))).ok())
        .collect();
    let argv = launch_recorder::launches(record);
    let prompts = launch_recorder::prompts(record);
    assert_eq!(argv.len(), envs.len(), "every launched provider must record its environment");
    assert_eq!(argv.len(), prompts.len(), "every launched provider must record its prompt");
    let launches = argv
        .into_iter()
        .zip(envs)
        .zip(prompts)
        // A provider gets its prompt on stdin or in argv (Goose's `--text`).
        .map(|((argv, env), prompt)| (argv[0].clone(), env, format!("{} {}", argv[1..].join(" "), prompt.trim())))
        .collect();
    Run {
        code: output.status.code(),
        // Rendered lines wrap at the terminal width.
        stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)).split_whitespace().collect::<Vec<_>>().join(" "),
        launches,
    }
}

fn binaries(run: &Run) -> Vec<&str> {
    run.launches.iter().map(|(binary, _, _)| binary.as_str()).collect()
}

/// Acceptance 4: a looping sequence with no document `agent`; one task passes
/// its `agent` through `with`, one runs a prompt declaring its own. The run
/// starts with no picker or error, each stub receives only its own task's
/// prompt on every pass, and each status line names it.
#[test]
fn tasks_name_their_providers_in_a_looping_sequence_with_no_document_agent() {
    let (fixture, record) = stage(
        "seq-task-providers-ac4",
        &[
            ("implement.md", "Token IMPLEMENT.\n"),
            ("review.md", "---\nagent: claude\n---\nToken REVIEW.\n"),
            (
                "seq.yaml",
                "kind: sequence\nloop:\n  max: 2\n  until: 'loop.count >= 2'\nsequence:\n  - name: implement\n    prompt: implement.md\n    with:\n      agent: goose\n  - name: review\n    prompt: review.md\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert!(!run.stderr.contains("agent resolution failed"), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["goose", "claude", "goose", "claude"], "stderr:\n{}", run.stderr);
    for (binary, env, prompt) in &run.launches {
        let token = if binary == "goose" { "IMPLEMENT" } else { "REVIEW" };
        assert!(prompt.contains(token), "{binary} received another task's prompt: {prompt}");
        assert!(env.starts_with(&format!("{binary}|")), "{binary} launched with AGENT={env}");
    }
    assert_eq!(run.stderr.matches("step 1/2 succeeded (via Goose)").count(), 2, "stderr:\n{}", run.stderr);
    assert_eq!(run.stderr.matches("step 2/2 succeeded (via Claude)").count(), 2, "stderr:\n{}", run.stderr);
}

/// A task's `with.agent` is explicit for its document, a referenced child
/// sequence keeps the agent it authors, and an invocation agent outranks
/// both.
mod task_with_and_caller_agent_precedence {
    use super::*;

    const FILES: &[(&str, &str)] = &[
        ("plain.md", "Token PLAIN.\n"),
        ("nested/inner.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: deep\n    prompt: ../plain.md\n"),
        (
            "seq.yaml",
            "kind: sequence\nagent: claude\nsequence:\n  - name: first\n    prompt: plain.md\n    with:\n      agent: goose\n  - name: outer\n    prompt: plain.md\n  - name: inner\n    sequence: nested/inner.yaml\n",
        ),
    ];

    #[test]
    fn without_a_caller_agent() {
        let (fixture, record) = stage("seq-task-providers-precedence", FILES, &["claude", "goose"]);
        let plain = run(&fixture, &record, &[]);
        assert_eq!(plain.code, Some(0), "stderr:\n{}", plain.stderr);
        assert_eq!(binaries(&plain), ["goose", "claude", "goose"], "stderr:\n{}", plain.stderr);
    }

    #[test]
    fn with_a_caller_agent() {
        let (fixture, record) = stage("seq-task-providers-caller", FILES, &["claude", "goose"]);
        let caller = run(&fixture, &record, &["--set", r#"{"agent":"claude"}"#]);
        assert_eq!(caller.code, Some(0), "stderr:\n{}", caller.stderr);
        assert_eq!(binaries(&caller), ["claude", "claude", "claude"], "stderr:\n{}", caller.stderr);
    }
}

/// The fallback model applies independently of the provider hint. An
/// authored model in the selected prompt takes precedence.
#[test]
fn a_model_fallback_applies_after_a_provider_switch() {
    let (fixture, record) = stage(
        "seq-task-providers-model",
        &[
            ("plain.md", "Token PLAIN.\n"),
            ("own.md", "---\nmodel: own-model\n---\nToken OWN.\n"),
            (
                "seq.yaml",
                "kind: sequence\nagent: claude\ndefault-values: {model: claude-model}\nsequence:\n  - name: same\n    prompt: plain.md\n  - name: switched\n    prompt: plain.md\n    with:\n      agent: goose\n  - name: owned\n    prompt: own.md\n    with:\n      agent: goose\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    let envs: Vec<&str> = run.launches.iter().map(|(_, env, _)| env.as_str()).collect();
    assert_eq!(envs, ["claude|claude-model", "goose|claude-model", "goose|own-model"], "stderr:\n{}", run.stderr);
}

/// Acceptance 6: a task naming a provider that is not installed fails
/// preflight, naming the task and its source, before any task launches, even
/// when its `when` is false.
#[test]
fn an_uninstalled_task_provider_fails_before_any_task_launches() {
    let (fixture, record) = stage(
        "seq-task-providers-uninstalled",
        &[
            ("plain.md", "Token PLAIN.\n"),
            (
                "seq.yaml",
                "kind: sequence\nagent: claude\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: later\n    prompt: plain.md\n    when: 'false'\n    with:\n      agent: gemini\n",
            ),
        ],
        &["claude"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a task launched: {:?}", run.launches);
    assert!(run.stderr.contains("cannot select a provider from"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("tasks[1].with.agent"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("seq.yaml"), "stderr:\n{}", run.stderr);
}

/// Acceptance 6: a graph of only shell and side-effect tasks runs without a
/// provider, a picker, or a provider-resolution error.
#[test]
fn a_shell_and_side_effect_graph_needs_no_provider() {
    let (fixture, record) = stage(
        "seq-task-providers-shell-only",
        &[(
            "seq.yaml",
            "kind: sequence\nsequence:\n  - name: stage\n    shell: \"printf staged > staged.flag\"\n  - name: note\n    side_effect:\n      append_line: ['notes.log', 'noted']\n",
        )],
        &[],
    );
    crate::common::write_shell_permissions(fixture.home(), "exact printf staged > staged.flag\n");
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert!(fixture.cwd().join("staged.flag").exists(), "stderr:\n{}", run.stderr);
    assert!(!run.stderr.contains("agent resolution failed"), "stderr:\n{}", run.stderr);
}

/// Acceptance 8: a task whose `agent` reads `seq.outputs` is decided at
/// launch, does not gate the run (there is no document `agent`), and
/// launches on the value composed at its turn. A skipped task claims no
/// provider.
#[test]
fn a_task_agent_read_from_an_earlier_output_is_decided_at_launch() {
    let (fixture, record) = stage(
        "seq-task-providers-at-launch",
        &[
            ("plain.md", "Token PLAIN.\n"),
            (
                "seq.yaml",
                "kind: sequence\nsequence:\n  - name: pick\n    shell: echo goose\n  - name: run\n    prompt: plain.md\n    with:\n      agent: \"{{ seq.outputs[0] }}\"\n  - name: never\n    prompt: plain.md\n    when: 'false'\n    with:\n      agent: goose\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["goose"], "stderr:\n{}", run.stderr);
    assert!(run.launches[0].1.starts_with("goose|"), "AGENT={}", run.launches[0].1);
    assert!(run.stderr.contains("step 2/3 succeeded (via Goose)"), "stderr:\n{}", run.stderr);
    assert!(!run.stderr.contains("step 3/3 succeeded (via"), "a skipped task claimed a provider:\n{}", run.stderr);
}

/// Acceptance 8: a runtime-mutated value is decided at launch too: the first
/// task's `success` writes `chosen`, and the second task's `agent` reads it.
#[test]
fn a_task_agent_read_from_a_runtime_write_is_decided_at_launch() {
    let (fixture, record) = stage(
        "seq-task-providers-runtime-write",
        &[
            ("first.md", "---\nagent: claude\nsuccess:\n  - set:\n      chosen: goose\n---\nToken FIRST.\n"),
            ("second.md", "Token SECOND.\n"),
            (
                "seq.yaml",
                "kind: sequence\nchosen: claude\nsequence:\n  - name: first\n    prompt: first.md\n  - name: second\n    prompt: second.md\n    with:\n      agent: \"{{ chosen }}\"\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["claude", "goose"], "stderr:\n{}", run.stderr);
}

/// Acceptance 8: an unavailable dynamic hint fails before that task spawns;
/// the earlier task has already run.
#[test]
fn an_unavailable_dynamic_hint_fails_before_its_task_spawns() {
    let (fixture, record) = stage(
        "seq-task-providers-dynamic-unavailable",
        &[
            ("plain.md", "Token PLAIN.\n"),
            (
                "seq.yaml",
                "kind: sequence\nagent: claude\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: pick\n    shell: echo gemini\n  - name: run\n    prompt: plain.md\n    with:\n      agent: \"{{ seq.outputs[1] }}\"\n",
            ),
        ],
        &["claude"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["claude"], "the dynamic task spawned; stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("The `gemini` provider is not installed"), "stderr:\n{}", run.stderr);
}

/// Acceptance 8: a retry whose `with` switches the provider reports each
/// attempt's actual identity, and the completion line names the final one.
#[test]
fn a_retry_that_switches_provider_reports_every_attempt() {
    let fixture = CliProcessFixture::named("seq-task-providers-retry");
    fixture.seed_user_config();
    // The first launch fails, so the document's `failure` stack retries it.
    let record = launch_recorder::install(&fixture, "claude", "exit 1");
    launch_recorder::install(&fixture, "goose", "printf 'answer %s\\n' \"$n\"");
    fs::write(
        fixture.cwd().join("flaky.md"),
        "---\nagent: claude\nfailure:\n  - {retry: {max_attempts: 1, with: {agent: goose}}}\n---\nToken FLAKY.\n",
    )
    .unwrap();
    fs::write(fixture.cwd().join("seq.yaml"), "kind: sequence\nsequence:\n  - name: flaky\n    prompt: flaky.md\n").unwrap();
    let output = fixture.command().args(["sequence", "seq.yaml", "--yolo"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let launched: Vec<String> = launch_recorder::launches(&record).into_iter().map(|argv| argv[0].clone()).collect();
    assert_eq!(launched, ["claude", "goose"], "stderr:\n{stderr}");
    assert_eq!(output.status.code(), Some(0), "stderr:\n{stderr}");
    assert!(
        stderr.contains("step 1/1 succeeded (via Goose; attempts: Claude → Goose)"),
        "stderr:\n{stderr}"
    );
}

/// A dry run judges each task's predicted provider without launching any: a
/// task's own `agent` and the sequence's are resolved, a `with.agent` read
/// from an earlier output is named as decided when the task runs, and
/// removing the Goose stub makes only the task whose own `agent` is Goose an
/// error.
#[test]
fn a_dry_run_judges_each_tasks_predicted_provider() {
    let files = [
        ("plain.md", "Token PLAIN.\n"),
        ("own.md", "---\nagent: goose\n---\nToken OWN.\n"),
        (
            "seq.yaml",
            "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: own\n    prompt: own.md\n  - name: inherits\n    prompt: plain.md\n  - name: pick\n    shell: echo goose\n  - name: dynamic\n    prompt: plain.md\n    with:\n      agent: \"{{ seq.outputs[2] }}\"\n",
        ),
    ];
    let (fixture, record) = stage("seq-task-providers-dry-run", &files, &["claude", "goose"]);
    let run = run(&fixture, &record, &["--dry-run"]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a dry run launched: {:?}", run.launches);
    assert!(
        run.stderr.contains("task dynamic (sequence[3]) ℹ not checked: provider, model requirement (known only at launch: the task's `agent` reads `seq`, `loop`, `group`, or `current`)"),
        "stderr:\n{}",
        run.stderr
    );
    for resolved in ["task own", "task inherits"] {
        assert!(!run.stderr.contains(resolved), "`{resolved}` resolves with no finding; stderr:\n{}", run.stderr);
    }

    let (fixture, record) = stage("seq-task-providers-dry-run-no-goose", &files, &["claude"]);
    let output = fixture.command().args(["sequence", "seq.yaml", "--yolo", "--dry-run", "--json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2), "stdout:\n{}", String::from_utf8_lossy(&output.stdout));
    assert!(launch_recorder::launches(&record).is_empty(), "a dry run launched");
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let errors: Vec<(String, String)> = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["severity"] == "error")
        .map(|diagnostic| (diagnostic["code"].as_str().unwrap().to_string(), diagnostic["trail"].to_string()))
        .collect();
    assert_eq!(errors.len(), 1, "{envelope:#}");
    assert_eq!(errors[0].0, "agent/not-installed", "{envelope:#}");
    assert!(errors[0].1.contains("own"), "{envelope:#}");
}

/// Acceptance 8, concurrent legs: a leg's `agent` decided at launch reads the
/// group's start snapshot, so a sibling's runtime write never moves it.
#[test]
fn a_concurrent_leg_hint_reads_the_group_start_snapshot() {
    let (fixture, record) = stage(
        "seq-task-providers-leg-snapshot",
        &[
            ("first.md", "---\nagent: claude\nsuccess:\n  - set:\n      chosen: goose\n---\nToken FIRST.\n"),
            ("sibling.md", "---\nagent: claude\nsuccess:\n  - set:\n      chosen: claude\n---\nToken SIBLING.\n"),
            ("leg.md", "Token LEG.\n"),
            (
                "seq.yaml",
                "kind: sequence\nchosen: claude\nsequence:\n  - name: first\n    prompt: first.md\n  - name: batch\n    group:\n      tasks:\n        - name: sibling\n          prompt: sibling.md\n        - name: leg\n          prompt: leg.md\n          with:\n            agent: \"{{ chosen }}\"\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    let leg: Vec<&str> = run
        .launches
        .iter()
        .filter(|(_, _, prompt)| prompt.contains("LEG"))
        .map(|(binary, _, _)| binary.as_str())
        .collect();
    assert_eq!(leg, ["goose"], "stderr:\n{}", run.stderr);
}

/// An expression error in a later task's `with` selection input is a typo,
/// not a later value: preflight fails naming the task's property before the
/// first task launches, for `agent` and `model` alike.
#[test]
fn an_invalid_with_selection_expression_fails_before_any_task_launches() {
    for key in ["agent", "model"] {
        let (fixture, record) = stage(
            &format!("seq-task-providers-invalid-with-{key}"),
            &[
                ("plain.md", "Token PLAIN.\n"),
                (
                    "seq.yaml",
                    &format!(
                        "kind: sequence\nagent: claude\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: second\n    prompt: plain.md\n    with:\n      {key}: '{{{{ no_such_function() }}}}'\n"
                    ),
                ),
            ],
            &["claude"],
        );
        let run = run(&fixture, &record, &[]);
        assert_eq!(run.code, Some(1), "{key}; stderr:\n{}", run.stderr);
        assert!(run.launches.is_empty(), "{key}: a task launched: {:?}", run.launches);
        assert!(run.stderr.contains("expression/unknown"), "{key}; stderr:\n{}", run.stderr);
        assert!(run.stderr.contains("task second (sequence[1])") && run.stderr.contains(&format!("┃ ▶ {key}: '{{{{ no_such_function() }}}}' ┃ ^")), "{key}; stderr:\n{}", run.stderr);
        assert!(run.stderr.contains(&format!("{key}: '{{{{ no_such_function() }}}}'")), "{key}; stderr:\n{}", run.stderr);
        assert!(run.stderr.contains("seq.yaml"), "{key}; stderr:\n{}", run.stderr);
        assert!(run.stderr.contains("no_such_function"), "{key}; stderr:\n{}", run.stderr);
    }
}

/// The document-hint control: the same expression in a later task's prompt
/// frontmatter fails before any task launches too (the document's own
/// frontmatter evaluation reports it first), naming the document.
#[test]
fn an_invalid_document_selection_expression_fails_before_any_task_launches() {
    for key in ["agent", "model"] {
        let (fixture, record) = stage(
            &format!("seq-task-providers-invalid-document-{key}"),
            &[
                ("plain.md", "Token PLAIN.\n"),
                ("bad.md", &format!("---\n{key}: '{{{{ no_such_function() }}}}'\n---\nToken BAD.\n")),
                (
                    "seq.yaml",
                    "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: second\n    prompt: bad.md\n",
                ),
            ],
            &["claude"],
        );
        let run = run(&fixture, &record, &[]);
        assert_eq!(run.code, Some(1), "{key}; stderr:\n{}", run.stderr);
        assert!(run.launches.is_empty(), "{key}: a task launched: {:?}", run.launches);
        assert!(run.stderr.contains("bad.md"), "{key}; stderr:\n{}", run.stderr);
        assert!(run.stderr.contains("no_such_function"), "{key}; stderr:\n{}", run.stderr);
    }
}

/// The expected outcome of one [`selection_cell!`].
enum Expect {
    /// Exit 0, launching exactly these stubs in order.
    Launches(&'static [&'static str]),
    /// Exit 1 before any launch, with this text on stderr.
    FailsBeforeLaunch(&'static str),
}

/// One edit of a single fixture: the sequence defaults to Claude, and one
/// task runs `task.md` with `frontmatter` and `with:` entries `with` (YAML
/// flow), under caller `args`. Claude and Goose are installed; Gemini is not.
fn selection_cell(name: &str, frontmatter: &str, with: &str, args: &[&str], expect: Expect) {
    let with = if with.is_empty() { String::new() } else { format!("    with: {with}\n") };
    let (fixture, record) = stage(
        &format!("seq-task-providers-cell-{name}"),
        &[
            ("task.md", &format!("---\ntitle: t\n{frontmatter}---\nToken TASK.\n")),
            ("seq.yaml", &format!("kind: sequence\ndefault-values: {{agent: claude}}\nsequence:\n  - name: only\n    prompt: task.md\n{with}")),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, args);
    match expect {
        Expect::Launches(expected) => {
            assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
            assert_eq!(binaries(&run), expected, "stderr:\n{}", run.stderr);
        }
        Expect::FailsBeforeLaunch(text) => {
            assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
            assert!(run.launches.is_empty(), "a task launched: {:?}", run.launches);
            assert!(run.stderr.contains(text), "expected `{text}`; stderr:\n{}", run.stderr);
        }
    }
}

/// One test per cell, so each row's process runs and reports on its own.
macro_rules! selection_cells {
    ($($name:ident: $frontmatter:expr, $with:expr, $args:expr => $expect:expr;)+) => {
        $(
            #[test]
            fn $name() {
                selection_cell(stringify!($name), $frontmatter, $with, $args, $expect);
            }
        )+
    };
}

// A missing or cleared defined agent can use the sequence's fallback, and a
// `null` caller setter clears the task's `with:` and document agents alike.
// An empty string remains an invalid name, and an empty list supplied by a
// caller setter contributes no provider.
selection_cells! {
    empty_hint_frontmatter_null_inherits: "agent: null\n", "", &[] => Expect::Launches(&["claude"]);
    empty_hint_with_null_inherits: "agent: gemini\n", "{ agent: null }", &[] => Expect::Launches(&["claude"]);
    empty_hint_setter_null_clears_the_documents_agent_to_the_fallback: "agent: goose\n", "", &["agent=null"]
        => Expect::Launches(&["claude"]);
    empty_hint_setter_null_outranks_with: "agent: goose\n", "{ agent: goose }", &["agent=null"]
        => Expect::Launches(&["claude"]);
    empty_hint_setter_list_uses_the_missing_provider_gate: "agent: goose\n", "", &["agent=[]"]
        => Expect::FailsBeforeLaunch("it names no provider");
    empty_hint_absent_inherits: "", "", &[] => Expect::Launches(&["claude"]);
    empty_hint_empty_string_is_an_invalid_name: "", "{ agent: '' }", &[]
        => Expect::FailsBeforeLaunch("cannot select a provider from");
    empty_hint_model_null_and_list_are_no_model: "model: null\n", "{ model: [] }", &[] => Expect::Launches(&["claude"]);
    nonempty_hint_scalar_launches_its_provider: "", "{ agent: goose }", &[] => Expect::Launches(&["goose"]);
    nonempty_hint_list_launches_its_one_installed_member: "", "{ agent: [gemini, goose] }", &[]
        => Expect::Launches(&["goose"]);
}

/// With no declared fallback, a `null` caller setter leaves the task with no
/// provider: preflight refuses it and nothing launches.
#[test]
fn empty_hint_setter_null_without_a_fallback_is_missing_a_provider() {
    let (fixture, record) = stage(
        "seq-task-providers-setter-null-no-fallback",
        &[
            ("task.md", "---\ntitle: t\nagent: goose\n---\nToken TASK.\n"),
            ("seq.yaml", "kind: sequence\nsequence:\n  - name: only\n    prompt: task.md\n    with: { agent: goose }\n"),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &["agent=null"]);
    assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a task launched: {:?}", run.launches);
    assert!(run.stderr.contains("(agent/missing)") && run.stderr.contains("agent= setter: names no provider (null)"), "stderr:\n{}", run.stderr);
}

/// A static `agent: []` in a later task's prompt frontmatter or `with` breaks
/// the launch schema's rule that an agent list needs at least one entry, so
/// preflight fails naming where it was written and no task launches, not even
/// the earlier one. `property` is the source-rooted property, `hint_file` the
/// file that wrote it.
fn assert_empty_agent_list_fails_preflight(name: &str, frontmatter: &str, with: &str, hint_file: &str, property: &str) {
    let with = if with.is_empty() { String::new() } else { format!("    with: {with}\n") };
    let (fixture, record) = stage(
        &format!("seq-task-providers-empty-list-{name}"),
        &[
            ("plain.md", "Token PLAIN.\n"),
            ("task.md", &format!("---\ntitle: t\n{frontmatter}---\nToken TASK.\n")),
            (
                "seq.yaml",
                &format!(
                    "kind: sequence\ndefault-values: {{agent: claude}}\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: second\n    prompt: task.md\n{with}"
                ),
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a task launched, the earlier one included: {:?}", run.launches);
    assert!(run.stderr.contains("cannot select a provider from"), "stderr:\n{}", run.stderr);
    // The rendered diagnostic wraps where the temp path's length puts it, so
    // match prose on a border-free, whitespace-collapsed copy and the path on
    // an unbroken fragment.
    let flat = run.stderr.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    assert!(flat.contains(&format!("`{property}` in")), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains(&format!("/cwd/{hint_file}")), "stderr:\n{}", run.stderr);
    assert!(flat.contains("needs at least one entry"), "stderr:\n{}", run.stderr);
    assert!(!run.stderr.contains("could not be evaluated"), "stderr:\n{}", run.stderr);
    // The run stops at selection, not at the launch schema; the report may
    // still show the schema's own finding for the same value.
    let stopped = flat.split("The run stopped at:").nth(1).unwrap_or_default();
    assert!(stopped.contains("needs at least one entry") && !stopped.contains("is not valid"), "the launch schema stopped it: {}", run.stderr);
}

#[test]
fn empty_hint_frontmatter_list_fails_preflight_before_any_task_launches() {
    assert_empty_agent_list_fails_preflight("frontmatter", "agent: []\n", "", "task.md", "agent");
}

#[test]
fn empty_hint_with_list_fails_preflight_before_any_task_launches() {
    assert_empty_agent_list_fails_preflight("with", "agent: gemini\n", "{ agent: [] }", "seq.yaml", "tasks[1].with.agent");
}

/// A body step of a referenced sequence document whose `agent` is `[]`
/// composes that document, which the launch schema would reject after the
/// earlier task ran: preflight fails naming the document instead. A caller
/// setter replacing `agent` leaves nothing to reject.
#[test]
fn empty_hint_nested_sequence_list_fails_its_body_step_before_any_task_launches() {
    let files: &[(&str, &str)] = &[
        ("plain.md", "Token PLAIN.\n"),
        ("inner.md", "---\nagent: []\nsequence:\n  - name: body\n---\nToken INNER.\n"),
        (
            "seq.yaml",
            "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: second\n    sequence: inner.md\n",
        ),
    ];
    let (fixture, record) = stage("seq-task-providers-empty-list-nested", files, &["claude"]);
    let failed = run(&fixture, &record, &[]);
    assert_eq!(failed.code, Some(1), "stderr:\n{}", failed.stderr);
    assert!(failed.launches.is_empty(), "a task launched, the earlier one included: {:?}", failed.launches);
    assert!(failed.stderr.contains("cannot select a provider from"), "stderr:\n{}", failed.stderr);
    assert!(failed.stderr.contains("from `agent` in"), "stderr:\n{}", failed.stderr);
    assert!(failed.stderr.contains("/cwd/inner.md"), "stderr:\n{}", failed.stderr);
    assert!(failed.stderr.contains("needs at least one entry"), "stderr:\n{}", failed.stderr);

    let (fixture, record) = stage("seq-task-providers-empty-list-nested-setter", files, &["claude"]);
    let replaced = run(&fixture, &record, &["agent=claude"]);
    assert_eq!(replaced.code, Some(0), "stderr:\n{}", replaced.stderr);
    assert_eq!(binaries(&replaced), ["claude", "claude"], "stderr:\n{}", replaced.stderr);
}

/// A hint reading a key only a lifecycle `set` creates (no static default) is
/// decided at launch: it does not gate the run, and launches on the value
/// written at runtime.
#[test]
fn a_task_agent_read_from_a_key_only_a_runtime_write_creates_is_decided_at_launch() {
    let (fixture, record) = stage(
        "seq-task-providers-runtime-only-write",
        &[
            ("first.md", "---\nagent: claude\nsuccess:\n  - set:\n      chosen: goose\n---\nToken FIRST.\n"),
            ("second.md", "Token SECOND.\n"),
            (
                "seq.yaml",
                "kind: sequence\nsequence:\n  - name: first\n    prompt: first.md\n  - name: second\n    prompt: second.md\n    with:\n      agent: \"{{ chosen }}\"\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["claude", "goose"], "stderr:\n{}", run.stderr);
}

// -- a higher-precedence source makes a circular hint irrelevant ---------------
//
// A hint reading the identity it selects (`env.AGENT` for `agent`, `env.MODEL`
// for `model`) cannot decide a launch, but it only has to when nothing above
// it does. A data sequence flag is a fallback. A defined caller input or a
// model environment variable can still settle a hint at higher precedence.

/// Run `seq.yaml` with `args` and the extra environment `envs` set on the child.
fn run_with_env(fixture: &CliProcessFixture, record: &Path, args: &[&str], envs: &[(&str, &str)]) -> Run {
    let output = fixture
        .command()
        .args(["sequence", "seq.yaml", "--yolo"])
        .args(args)
        .envs(envs.iter().copied())
        .output()
        .unwrap();
    let envs: Vec<String> = (0..)
        .map_while(|n| fs::read_to_string(record.join(format!("env-{n}"))).ok())
        .collect();
    let argv = launch_recorder::launches(record);
    let prompts = launch_recorder::prompts(record);
    assert_eq!(argv.len(), envs.len(), "every launched provider must record its environment");
    assert_eq!(argv.len(), prompts.len(), "every launched provider must record its prompt");
    let launches = argv
        .into_iter()
        .zip(envs)
        .zip(prompts)
        .map(|((argv, env), prompt)| (argv[0].clone(), env, format!("{} {}", argv[1..].join(" "), prompt.trim())))
        .collect();
    Run {
        code: output.status.code(),
        stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)).split_whitespace().collect::<Vec<_>>().join(" "),
        launches,
    }
}

/// Stage one prompt task: `task.md` carries `frontmatter`, the sequence's own
/// frontmatter is `sequence_frontmatter`, and the task's `with:` is `with`
/// (YAML flow, or empty). Claude and Goose are installed.
fn stage_circular(name: &str, sequence_frontmatter: &str, frontmatter: &str, with: &str) -> (CliProcessFixture, PathBuf) {
    let with = if with.is_empty() { String::new() } else { format!("    with: {with}\n") };
    stage(
        &format!("seq-task-providers-override-{name}"),
        &[
            ("task.md", &format!("---\ntitle: t\n{frontmatter}---\nToken TASK.\n")),
            ("seq.yaml", &format!("kind: sequence\n{sequence_frontmatter}sequence:\n  - name: only\n    prompt: task.md\n{with}")),
        ],
        &["claude", "goose"],
    )
}

/// The run launched exactly one Claude, with no error on stderr.
fn assert_one_claude(run: &Run) {
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(run), ["claude"], "stderr:\n{}", run.stderr);
    assert!(!run.stderr.contains("Error"), "stderr:\n{}", run.stderr);
    assert!(run.launches[0].1.starts_with("claude|"), "AGENT|MODEL={}", run.launches[0].1);
}

/// The one Claude launch received `explicit-model` as its argument and its
/// `MODEL`.
fn assert_explicit_model(run: &Run) {
    assert_one_claude(run);
    let (_, env, argv) = &run.launches[0];
    assert_eq!(env, "claude|explicit-model", "stderr:\n{}", run.stderr);
    assert!(argv.contains("--model explicit-model"), "argv: {argv}");
}

/// R2-F2.1: a document `agent` reading `env.AGENT` under `--claude`.
#[test]
fn a_data_provider_flag_preserves_a_circular_document_agent() {
    let (fixture, record) = stage_circular("doc-agent-flag", "", "agent: '{{ env.AGENT }}'\n", "");
    let result = run(&fixture, &record, &["--claude"]);
    assert_eq!(result.code, Some(1), "{}", result.stderr);
    assert!(result.launches.is_empty());
    assert!(result.stderr.contains("env.AGENT"), "{}", result.stderr);
}

/// R2-F2.1, the other flag spelling.
#[test]
fn a_data_provider_option_preserves_a_circular_document_agent() {
    let (fixture, record) = stage_circular("doc-agent-provider", "", "agent: '{{ env.AGENT }}'\n", "");
    let result = run(&fixture, &record, &["--provider", "claude"]);
    assert_eq!(result.code, Some(1), "{}", result.stderr);
    assert!(result.launches.is_empty());
    assert!(result.stderr.contains("env.AGENT"), "{}", result.stderr);
}

/// R2-F2.2: the same expression in the task's `with.agent`.
#[test]
fn a_data_provider_flag_preserves_a_circular_with_agent() {
    let (fixture, record) = stage_circular("with-agent-flag", "", "", "{ agent: '{{ env.AGENT }}' }");
    let result = run(&fixture, &record, &["--claude"]);
    assert_eq!(result.code, Some(1), "{}", result.stderr);
    assert!(result.launches.is_empty());
    assert!(result.stderr.contains("env.AGENT"), "{}", result.stderr);
}

/// R2-F2.3: a document `model` reading `env.MODEL` under `--model`, with a
/// static Claude agent.
#[test]
fn a_data_model_flag_preserves_a_circular_document_model() {
    let (fixture, record) = stage_circular("doc-model-flag", "agent: claude\n", "model: '{{ env.MODEL }}'\n", "");
    let result = run(&fixture, &record, &["--model", "explicit-model"]);
    assert_eq!(result.code, Some(1), "{}", result.stderr);
    assert!(result.launches.is_empty());
    assert!(result.stderr.contains("env.MODEL"), "{}", result.stderr);
}

/// R2-F2.4 (control): a caller setter `agent` replaces the circular hint.
#[test]
fn a_caller_agent_replaces_a_circular_document_agent() {
    let (fixture, record) = stage_circular("doc-agent-setter", "", "agent: '{{ env.AGENT }}'\n", "");
    assert_one_claude(&run(&fixture, &record, &["agent=claude"]));
}

/// R2-F2.5 (control): a caller setter `model` replaces the circular hint.
#[test]
fn a_caller_model_replaces_a_circular_document_model() {
    let (fixture, record) = stage_circular("doc-model-setter", "agent: claude\n", "model: '{{ env.MODEL }}'\n", "");
    assert_explicit_model(&run(&fixture, &record, &["model=explicit-model"]));
}

/// R2-F2.6 (control): a noncircular dynamic `agent` under `--claude`.
#[test]
fn a_data_provider_flag_yields_to_an_agent_decided_at_launch() {
    let (fixture, record) = stage(
        "seq-task-providers-override-dynamic-flag",
        &[
            ("plain.md", "Token PLAIN.\n"),
            (
                "seq.yaml",
                "kind: sequence\nsequence:\n  - name: pick\n    shell: echo goose\n  - name: run\n    prompt: plain.md\n    with:\n      agent: \"{{ seq.outputs[0] }}\"\n",
            ),
        ],
        &["claude", "goose"],
    );
    let result = run(&fixture, &record, &["--claude"]);
    assert_eq!(result.code, Some(0), "{}", result.stderr);
    assert_eq!(binaries(&result), ["goose"]);
}

/// R2-F2.8: the task's `with.model` reading `env.MODEL` under `--model`.
#[test]
fn a_data_model_flag_preserves_a_circular_with_model() {
    let (fixture, record) = stage_circular("with-model-flag", "agent: claude\n", "", "{ model: '{{ env.MODEL }}' }");
    let result = run(&fixture, &record, &["--model", "explicit-model"]);
    assert_eq!(result.code, Some(1), "{}", result.stderr);
    assert!(result.launches.is_empty());
    assert!(result.stderr.contains("env.MODEL"), "{}", result.stderr);
}

/// R2-F2.9: a captured generic `MODEL` outranks the document's circular
/// `model`.
#[test]
fn a_captured_model_variable_replaces_a_circular_document_model() {
    let (fixture, record) = stage_circular("doc-model-env", "agent: claude\n", "model: '{{ env.MODEL }}'\n", "");
    assert_explicit_model(&run_with_env(&fixture, &record, &[], &[("MODEL", "explicit-model")]));
}

/// R2-F2.9: so does Claude's own model variable, `CLAUDE_MODEL`.
#[test]
fn a_captured_provider_model_variable_replaces_a_circular_document_model() {
    let (fixture, record) = stage_circular("doc-model-claude-env", "agent: claude\n", "model: '{{ env.MODEL }}'\n", "");
    assert_explicit_model(&run_with_env(&fixture, &record, &[], &[("CLAUDE_MODEL", "explicit-model")]));
}

/// An invocation agent reaches group legs and nested sequence calls, above a
/// leg's own `with.agent`.
#[test]
fn a_caller_agent_replaces_circular_document_agents_in_legs_and_nested_tasks() {
    let (fixture, record) = stage(
        "seq-task-providers-override-containers",
        &[
            ("self.md", "---\nagent: '{{ env.AGENT }}'\n---\nToken SELF.\n"),
            ("nested/inner.yaml", "kind: sequence\nsequence:\n  - name: deep\n    prompt: ../self.md\n"),
            (
                "seq.yaml",
                "kind: sequence\nsequence:\n  - name: batch\n    group:\n      tasks:\n        - name: leg\n          prompt: self.md\n        - name: other\n          prompt: self.md\n          with:\n            agent: goose\n  - name: inner\n    sequence: nested/inner.yaml\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &["agent=claude"]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["claude", "claude", "claude"], "stderr:\n{}", run.stderr);
}

/// A provider flag decides only the provider: a circular `model` with no
/// higher model source still fails before any launch, and the remedy does not
/// name the flag the caller passed.
#[test]
fn a_provider_flag_does_not_replace_a_circular_model() {
    let (fixture, record) = stage_circular("doc-model-provider-only", "", "model: '{{ env.MODEL }}'\n", "");
    let run = run(&fixture, &record, &["--claude"]);
    assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a task launched: {:?}", run.launches);
    assert!(run.stderr.replace("┃ ", "").contains("the very identity that setting selects"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("env.MODEL"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("task.md ┃ ┃ --- ┃ title: t ┃ ▶ model: '{{ env.MODEL }}' ┃ ^"), "stderr:\n{}", run.stderr);
    // The rendered remedy wraps behind a gutter.
    let text = run.stderr.replace("┃ ", "");
    assert!(text.contains("Write the setting from a value that does not depend on the choice."), "stderr:\n{}", run.stderr);
    assert!(!text.contains("pass --claude"), "stderr:\n{}", run.stderr);
}

/// R2-F2.7 at the binary: a circular `agent` with nothing above it still
/// fails before any launch, located at the hint.
#[test]
fn a_circular_agent_with_no_override_fails_before_any_launch() {
    let (fixture, record) = stage_circular("doc-agent-none", "agent: claude\n", "", "{ agent: '{{ env.AGENT }}' }");
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(1), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a task launched: {:?}", run.launches);
    assert!(run.stderr.replace("┃ ", "").contains("the very identity that setting selects"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("▶ with: { agent: '{{ env.AGENT }}' } ┃ ^"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("env.AGENT"), "stderr:\n{}", run.stderr);
}

/// A failed or empty-list `agent` is still an authoring error under a
/// provider flag: the later task's prompt would evaluate it at launch and
/// fail after the first task ran, so preflight fails before either launches.
#[test]
fn a_provider_flag_does_not_excuse_a_failed_or_empty_agent() {
    for (name, agent, cause) in [
        ("failed", "'{{ no_such_function() }}'", "Unknown Function: no_such_function"),
        ("empty", "[]", "an `agent` list needs at least one entry"),
    ] {
        let (fixture, record) = stage(
            &format!("seq-task-providers-override-{name}"),
            &[
                ("plain.md", "Token PLAIN.\n"),
                (
                    "seq.yaml",
                    &format!(
                        "kind: sequence\nsequence:\n  - name: first\n    prompt: plain.md\n  - name: second\n    prompt: plain.md\n    with:\n      agent: {agent}\n"
                    ),
                ),
            ],
            &["claude"],
        );
        let run = run(&fixture, &record, &["--claude"]);
        assert_eq!(run.code, Some(1), "{name}; stderr:\n{}", run.stderr);
        assert!(run.launches.is_empty(), "{name}: a task launched: {:?}", run.launches);
        assert!(run.stderr.contains(cause), "{name}; stderr:\n{}", run.stderr);
        assert!(run.stderr.contains(&format!("▶ agent: {agent} ┃ ^")), "{name}; stderr:\n{}", run.stderr);
        assert!(!run.stderr.replace("┃ ", "").contains("pass --claude"), "{name}; stderr:\n{}", run.stderr);
    }
}

// -- the composed prompt names the identity that launches ----------------------
//
// R2-F1: a task's identity is selected from its document's effective
// frontmatter before its body renders, so the prompt's `env.AGENT`/`env.MODEL`,
// the child's `AGENT`/`MODEL`, and the spawned provider agree, whether the
// hint is decided at launch, read from a document an earlier task rewrote, or
// static.

/// A body that reports the identity it was composed under.
const IDENTITY_BODY: &str = "BODY_AGENT={{ env.AGENT }}\n";

/// Each launch spawned `expected` in order, and its prompt and child `AGENT`
/// name the provider that spawned.
fn assert_identity_agrees(run: &Run, expected: &[&str]) {
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(run), expected, "stderr:\n{}", run.stderr);
    for (binary, env, prompt) in &run.launches {
        assert!(env.starts_with(&format!("{binary}|")), "{binary} launched with AGENT|MODEL={env}");
        assert!(prompt.contains(&format!("BODY_AGENT={binary}")), "{binary} received: {prompt}");
    }
}

/// One row per case: the staged files, the stubs that launch in order, and
/// the completion lines stderr must carry. Claude and Goose are installed.
macro_rules! identity_rows {
    ($($(#[$doc:meta])* $name:ident: [$($file:expr => $text:expr),+ $(,)?] => $expected:expr, [$($line:expr),* $(,)?];)+) => {
        $(
            $(#[$doc])*
            #[test]
            fn $name() {
                let (fixture, record) = stage(
                    &format!("seq-task-identity-{}", stringify!($name)),
                    &[$(($file, AsRef::<str>::as_ref(&$text))),+],
                    &["claude", "goose"],
                );
                let document = if stringify!($name) == "identity_body_step" { "seq.md" } else { "seq.yaml" };
                let run = run_document(&fixture, &record, document, &[]);
                assert_identity_agrees(&run, $expected);
                $(assert!(run.stderr.contains($line), "missing `{}`; stderr:\n{}", $line, run.stderr);)*
            }
        )+
    };
}

identity_rows! {
    /// `with.agent` reads an earlier shell output and overrides a defined agent.
    identity_dynamic_with_agent: [
        "body.md" => IDENTITY_BODY,
        "seq.yaml" => r#"kind: sequence
agent: claude
sequence:
  - name: pick
    shell: echo goose
  - name: run
    prompt: body.md
    with:
      agent: "{{ seq.outputs[0] }}"
"#,
    ] => &["goose"], ["step 2/2 succeeded (via Goose)"];

    /// A late null clears both defined agents and reaches the sequence default.
    identity_dynamic_with_null_agent_uses_default: [
        "body.md" => format!("---\nagent: claude\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => r#"kind: sequence
agent: claude
default-values: {agent: goose}
sequence:
  - name: pick
    shell: echo clear
  - name: run
    prompt: body.md
    with:
      agent: "{{ seq.outputs[0] == 'clear' ? null : 'claude' }}"
"#,
    ] => &["goose"], ["step 2/2 succeeded (via Goose)"];

    /// R2-F1.2: the same expression in the prompt's own frontmatter.
    identity_dynamic_document_agent: [
        "body.md" => format!("---\nagent: \"{{{{ seq.outputs[0] }}}}\"\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: pick\n    shell: echo goose\n  - name: run\n    prompt: body.md\n",
    ] => &["goose"], ["step 2/2 succeeded (via Goose)"];

    /// R2-F1.4: a concurrent leg's `with.agent` from a group variable.
    identity_group_leg_agent: [
        "body.md" => IDENTITY_BODY,
        "seq.yaml" => r#"kind: sequence
agent: claude
sequence:
  - name: batch
    group:
      variables:
        choice: goose
      tasks:
        - name: leg
          prompt: body.md
          with:
            agent: "{{ group.choice }}"
"#,
    ] => &["goose"], [];

    /// R2-F1.5: an earlier shell replaces the prompt with one naming Goose,
    /// so its statically predicted Claude no longer applies.
    identity_rewritten_document_agent: [
        "task.md" => format!("---\nagent: claude\n---\n{IDENTITY_BODY}"),
        "goose.md" => format!("---\nagent: goose\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: swap\n    shell: cp goose.md task.md\n  - name: run\n    prompt: task.md\n",
    ] => &["goose"], ["step 2/2 succeeded (via Goose)"];

    /// R2-F1.6 (control): a static own provider.
    identity_static_own_agent: [
        "task.md" => format!("---\nagent: goose\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: run\n    prompt: task.md\n",
    ] => &["goose"], ["step 1/1 succeeded (via Goose)"];

    /// R2-F1.7 (control): an external `kind: task` file with a static
    /// `with.agent`.
    identity_external_task_static_agent: [
        "body.md" => IDENTITY_BODY,
        "task.yaml" => "kind: task\nprompt: body.md\nwith:\n  agent: goose\n",
        "seq.yaml" => "kind: sequence\nagent: claude\nsequence:\n  - name: run\n    task: task.yaml\n",
    ] => &["goose"], [];

    /// R2-F1.8 (control): a looping prompt with a static own provider.
    identity_looping_prompt_static_agent: [
        "task.md" => format!("---\nagent: goose\nloop:\n  max: 1\n  until: 'loop.count >= 1'\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: run\n    prompt: task.md\n",
    ] => &["goose"], [];

    /// R2-F1.9 (control): a Claude prompt proxies to a Goose prompt; each
    /// body names its own provider.
    identity_proxy_target: [
        "claude.md" => format!("---\nagent: claude\nsuccess:\n  - {{proxy: goose.md}}\n---\n{IDENTITY_BODY}"),
        "goose.md" => format!("---\nagent: goose\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => "kind: sequence\nsequence:\n  - name: run\n    prompt: claude.md\n",
    ] => &["claude", "goose"], [];

    /// R2-F1.10 (control): a body step composes its sequence document under
    /// that document's provider.
    identity_body_step: [
        "seq.md" => format!("---\nagent: goose\nsequence:\n  - name: body\n---\n{IDENTITY_BODY}"),
    ] => &["goose"], [];

    /// R2-F1.11: the producer and the dynamic task inside an inline nested
    /// sequence.
    identity_inline_nested_dynamic_agent: [
        "body.md" => IDENTITY_BODY,
        "seq.yaml" => r#"kind: sequence
agent: claude
sequence:
  - name: inner
    sequence:
      - name: pick
        shell: echo goose
      - name: run
        prompt: body.md
        with:
          agent: "{{ seq.outputs[0] }}"
"#,
    ] => &["goose"], [];

    /// R2-F1.12: R2-F1.1 with no root `agent` to fall back on.
    identity_dynamic_with_agent_without_fallback: [
        "body.md" => IDENTITY_BODY,
        "seq.yaml" => r#"kind: sequence
sequence:
  - name: pick
    shell: echo goose
  - name: run
    prompt: body.md
    with:
      agent: "{{ seq.outputs[0] }}"
"#,
    ] => &["goose"], ["step 2/2 succeeded (via Goose)"];

    /// R2-F1.13: an external `kind: task` file carrying the dynamic hint.
    identity_external_task_dynamic_agent: [
        "body.md" => IDENTITY_BODY,
        "task.yaml" => "kind: task\nprompt: body.md\nwith:\n  agent: \"{{ seq.outputs[0] }}\"\n",
        "seq.yaml" => "kind: sequence\nagent: claude\nsequence:\n  - name: pick\n    shell: echo goose\n  - name: run\n    task: task.yaml\n",
    ] => &["goose"], [];

    /// R2-F1.14: the producer and the dynamic task in a file-reference nested
    /// sequence.
    identity_file_nested_dynamic_agent: [
        "body.md" => IDENTITY_BODY,
        "nested/inner.yaml" => r#"kind: sequence
sequence:
  - name: pick
    shell: echo goose
  - name: run
    prompt: ../body.md
    with:
      agent: "{{ seq.outputs[0] }}"
"#,
        "seq.yaml" => "kind: sequence\nagent: claude\nsequence:\n  - name: inner\n    sequence: nested/inner.yaml\n",
    ] => &["goose"], [];
}

/// R2-F1.3: `with.model` from an earlier shell output renders in the body as
/// the model the child receives.
#[test]
fn identity_dynamic_with_model() {
    let (fixture, record) = stage(
        "seq-task-identity-dynamic-model",
        &[
            ("body.md", "BODY_MODEL={{ env.MODEL }}\n"),
            (
                "seq.yaml",
                "kind: sequence\nagent: claude\nsequence:\n  - name: pick\n    shell: echo new-model\n  - name: run\n    prompt: body.md\n    with:\n      model: \"{{ seq.outputs[0] }}\"\n",
            ),
        ],
        &["claude", "goose"],
    );
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["claude"], "stderr:\n{}", run.stderr);
    let (_, env, prompt) = &run.launches[0];
    assert_eq!(env, "claude|new-model", "stderr:\n{}", run.stderr);
    assert!(prompt.contains("--model new-model"), "argv and prompt: {prompt}");
    assert!(prompt.contains("BODY_MODEL=new-model"), "argv and prompt: {prompt}");
}

// -- a frontmatter command's identity reaches the body -------------------------
//
// R3-F1: an `agent`/`model` a frontmatter `$( … )` produces is selected inside
// the one full preparation, after the command runs and before the body
// renders, so the body names the identity that launches.

/// A prompt whose own `agent` is a frontmatter command answering Goose.
fn shell_agent_task() -> String {
    format!("---\nagent: '$(echo goose)'\n---\n{IDENTITY_BODY}")
}

identity_rows! {
    /// R3-F1.1: the prompt's own `agent` command, root fallback Claude.
    identity_shell_document_agent: [
        "task.md" => shell_agent_task(),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: run\n    prompt: task.md\n",
    ] => &["goose"], ["step 1/1 succeeded (via Goose)"];

    /// R3-F1.3: a frontmatter key runs the command and `agent` reads it.
    identity_shell_indirect_document_agent: [
        "task.md" => format!("---\nchoice: '$(echo goose)'\nagent: '{{{{ choice }}}}'\n---\n{IDENTITY_BODY}"),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: run\n    prompt: task.md\n",
    ] => &["goose"], ["step 1/1 succeeded (via Goose)"];

    /// R3-F1.4: the same prompt as a concurrent group leg.
    identity_shell_group_leg_agent: [
        "task.md" => shell_agent_task(),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: batch\n    group:\n      tasks:\n        - name: leg\n          prompt: task.md\n",
    ] => &["goose"], [];

    /// R3-F1.5: the same prompt through an external `kind: task` file.
    identity_shell_external_task_agent: [
        "task.md" => shell_agent_task(),
        "task.yaml" => "kind: task\nprompt: task.md\n",
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: run\n    task: task.yaml\n",
    ] => &["goose"], [];

    /// R3-F1.6: the same prompt inside an inline nested sequence.
    identity_shell_inline_nested_agent: [
        "task.md" => shell_agent_task(),
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: inner\n    sequence:\n      - name: run\n        prompt: task.md\n",
    ] => &["goose"], [];

    /// R3-F1.7: the same prompt inside a file-reference nested sequence.
    identity_shell_file_nested_agent: [
        "task.md" => shell_agent_task(),
        "nested/inner.yaml" => "kind: sequence\nsequence:\n  - name: run\n    prompt: ../task.md\n",
        "seq.yaml" => "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: inner\n    sequence: nested/inner.yaml\n",
    ] => &["goose"], [];

    /// R3-F1.8: R3-F1.1 with no root `agent` to fall back on.
    identity_shell_document_agent_without_fallback: [
        "task.md" => shell_agent_task(),
        "seq.yaml" => "kind: sequence\nsequence:\n  - name: run\n    prompt: task.md\n",
    ] => &["goose"], ["step 1/1 succeeded (via Goose)"];
}

/// Stage one prompt task, `task.md`, whose body reports both identity values.
fn stage_identity_model(name: &str, frontmatter: &str, with: &str) -> (CliProcessFixture, PathBuf) {
    let with = if with.is_empty() { String::new() } else { format!("    with: {with}\n") };
    stage(
        &format!("seq-task-identity-{name}"),
        &[
            ("task.md", &format!("---\n{frontmatter}---\nBODY_AGENT={{{{ env.AGENT }}}}\nBODY_MODEL={{{{ env.MODEL }}}}\n")),
            ("seq.yaml", &format!("kind: sequence\nagent: claude\nsequence:\n  - name: run\n    prompt: task.md\n{with}")),
        ],
        &["claude", "goose"],
    )
}

/// The run launched one Claude with `model` as its `--model`, its `MODEL`,
/// and the model its body names.
fn assert_claude_model_agrees(run: &Run, model: &str) {
    assert_one_claude(run);
    let (_, env, prompt) = &run.launches[0];
    assert_eq!(env, &format!("claude|{model}"), "stderr:\n{}", run.stderr);
    assert!(prompt.contains(&format!("--model {model}")), "argv and prompt: {prompt}");
    assert!(prompt.contains("BODY_AGENT=claude"), "argv and prompt: {prompt}");
    assert!(prompt.contains(&format!("BODY_MODEL={model}")), "argv and prompt: {prompt}");
}

/// R3-F1.2: the prompt's own `model` command.
#[test]
fn identity_shell_document_model() {
    let (fixture, record) = stage_identity_model("shell-document-model", "model: '$(echo fresh-model)'\n", "");
    assert_claude_model_agrees(&run(&fixture, &record, &[]), "fresh-model");
}

/// R3-F1.9: a resolved `with.model` that merely looks like a command is data:
/// the child and the body both receive it as written, and nothing runs it.
#[test]
fn identity_literal_command_looking_with_model() {
    let (fixture, record) = stage_identity_model("literal-with-model", "", "{model: '$(echo x)'}");
    assert_claude_model_agrees(&run(&fixture, &record, &[]), "$(echo x)");
}

/// R3-F1.10 (control): the same text as `with.agent` is an unknown provider,
/// located at the task, and nothing launches.
#[test]
fn identity_literal_command_looking_with_agent_fails_without_a_launch() {
    let (fixture, record) = stage_identity_model("literal-with-agent", "", "{agent: '$(echo goose)'}");
    let run = run(&fixture, &record, &[]);
    assert_ne!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "launched: {:?}", run.launches);
    assert!(run.stderr.contains("$(echo goose)"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("run"), "the task is named; stderr:\n{}", run.stderr);
}

/// R3-F1.11 (control): on a data sequence `--claude` is a fallback, and the
/// sequence's own `agent` is inherited state, so the document's agent command
/// decides the body and the child alike.
#[test]
fn identity_shell_document_agent_outranks_a_data_sequence_provider_flag() {
    let (fixture, record) = stage_identity_model("shell-agent-claude-flag", "agent: '$(echo goose)'\n", "");
    let run = run(&fixture, &record, &["--claude"]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["goose"], "stderr:\n{}", run.stderr);
    assert!(run.launches[0].1.starts_with("goose|"), "AGENT|MODEL={}", run.launches[0].1);
    assert!(run.launches[0].2.contains("BODY_AGENT=goose"), "prompt: {}", run.launches[0].2);
}

/// An invocation `agent` setter outranks the document's agent command for
/// the body and the child alike.
#[test]
fn identity_shell_document_agent_under_an_agent_setter() {
    let (fixture, record) = stage_identity_model("shell-agent-claude-setter", "agent: '$(echo goose)'\n", "");
    let run = run(&fixture, &record, &["agent=claude"]);
    assert_one_claude(&run);
    assert!(run.launches[0].2.contains("BODY_AGENT=claude"), "prompt: {}", run.launches[0].2);
}

/// R3-F1.12 (control): A defined caller model outranks the document's model command for
/// the body and the child alike.
#[test]
fn identity_shell_document_model_under_an_explicit_model() {
    let (fixture, record) =
        stage_identity_model("shell-model-explicit", "model: '$(echo fresh-model)'\n", "");
    let run = run(&fixture, &record, &["model=explicit-model"]);
    assert_explicit_model(&run);
    assert!(run.launches[0].2.contains("BODY_MODEL=explicit-model"), "prompt: {}", run.launches[0].2);
}

/// R3-F1.16: selecting the identity adds no compose pass: the frontmatter
/// command that picks the agent and a body command each run once.
#[test]
fn identity_shell_selection_runs_each_command_once() {
    let (fixture, record) = stage(
        "seq-task-identity-shell-runs-once",
        &[
            ("pick.sh", "#!/bin/sh\necho fm >> runs.log\necho goose\n"),
            ("body.sh", "#!/bin/sh\necho body >> runs.log\necho from-body\n"),
            ("task.md", &format!("---\nagent: '$(./pick.sh)'\n---\n{IDENTITY_BODY}\n::shell ./body.sh\n")),
            ("seq.yaml", "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: run\n    prompt: task.md\n"),
        ],
        &["claude", "goose"],
    );
    for script in ["pick.sh", "body.sh"] {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fixture.cwd().join(script), fs::Permissions::from_mode(0o755)).unwrap();
    }
    crate::common::write_shell_permissions(fixture.home(), "exact ./pick.sh\nexact ./body.sh\n");
    let run = run(&fixture, &record, &[]);
    assert_identity_agrees(&run, &["goose"]);
    assert!(run.launches[0].2.contains("from-body"), "prompt: {}", run.launches[0].2);
    let runs = fs::read_to_string(fixture.cwd().join("runs.log")).unwrap();
    assert_eq!(runs.lines().collect::<Vec<_>>(), ["fm", "body"], "each command once, frontmatter first");
}

/// R3-F1 sibling: a retried attempt rereads the document with the identity the
/// first attempt's frontmatter command selected, so its body names it too.
#[test]
fn identity_shell_document_agent_on_retry() {
    let fixture = CliProcessFixture::named("seq-task-identity-shell-retry");
    fixture.seed_user_config();
    crate::common::write_shell_permissions(fixture.home(), "exact echo goose\n");
    // Goose fails its first launch, so the document's `failure` stack retries.
    let record = launch_recorder::install(
        &fixture,
        "goose",
        &format!("if [ \"$n\" = 0 ]; then exit 1; fi; {RECORD_ENV}"),
    );
    launch_recorder::install(&fixture, "claude", RECORD_ENV);
    fs::write(
        fixture.cwd().join("flaky.md"),
        format!("---\nagent: '$(echo goose)'\nfailure:\n  - {{retry: {{max_attempts: 1}}}}\n---\n{IDENTITY_BODY}"),
    )
    .unwrap();
    fs::write(fixture.cwd().join("seq.yaml"), "kind: sequence\ndefault-values: {agent: claude}\nsequence:\n  - name: flaky\n    prompt: flaky.md\n").unwrap();
    let output = fixture.command().args(["sequence", "seq.yaml", "--yolo"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stderr:\n{stderr}");
    let launches = launch_recorder::launches(&record);
    let launched: Vec<&str> = launches.iter().map(|argv| argv[0].as_str()).collect();
    assert_eq!(launched, ["goose", "goose"], "stderr:\n{stderr}");
    // Goose receives its prompt in argv (`--text`).
    for (attempt, argv) in launches.iter().enumerate() {
        assert!(argv.iter().any(|arg| arg == "BODY_AGENT=goose"), "attempt {attempt} argv: {argv:?}");
    }
    assert_eq!(fs::read_to_string(record.join("env-1")).unwrap(), "goose|unset", "the retried child");
}

fn stage_model_removal(name: &str, opening_model: &str, sequence_frontmatter: &str, with: &str) -> (CliProcessFixture, PathBuf) {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    let record = launch_recorder::install(
        &fixture,
        "goose",
        &format!("{RECORD_ENV}; if [ \"$n\" = 0 ]; then cp fresh.md task.md; exit 1; fi"),
    );
    fs::write(
        fixture.cwd().join("task.md"),
        format!("---\nagent: goose\n{opening_model}failure:\n  - {{retry: {{max_attempts: 1}}}}\n---\nBODY_MODEL={{{{ env.MODEL }}}}\n"),
    )
    .unwrap();
    fs::write(
        fixture.cwd().join("fresh.md"),
        "---\nagent: goose\nfailure:\n  - {retry: {max_attempts: 1}}\n---\nBODY_MODEL={{ env.MODEL }}\n",
    )
    .unwrap();
    fs::write(fixture.cwd().join("seq.yaml"), format!("kind: sequence\n{sequence_frontmatter}sequence:\n  - name: run\n    prompt: task.md\n{with}")).unwrap();
    (fixture, record)
}

#[test]
fn a_retry_drops_a_model_removed_from_its_document() {
    let (fixture, record) = stage_model_removal("seq-task-model-removed-on-retry", "model: opening-model\n", "", "");

    let run = run(&fixture, &record, &[]);

    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["goose", "goose"], "stderr:\n{}", run.stderr);
    assert_eq!(run.launches[0].1, "goose|opening-model");
    assert_eq!(run.launches[1].1, "goose|unset", "the reread must clear the document-owned model");
    assert!(!run.launches[1].2.contains("opening-model"), "the retried argv and prompt: {}", run.launches[1].2);
}

#[test]
fn a_retry_retains_a_model_supplied_by_with() {
    let (fixture, record) = stage_model_removal("seq-task-with-model-on-retry", "model: opening-model\n", "", "    with: {model: with-model}\n");
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(run.launches.len(), 2);
    for (_, env, prompt) in &run.launches {
        assert_eq!(env, "goose|with-model");
        assert!(prompt.contains("BODY_MODEL=with-model"), "{prompt}");
    }
}

#[test]
fn a_retry_retains_a_genuine_enclosing_model_fallback() {
    let (fixture, record) = stage_model_removal("seq-task-enclosing-model-on-retry", "", "agent: goose\nmodel: enclosing-model\n", "");
    // The task inherits the sequence's provider and model.
    for name in ["task.md", "fresh.md"] {
        let path = fixture.cwd().join(name);
        let text = fs::read_to_string(&path).unwrap().replace("agent: goose\n", "");
        fs::write(path, text).unwrap();
    }
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(run.launches.len(), 2);
    for (_, env, prompt) in &run.launches {
        assert_eq!(env, "goose|enclosing-model");
        assert!(prompt.contains("BODY_MODEL=enclosing-model"), "{prompt}");
    }
}

#[test]
fn a_retry_keeps_the_callers_captured_model() {
    let (fixture, record) = stage_model_removal("seq-task-captured-model-on-retry", "model: opening-model\n", "", "");
    let run = run_with_env(&fixture, &record, &[], &[("MODEL", "captured-model")]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(run.launches.len(), 2);
    for (_, env, prompt) in &run.launches {
        assert_eq!(env, "goose|captured-model");
        assert!(prompt.contains("BODY_MODEL=captured-model"), "{prompt}");
    }
}

#[test]
fn a_rewritten_prompt_drops_its_predicted_model_before_first_launch() {
    let (fixture, record) = stage(
        "seq-task-model-removed-before-first-launch",
        &[
            ("task.md", "---\nagent: goose\nmodel: opening-model\n---\nBODY_MODEL={{ env.MODEL }}\n"),
            ("fresh.md", "---\nagent: goose\n---\nBODY_MODEL={{ env.MODEL }}\n"),
            ("seq.yaml", "kind: sequence\nsequence:\n  - name: rewrite\n    shell: cp fresh.md task.md\n  - name: run\n    prompt: task.md\n"),
        ],
        &["goose"],
    );
    crate::common::write_shell_permissions(fixture.home(), "exact cp fresh.md task.md\n");
    let run = run(&fixture, &record, &[]);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(binaries(&run), ["goose"]);
    assert_eq!(run.launches[0].1, "goose|unset");
    assert!(!run.launches[0].2.contains("opening-model"), "{}", run.launches[0].2);
}


/// A provider flag on a data sequence is a fallback beneath a document's own
/// agent and a task's `with.agent`; on a Markdown root it is an invocation
/// setter, above both.
#[test]
fn a_markdown_flag_sets_the_agent_while_a_data_flag_supplies_a_fallback() {
    let (fixture, record) = stage(
        "seq-flag-agent-shape",
        &[
            ("plain.md", "Token PLAIN.\n"),
            ("own.md", "---\nagent: goose\n---\nToken OWN.\n"),
            ("seq.yaml", "kind: sequence\nsequence:\n  - {name: plain, prompt: plain.md}\n  - {name: own, prompt: own.md}\n  - {name: explicit, prompt: plain.md, with: {agent: goose}}\n"),
            ("seq.md", "---\nsequence: ./seq.yaml\n---\nBody.\n"),
        ],
        &["claude", "goose"],
    );
    let data = run_document(&fixture, &record, "seq.yaml", &["--provider=claude"]);
    assert_eq!(data.code, Some(0), "{}", data.stderr);
    assert_eq!(binaries(&data), ["claude", "goose", "goose"]);
    let markdown = run_document(&fixture, &record, "seq.md", &["--claude"]);
    assert_eq!(markdown.code, Some(0), "{}", markdown.stderr);
    assert_eq!(&binaries(&markdown)[3..], ["claude", "claude", "claude"]);
}

// -- the preview and the launch select from the same inputs -------------------
//
// Each row runs one sequence twice, as `--dry-run --json` and for real, and
// compares the provider and model the preview names for each task with the
// ones each launch received. The order under test: an invocation setter, the
// call's `with:` (a null clearing the key), the called document's own value,
// the sender's live value, then fallbacks from the call outward.

mod preview_and_launch {
    use super::*;

    /// `binary|model` per task as the preview names it, then per launch as
    /// the child saw it. A task with no model is `unset` in both.
    fn selected(name: &str, files: &[(&str, &str)], args: &[&str]) -> (Vec<String>, Vec<String>) {
        let (fixture, record) = stage(&format!("seq-task-preview-{name}"), files, &["claude", "goose"]);
        let output = fixture.command().args(["sequence", "seq.yaml", "--yolo", "--dry-run", "--json"]).args(args).output().unwrap();
        let envelope: serde_json::Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
        assert!(launch_recorder::launches(&record).is_empty(), "the preview launched a provider");
        let previewed = envelope["models"].as_array().unwrap().iter()
            .map(|row| format!("{}|{}", row["provider"].as_str().unwrap(), row["model"].as_str().unwrap()).replace("|default", "|unset"))
            .collect();
        let run = run(&fixture, &record, args);
        assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
        (previewed, run.launches.into_iter().map(|(_, env, _)| env).collect())
    }

    fn assert_selected(name: &str, files: &[(&str, &str)], args: &[&str], expected: &[&str]) {
        let (previewed, launched) = selected(name, files, args);
        assert_eq!(launched, expected, "the launches");
        assert_eq!(previewed, expected, "the preview");
    }

    const PLAIN: (&str, &str) = ("plain.md", "Token PLAIN.\n");
    const OWN: (&str, &str) = ("own.md", "---\nmodel: own-model\n---\nToken OWN.\n");

    /// A data sequence with no agent or model of its own.
    const TASK_MODELS: &str = "kind: sequence\nsequence:\n  - { name: plain, prompt: plain.md }\n  - { name: own, prompt: own.md }\n  - { name: explicit, prompt: plain.md, with: { model: with-model } }\n  - { name: cleared, prompt: own.md, with: { model: null } }\n  - { name: switched, prompt: own.md, with: { agent: claude } }\n";

    /// Provider and model flags on a data sequence are its fallbacks: a
    /// document's own model and a task's `with.model` outrank them, a null
    /// `with.model` clears down to them, and a `with.agent` switches the
    /// provider while the document keeps its model.
    #[test]
    fn data_sequence_flags_are_fallbacks() {
        assert_selected("data-flags", &[PLAIN, OWN, ("seq.yaml", TASK_MODELS)], &["--goose", "--model", "cli-model"],
            &["goose|cli-model", "goose|own-model", "goose|with-model", "goose|cli-model", "claude|own-model"]);
    }

    #[test]
    fn an_invocation_model_outranks_a_task_model_a_null_and_a_documents_own() {
        assert_selected("invocation-model", &[PLAIN, OWN, ("seq.yaml", TASK_MODELS)], &["--goose", "model=inv-model"],
            &["goose|inv-model", "goose|inv-model", "goose|inv-model", "goose|inv-model", "claude|inv-model"]);
    }

    /// The sender's authored model passes to a task that switches provider,
    /// a document's own model outranks it, and a null `with.model` masks both
    /// so the fallback fills the key.
    #[test]
    fn a_provider_switch_keeps_the_winning_model_and_a_cleared_model_takes_the_fallback() {
        let sequence = "kind: sequence\nagent: claude\nmodel: claude-model\ndefault-values: { model: fallback-model }\nsequence:\n  - { name: same, prompt: plain.md }\n  - { name: switched, prompt: plain.md, with: { agent: goose } }\n  - { name: owned, prompt: own.md, with: { agent: goose } }\n  - { name: cleared, prompt: own.md, with: { model: null } }\n";
        assert_selected("provider-switch", &[PLAIN, OWN, ("seq.yaml", sequence)], &[],
            &["claude|claude-model", "goose|claude-model", "goose|own-model", "claude|fallback-model"]);
    }

    /// A sender holding `same-model` three ways, calling a task that offers
    /// its own fallback. `holds` is the sender's frontmatter and `rows` its
    /// rows before the call.
    fn sender_holding(holds: &str, rows: &str) -> String {
        format!("kind: sequence\nagent: claude\n{holds}sequence:\n{rows}  - name: one\n    prompt: plain.md\n    default-values: {{ model: call-model }}\n")
    }

    // A value the sender only took from its own `default-values` stays a
    // fallback, so the call's nearer fallback wins; the same value authored
    // or written at run time is live state, which outranks every fallback.
    #[test]
    fn a_fallback_the_sender_took_yields_to_the_calls_fallback() {
        let sequence = sender_holding("default-values: { model: same-model }\n", "");
        assert_selected("took-fallback", &[PLAIN, ("seq.yaml", &sequence)], &[], &["claude|call-model"]);
    }

    #[test]
    fn the_same_value_authored_by_the_sender_outranks_the_calls_fallback() {
        let sequence = sender_holding("model: same-model\n", "");
        assert_selected("authored-model", &[PLAIN, ("seq.yaml", &sequence)], &[], &["claude|same-model"]);
    }

    /// The write is unknown to the preview, which leaves the task's model for
    /// its turn.
    #[test]
    fn the_same_value_written_at_run_time_outranks_the_calls_fallback() {
        let sequence = sender_holding("", "  - { name: write, side_effect: { set: { model: same-model } } }\n");
        let (_, launched) = selected("written-model", &[PLAIN, ("seq.yaml", &sequence)], &[]);
        assert_eq!(launched, ["claude|same-model"]);
    }

    const SCOPED_LEAF: &str = "Token {{ region }}.\n";

    /// A prompt called from a referenced document, with a fallback for
    /// `region` and `model` at every scope: the call, the calling document,
    /// the document that called it, and the prompt itself, whose `$schema`
    /// defaults `region` last. The nearest `nulls` scopes write null entries.
    fn scoped(nulls: usize) -> Vec<(&'static str, String)> {
        let entry = |scope: usize, name: &str| match scope < nulls {
            true => "default-values: { region: null, model: null }".to_string(),
            false => format!("default-values: {{ region: {name}, model: {name}-model }}"),
        };
        vec![
            ("seq.yaml", format!("kind: sequence\nagent: claude\n{}\nsequence:\n  - {{ name: outer, sequence: inner.yaml }}\n", entry(2, "root"))),
            ("inner.yaml", format!("kind: sequence\n{}\nsequence:\n  - name: one\n    prompt: leaf.md\n    {}\n", entry(1, "inner"), entry(0, "call"))),
            ("leaf.md", format!("---\n$schema: {{ region: 'string(default(schema))' }}\n{}\n---\n{SCOPED_LEAF}", entry(3, "local"))),
        ]
    }

    /// The fallback that fills both keys with the nearest `nulls` scopes
    /// writing null: its model at the preview and the launch, and its
    /// `region` in the launched prompt.
    fn assert_scope_wins(nulls: usize, winner: &str) {
        let files = scoped(nulls);
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        let (fixture, record) = stage(&format!("seq-task-preview-scope-{winner}"), &files, &["claude"]);
        let output = fixture.command().args(["sequence", "seq.yaml", "--yolo", "--dry-run", "--json"]).output().unwrap();
        let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let model = if winner == "schema" { "unset".to_string() } else { format!("{winner}-model") };
        let previewed = envelope["models"][0]["model"].as_str().unwrap().replace("default", "unset");
        assert_eq!(previewed, model, "the preview: {envelope:#}");
        let run = run(&fixture, &record, &[]);
        assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
        let [(_, env, prompt)] = run.launches.as_slice() else { panic!("{:?}", run.launches) };
        assert_eq!(env, &format!("claude|{model}"));
        assert!(prompt.contains(&format!("Token {winner}.")), "{prompt}");
    }

    #[test]
    fn conflicting_fallbacks_settle_at_the_call() { assert_scope_wins(0, "call"); }

    #[test]
    fn a_null_call_entry_leaves_the_calling_documents_fallback() { assert_scope_wins(1, "inner"); }

    #[test]
    fn null_entries_in_the_nearer_scopes_leave_the_outer_documents_fallback() { assert_scope_wins(2, "root"); }

    #[test]
    fn null_entries_in_every_sender_leave_the_prompts_own_fallback() { assert_scope_wins(3, "local"); }

    #[test]
    fn null_entries_at_every_scope_leave_the_schema_default() { assert_scope_wins(4, "schema"); }

    /// An inline container's `default-values` is a nearer declaration than
    /// its enclosing document's, as a referenced document's is.
    #[test]
    fn an_inline_containers_fallback_outranks_its_enclosing_documents() {
        let sequence = "kind: sequence\nagent: claude\ndefault-values: { model: root-model }\nsequence:\n  - name: outer\n    default-values: { model: inner-model }\n    sequence:\n      - { name: one, prompt: plain.md }\n";
        assert_selected("inline-container-fallback", &[PLAIN, ("seq.yaml", sequence)], &[], &["claude|inner-model"]);
    }

    /// A null entry in the container's declaration leaves the enclosing
    /// document's fallback.
    #[test]
    fn a_null_inline_container_entry_leaves_the_enclosing_documents_fallback() {
        let sequence = "kind: sequence\nagent: claude\ndefault-values: { model: root-model }\nsequence:\n  - name: outer\n    default-values: { model: null }\n    sequence:\n      - { name: one, prompt: plain.md }\n";
        assert_selected("inline-container-null-fallback", &[PLAIN, ("seq.yaml", sequence)], &[], &["claude|root-model"]);
    }
}

/// A caller setter is every task's winning `agent`, above a runtime write of
/// `agent` by the root's or the task document's `initialize`. An empty one
/// (`agent=[]`, `agent=null`) names no provider, so no `set` can supply one:
/// the run refuses before launching, and the dry run predicts the same
/// missing provider, never an agent decided at launch. A named one is the
/// provider both runs choose.
macro_rules! setter_over_a_runtime_agent {
    ($($name:ident: $setter:literal, $seq:expr, $task:expr => $launched:expr;)+) => {$(
        #[test]
        fn $name() {
            let files = [("task.md", $task), ("seq.yaml", $seq)];
            let (fixture, record) = stage(stringify!($name), &files, &["claude", "goose"]);
            let live = run(&fixture, &record, &[$setter]);
            let launched: &[&str] = $launched;
            assert_eq!((live.code, binaries(&live)), (Some(if launched.is_empty() { 1 } else { 0 }), launched.to_vec()), "stderr:\n{}", live.stderr);
            let output = fixture.command().args(["sequence", "seq.yaml", "--yolo", "--dry-run", "--json", $setter]).output().unwrap();
            let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            let rows = envelope["diagnostics"].as_array().unwrap();
            let codes: Vec<&str> = rows.iter().filter(|row| row["severity"] == "error").filter_map(|row| row["code"].as_str()).collect();
            assert_eq!(codes.contains(&"agent/missing"), launched.is_empty(), "{envelope:#}");
            assert!(
                !rows.iter().any(|row| row["message"].as_str().is_some_and(|message| message.starts_with("not checked: provider"))),
                "the prediction deferred the provider: {envelope:#}"
            );
            assert!(launch_recorder::launches(&record).len() == launched.len(), "a dry run launched");
        }
    )+};
}

const ROOT_SETS_AGENT: &str = "kind: sequence\ninitialize:\n  - set: { agent: goose }\nsequence:\n  - name: only\n    prompt: task.md\n";
const PLAIN_SEQUENCE: &str = "kind: sequence\nsequence:\n  - name: only\n    prompt: task.md\n";
const TASK_SETS_AGENT: &str = "---\ninitialize:\n  - set: { agent: goose }\n---\nToken TASK.\n";

setter_over_a_runtime_agent! {
    empty_hint_setter_list_over_a_root_initialize_agent: "agent=[]", ROOT_SETS_AGENT, "Token TASK.\n" => &[];
    empty_hint_setter_list_over_a_task_initialize_agent: "agent=[]", PLAIN_SEQUENCE, TASK_SETS_AGENT => &[];
    empty_hint_setter_null_over_a_root_initialize_agent: "agent=null", ROOT_SETS_AGENT, "Token TASK.\n" => &[];
    empty_hint_setter_null_over_a_task_initialize_agent: "agent=null", PLAIN_SEQUENCE, TASK_SETS_AGENT => &[];
    nonempty_hint_setter_over_a_root_initialize_agent: "agent=claude", ROOT_SETS_AGENT, "Token TASK.\n" => &["claude"];
}
