//! A live sequence refusal about a value the run supplied names its supplier:
//! a lifecycle `set` is not the caller and not the task, and a caller setter
//! stays the caller's inside a sequence. The preflight report, its closing
//! "The run stopped at:" line included, names the same supplier. A value a
//! task's `with:` supplies is covered by `launch_refusal_blocks`.

use std::fs;

use crate::common::CliProcessFixture;

const PROMPT: &str = "---\nagent: goose\ninteractive: false\n---\n\nTask body.\n";
const SET: &str = "a lifecycle `set` earlier in the run";

/// The stderr words of a sequence run of `root` that launches no provider.
fn refused(name: &str, path: &str, root: &str, extra: &[&str]) -> String {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fixture.seed_user_config();
    fs::write(fixture.cwd().join("p.md"), PROMPT).unwrap();
    fs::write(fixture.cwd().join(path), root).unwrap();
    let launches = fixture.cwd().join("launches");
    let output = fixture
        .command()
        .env("FAKE_DIR", &launches)
        .args(["sequence", path])
        .args(extra)
        .output()
        .unwrap();
    let words = String::from_utf8_lossy(&output.stderr)
        .split_whitespace()
        .filter(|word| *word != "┃")
        .collect::<Vec<_>>()
        .join(" ");
    assert_ne!(output.status.code(), Some(0), "{words}");
    assert!(!launches.exists(), "{words}");
    words
}

fn assert_interactive_conflict_from(words: &str, supplier: &str) {
    for setting in ["interactive", "timeout"] {
        assert!(words.contains(&format!("{setting}: supplied by {supplier}")), "{setting}: {words}");
    }
}

#[test]
fn an_initialize_write_is_named_as_the_supplier_of_a_task_setting() {
    let root = "kind: sequence\nagent: goose\ninitialize:\n  - set: { interactive: true, timeout: 5s }\nsequence:\n  - name: one\n    prompt: ./p.md\n";
    assert_interactive_conflict_from(&refused("launch-origin-initialize", "root.yaml", root, &[]), SET);
}

#[test]
fn an_earlier_tasks_write_is_named_as_the_supplier_of_a_task_setting() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - name: zero\n    side_effect:\n      set: { interactive: true, timeout: 5s }\n  - name: one\n    prompt: ./p.md\n";
    assert_interactive_conflict_from(&refused("launch-origin-side-effect", "root.yaml", root, &[]), SET);
}

#[test]
fn a_write_is_named_as_the_supplier_of_a_body_steps_setting() {
    let root = "---\nagent: goose\ninitialize:\n  - set: { interactive: true, timeout: 5s }\nsequence:\n  - name: one\n---\n\nBody.\n";
    assert_interactive_conflict_from(&refused("launch-origin-body", "root.md", root, &[]), SET);
}

#[test]
fn a_setter_stays_the_callers_inside_a_sequence() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n";
    let words = refused("launch-origin-setter", "root.yaml", root, &["interactive=true", "timeout=5s"]);
    for setting in ["interactive", "timeout"] {
        assert!(words.contains(&format!("{setting}: supplied by the caller (`{setting}=…`)")), "{words}");
    }
}

/// The root's own preparation meets the value `initialize` wrote.
#[test]
fn a_preflight_report_and_its_last_line_name_the_write() {
    let root = "---\nagent: goose\ninitialize:\n  - set: { prologue: ./absent.md }\nsequence:\n  - name: one\n---\n\nBody.\n";
    let words = refused("launch-origin-report", "root.md", root, &[]);
    let (rows, stopped) = words.split_once("The run stopped at:").unwrap_or_else(|| panic!("{words}"));
    assert!(rows.contains(SET) && stopped.contains(SET), "{words}");
    assert!(!words.contains("the run supplied"), "{words}");
}

#[rstest::rstest]
#[case::markdown("root.md", "---\nagent: goose\n$schema:\n  count: number(required)\ncount: 1\ninitialize:\n  - set: { count: abc }\nsequence:\n  - name: one\n---\n\nBody.\n")]
#[case::yaml("root.yaml", "kind: sequence\nagent: goose\n$schema:\n  count: number(required)\ncount: 1\ninitialize:\n  - set: { count: abc }\nsequence:\n  - name: one\n    prompt: ./p.md\n")]
fn a_preflight_schema_row_names_the_write_not_the_caller(#[case] path: &str, #[case] root: &str) {
    let words = refused("launch-origin-report-schema", path, root, &[]);
    assert!(words.contains("/count") && words.contains("abc"), "{words}");
    assert!(words.contains(SET), "{words}");
    assert!(!words.contains("command-line"), "{words}");
}
