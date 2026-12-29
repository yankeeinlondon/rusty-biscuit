//! A refused lifecycle write reported by `md compose` names the whole target
//! and mutation root, in its terminal and its JSON output alike, however long
//! the paths are.
//!
//! Messages were once cut to 240 characters. Each run launches from a
//! 100-character project directory under the fixture's temp workspace and
//! writes to a target in a 100-character directory beside it, so the two
//! paths are together longer than that old limit wherever the workspace is. The `edit` rows install the fake editor as `code`; a refused target
//! never reaches it.

use std::path::PathBuf;

use serde_json::Value;
use test_toolkit::fake_editor::FAKE_EDITOR_RECORD;

use crate::common::CliProcessFixture;
use crate::editor_support::{editor_dir, install_fake_editor};

const LONG_PROJECT: &str = "a-project-directory-with-a-one-hundred-character-name-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
const LONG_OUTSIDE: &str = "an-outside-directory-with-a-one-hundred-character-name-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

/// A launch directory with a long name, the refused target outside it, and
/// the fake editor.
struct LongRoot {
    fixture: CliProcessFixture,
    _editors: tempfile::TempDir,
    editor: PathBuf,
    record: PathBuf,
    root: PathBuf,
    target: PathBuf,
}

impl LongRoot {
    fn stage(name: &str) -> Self {
        let fixture = CliProcessFixture::named(name);
        let root = fixture.cwd().join(LONG_PROJECT);
        std::fs::create_dir_all(&root).unwrap();
        let root = biscuit_file::canonicalize_simplified(&root).expect("the launch directory exists");
        let target = fixture.workspace_path().join(LONG_OUTSIDE).join("refused-target-file.md");
        let editors = editor_dir();
        let editor = install_fake_editor(editors.path(), "code");
        let record = fixture.tmp_dir().join("editor-record");
        Self { fixture, _editors: editors, editor, record, root, target }
    }

    /// Compose a document whose `initialize` runs `action` on the target,
    /// with `extra` arguments; returns the exit status, stdout, and stderr.
    fn compose(&self, action: &str, extra: &[&str]) -> (Option<i32>, String, String) {
        let target = serde_json::to_string(&self.target.to_string_lossy()).unwrap();
        let action = action.replace("TARGET", &target);
        let document = self.root.join("doc.md");
        std::fs::write(&document, format!("---\ncount: 1\ninitialize:\n  - {action}\n---\nbody\n")).unwrap();
        let output = self
            .fixture
            .command_builder()
            .ambient_context(&self.root)
            // Wide enough that a status line naming both paths never wraps.
            .rendering_input("COLUMNS", "4000")
            .build()
            .arg("compose")
            .arg(&document)
            .args(extra)
            .env("EDITOR", &self.editor)
            .env_remove("VISUAL")
            .env("DISPLAY", ":0")
            .env_remove("WAYLAND_DISPLAY")
            .env(FAKE_EDITOR_RECORD, &self.record)
            .output()
            .expect("md runs");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// `text` names the whole target and root, the two are longer than the
    /// old 240-character limit, and nothing ran or was written.
    fn assert_full_refusal(&self, text: &str) {
        let flat = prose(text);
        // The facts and the message spell paths with forward slashes on every OS.
        let target = prose(&biscuit_file::to_forward_slash_string(&self.target));
        let root = prose(&biscuit_file::to_forward_slash_string(&self.root));
        assert_eq!(flat.matches("outsidethefolderthisrunmaychange").count(), 1, "one refusal; output was:\n{text}");
        assert!(flat.contains(&format!("`{target}`")), "names the whole target; output was:\n{text}");
        assert!(flat.contains(&format!("(`{root}`)")), "names the whole root; output was:\n{text}");
        self.assert_nothing_ran(&target, &root);
    }

    /// `refusal` is the classified refusal, whose facts name the whole target
    /// and root.
    fn assert_refusal_facts(&self, refusal: &Value) {
        let target = biscuit_file::to_forward_slash_string(&self.target);
        let root = biscuit_file::to_forward_slash_string(&self.root);
        assert_eq!(refusal["code"], "system/file/not-allowed", "{refusal:#}");
        assert_eq!(refusal["detail"]["reason"], "outside_mutation_root", "{refusal:#}");
        assert_eq!((refusal["detail"]["path"].as_str(), refusal["detail"]["root"].as_str()), (Some(target.as_str()), Some(root.as_str())), "{refusal:#}");
        self.assert_nothing_ran(&target, &root);
    }

    fn assert_nothing_ran(&self, target: &str, root: &str) {
        assert!(target.chars().count() + root.chars().count() > 240, "the fixture exceeds the old limit: {target} {root}");
        assert!(!self.target.exists(), "the refused target was written");
        assert!(!self.record.exists(), "the editor never runs for a refused target");
    }
}

/// `text` without whitespace, so a line wrapped by the renderer still matches.
fn prose(text: &str) -> String {
    text.split_whitespace().collect()
}

/// The one failure diagnostic in a JSON run's envelope.
fn json_failure(status: Option<i32>, stdout: &str, stderr: &str) -> Value {
    assert_eq!(status, Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(stderr, "", "a data output keeps stderr empty");
    let envelope: Value = serde_json::from_str(stdout).expect("one JSON envelope");
    let diagnostics = envelope["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(diagnostics.len(), 1, "{envelope}");
    diagnostics[0].clone()
}

#[test]
fn an_effect_refusal_names_the_whole_long_root_on_the_terminal() {
    let staged = LongRoot::stage("refusal-effect-md");

    let (status, _stdout, stderr) = staged.compose("ensure_file: TARGET", &[]);

    assert_eq!(status, Some(1), "{stderr}");
    staged.assert_full_refusal(&stderr);
}

#[test]
fn an_effect_refusal_names_the_whole_long_root_in_json() {
    let staged = LongRoot::stage("refusal-effect-json");

    let (status, stdout, stderr) = staged.compose("ensure_file: TARGET", &["--output", "json"]);

    staged.assert_refusal_facts(&json_failure(status, &stdout, &stderr));
}

#[test]
fn a_frontmatter_writer_refusal_names_the_whole_long_root_in_json() {
    let staged = LongRoot::stage("refusal-frontmatter-json");

    let (status, stdout, stderr) = staged.compose("set_frontmatter: [TARGET, count, 2]", &["--output", "json"]);

    staged.assert_refusal_facts(&json_failure(status, &stdout, &stderr));
}

#[test]
fn an_edit_refusal_names_the_whole_long_target_and_root_on_the_terminal() {
    let staged = LongRoot::stage("refusal-edit-md");

    let (status, _stdout, stderr) = staged.compose("edit: TARGET", &[]);

    assert_eq!(status, Some(1), "{stderr}");
    assert!(prose(&stderr).contains("LifecycleActionFailed:initialize[0].edit"), "{stderr}");
    assert!(prose(&stderr).contains("Thefileoperationwasrefused:"), "{stderr}");
    staged.assert_full_refusal(&stderr);
}

#[test]
fn an_edit_refusal_names_the_whole_long_target_and_root_in_json() {
    let staged = LongRoot::stage("refusal-edit-json");

    let (status, stdout, stderr) = staged.compose("edit: TARGET", &["--output", "json"]);

    let event = json_failure(status, &stdout, &stderr);
    assert_eq!(event["detail"]["reason"], "edit_failed", "{event:#}");
    assert_eq!(event["detail"]["property"], "initialize[0].edit", "{event:#}");
    // The refusal is the edit failure's immediate cause, with its own facts.
    staged.assert_refusal_facts(&event["cause"]);
}

/// A document failure caught by the lifecycle is one log entry on stderr,
/// before what `failed` and `finalize` print, and the `failed` handler reads
/// the same `err.*` as the data output's run of the same document.
#[test]
fn a_document_failure_is_one_entry_before_the_failed_and_finalize_output() {
    let fixture = CliProcessFixture::named("lifecycle-document-failure-entry");
    fixture.write_file(
        "cwd/doc.md",
        "---\ntitle: t\nfailed:\n  - message: \"failed saw {{ err.code }}: {{ err.detail.reason }}\"\nfinalize:\n  - message: finalized\n---\nHello {{ 3 / 0 }}\n",
    );
    let run = |extra: &[&str]| {
        fixture
            .command_builder()
            .rendering_input("MD_TEST_STDERR_COLUMNS", "200")
            .build()
            .args(["compose", "doc.md"])
            .args(extra)
            .output()
            .expect("md runs")
    };

    let plain = run(&[]);
    let stderr = String::from_utf8_lossy(&plain.stderr).replace("\r\n", "\n");
    assert_eq!(plain.status.code(), Some(1), "{stderr}");
    assert!(plain.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&plain.stdout));
    assert!(!stderr.contains('\x1b'), "a piped stderr is plain: {stderr:?}");
    assert_eq!(stderr.matches("■ Error: ").count(), 1, "the error is shown once: {stderr}");
    let entry = stderr.find("(expression/arguments/invalid-value)").expect("the failure's entry");
    for row in ["┃ doc.md", "┃ ▶ Hello {{ 3 / 0 }}", "┃         ^^^^^^^^^^^"] {
        assert_eq!(stderr.lines().filter(|line| *line == row).count(), 1, "{row:?} in: {stderr}");
    }
    assert!(!stderr.contains(" │ "), "no line-number gutter: {stderr}");
    assert_eq!(stderr.matches("The expression divides by zero. Guard the divisor.").count(), 1, "{stderr}");
    let failed = stderr.find("failed saw ").expect("`failed` ran");
    let finalized = stderr.find("finalized").expect("`finalize` ran");
    assert!(entry < failed && failed < finalized, "{stderr}");
    assert!(!stderr.contains("MarkdownError"), "no second rendering of the error: {stderr}");

    let data = run(&["--output", "json"]);
    assert_eq!(data.status.code(), Some(1));
    assert!(data.stderr.is_empty(), "{}", String::from_utf8_lossy(&data.stderr));
    let envelope: Value = serde_json::from_slice(&data.stdout).expect("one JSON envelope");
    let handler = envelope["lifecycle_output"]
        .as_array()
        .expect("lifecycle output")
        .iter()
        .find(|entry| entry["stage"] == "failed")
        .and_then(|entry| entry["text"].as_str())
        .expect("`failed` printed")
        .to_string();
    assert!(handler.starts_with("failed saw "), "{handler}");
    assert!(stderr.lines().any(|line| line.ends_with(handler.as_str())), "the handler saw the same `err.*`: {handler:?} in {stderr}");
}
