//! Explicit task inputs win over caller setters and lifecycle writes.
//! Dry-run references, shell approval, and live composition use that same
//! value for the occurrence.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, write_shell_permissions};

fn stage(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fixture.install_echo();
    fixture.seed_user_config();
    write_shell_permissions(fixture.home(), "prefix echo");
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fixture
}

fn launches_dir(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("launches")
}

/// The exit code and the error rows of a dry run.
fn dry(fixture: &CliProcessFixture, args: &[&str]) -> (Option<i32>, Vec<Value>) {
    let output = fixture.command().args(args).args(["--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{args:?} {err}: {}", String::from_utf8_lossy(&output.stderr)));
    let errors = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").cloned().collect();
    (output.status.code(), errors)
}

/// The exit code, output words, and launched prompts of a real run.
fn live(fixture: &CliProcessFixture, args: &[&str], plan: &str) -> (Option<i32>, String, Vec<String>) {
    let dir = launches_dir(fixture);
    let _ = fs::remove_dir_all(&dir);
    let output = fixture.command().env("FAKE_DIR", &dir).env("FAKE_PLAN", plan).args(args).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let prompts = (1..).map_while(|n| fs::read_to_string(dir.join(format!("launch-{n}.txt"))).ok()).collect();
    (output.status.code(), words, prompts)
}

/// A clean dry run and one successful launch whose prompt holds `expected`.
fn assert_runs(fixture: &CliProcessFixture, args: &[&str], expected: &str) {
    let (code, errors) = dry(fixture, args);
    assert_eq!(code, Some(0), "{args:?}: {errors:#?}");
    let (code, words, prompts) = live(fixture, args, "");
    assert_eq!(code, Some(0), "{args:?}: {words}");
    let [prompt] = prompts.as_slice() else { panic!("{args:?}: {prompts:?} {words}") };
    assert!(prompt.contains(expected), "{args:?}: {prompt}");
}

fn sequence(with: &str, prompt: &str) -> String {
    format!("kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: {prompt}\n{with}")
}

/// One generated test per case, so each stays within the Level 1 limit.
macro_rules! cases {
    ($check:ident: $($name:ident => ($($argument:expr),+)),+ $(,)?) => {
        $(#[test] fn $name() { $check($($argument),+); })+
    };
}

const PLAIN: &str = "---\nagent: goose\n---\n\nTask body.\n";

fn section_stage(name: &str, section: &str, target: &str) -> CliProcessFixture {
    let root = sequence(&format!("    with:\n      {section}: ./{target}.md\n"), "./p.md");
    stage(name, &[("p.md", PLAIN), ("good.md", "GOOD CONTENT\n"), ("root.yaml", &root)])
}

/// A task's section wins over the caller's valid section text.
fn a_task_section_wins(section: &str, json: bool) {
    let root = sequence(&format!("    with:\n      {section}: The task section.\n"), "./p.md");
    let fixture = stage("task-section-wins", &[("p.md", PLAIN), ("root.yaml", &root)]);
    let setter = format!("{section}=The caller section.");
    let object = format!("{{\"{section}\":\"The caller section.\"}}");
    let args: &[&str] = if json { &["sequence", "root.yaml", "--set", &object] } else { &["sequence", "root.yaml", &setter] };
    assert_runs(&fixture, args, "The task section.");
}

cases!(a_task_section_wins:
    a_prologue_with_shadows_the_setter_target => ("prologue", false),
    an_epilogue_with_shadows_the_setter_target => ("epilogue", false),
    a_prologue_with_shadows_the_set_object_target => ("prologue", true),
);

/// A missing target refuses the dry run and the real run before any launch,
/// naming whichever value won.
fn the_winning_missing_target_refuses(section: &str, with_target: &str, setter: Option<&str>, supplier: &str) {
    let fixture = section_stage("setter-section-refused", section, with_target);
    let setter = setter.map(|target| format!("{section}={target}"));
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(setter.as_deref());
    let (code, errors) = dry(&fixture, &args);
    assert_eq!(code, Some(2), "{errors:#?}");
    assert!(!errors.is_empty(), "{args:?}");
    let key = supplier.trim_start_matches("with.");
    assert!(errors.iter().all(|row| row["detail"]["supplier"] == "with" && row["detail"]["supplier_key"] == key), "{errors:#?}");
    let (code, words, prompts) = live(&fixture, &args, "");
    assert!(code != Some(0) && prompts.is_empty() && words.contains(supplier), "{words}");
}

cases!(the_winning_missing_target_refuses:
    a_with_target_without_a_setter_refuses => ("prologue", "absent", None, "with.prologue"),
    a_missing_with_target_shadows_a_present_setter => ("epilogue", "absent", Some("The caller section."), "with.epilogue"),
);

const FILE_BODY: &str = "---\nagent: goose\n---\n\n::file {{ target }}\n";

/// A body inclusion reads the explicit input in each kind of task container,
/// including when the input becomes known at the task's turn.
fn a_task_input_decides_a_body_reference(root: &str) {
    let task = "kind: task\nname: tf\nprompt: ./t.md\nwith:\n  target: ./good.md\n";
    let fixture = stage(
        "setter-body-reference",
        &[("t.md", FILE_BODY), ("good.md", "GOOD CONTENT\n"), ("root.yaml", root), ("task.yaml", task)],
    );
    assert_runs(&fixture, &["sequence", "root.yaml", "target=./absent.md"], "GOOD CONTENT");
}

cases!(a_task_input_decides_a_body_reference:
    a_step_with_shadows_the_setter => ("kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./t.md\n    with:\n      target: ./good.md\n"),
    a_late_with_shadows_the_setter => ("kind: sequence\nagent: goose\nsequence:\n  - name: zero\n    shell: echo ./good.md\n  - name: one\n    prompt: ./t.md\n    with:\n      target: \"{{ last(seq.outputs) }}\"\n"),
    a_group_leg_with_shadows_the_setter => ("kind: sequence\nagent: goose\nsequence:\n  - name: grp\n    group:\n      name: g\n      tasks:\n        - name: leg\n          prompt: ./t.md\n          with:\n            target: ./good.md\n"),
    a_nested_with_shadows_the_setter => ("kind: sequence\nagent: goose\nsequence:\n  - name: nest\n    sequence:\n      - name: inner\n        prompt: ./t.md\n        with:\n          target: ./good.md\n"),
    a_task_file_with_shadows_the_setter => ("kind: sequence\nagent: goose\nsequence:\n  - name: tf\n    task: ./task.yaml\n"),
);

const SHELL_BODY: &str = "---\nagent: goose\nword: authored\n---\n\n::shell echo {{ word }}\n";
const TASKED: &str = "    with:\n      word: tasked\n";

/// Pre-flight approves the command the effective value makes, so the task's
/// membership check admits it at its turn.
fn preflight_approves_the_effective_command(prompt: &str, with: &str, extra: &[&str], expected: &str) {
    let root = sequence(with, "./body.md");
    let fixture = stage("setter-preflight-approval", &[("body.md", prompt), ("root.yaml", &root)]);
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(extra);
    assert_runs(&fixture, &args, expected);
}

cases!(preflight_approves_the_effective_command:
    an_authored_value_is_approved => (SHELL_BODY, "", &[], "authored"),
    a_with_value_is_approved => (SHELL_BODY, TASKED, &[], "tasked"),
    a_setter_value_is_approved => (SHELL_BODY, "", &["word=caller"], "caller"),
    a_with_over_a_setter_is_approved => (SHELL_BODY, TASKED, &["word=caller"], "tasked"),
    a_with_over_a_set_object_is_approved => (SHELL_BODY, TASKED, &["--set", "{\"word\":\"caller\"}"], "tasked"),
);

/// An inline document's command comes from the `prompt` it composes with.
#[test]
fn an_explicit_inline_prompt_command_is_approved() {
    let inline = "---\nagent: goose\nword: authored\nprompt: Unused.\n---\n";
    let root = sequence("    with:\n      prompt: \"::shell echo from-tasked\"\n", "./inline.md");
    let fixture = stage("setter-preflight-inline", &[("inline.md", inline), ("root.yaml", &root)]);
    // The fake agent writes no body, so the run fails after its one launch.
    let (_, words, prompts) = live(&fixture, &["sequence", "root.yaml", "word=caller", "prompt=::shell echo from-{{ word }}"], "");
    let [prompt] = prompts.as_slice() else { panic!("{prompts:?} {words}") };
    assert!(prompt.contains("from-tasked") && !prompt.contains("from-caller"), "{prompt}");
}

fn approval_uses_the_effective_initialize_or_task_value(explicit: &str, expected: &str) {
    let root = format!("kind: sequence\nagent: goose\ninitialize:\n  - set: {{ word: initialized }}\nsequence:\n  - name: one\n    prompt: ./body.md\n{explicit}");
    let fixture = stage("setter-preflight-initialize", &[("body.md", SHELL_BODY), ("root.yaml", &root)]);
    assert_runs(&fixture, &["sequence", "root.yaml", "word=caller"], expected);
}

cases!(approval_uses_the_effective_initialize_or_task_value:
    an_initialize_write_is_approved_over_the_setter => ("", "initialized"),
    a_with_value_is_approved_over_an_initialize_write => (TASKED, "tasked"),
);

#[test]
fn a_lifecycle_command_is_approved_with_the_explicit_task_value() {
    let event = "---\nagent: goose\nword: authored\nstart:\n  - shell: echo event-{{ word }}\n---\n\nTask body.\n";
    let root = sequence(TASKED, "./event.md");
    let fixture = stage("setter-preflight-event", &[("event.md", event), ("root.yaml", &root)]);
    let (code, words, prompts) = live(&fixture, &["sequence", "root.yaml", "word=caller"], "");
    assert_eq!((code, prompts.len()), (Some(0), 1), "{words}");
    assert!(words.contains("event-tasked") && !words.contains("event-caller"), "{words}");
}

/// A retried root approves against the values its first attempt approved
/// under, so the closed approval still covers the same commands.
#[test]
fn a_retried_root_keeps_its_approval_of_caller_valued_commands() {
    let root = "kind: sequence\nagent: goose\ninitialize:\n  - set: { other: initialized }\nfailure:\n  - retry: { max_attempts: 1 }\nsequence:\n  - name: one\n    prompt: ./body.md\n";
    let fixture = stage("setter-preflight-retry", &[("body.md", SHELL_BODY), ("root.yaml", root)]);
    let (code, words, prompts) = live(&fixture, &["sequence", "root.yaml", "word=caller"], "fail,ok");
    assert_eq!((code, prompts.len()), (Some(0), 2), "{words}");
    assert!(prompts.iter().all(|prompt| prompt.contains("caller")), "{prompts:?}");
}

const EVENT_PROGRAM: &str = "---\nagent: goose\nstart:\n  - shell: \"{{ runner }} --version\"\n---\n\nTask body.\n";

/// The built-in blacklist judges the command the effective value makes.
#[test]
fn the_blacklist_ignores_a_shadowed_setter_value() {
    let root = sequence("    with:\n      runner: echo\n", "./event.md");
    let fixture = stage("setter-blacklist-replaced", &[("event.md", EVENT_PROGRAM), ("root.yaml", &root)]);
    assert_runs(&fixture, &["sequence", "root.yaml", "runner=mkfs"], "Task body.");
}

#[test]
fn the_blacklist_refuses_the_explicit_value() {
    let root = sequence("    with:\n      runner: mkfs\n", "./event.md");
    let fixture = stage("setter-blacklist-explicit", &[("event.md", EVENT_PROGRAM), ("root.yaml", &root)]);
    let args = ["sequence", "root.yaml", "runner=echo"];
    let (code, errors) = dry(&fixture, &args);
    assert_eq!(code, Some(2), "{errors:#?}");
    assert!(errors.iter().any(|row| row["code"] == "shell/not-approved/rejected" && row["detail"]["reason"] == "blacklisted"), "{errors:#?}");
    let (code, words, prompts) = live(&fixture, &args, "");
    assert!(code != Some(0) && prompts.is_empty() && words.contains("(shell/not-approved/rejected)") && words.contains("`mkfs --version` is on the built-in list of dangerous"), "{words}");
}
