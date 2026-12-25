//! Live launch refusals name the value's supplier in the report and in its
//! closing line. Isolated launch settings stay in the caller's document.

use std::fs;

use crate::common::CliProcessFixture;

const PROMPT: &str = "---\nagent: goose\ninteractive: false\n---\n\nTask body.\n";
const SET: &str = "a lifecycle `set` earlier in the run";

fn run(name: &str, path: &str, root: &str, extra: &[&str]) -> (Option<i32>, String, Option<String>) {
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
    let prompt = fs::read_to_string(launches.join("launch-1.txt")).ok();
    (output.status.code(), words, prompt)
}

/// The stderr words of a sequence run of `root` that launches no provider.
fn refused(name: &str, path: &str, root: &str, extra: &[&str]) -> String {
    let (code, words, prompt) = run(name, path, root, extra);
    assert_ne!(code, Some(0), "{words}");
    assert!(prompt.is_none(), "{words}");
    words
}

fn assert_interactive_conflict_from(words: &str, supplier: &str) {
    for setting in ["interactive setting", "timeout"] {
        assert!(words.contains(&format!("The {setting} was supplied by {supplier}.")), "{setting}: {words}");
    }
}

#[rstest::rstest]
#[case::initialize("kind: sequence\nagent: goose\ninitialize:\n  - set: { interactive: true, timeout: 5s }\nsequence:\n  - name: one\n    prompt: ./p.md\n", &[])]
#[case::earlier_task("kind: sequence\nagent: goose\nsequence:\n  - name: zero\n    side_effect:\n      set: { interactive: true, timeout: 5s }\n  - name: one\n    prompt: ./p.md\n", &[])]
fn isolated_launch_settings_stay_in_the_calling_sequence(#[case] root: &str, #[case] extra: &[&str]) {
    let (code, words, prompt) = run("launch-origin-isolated", "root.yaml", root, extra);

    assert_eq!(code, Some(0), "{words}");
    assert!(prompt.is_some_and(|prompt| prompt.contains("Task body.")), "{words}");
}

/// An invocation setter applies to every document of the run, an isolated
/// key included, so the task's own launch meets both settings and names the
/// caller as their supplier.
#[test]
fn isolated_launch_settings_from_invocation_setters_reach_the_task() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n";
    let words = refused("launch-origin-isolated-setter", "root.yaml", root, &["interactive=true", "timeout=5s"]);
    assert!(words.contains("(session/conflict)"), "{words}");
    assert!(words.contains("The interactive setting was supplied by the caller (`interactive=…`)."), "{words}");
    assert!(words.contains("The timeout was supplied by the caller (`timeout=…`)."), "{words}");
}

#[test]
fn a_write_is_named_as_the_supplier_of_a_body_steps_setting() {
    let root = "---\nagent: goose\ninitialize:\n  - set: { interactive: true, timeout: 5s }\nsequence:\n  - name: one\n---\n\nBody.\n";
    assert_interactive_conflict_from(&refused("launch-origin-body", "root.md", root, &[]), SET);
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
    assert!(words.contains("The value comes from a lifecycle `set` earlier in the run."), "{words}");
    assert!(!words.contains("command-line"), "{words}");
}
