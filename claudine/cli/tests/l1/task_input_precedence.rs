//! An invocation setter (`key=value`, `--set`) outranks a task's `with:`, and
//! a task's `with:` decides the input when no setter names the key. Dry-run
//! references, shell approval, the blacklist, and live composition all use
//! that one winning value for the occurrence.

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

/// A clean dry run and one successful launch whose prompt holds `expected`
/// and not `rejected`, the value that lost.
fn assert_runs(fixture: &CliProcessFixture, args: &[&str], expected: &str, rejected: &str) {
    let (code, errors) = dry(fixture, args);
    assert_eq!(code, Some(0), "{args:?}: {errors:#?}");
    let (code, words, prompts) = live(fixture, args, "");
    assert_eq!(code, Some(0), "{args:?}: {words}");
    let [prompt] = prompts.as_slice() else { panic!("{args:?}: {prompts:?} {words}") };
    assert!(prompt.contains(expected) && !prompt.contains(rejected), "{args:?}: {prompt}");
}

/// A dry run and a real run that both refuse before any launch. Returns the
/// dry run's error rows and the real run's output words.
fn assert_refuses(fixture: &CliProcessFixture, args: &[&str]) -> (Vec<Value>, String) {
    let (code, errors) = dry(fixture, args);
    assert_eq!(code, Some(2), "{args:?}: {errors:#?}");
    assert!(!errors.is_empty(), "{args:?}");
    let (code, words, prompts) = live(fixture, args, "");
    assert!(code != Some(0) && prompts.is_empty(), "{args:?}: {prompts:?} {words}");
    (errors, words)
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

/// How a case names the key on the command line, if it does.
#[derive(Clone, Copy)]
enum Setter {
    None,
    Inline,
    Object,
}

fn section_stage(name: &str, section: &str, target: &str) -> CliProcessFixture {
    let root = sequence(&format!("    with:\n      {section}: ./{target}.md\n"), "./p.md");
    stage(name, &[("p.md", PLAIN), ("good.md", "GOOD CONTENT\n"), ("root.yaml", &root)])
}

/// The caller's section text replaces the task's, and the task's is composed
/// when the caller names none.
fn the_winning_section_is_composed(section: &str, setter: Setter) {
    let root = sequence(&format!("    with:\n      {section}: The task section.\n"), "./p.md");
    let fixture = stage("task-section-wins", &[("p.md", PLAIN), ("root.yaml", &root)]);
    let inline = format!("{section}=The caller section.");
    let object = format!("{{\"{section}\":\"The caller section.\"}}");
    let (args, expected, rejected): (&[&str], _, _) = match setter {
        Setter::None => (&["sequence", "root.yaml"], "The task section.", "The caller section."),
        Setter::Inline => (&["sequence", "root.yaml", &inline], "The caller section.", "The task section."),
        Setter::Object => (&["sequence", "root.yaml", "--set", &object], "The caller section.", "The task section."),
    };
    assert_runs(&fixture, args, expected, rejected);
}

cases!(the_winning_section_is_composed:
    a_prologue_setter_outranks_the_with => ("prologue", Setter::Inline),
    an_epilogue_setter_outranks_the_with => ("epilogue", Setter::Inline),
    a_prologue_set_object_outranks_the_with => ("prologue", Setter::Object),
    a_prologue_with_is_composed_without_a_setter => ("prologue", Setter::None),
    an_epilogue_with_is_composed_without_a_setter => ("epilogue", Setter::None),
);

/// A missing target refuses the dry run and the real run before any launch,
/// naming whichever value won as its supplier.
fn the_winning_missing_target_refuses(section: &str, with_target: &str, setter: Option<&str>, named: &str) {
    let fixture = section_stage("setter-section-refused", section, with_target);
    let setter = setter.map(|target| format!("{section}={target}"));
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(setter.as_deref());
    let (errors, words) = assert_refuses(&fixture, &args);
    let names_the_winner = |row: &Value| match &setter {
        Some(argument) => row["detail"]["supplier"] == "setter" && row["detail"]["setter_argument"] == argument.as_str(),
        None => row["detail"]["supplier"] == "with" && row["detail"]["supplier_key"] == section,
    };
    assert!(errors.iter().all(names_the_winner), "{errors:#?}");
    assert!(words.contains(named), "{words}");
}

cases!(the_winning_missing_target_refuses:
    a_with_target_without_a_setter_refuses => ("prologue", "absent", None, "with.prologue"),
    a_missing_setter_target_outranks_a_present_with => ("epilogue", "good", Some("./absent.md"), "epilogue=./absent.md"),
);

/// A setter's section text is composed in place of the task's missing target,
/// which is then never read.
#[test]
fn a_present_setter_outranks_a_missing_with_target() {
    let fixture = section_stage("setter-section-replaces", "epilogue", "absent");
    assert_runs(&fixture, &["sequence", "root.yaml", "epilogue=The caller section."], "The caller section.", "absent.md");
}

const FILE_BODY: &str = "---\nagent: goose\n---\n\n::file {{ target }}\n";

const STEP: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./t.md\n    with:\n      target: ./WITH.md\n";
const LATE: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: zero\n    shell: echo ./WITH.md\n  - name: one\n    prompt: ./t.md\n    with:\n      target: \"{{ last(seq.outputs) }}\"\n";
const GROUP_LEG: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: grp\n    group:\n      name: g\n      tasks:\n        - name: leg\n          prompt: ./t.md\n          with:\n            target: ./WITH.md\n";
const NESTED: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: nest\n    sequence:\n      - name: inner\n        prompt: ./t.md\n        with:\n          target: ./WITH.md\n";
const TASK_FILE: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: tf\n    task: ./task.yaml\n";

/// A body inclusion reads the setter's target in each kind of task container,
/// and the task's `with:` target only when no setter names it. `WITH` in a
/// root stands for the target the task's `with:` supplies, including one that
/// becomes known at the task's turn.
fn the_winning_input_decides_a_body_reference(root: &str, with_target: &str, setter: Option<&str>) {
    let task = "kind: task\nname: tf\nprompt: ./t.md\nwith:\n  target: ./WITH.md\n".replace("WITH", with_target);
    let root = root.replace("WITH", with_target);
    let fixture = stage(
        "setter-body-reference",
        &[("t.md", FILE_BODY), ("good.md", "GOOD CONTENT\n"), ("root.yaml", &root), ("task.yaml", &task)],
    );
    let setter = setter.map(|target| format!("target=./{target}.md"));
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(setter.as_deref());
    if setter.as_deref().unwrap_or(with_target).contains("absent") {
        let (errors, words) = assert_refuses(&fixture, &args);
        assert!(errors.iter().any(|row| row["code"] == "transclude/missing-file"), "{errors:#?}");
        assert!(words.contains("absent.md"), "{words}");
    } else {
        assert_runs(&fixture, &args, "GOOD CONTENT", "absent.md");
    }
}

cases!(the_winning_input_decides_a_body_reference:
    a_missing_setter_target_outranks_a_step_with => (STEP, "good", Some("absent")),
    a_missing_setter_target_outranks_a_late_with => (LATE, "good", Some("absent")),
    a_missing_setter_target_outranks_a_group_leg_with => (GROUP_LEG, "good", Some("absent")),
    a_missing_setter_target_outranks_a_nested_with => (NESTED, "good", Some("absent")),
    a_missing_setter_target_outranks_a_task_file_with => (TASK_FILE, "good", Some("absent")),
    a_present_setter_target_outranks_a_missing_step_with => (STEP, "absent", Some("good")),
    a_present_setter_target_outranks_a_missing_late_with => (LATE, "absent", Some("good")),
    a_present_setter_target_outranks_a_missing_group_leg_with => (GROUP_LEG, "absent", Some("good")),
    a_present_setter_target_outranks_a_missing_nested_with => (NESTED, "absent", Some("good")),
    a_present_setter_target_outranks_a_missing_task_file_with => (TASK_FILE, "absent", Some("good")),
    a_step_with_decides_without_a_setter => (STEP, "good", None),
    a_late_with_decides_without_a_setter => (LATE, "good", None),
    a_group_leg_with_decides_without_a_setter => (GROUP_LEG, "good", None),
    a_nested_with_decides_without_a_setter => (NESTED, "good", None),
    a_task_file_with_decides_without_a_setter => (TASK_FILE, "good", None),
);

const SHELL_BODY: &str = "---\nagent: goose\nword: authored\n---\n\n::shell echo {{ word }}\n";
const TASKED: &str = "    with:\n      word: tasked\n";
/// Every value a case could have composed instead of the one it expects.
const WORDS: [&str; 4] = ["authored", "tasked", "caller", "initialized"];

fn assert_runs_with_word(fixture: &CliProcessFixture, args: &[&str], expected: &str) {
    let (code, errors) = dry(fixture, args);
    assert_eq!(code, Some(0), "{args:?}: {errors:#?}");
    let (code, words, prompts) = live(fixture, args, "");
    assert_eq!(code, Some(0), "{args:?}: {words}");
    let [prompt] = prompts.as_slice() else { panic!("{args:?}: {prompts:?} {words}") };
    let composed: Vec<_> = WORDS.iter().filter(|word| prompt.contains(**word)).collect();
    assert_eq!(composed, [&expected], "{args:?}: {prompt}");
}

/// Pre-flight approves the command the effective value makes, so the task's
/// membership check admits it at its turn.
fn preflight_approves_the_effective_command(prompt: &str, with: &str, extra: &[&str], expected: &str) {
    let root = sequence(with, "./body.md");
    let fixture = stage("setter-preflight-approval", &[("body.md", prompt), ("root.yaml", &root)]);
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(extra);
    assert_runs_with_word(&fixture, &args, expected);
}

cases!(preflight_approves_the_effective_command:
    an_authored_value_is_approved => (SHELL_BODY, "", &[], "authored"),
    a_with_value_is_approved => (SHELL_BODY, TASKED, &[], "tasked"),
    a_setter_value_is_approved => (SHELL_BODY, "", &["word=caller"], "caller"),
    a_setter_over_a_with_is_approved => (SHELL_BODY, TASKED, &["word=caller"], "caller"),
    a_set_object_over_a_with_is_approved => (SHELL_BODY, TASKED, &["--set", "{\"word\":\"caller\"}"], "caller"),
);

/// An inline document's command comes from the `prompt` it composes with: the
/// setter's when one names `prompt`, else the task's.
fn the_winning_inline_prompt_command_is_approved(extra: &[&str], expected: &str, rejected: &str) {
    let inline = "---\nagent: goose\nword: authored\nprompt: Unused.\n---\n";
    let root = sequence("    with:\n      prompt: \"::shell echo from-tasked\"\n", "./inline.md");
    let fixture = stage("setter-preflight-inline", &[("inline.md", inline), ("root.yaml", &root)]);
    let mut args = vec!["sequence", "root.yaml", "word=caller"];
    args.extend(extra);
    // The fake agent writes no body, so the run fails after its one launch.
    let (_, words, prompts) = live(&fixture, &args, "");
    let [prompt] = prompts.as_slice() else { panic!("{prompts:?} {words}") };
    assert!(prompt.contains(expected) && !prompt.contains(rejected), "{prompt}");
}

cases!(the_winning_inline_prompt_command_is_approved:
    a_setter_inline_prompt_command_is_approved_over_the_with => (&["prompt=::shell echo from-{{ word }}"], "from-caller", "from-tasked"),
    a_with_inline_prompt_command_is_approved_without_a_prompt_setter => (&[], "from-tasked", "from-caller"),
);

/// The root's own `initialize` write is its live state: a task's document
/// keeps its authored value over it, a task's `with:` outranks both, and the
/// setter still outranks them all in the task's document.
fn approval_uses_the_effective_value_under_an_initialize_write(explicit: &str, extra: &[&str], expected: &str) {
    let root = format!("kind: sequence\nagent: goose\ninitialize:\n  - set: {{ word: initialized }}\nsequence:\n  - name: one\n    prompt: ./body.md\n{explicit}");
    let fixture = stage("setter-preflight-initialize", &[("body.md", SHELL_BODY), ("root.yaml", &root)]);
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(extra);
    assert_runs_with_word(&fixture, &args, expected);
}

cases!(approval_uses_the_effective_value_under_an_initialize_write:
    an_authored_value_is_approved_over_an_initialize_write => ("", &[], "authored"),
    a_with_value_is_approved_over_an_initialize_write => (TASKED, &[], "tasked"),
    a_setter_is_approved_over_an_initialize_write => ("", &["word=caller"], "caller"),
    a_setter_is_approved_over_a_with_and_an_initialize_write => (TASKED, &["word=caller"], "caller"),
);

fn a_lifecycle_command_is_approved_with_the_winning_value(extra: &[&str], expected: &str) {
    let event = "---\nagent: goose\nword: authored\nstart:\n  - shell: echo event-{{ word }}\n---\n\nTask body.\n";
    let root = sequence(TASKED, "./event.md");
    let fixture = stage("setter-preflight-event", &[("event.md", event), ("root.yaml", &root)]);
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(extra);
    let (code, words, prompts) = live(&fixture, &args, "");
    assert_eq!((code, prompts.len()), (Some(0), 1), "{words}");
    let ran: Vec<_> = WORDS.iter().filter(|word| words.contains(&format!("event-{word}"))).collect();
    assert_eq!(ran, [&expected], "{words}");
}

cases!(a_lifecycle_command_is_approved_with_the_winning_value:
    a_lifecycle_command_is_approved_with_the_setter_over_the_with => (&["word=caller"], "caller"),
    a_lifecycle_command_is_approved_with_the_with_value_without_a_setter => (&[], "tasked"),
);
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

/// The built-in blacklist judges the command the winning value makes.
fn the_blacklist_judges_the_winning_runner(with: &str, setter: Option<&str>) {
    let root = sequence(&format!("    with:\n      runner: {with}\n"), "./event.md");
    let fixture = stage("setter-blacklist", &[("event.md", EVENT_PROGRAM), ("root.yaml", &root)]);
    let mut args = vec!["sequence", "root.yaml"];
    args.extend(setter);
    if setter.unwrap_or(with).contains("mkfs") {
        let (errors, words) = assert_refuses(&fixture, &args);
        assert!(errors.iter().any(|row| row["code"] == "shell/not-approved/rejected" && row["detail"]["reason"] == "blacklisted"), "{errors:#?}");
        assert!(words.contains("(shell/not-approved/rejected)") && words.contains("`mkfs --version` is on the built-in list of dangerous"), "{words}");
    } else {
        assert_runs(&fixture, &args, "Task body.", "mkfs");
    }
}

cases!(the_blacklist_judges_the_winning_runner:
    the_blacklist_refuses_a_setter_value_over_a_safe_with => ("echo", Some("runner=mkfs")),
    the_blacklist_ignores_a_with_value_the_setter_replaces => ("mkfs", Some("runner=echo")),
    the_blacklist_refuses_a_with_value_without_a_setter => ("mkfs", None),
);
