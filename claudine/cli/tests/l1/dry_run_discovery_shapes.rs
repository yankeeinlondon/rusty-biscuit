//! A real run's approval discovery refuses a directive whose target reads a
//! value that discovery does not evaluate the way the composition does: a
//! document's own frontmatter `topic: "{{ has_alias('zz') }}"` (a shell
//! probe discovery answers `false`) read by `::file ./{{ topic }}.md`. The
//! refusal depends on the document's shape, never on the value, so the dry
//! run reports it as the run's error (`shell/malformed`, "dynamic command
//! shape") on every route: `compose`, `inline-compose`, a sequence's root
//! body, and a `prompt:` task. A literal `topic` is the static control both
//! runs pass. A value the caller supplies (a task's `with:`) is data for
//! discovery, so the shape is known and only the value waits: both runs
//! accept the shape, and the dry run leaves the inclusion `not checked`.
//!
//! The real runs use the compiled `claudine-fake-goose`, which appends one
//! line per launch to `PROVIDER_MARKER`.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const SHAPE: &str = "shell/malformed";
const NOT_CHECKED: &str = "dm.check.not_checked";
const PROBE: &str = "{{ has_alias('zz') }}";

fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    // Whatever the probe answers, the file it names exists.
    for name in ["zz.md", "true.md", "false.md"] {
        fs::write(fixture.cwd().join(name), "Included.\n").unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

fn launches(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count())
}

/// The fixture's command with no `SHELL`, so `has_alias` answers `false`
/// without starting a login shell (on Windows its `pwsh`/`powershell`
/// fallback finds neither on the fixture's `PATH`). The refusal is the
/// shape's and either answer names an existing file, so the inherited shell
/// only cost time: the two tests whose real run evaluates the probe took
/// 10-13 s on native Windows with it, 3 s without.
fn command_for(fixture: &CliProcessFixture) -> assert_cmd::Command {
    let mut command = fixture.command();
    command.env("PROVIDER_MARKER", marker(fixture)).env_remove("SHELL");
    command
}

/// The exit code and `(code, severity, message)` rows of a `--json` dry run.
fn dry_run(fixture: &CliProcessFixture, command: &[&str]) -> (Option<i32>, Vec<(String, String, String)>) {
    let output = command_for(fixture)
        .args(command)
        .args(["--dry-run", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(launches(fixture), 0, "a dry run launched a provider");
    let rows = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let text = |key: &str| row[key].as_str().unwrap_or_default().to_string();
            let reason = if row["code"] == SHAPE {
                assert!(row["detail"]["command"].is_string(), "{row:#}");
                // A shell probe's refusal names the value it reads as
                // `dependency`, a frontmatter `$( … )`'s the key as `name`.
                let operand = if row["detail"]["reason"] == "unevaluated_dependency_shape" { "dependency" } else {
                    assert_eq!(row["detail"]["reason"], "dynamic_command_shape", "{row:#}");
                    "name"
                };
                row["detail"][operand].as_str().unwrap().to_string()
            } else { text("message") };
            (text("code"), text("severity"), reason)
        })
        .collect();
    (output.status.code(), rows)
}

fn real_run(fixture: &CliProcessFixture, command: &[&str]) -> (Option<i32>, String) {
    let output = command_for(fixture).args(command).output().unwrap();
    (output.status.code(), strip_ansi(&String::from_utf8_lossy(&output.stderr)))
}

/// What the dry run concludes.
enum Dry {
    /// Exit 2 with the one error row the discovery refusal is.
    Refused,
    /// Exit 0 with no error, and the construct `not checked: <check>`.
    Unchecked(&'static str),
    /// Exit 0 with no row at all.
    Proven,
}

fn assert_paired(name: &str, files: &[(&str, String)], command: &[&str], dry: Dry, real: i32, launched: usize) {
    assert_paired_approving(name, files, command, dry, real, launched, None);
}

/// [`assert_paired`] with `rules` as the user's `permissions.shell-commands`.
fn assert_paired_approving(
    name: &str,
    files: &[(&str, String)],
    command: &[&str],
    dry: Dry,
    real: i32,
    launched: usize,
    rules: Option<&str>,
) {
    let fixture = staged(name, files);
    if let Some(rules) = rules {
        crate::common::write_shell_permissions(fixture.home(), rules);
    }
    let (code, rows) = dry_run(&fixture, command);
    let errors: Vec<&(String, String, String)> = rows.iter().filter(|(_, severity, _)| severity == "error").collect();
    match dry {
        Dry::Refused => {
            assert_eq!(code, Some(2), "{rows:#?}");
            assert_eq!(errors.len(), 1, "{rows:#?}");
            assert_eq!(errors[0].0, SHAPE, "{rows:#?}");
            // The value the command's shape depends on.
            assert!(errors[0].2.contains("topic"), "{rows:#?}");
        }
        Dry::Unchecked(check) => {
            assert_eq!(code, Some(0), "{rows:#?}");
            assert!(errors.is_empty(), "{rows:#?}");
            assert!(
                rows.iter().any(|(code, _, message)| code == NOT_CHECKED && message.starts_with(&format!("not checked: {check}"))),
                "{rows:#?}"
            );
        }
        Dry::Proven => {
            assert_eq!(code, Some(0), "{rows:#?}");
            assert!(rows.iter().all(|(code, _, _)| code != NOT_CHECKED) && errors.is_empty(), "{rows:#?}");
        }
    }
    let (code, stderr) = real_run(&fixture, command);
    assert_eq!(code, Some(real), "{stderr}");
    assert_eq!(launches(&fixture), launched, "{stderr}");
    if matches!(dry, Dry::Refused) {
        assert!(stderr.contains("Shell Command Shape Is Not Known Before the Run"), "{stderr}");
    }
}

fn compose_doc(topic: &str) -> Vec<(&'static str, String)> {
    vec![("doc.md", format!("---\nagent: goose\ntopic: \"{topic}\"\n---\nHi\n\n::file ./{{{{ topic }}}}.md\n"))]
}

fn inline_doc(topic: &str) -> Vec<(&'static str, String)> {
    vec![("doc.md", format!("---\nagent: goose\ntopic: \"{topic}\"\nprompt: |\n  Hi\n\n  ::file ./{{{{ topic }}}}.md\n---\n"))]
}

fn root_body(topic: &str) -> Vec<(&'static str, String)> {
    vec![(
        "seq.md",
        format!("---\nagent: goose\ntopic: \"{topic}\"\nsequence:\n  - name: body\n---\nHi\n\n::file ./{{{{ topic }}}}.md\n"),
    )]
}

fn prompt_task(topic: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: task\n    prompt: task.md\n".to_string()),
        ("task.md", format!("---\ntopic: \"{topic}\"\n---\nHi\n\n::file ./{{{{ topic }}}}.md\n")),
    ]
}

#[test]
fn a_compose_target_reading_its_own_shell_probe_value_is_the_discovery_refusal() {
    assert_paired("shape-compose", &compose_doc(PROBE), &["compose", "doc.md"], Dry::Refused, 1, 0);
}

#[test]
fn a_compose_target_reading_a_literal_composes() {
    assert_paired("shape-compose-literal", &compose_doc("zz"), &["compose", "doc.md"], Dry::Proven, 0, 1);
}

/// The inline run delivers its `prompt:` as the body it walks; the stub
/// writes no artifact, so the real run fails after the launch, at its
/// artifact check, which the dry run does not judge.
#[test]
fn an_inline_target_reading_its_own_shell_probe_value_is_the_discovery_refusal() {
    assert_paired("shape-inline", &inline_doc(PROBE), &["inline-compose", "doc.md"], Dry::Refused, 1, 0);
}

#[test]
fn an_inline_target_reading_a_literal_launches() {
    assert_paired("shape-inline-literal", &inline_doc("zz"), &["inline-compose", "doc.md"], Dry::Proven, 1, 1);
}

#[test]
fn a_root_body_target_reading_the_roots_shell_probe_value_is_the_discovery_refusal() {
    assert_paired("shape-root-body", &root_body(PROBE), &["sequence", "seq.md"], Dry::Refused, 1, 0);
}

#[test]
fn a_root_body_target_reading_a_literal_composes() {
    assert_paired("shape-root-body-literal", &root_body("zz"), &["sequence", "seq.md"], Dry::Proven, 0, 1);
}

#[test]
fn a_prompt_task_target_reading_its_own_shell_probe_value_is_the_discovery_refusal() {
    assert_paired("shape-prompt-task", &prompt_task(PROBE), &["sequence", "seq.yaml"], Dry::Refused, 1, 0);
}

#[test]
fn a_prompt_task_target_reading_a_literal_composes() {
    assert_paired("shape-prompt-task-literal", &prompt_task("zz"), &["sequence", "seq.yaml"], Dry::Proven, 0, 1);
}

/// The same probe in the task's `with:` reaches the prompt as data, which
/// discovery observes: the shape is known, the value is not until the task
/// runs. The real run evaluates the probe and includes the file it names.
#[test]
fn a_prompt_task_target_reading_a_with_probe_value_is_not_checked() {
    let files = vec![
        (
            "seq.yaml",
            format!("kind: sequence\nagent: goose\nsequence:\n  - name: task\n    prompt: task.md\n    with:\n      topic: \"{PROBE}\"\n"),
        ),
        ("task.md", "---\n$schema:\n  topic: string(required)\n---\nHi\n\n::file ./{{ topic }}.md\n".to_string()),
    ];
    assert_paired("shape-prompt-task-with", &files, &["sequence", "seq.yaml"], Dry::Unchecked("transclusion"), 0, 1);
}

/// R7-F3.S5: a frontmatter `$( … )` the passive preview leaves as written
/// decides a `::shell` command's shape too. A `prompt:` task's approval
/// discovery refuses it before any task runs; the dry run's blacklist walk
/// of the same commands meets that refusal, which is its row (it was once
/// swallowed there). A literal value is the control both runs pass.
fn prompt_task_command(topic: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: task\n    prompt: task.md\n".to_string()),
        ("task.md", format!("---\ntopic: \"{topic}\"\n---\nHi\n\n::shell {PRINT_ARGUMENT} {{{{ topic }}}}\n")),
    ]
}

/// A program on the fixture `PATH` of every OS that takes the value as its
/// argument and exits 0: Windows has no `echo` executable (it is a `cmd`
/// builtin), and `where` succeeds for a program that exists.
const PRINT_ARGUMENT: &str = if cfg!(windows) { "where" } else { "echo" };

#[test]
fn a_prompt_task_command_reading_its_own_shell_expansion_is_the_discovery_refusal() {
    assert_paired("shape-prompt-task-shell", &prompt_task_command("$(echo zz)"), &["sequence", "seq.yaml", "--yolo"], Dry::Refused, 1, 0);
}

#[test]
fn a_prompt_task_command_reading_a_literal_runs() {
    assert_paired_approving(
        "shape-prompt-task-shell-literal",
        &prompt_task_command("hostname"),
        &["sequence", "seq.yaml", "--yolo"],
        Dry::Unchecked("`::shell` directive"),
        0,
        1,
        Some(&format!("prefix {PRINT_ARGUMENT}\n")),
    );
}

const SECTION_SHAPE: &str = "transclude/not-ready";
const SECTION_COMMAND: &str = "$(echo ./zz.md)";

fn assert_section_dependency(
    name: &str,
    files: &[(&str, String)],
    args: &[&str],
    key: &str,
    source_file: &str,
    expected_line: Option<u64>,
    task: bool,
    missing_sibling: bool,
) {
    let fixture = staged(name, files);
    let output = command_for(&fixture).args(args).args(["--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    let rows = report["diagnostics"].as_array().unwrap();
    assert_eq!(output.status.code(), Some(2), "{report:#?}");
    assert_eq!(launches(&fixture), 0);
    let pending: Vec<_> = rows.iter().filter(|row| row["code"] == SECTION_SHAPE).collect();
    let [row] = pending.as_slice() else { panic!("{rows:#?}") };
    assert_eq!(row["severity"], "error", "{rows:#?}");
    assert_eq!(row["detail"]["reason"], "pending_section_target", "{row:#?}");
    assert_eq!(row["detail"]["property"], key, "{row:#?}");
    let message = row["message"].as_str().unwrap();
    assert!(message.contains(&format!("`{key}:`")) && message.contains("static file reference"), "{row:#?}");
    assert!(row["location"]["file"].as_str().unwrap().ends_with(source_file), "{row:#?}");
    assert_eq!(row["location"]["line"].as_u64(), expected_line, "{row:#?}");
    if task {
        assert!(row["trail"].as_array().is_some_and(|trail| trail.iter().any(|frame| frame["frame"] == "task")), "{row:#?}");
    }
    assert!(rows.iter().any(|row| {
        row["code"] == NOT_CHECKED && row["message"].as_str().unwrap().starts_with("not checked: transclusion")
    }), "{rows:#?}");
    let missing: Vec<_> = rows.iter().filter(|row| row["code"] == "transclude/missing-file").collect();
    assert_eq!(missing.len(), usize::from(missing_sibling), "{rows:#?}");
    if let Some(row) = missing.first() {
        assert_eq!(row["detail"]["reference"], "./missing.md", "{row:#?}");
    }
    let (code, stderr) = real_run(&fixture, args);
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(launches(&fixture), 0, "{stderr}");
    assert!(stderr.contains("before approval"), "{stderr}");
    assert!(stderr.contains("static file reference"), "{stderr}");
    assert!(!stderr.contains("File not found: $("), "{stderr}");
}

#[test]
fn pending_section_chained_prologue_keeps_its_authored_source() {
    assert_section_dependency(
        "pending-section-chained",
        &[("doc.md", format!("---\nagent: goose\nprologue: '{SECTION_COMMAND}'\n---\nVisible.\n"))],
        &["compose", "doc.md"], "prologue", "doc.md", Some(3), false, false,
    );
}

#[test]
fn pending_section_chained_keeps_an_independent_literal_missing_epilogue() {
    assert_section_dependency(
        "pending-section-independent",
        &[("doc.md", format!("---\nagent: goose\nprologue: '{SECTION_COMMAND}'\nepilogue: ./missing.md\n---\nVisible.\n"))],
        &["compose", "doc.md"], "prologue", "doc.md", Some(3), false, true,
    );
}

#[test]
fn pending_section_inline_epilogue_reads_another_key() {
    assert_section_dependency(
        "pending-section-inline",
        &[("doc.md", format!("---\nagent: goose\npath: '{SECTION_COMMAND}'\nepilogue: '{{{{ path }}}}'\nprompt: Visible.\n---\n"))],
        &["inline-compose", "doc.md"], "epilogue", "doc.md", Some(4), false, false,
    );
}

#[test]
fn pending_section_uses_a_caller_supplied_command() {
    assert_section_dependency(
        "pending-section-setter",
        &[("doc.md", "---\nagent: goose\nprologue: '{{ path }}'\n---\nVisible.\n".into())],
        &["compose", "doc.md", "path=$(echo ./zz.md)"], "prologue", "doc.md", Some(3), false, false,
    );
}

#[test]
fn pending_section_chained_task_keeps_its_scope() {
    assert_section_dependency(
        "pending-section-sequence-task",
        &[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: task, prompt: ./doc.md}]\n".into()),
            ("doc.md", format!("---\nepilogue: '{SECTION_COMMAND}'\n---\nVisible.\n")),
        ],
        &["sequence", "seq.yaml"], "epilogue", "doc.md", Some(2), true, false,
    );
}

#[test]
fn pending_section_inline_task_keeps_its_scope() {
    assert_section_dependency(
        "pending-section-sequence-inline",
        &[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: task, prompt: ./doc.md}]\n".into()),
            ("doc.md", format!("---\nkind: inline-compose\nprologue: '{SECTION_COMMAND}'\nprompt: Visible.\n---\n")),
        ],
        &["sequence", "seq.yaml"], "prologue", "doc.md", Some(3), true, false,
    );
}

#[test]
fn pending_section_implicit_sequence_body_keeps_the_preflight_stop() {
    assert_section_dependency(
        "pending-section-sequence-body",
        &[("seq.md", format!("---\nagent: goose\nepilogue: '{SECTION_COMMAND}'\nsequence: [{{name: body}}]\n---\nVisible.\n"))],
        &["sequence", "seq.md"], "epilogue", "seq.md", Some(3), false, false,
    );
}

#[test]
fn pending_section_reports_the_child_that_owns_it() {
    assert_section_dependency(
        "pending-section-child",
        &[
            ("doc.md", "---\nagent: goose\n---\nVisible.\n\n::file ./child.md\n".into()),
            ("child.md", format!("---\nprologue: '{SECTION_COMMAND}'\n---\nVisible.\n")),
        ],
        &["compose", "doc.md"], "prologue", "child.md", Some(2), false, false,
    );
}

#[test]
fn pending_section_caller_supplied_value_does_not_name_a_replaced_declaration() {
    assert_section_dependency(
        "pending-section-direct-setter",
        &[("doc.md", "---\nagent: goose\nprologue: ./zz.md\n---\nVisible.\n".into())],
        &["compose", "doc.md", "prologue=$(echo ./zz.md)"], "prologue", "doc.md", None, false, false,
    );
}
