//! `ComposeOptions::with_data_defaults`: a caller's fallback value for a
//! top-level key fills it only where the document and every defined input
//! (external state, overrides, setters) leave it absent or `null`, before the
//! schema judges the document. A taken default is data, and a file reference
//! in it resolves from the context that authored the default, never from the
//! document. An included child inherits the value its parent took, never the
//! fallback itself.

use std::path::{Path, PathBuf};

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords, ComposeContext, ComposeOptions};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A canonical folder with a `.git` marker, so every context it builds stays
/// inside it.
struct Repo {
    _temp: TempDir,
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        std::fs::create_dir_all(root.join(".git")).expect("git marker");
        Self { _temp: temp, root }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(&path, text).expect("write");
        path
    }

    /// The context a default authored in `folder` carries.
    fn origin(&self, folder: &str) -> FileResolutionContext {
        FileResolutionContext::new(self.root.join(folder)).with_repository_root(&self.root)
    }

    fn defaults(&self, folder: &str, values: Value) -> CallerInputRecords {
        values
            .as_object()
            .expect("an object")
            .iter()
            .map(|(key, value)| (key.clone(), CallerInputRecord::new(value.clone(), self.origin(folder))))
            .collect()
    }

    fn options(&self, path: &Path) -> ComposeOptions {
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(&self.root, "")).with_source_file(path)
    }

    fn compose(&self, path: &Path, options: ComposeOptions) -> darkmatter::markdown::MarkdownResult<Markdown> {
        let request = crate::request_support::request(options);
        Markdown::try_from(path).expect("document loads").compose_with(&request).map(|(composed, _)| composed)
    }
}

/// A selected file outside the launch checkout shows its faithful absolute path.
fn native(path: PathBuf) -> Value {
    json!(biscuit_file::faithful_path_text(&path).expect("a Unicode fixture path"))
}

#[test]
fn a_default_file_resolves_from_its_origin_and_an_authored_one_from_the_document() {
    let repo = Repo::new();
    repo.write("callers/spec.md", "caller's\n");
    repo.write("docs/spec.md", "document's\n");
    let schema = "$schema:\n  spec: file\n";
    let defaults = repo.defaults("callers", json!({ "spec": "spec.md" }));

    let taken = repo.write("docs/taken.md", &format!("---\n{schema}---\nBody.\n"));
    let composed = repo.compose(&taken, repo.options(&taken).with_data_defaults(defaults.clone())).expect("composes");
    assert_eq!(composed.frontmatter().as_map()["spec"], native(repo.root.join("callers").join("spec.md")));

    let authored = repo.write("docs/authored.md", &format!("---\n{schema}spec: spec.md\n---\nBody.\n"));
    let composed = repo.compose(&authored, repo.options(&authored).with_data_defaults(defaults)).expect("composes");
    assert_ne!(
        composed.frontmatter().as_map()["spec"],
        native(repo.root.join("callers").join("spec.md")),
        "the document's own value is not the default's"
    );
}

#[test]
fn nested_file_occurrences_in_a_default_resolve_from_its_origin() {
    let repo = Repo::new();
    repo.write("callers/a.md", "a\n");
    repo.write("callers/b.md", "b\n");
    let path = repo.write("docs/doc.md", "---\n$schema:\n  specs: file[]\n---\nBody.\n");
    let defaults = repo.defaults("callers", json!({ "specs": ["a.md", "b.md"] }));
    let composed = repo.compose(&path, repo.options(&path).with_data_defaults(defaults)).expect("composes");
    assert_eq!(
        composed.frontmatter().as_map()["specs"],
        json!([native(repo.root.join("callers").join("a.md")), native(repo.root.join("callers").join("b.md"))])
    );
}

#[test]
fn an_explicit_null_clears_a_value_before_the_fallback_and_a_defined_value_wins() {
    let repo = Repo::new();
    let defaults = repo.defaults("callers", json!({ "topic": "fallback" }));
    let render = |frontmatter: &str, options: &dyn Fn(ComposeOptions) -> ComposeOptions| {
        let path = repo.write("doc.md", &format!("---\n{frontmatter}---\n{{{{ topic }}}}\n"));
        let composed =
            repo.compose(&path, options(repo.options(&path).with_data_defaults(defaults.clone()))).expect("composes");
        composed.content().trim_end().to_string()
    };
    assert_eq!(render("other: 1\n", &|options| options), "fallback", "absent takes the default");
    assert_eq!(render("topic: null\n", &|options| options), "fallback", "null takes the default");
    assert_eq!(render("topic: authored\n", &|options| options), "authored");
    assert_eq!(
        render("topic: authored\n", &|options| options.with_set_overrides(json!({ "topic": null }))),
        "fallback",
        "an override's null clears the authored value first"
    );
    assert_eq!(render("other: 1\n", &|options| options.with_set_overrides(json!({ "topic": "set" }))), "set");
    assert_eq!(
        render("other: 1\n", &|options| options.with_external_state(json!({ "topic": "state" }))),
        "state",
        "external state is a defined input"
    );
}

#[test]
fn a_default_is_data_and_is_never_scanned() {
    let repo = Repo::new();
    let path = repo.write("doc.md", "---\nsecret: hidden\n---\n[{{ note }}] [{{ shell }}]\n");
    let defaults = repo.defaults("callers", json!({ "note": "{{ secret }}", "shell": "$(echo ran)" }));
    let composed = repo.compose(&path, repo.options(&path).with_data_defaults(defaults)).expect("composes");
    assert_eq!(composed.frontmatter().as_map()["note"], json!("{{ secret }}"));
    assert_eq!(composed.frontmatter().as_map()["shell"], json!("$(echo ran)"));
    let body = composed.content();
    assert!(!body.contains("hidden"), "{body}");
    assert!(!body.contains("[ran]"), "{body}");
}

#[test]
fn a_required_key_is_satisfied_by_a_default_before_the_schema_judges_it() {
    let repo = Repo::new();
    let path = repo.write("doc.md", "---\n$schema:\n  topic: string(required)\n---\n{{ topic }}\n");
    assert!(repo.compose(&path, repo.options(&path)).is_err(), "nothing supplies the required key");
    let defaults = repo.defaults("callers", json!({ "topic": "fallback" }));
    let composed = repo.compose(&path, repo.options(&path).with_data_defaults(defaults)).expect("the default satisfies it");
    assert_eq!(composed.content().trim_end(), "fallback");
}

#[test]
fn a_child_inherits_the_value_its_parent_took_never_the_fallback() {
    let repo = Repo::new();
    repo.write("child.md", "[{{ topic }}] [{{ guarded }}]\n");
    let path = repo.write(
        "parent.md",
        "---\n$schema:\n  guarded: string(isolated)\ntopic: parent\nguarded: parent\n---\n::file ./child.md\n",
    );
    let defaults = repo.defaults("callers", json!({ "topic": "fallback", "guarded": "fallback" }));
    let composed = repo.compose(&path, repo.options(&path).with_data_defaults(defaults)).expect("composes");
    let body = composed.content();
    assert!(body.contains("[parent]"), "the parent's value passes down: {body}");
    assert!(!body.contains("fallback"), "the fallback never reaches the child: {body}");
}

#[test]
fn a_passive_preparation_takes_defaults_in_the_same_order() {
    let repo = Repo::new();
    repo.write("callers/spec.md", "caller's\n");
    let path = repo.write("docs/doc.md", "---\n$schema:\n  spec: file(required)\n  topic: string(required)\ntopic: null\n---\n{{ topic }}\n");
    let defaults = repo.defaults("callers", json!({ "spec": "spec.md", "topic": "fallback" }));
    let composed =
        repo.compose(&path, repo.options(&path).with_dry_run().with_data_defaults(defaults)).expect("prepares");
    assert_eq!(composed.frontmatter().as_map()["spec"], native(repo.root.join("callers").join("spec.md")));
    assert_eq!(composed.frontmatter().as_map()["topic"], json!("fallback"));
}
