//! Lifecycle file actions store a reference that selects the bound file from
//! the destination, and refuse one that cannot be written faithfully.
//!
//! Each fixture is a fresh repository holding `sub/mod.md` and a same-named
//! neighbor `docs/sub/mod.md` of the running document `docs/prompt.md`, which
//! receives `spec` from a caller at the repository root. Its `composed` stack
//! runs through the `md` host over the composed frontmatter and the files the
//! composition bound to it, as `md compose` runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use biscuit_file::FileReference;
use darkmatter::effects::EffectEngine;
use darkmatter::lifecycle::executor::LifecycleEventOutcome;
use darkmatter::lifecycle::md_host::{self, CommandOutput, MdEvent, MdRuntimeState, MdStackContext};
use darkmatter::lifecycle::run::ShellRefusal;
use darkmatter::lifecycle::{LifecycleEffects, LifecycleSignal, LifecycleTiming};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals;
use darkmatter::markdown::compose::{
    CallerInputRecord, CallerInputRecords, ComposeContext, ComposeOptions, ComposeReport, EvaluatedValue, FileValue,
    FileValueMode, SharedFrontmatter, ValuePathSegment,
};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::request_support::{context_at, request_at};

/// The receiving document: `spec` is the caller's eager file, `out` its lazy
/// one, and the body is irrelevant.
const RECEIVER: &str = "---
$schema:
  spec: file(required; eager)
  out: file
---
Body
";

struct Silent;

impl LifecycleEffects for Silent {
    fn stdout(&self, _: &str) {}
    fn stderr(&self, _: LifecycleSignal, _: &str) {}
    fn info(&self, _: &str) {}
    fn warn(&self, _: &str) {}
    fn success(&self, _: &str) {}
    fn message(&self, _: &str) {}
    fn speech(&self, _: &str) {}
    fn effect(&self, _: &str) {}
    fn notification(&self, _: &str) {}
}

impl CommandOutput for Silent {
    fn stdout(&self, _: &str) {}
    fn stderr(&self, _: &str) {}
}

/// What one `composed` stack did.
struct Ran {
    outcome: LifecycleEventOutcome,
    /// The live frontmatter the stack left, with its bound files.
    live: SharedFrontmatter,
}

impl Ran {
    fn succeeded(self) -> Self {
        assert!(
            self.outcome.action_error.is_none() && self.outcome.evaluation_error.is_none(),
            "{:?}",
            self.outcome
        );
        self
    }

    fn live(&self, key: &str) -> Value {
        self.live.get(key).cloned().unwrap_or(Value::Null)
    }
}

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
        checkout.write("docs/sub/mod.md", "the receiver's neighbor\n");
        checkout.write("docs/other.md", "---\ntitle: other\n---\nBody\n");
        checkout.write("notes/other.md", "---\ntitle: notes\n---\nBody\n");
        checkout
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.root.join(relative)).unwrap()
    }

    fn mod_md(&self) -> PathBuf {
        self.root.join("sub").join("mod.md")
    }

    /// Composes `document` at `docs/prompt.md` launched from the repository
    /// root with `supplied` caller values, then runs `actions` as its
    /// `composed` stack, writing under `mutation_root`.
    fn run(&self, document: &str, supplied: &[(&str, &str)], actions: Value, mutation_root: &Path) -> Ran {
        self.run_seeded(document, supplied, actions, mutation_root, |_| {})
    }

    /// [`Self::run`], with `seed` adjusting the bound frontmatter the stack
    /// starts from.
    fn run_seeded(
        &self,
        document: &str,
        supplied: &[(&str, &str)],
        actions: Value,
        mutation_root: &Path,
        seed: impl FnOnce(&mut SharedFrontmatter),
    ) -> Ran {
        let path = self.write("docs/prompt.md", document);
        let launch = self.root.as_path();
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
        let (composed, report) =
            Markdown::try_from(path.as_path()).unwrap().compose_with(&request).expect("the document composes");
        let mut frontmatter = bound_frontmatter(&composed, &report);
        seed(&mut frontmatter);

        let lifecycle = json!({ "composed": actions });
        let config = md_host::parse_lifecycle(&lifecycle, &path, None)
            .unwrap_or_else(|error| panic!("{lifecycle} parses: {error}"));
        let live = Mutex::new(frontmatter.clone());
        let state = MdRuntimeState::default();
        let approved = ShellPreApprovals::new();
        let engine = EffectEngine::builder().mutation_root(mutation_root).auto_rehash(false).build();
        let timing = LifecycleTiming::default();
        let never = || false;
        let context = MdStackContext {
            request: &request,
            source_path: &path,
            frontmatter: &frontmatter,
            live_frontmatter: &live,
            state: &state,
            approved: &approved,
            effect_engine: &engine,
            effects: &Silent,
            output: &Silent,
            timing: &timing,
            interrupted: &never,
            editor: None,
        };
        let event = MdEvent {
            signal: LifecycleSignal::Start,
            name: "composed",
            error: None,
            shells: Err(ShellRefusal::Locked),
        };
        let outcome = md_host::evaluate(&context, &config, &event);
        let live = live.into_inner().unwrap();
        Ran { outcome, live }
    }

    /// [`Self::run`] of [`RECEIVER`] with `spec=sub/mod.md`, under the
    /// repository root.
    fn run_receiver(&self, actions: Value) -> Ran {
        self.run(RECEIVER, &[("spec", "sub/mod.md")], actions, &self.root)
    }

    /// The file the document at `relative` selects for its stored `spec`
    /// when it is composed from the repository root with `spec` declared
    /// `file(eager)`, and what its `absolute(spec)` showed. The document is
    /// restored afterwards.
    fn reread(&self, relative: &str) -> (PathBuf, String) {
        let path = self.root.join(relative);
        let existing = fs::read_to_string(&path).unwrap();
        let spec = frontmatter_of(&existing)["spec"].clone();
        let document = format!(
            "---\n$schema:\n  spec: file(eager)\nspec: {}\n---\nABS={{{{ absolute(spec) }}}}\n",
            serde_json::to_string(&spec).unwrap()
        );
        fs::write(&path, &document).unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&self.root, &document))
            .with_source_file(&path);
        let request = request_at(&self.root, options);
        let (composed, report) =
            Markdown::try_from(path.as_path()).unwrap().compose_with(&request).expect("the destination composes");
        let selected = report
            .file_values
            .get(&[key("spec")])
            .unwrap_or_else(|| panic!("{relative}: the stored reference selects a file"))
            .path()
            .to_path_buf();
        fs::write(&path, existing).unwrap();
        (selected, composed.content().trim().to_string())
    }
}

/// The composed frontmatter with the files the composition bound to it, as
/// `md compose` hands it to the lifecycle.
fn bound_frontmatter(composed: &Markdown, report: &ComposeReport) -> SharedFrontmatter {
    let mut frontmatter = SharedFrontmatter::default();
    for (name, value) in composed.frontmatter().as_map() {
        let files = report.file_values.select(&[key(name)]);
        frontmatter.insert_evaluated(name.clone(), EvaluatedValue::new(value.clone(), files));
    }
    frontmatter
}

fn key(name: &str) -> ValuePathSegment {
    ValuePathSegment::Key(name.to_string())
}

/// The frontmatter of the Markdown `text`, as JSON.
fn frontmatter_of(text: &str) -> Value {
    let md = Markdown::from(text.to_string());
    Value::Object(md.frontmatter().as_map().iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

fn absolute_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A destination whose plain lookup of `sub/mod.md` reaches the bound file
/// stores that text.
#[test]
fn file_value_unshadowed_destination_stores_the_checkout_relative_text() {
    let checkout = Checkout::new();

    checkout
        .run_receiver(json!([{ "set_frontmatter": ["../notes/other.md", "spec", "{{ spec }}"] }]))
        .succeeded();

    assert_eq!(frontmatter_of(&checkout.read("notes/other.md"))["spec"], json!("sub/mod.md"));
    let (selected, body) = checkout.reread("notes/other.md");
    assert_eq!(selected, checkout.mod_md());
    assert_eq!(body, format!("ABS={}", absolute_text(&checkout.mod_md())));
}

/// A destination beside a same-named neighbor stores the repository-rooted
/// form, which still selects the bound file there.
#[test]
fn file_value_shadowed_destination_stores_the_repository_rooted_reference() {
    let checkout = Checkout::new();

    checkout
        .run_receiver(json!([{ "set_frontmatter": ["other.md", "spec", "{{ spec }}"] }]))
        .succeeded();

    assert_eq!(frontmatter_of(&checkout.read("docs/other.md"))["spec"], json!("&/sub/mod.md"));
    let (selected, body) = checkout.reread("docs/other.md");
    assert_eq!(selected, checkout.mod_md());
    assert_eq!(body, format!("ABS={}", absolute_text(&checkout.mod_md())));
}

/// A caller's lazy file planned from the launch root is stored so that the
/// destination plans the same missing file, not one beside itself.
#[test]
fn file_value_lazy_planned_file_from_another_directory_stores_the_repository_rooted_reference() {
    let checkout = Checkout::new();

    checkout
        .run(
            RECEIVER,
            &[("spec", "sub/mod.md"), ("out", "sub/new.md")],
            json!([{ "set_frontmatter": ["../notes/other.md", "out", "{{ out }}"] }]),
            &checkout.root,
        )
        .succeeded();

    let stored = frontmatter_of(&checkout.read("notes/other.md"))["out"].clone();
    assert_eq!(stored, json!("&/sub/new.md"));
    let destination = context_at(&checkout.root).for_source(checkout.root.join("notes").join("other.md"));
    let reference = FileReference::new(stored.as_str().unwrap()).unwrap();
    assert_eq!(reference.resolve_in_context(&destination).unwrap(), None, "the file is still missing");
    let planned = reference.plan_local_target(&destination).expect("the stored reference plans a file");
    assert_eq!(planned.path(), checkout.root.join("sub").join("new.md"));
    assert!(!checkout.root.join("notes").join("sub").join("new.md").exists());
}

/// A destination in a checkout nested inside the mutation root reads `&/` as
/// its own root, so the faithful absolute reference is stored.
#[test]
fn file_value_destination_in_a_nested_checkout_stores_an_absolute_reference() {
    let checkout = Checkout::new();
    gix::init(checkout.root.join("nested")).expect("initialize the nested repository");
    checkout.write("nested/docs/other.md", "---\ntitle: nested\n---\nBody\n");

    checkout
        .run_receiver(json!([{ "set_frontmatter": ["../nested/docs/other.md", "spec", "{{ spec }}"] }]))
        .succeeded();

    let stored = frontmatter_of(&checkout.read("nested/docs/other.md"))["spec"].clone();
    // A stored absolute reference uses `/` wherever that keeps the name.
    assert_eq!(stored, json!(biscuit_file::faithful_path_text(&checkout.mod_md()).unwrap()));
    let (selected, _) = checkout.reread("nested/docs/other.md");
    assert_eq!(selected, checkout.mod_md());
}

/// Every bound leaf of a nested structured value is stored as a reference,
/// in frontmatter and in a JSON Lines record; unbound text stays as it is.
#[test]
fn file_value_nested_leaves_and_jsonl_records_store_references() {
    let checkout = Checkout::new();

    checkout
        .run_receiver(json!([
            { "set": { "files": { "main": "{{ spec }}", "list": ["{{ spec }}", "sub/mod.md"], "note": "{{ spec }}!" } } },
            { "set_frontmatter": ["other.md", "files", "{{ files }}"] },
            { "append_jsonl": ["log.jsonl", "{{ files }}"] },
        ]))
        .succeeded();

    let expected = json!({ "main": "&/sub/mod.md", "list": ["&/sub/mod.md", "sub/mod.md"], "note": "sub/mod.md!" });
    assert_eq!(frontmatter_of(&checkout.read("docs/other.md"))["files"], expected);
    let line: Value = serde_json::from_str(checkout.read("docs/log.jsonl").trim()).unwrap();
    assert_eq!(line, expected);
}

/// A write to the running document stores the reference on disk while the
/// live state keeps the value as it was read, with its file: a later
/// `absolute()` of the written key reads the bound file, not the neighbor.
#[test]
fn file_value_write_to_the_active_document_keeps_the_live_binding() {
    let checkout = Checkout::new();

    let ran = checkout
        .run_receiver(json!([
            { "set_frontmatter": ["prompt.md", "copy", "{{ spec }}"] },
            { "set": { "where": "{{ absolute(copy) }}" } },
        ]))
        .succeeded();

    assert_eq!(frontmatter_of(&checkout.read("docs/prompt.md"))["copy"], json!("&/sub/mod.md"));
    assert_eq!(ran.live("copy"), json!("sub/mod.md"));
    assert_eq!(ran.live.bindings().get(&[key("copy")]).map(|file| file.path().to_path_buf()), Some(checkout.mod_md()));
    assert_eq!(ran.live("where"), json!(absolute_text(&checkout.mod_md())));
}

/// A bound target outside the mutation root fails before anything is
/// written, although its spelling would select a file inside the root.
#[test]
fn file_value_bound_target_outside_the_mutation_root_fails_before_writing() {
    let checkout = Checkout::new();
    let docs = checkout.root.join("docs");
    let before = (checkout.read("sub/mod.md"), checkout.read("docs/sub/mod.md"));

    let ran = checkout.run(
        RECEIVER,
        &[("spec", "sub/mod.md")],
        json!([{ "set_frontmatter": ["{{ spec }}", "touched", true] }]),
        &docs,
    );

    let error = ran.outcome.action_error.expect("the write is refused");
    assert_eq!(error.to_value()["code"], json!("system/file/not-allowed"), "{}", error.to_value());
    assert_eq!((checkout.read("sub/mod.md"), checkout.read("docs/sub/mod.md")), before);
}

/// A plain write equal to a file's spelling replaces its identity: the value
/// then resolves by ordinary lookup, which here finds the neighbor, while a
/// whole-value copy still reads the bound file.
#[test]
fn file_value_equal_text_plain_set_clears_the_identity() {
    let checkout = Checkout::new();

    let ran = checkout
        .run_receiver(json!([
            { "set": { "copy": "{{ spec }}" } },
            { "set": { "spec": "sub/mod.md" } },
            { "set": { "plain": "{{ absolute(spec) }}", "copied": "{{ absolute(copy) }}" } },
        ]))
        .succeeded();

    assert_eq!(ran.live("spec"), json!("sub/mod.md"));
    assert!(ran.live.bindings().get(&[key("spec")]).is_none());
    assert_eq!(ran.live("plain"), json!(absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"))));
    assert_eq!(ran.live("copied"), json!(absolute_text(&checkout.mod_md())));
}

/// A bound leaf whose every spelling would read as something else (here a
/// directory literally named `{{UNDECLARED_FILE_ROOT}}`, which a reference
/// reads as an environment expansion) fails with the registered error before
/// the destination or the live state changes.
#[test]
fn file_value_unrepresentable_leaf_fails_before_any_change() {
    let checkout = Checkout::new();
    let deep = checkout.write("{{UNDECLARED_FILE_ROOT}}/deep.md", "found by a search\n");
    let before = checkout.read("docs/other.md");

    // The eager recursive search a `file(eager)` value runs, bound as the
    // composition binds it. (Composed through a caller value, the spelling's
    // literal `{{…}}` is interpolated again, so the binding is seeded here.)
    let launch = context_at(&checkout.root);
    let target = FileReference::new("%deep.md")
        .unwrap()
        .resolve_detailed(&launch)
        .selected_local_target()
        .expect("the search selects the file");
    assert_eq!(target.path(), deep.as_path());
    let file = FileValue::new(target, launch, vec![key("found")], None, FileValueMode::Eager);
    let spelling = "{{UNDECLARED_FILE_ROOT}}/deep.md";
    let ran = checkout.run_seeded(
        RECEIVER,
        &[("spec", "sub/mod.md")],
        json!([
            { "set": { "files": { "main": "{{ found }}" } } },
            { "set_frontmatter": ["other.md", "files", "{{ files }}"] },
            { "set_frontmatter": ["prompt.md", "files", "{{ files }}"] },
        ]),
        &checkout.root,
        |frontmatter| frontmatter.insert_evaluated("found".into(), EvaluatedValue::file(spelling, file)),
    );

    let error = ran.outcome.action_error.expect("the write is refused");
    let event = error.to_value();
    assert_eq!(event["code"], json!("system/file/unrepresentable-reference"), "{event}");
    assert_eq!(event["detail"]["property"], json!("/main"), "{event}");
    assert_eq!(event["detail"]["reference"], json!("%deep.md"), "{event}");
    let destination = event["detail"]["destination"].as_str().expect("the destination is named").replace('\\', "/");
    assert!(destination.ends_with("docs/other.md"), "{event}");
    assert_eq!(checkout.read("docs/other.md"), before);
    assert!(deep.is_file());
    // The `set` before it ran; the refused write changed nothing live.
    assert_eq!(ran.live.bindings().get(&[key("files"), key("main")]).map(|file| file.path().to_path_buf()), Some(deep));
    assert!(frontmatter_of(&checkout.read("docs/prompt.md")).get("files").is_none());
}
