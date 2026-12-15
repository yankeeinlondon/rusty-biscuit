//! A resolved `file` value shows its path in the launch checkout, so it
//! compares equal to the checkout's Git lists, while the file it selected
//! stays bound to it for file operands.
//!
//! Each fixture is a fresh repository (no commit) holding `sub/mod.md` staged
//! (so dirty), `sub/new.md` untracked, and `docs/sub/mod.md`, a same-named
//! neighbor of the receiving document `docs/prompt.md`.

use std::fs;
use std::path::{Path, PathBuf};

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{
    CallerInputRecord, CallerInputRecords, ComposeContext, ComposeOptions, ComposeReport, FileValueMode,
    ValuePathSegment,
};
use gix::bstr::ByteSlice;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::request_support::{context_at, request_at};

const RECEIVER: &str = "---
$schema:
  spec: file(required; eager)
  alias: string
  joined: string
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
untracked: \"{{ contains(ctx.untracked_files, spec) }}\"
alias: \"{{ spec }}\"
joined: \"{{ spec + '' }}\"
---
SPEC={{ spec }}
ABS={{ absolute(spec) }}
ALIAS_ABS={{ absolute(alias) }}
";

struct Checkout {
    _dir: TempDir,
    root: PathBuf,
}

impl Checkout {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("checkout root");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical checkout root");
        gix::init(&root).expect("initialize repository");
        let checkout = Self { _dir: dir, root };
        checkout.write("sub/mod.md", "the caller's file\n");
        checkout.write("sub/new.md", "untracked\n");
        checkout.write("docs/sub/mod.md", "the receiver's neighbor\n");
        checkout.stage(&["sub/mod.md"]);
        checkout
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    /// Adds `paths` to the index, which with no commit makes each one staged.
    fn stage(&self, paths: &[&str]) {
        let mut state = gix::index::State::new(gix::hash::Kind::Sha1);
        for path in paths {
            state.dangerously_push_entry(
                gix::index::entry::Stat::default(),
                gix::ObjectId::empty_blob(gix::hash::Kind::Sha1),
                gix::index::entry::Flags::empty(),
                gix::index::entry::Mode::FILE,
                path.as_bytes().as_bstr(),
            );
        }
        state.sort_entries();
        let mut index = gix::index::File::from_state(state, self.root.join(".git/index"));
        index.write(gix::index::write::Options::default()).expect("write fixture index");
    }

    /// Composes `document` (written at `docs/prompt.md`) launched from
    /// `launch`, with `spec` supplied there as `raw`.
    fn compose(&self, document: &str, launch: &Path, supplied: &[(&str, &str)]) -> (Markdown, ComposeReport) {
        let path = self.write("docs/prompt.md", document);
        let origin = context_at(launch);
        let overrides: serde_json::Map<String, Value> =
            supplied.iter().map(|(key, raw)| (key.to_string(), json!(raw))).collect();
        let records: CallerInputRecords = supplied
            .iter()
            .map(|(key, raw)| (key.to_string(), CallerInputRecord::new(json!(raw), origin.clone())))
            .collect();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(launch, document))
            .with_source_file(&path)
            .with_set_overrides(Value::Object(overrides))
            .with_caller_input_records(records);
        let request = request_at(launch, options);
        Markdown::try_from(path.as_path()).unwrap().compose_with(&request).expect("the document composes")
    }
}

fn key(name: &str) -> ValuePathSegment {
    ValuePathSegment::Key(name.to_string())
}

fn frontmatter(composed: &Markdown, key: &str) -> Value {
    composed.frontmatter().as_map().get(key).cloned().unwrap_or(Value::Null)
}

/// Each way a caller can name the dirty `sub/mod.md`, from where it is
/// written: the run shows `sub/mod.md`, compares equal to the Git lists, and
/// keeps the caller's file even beside the receiver's `docs/sub/mod.md`.
#[test]
fn file_value_caller_references_spell_the_launch_checkout_path() {
    let checkout = Checkout::new();
    let sub = checkout.root.join("sub");
    let absolute = checkout.root.join("sub").join("mod.md");
    let absolute_text = absolute.to_string_lossy().into_owned();
    for (launch, raw) in [
        (checkout.root.as_path(), "sub/mod.md"),
        (checkout.root.as_path(), "./sub/mod.md"),
        (checkout.root.as_path(), absolute_text.as_str()),
        (sub.as_path(), "mod.md"),
        (sub.as_path(), "./mod.md"),
        (sub.as_path(), absolute_text.as_str()),
    ] {
        let (composed, report) = checkout.compose(RECEIVER, launch, &[("spec", raw)]);
        let case = format!("`{raw}` from {}", launch.display());
        assert_eq!(frontmatter(&composed, "spec"), json!("sub/mod.md"), "{case}");
        assert_eq!(frontmatter(&composed, "dirty"), json!(true), "{case}");
        assert_eq!(frontmatter(&composed, "untracked"), json!(false), "{case}");
        let bound = report.file_values.get(&[key("spec")]).unwrap_or_else(|| panic!("{case}: spec is bound"));
        assert_eq!(bound.path(), absolute.as_path(), "{case}");
        assert_eq!(bound.reference(), raw, "{case}");
        assert_eq!(bound.mode(), FileValueMode::Eager, "{case}");
        assert!(bound.supplier().is_some(), "{case}: a caller supplied it");
        let body = composed.content();
        assert!(body.contains("SPEC=sub/mod.md"), "{case}: {body}");
        // The receiver's own `docs/sub/mod.md` does not capture the caller's file.
        let shown = biscuit_file::to_forward_slash_string(&absolute);
        assert!(
            body.contains(&format!("ABS={absolute_text}")) || body.contains(&format!("ABS={shown}")),
            "{case}: {body}"
        );
    }
}

/// A whole-value copy keeps the file; text built from it is bound to nothing.
#[test]
fn file_value_whole_value_copy_keeps_the_file_and_new_text_does_not() {
    let checkout = Checkout::new();
    let (composed, report) = checkout.compose(RECEIVER, &checkout.root, &[("spec", "sub/mod.md")]);
    assert_eq!(frontmatter(&composed, "alias"), json!("sub/mod.md"));
    assert_eq!(frontmatter(&composed, "joined"), json!("sub/mod.md"));
    let spec = report.file_values.get(&[key("spec")]).expect("spec is bound");
    let alias = report.file_values.get(&[key("alias")]).expect("alias copies spec's file");
    assert_eq!(alias, spec);
    assert!(report.file_values.get(&[key("joined")]).is_none(), "concatenation builds new text");
    let absolute = checkout.root.join("sub").join("mod.md");
    let body = composed.content();
    assert!(body.contains(&format!("ALIAS_ABS={}", absolute.to_string_lossy())), "{body}");
}

/// The untracked list follows the same spelling, and a file in no list
/// matches none.
#[test]
fn file_value_untracked_and_clean_comparisons_use_the_same_spelling() {
    let checkout = Checkout::new();
    let (composed, _) = checkout.compose(RECEIVER, &checkout.root.join("sub"), &[("spec", "new.md")]);
    assert_eq!(frontmatter(&composed, "spec"), json!("sub/new.md"));
    assert_eq!(frontmatter(&composed, "untracked"), json!(true));

    checkout.write("clean.md", "neither staged nor listed\n");
    let ignore = checkout.write(".git/info/exclude", "clean.md\n");
    assert!(ignore.is_file());
    let (composed, _) = checkout.compose(RECEIVER, &checkout.root, &[("spec", "clean.md")]);
    assert_eq!(frontmatter(&composed, "spec"), json!("clean.md"));
    assert_eq!(frontmatter(&composed, "dirty"), json!(false));
    assert_eq!(frontmatter(&composed, "untracked"), json!(false));
}

/// A document's own eager value is spelled and bound before the expressions
/// that read it run; its lazy value keeps its authored text, unbound.
#[test]
fn file_value_document_eager_value_is_spelled_before_dependents_and_lazy_keeps_its_text() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  spec: file(required; eager)
  out: file
spec: ../sub/mod.md
out: ./out/new.md
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
---
{{ spec }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_eq!(frontmatter(&composed, "spec"), json!("sub/mod.md"));
    assert_eq!(frontmatter(&composed, "dirty"), json!(true));
    assert_eq!(frontmatter(&composed, "out"), json!("./out/new.md"));
    let spec = report.file_values.get(&[key("spec")]).expect("the document's eager file is bound");
    assert_eq!(spec.path(), checkout.root.join("sub").join("mod.md").as_path());
    assert!(spec.supplier().is_none(), "the document wrote it");
    assert!(report.file_values.get(&[key("out")]).is_none());
}

/// A caller's lazy value binds its planned path without the file existing.
#[test]
fn file_value_caller_lazy_value_binds_without_a_file() {
    let checkout = Checkout::new();
    let document = "---\n$schema:\n  out: file\n---\n{{ out }}\n";
    let (composed, report) = checkout.compose(document, &checkout.root.join("sub"), &[("out", "later/out.md")]);
    assert_eq!(frontmatter(&composed, "out"), json!("sub/later/out.md"));
    let out = report.file_values.get(&[key("out")]).expect("the lazy file is bound");
    assert_eq!(out.mode(), FileValueMode::PlannedLazy);
    assert_eq!(out.path(), checkout.root.join("sub").join("later").join("out.md").as_path());
    assert!(!out.path().exists());
}

/// A string property equal to a file's spelling is a plain string.
#[test]
fn file_value_plain_string_with_the_same_text_is_unbound() {
    let checkout = Checkout::new();
    let document = "---\n$schema:\n  label: string\n---\n{{ label }}\n";
    let (composed, report) = checkout.compose(document, &checkout.root, &[("label", "sub/mod.md")]);
    assert_eq!(frontmatter(&composed, "label"), json!("sub/mod.md"));
    assert!(report.file_values.is_empty());
}

/// Without a launch checkout, a selected file shows its absolute path.
#[test]
fn file_value_without_a_checkout_spells_the_absolute_path() {
    let dir = tempfile::tempdir().unwrap();
    let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("sub/mod.md"), "x\n").unwrap();
    let path = root.join("prompt.md");
    let document = "---\n$schema:\n  spec: file(required; eager)\n---\n{{ spec }}\n";
    fs::write(&path, document).unwrap();
    let origin = context_at(&root);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&root, document))
        .with_source_file(&path)
        .with_set_overrides(json!({"spec": "sub/mod.md"}))
        .with_caller_input_records(
            [("spec".to_string(), CallerInputRecord::new(json!("sub/mod.md"), origin))].into_iter().collect(),
        );
    let (composed, report) =
        Markdown::try_from(path.as_path()).unwrap().compose_with(&request_at(&root, options)).unwrap();
    let selected = root.join("sub").join("mod.md");
    let expected = biscuit_file::faithful_path_text(&selected).unwrap();
    assert_eq!(frontmatter(&composed, "spec"), json!(expected));
    assert_eq!(report.file_values.get(&[key("spec")]).map(|file| file.path().to_path_buf()), Some(selected));
}

/// A schema default for an absent eager file is bound before the first
/// pass, so an expression comparing it with a Git list sees its spelling.
#[test]
fn file_value_schema_default_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  spec: file(eager; default(../sub/mod.md))
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
---
{{ spec }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_eq!(frontmatter(&composed, "spec"), json!("sub/mod.md"));
    assert_eq!(frontmatter(&composed, "dirty"), json!(true));
    let spec = report.file_values.get(&[key("spec")]).expect("the default's file is bound");
    assert_eq!(spec.path(), checkout.root.join("sub").join("mod.md").as_path());
    assert!(spec.supplier().is_none(), "the schema supplied it");
}

/// An imported type's default resolves beside the schema file that declares
/// it, even when the receiving document has a file of the same name.
#[test]
fn file_value_imported_default_resolves_from_its_declaring_file() {
    let checkout = Checkout::new();
    checkout.write(
        "types/types.yaml",
        "kind: schema\ntypes:\n  Doc: file(required; eager; default(./note.md))\n",
    );
    checkout.write("types/note.md", "the declaration's note\n");
    checkout.write("docs/note.md", "the receiver's note\n");
    let document = "---\n$schema:\n  spec: Doc@../types/types.yaml\n---\n{{ spec }}\n";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_eq!(frontmatter(&composed, "spec"), json!("types/note.md"));
    let spec = report.file_values.get(&[key("spec")]).expect("the default's file is bound");
    assert_eq!(spec.path(), checkout.root.join("types").join("note.md").as_path());
}
