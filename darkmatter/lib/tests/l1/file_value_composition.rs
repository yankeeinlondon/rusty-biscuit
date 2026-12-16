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
use darkmatter::markdown::compose::shell_expansion::types::{
    ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest,
};
use darkmatter::markdown::compose::{
    CallerInputRecord, CallerInputRecords, ComposeContext, ComposeOptions, ComposeReport, FileValueMode,
    ShellExpansionError, ValuePathSegment,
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
        self.compose_with(document, launch, supplied, |options| options)
    }

    /// [`Self::compose`], with `extra` changing the options first.
    fn compose_with(
        &self,
        document: &str,
        launch: &Path,
        supplied: &[(&str, &str)],
        extra: impl FnOnce(ComposeOptions) -> ComposeOptions,
    ) -> (Markdown, ComposeReport) {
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
        let request = request_at(launch, extra(options));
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

/// Answers every shell request with a one-time approval.
struct AllowAll;

impl ShellApprovalHandler for AllowAll {
    fn approve(&self, _request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        Ok(ShellApprovalDecision::AllowOnce)
    }
}

/// A document's own eager file at `at`, read by `dirty` and copied whole to
/// `copy`: both show the staged root `sub/mod.md`, never the receiver's
/// neighbor `docs/sub/mod.md`, and both carry its identity.
fn assert_document_file(checkout: &Checkout, composed: &Markdown, report: &ComposeReport, at: &[ValuePathSegment]) {
    let selected = checkout.root.join("sub").join("mod.md");
    let fm = Value::Object(composed.frontmatter().as_map().clone().into_iter().collect());
    let pointer: String = at
        .iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => format!("/{key}"),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect();
    assert_eq!(fm.pointer(&pointer), Some(&json!("sub/mod.md")), "{pointer} in {fm}");
    assert_eq!(fm["copy"], json!("sub/mod.md"), "{fm}");
    assert_eq!(fm["dirty"], json!(true), "{fm}");
    let bound = report.file_values.get(at).unwrap_or_else(|| panic!("{pointer} is bound: {:?}", report.file_values));
    assert_eq!(bound.path(), selected.as_path());
    assert_eq!(bound.mode(), FileValueMode::Eager);
    assert!(bound.supplier().is_none(), "the document wrote {pointer}");
    let copy = report.file_values.get(&[key("copy")]).expect("the direct copy carries the file");
    assert_eq!(copy.path(), selected.as_path());
    let body = composed.content();
    let absolute = biscuit_file::to_forward_slash_string(&selected);
    assert!(
        body.contains(&format!("ABS={}", selected.to_string_lossy())) || body.contains(&format!("ABS={absolute}")),
        "{body}"
    );
}

/// R1-F1.1: an eager scalar an expression produces is spelled and bound
/// before `dirty` and `copy` read it.
#[test]
fn file_value_document_expression_scalar_is_materialized_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  spec: file(required; eager)
base: ../sub
spec: \"{{ base + '/mod.md' }}\"
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
copy: \"{{ spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("spec")]);
}

/// R1-F1.2: a literal eager leaf of an inline mapping.
#[test]
fn file_value_document_inline_mapping_leaf_is_materialized() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    spec: file(required; eager)
paths:
  spec: ../sub/mod.md
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R1-F1.3: the same leaf through an imported named mapping type.
#[test]
fn file_value_document_imported_mapping_type_leaf_is_materialized() {
    let checkout = Checkout::new();
    checkout.write("types/types.yaml", "kind: schema\ntypes:\n  Paths:\n    spec: file(required; eager)\n");
    let document = "---
$schema:
  paths: Paths@../types/types.yaml
paths:
  spec: ../sub/mod.md
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R1-F1.4: the same leaf as a keyed dictionary's value.
#[test]
fn file_value_document_dictionary_value_is_materialized() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    \"<string>\": file(eager)
paths:
  main: ../sub/mod.md
dirty: \"{{ contains(ctx.dirty_files, paths.main) }}\"
copy: \"{{ paths.main }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("main")]);
}

/// R1-F1.5: a mapping leaf an expression produces.
#[test]
fn file_value_document_expression_mapping_leaf_is_materialized() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    spec: file(required; eager)
base: ../sub
paths:
  spec: \"{{ base + '/mod.md' }}\"
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R1-F1.6: a literal leaf is bound although a sibling still holds a
/// template, and keeps its binding when that sibling resolves.
#[test]
fn file_value_document_literal_leaf_beside_a_templated_sibling_is_materialized() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    spec: file(required; eager)
    label: string
paths:
  spec: ../sub/mod.md
  label: \"{{ 'the spec' }}\"
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
    assert_eq!(frontmatter(&composed, "paths")["label"], json!("the spec"));
}

/// R1-F1.7: an array item an expression produces keeps its position.
#[test]
fn file_value_document_expression_array_item_is_materialized() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  specs: file(eager)[]
base: ../sub
specs:
  - ../sub/new.md
  - \"{{ base + '/mod.md' }}\"
dirty: \"{{ contains(ctx.dirty_files, specs[1]) }}\"
copy: \"{{ specs[1] }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("specs"), ValuePathSegment::Index(1)]);
    assert_eq!(frontmatter(&composed, "specs")[0], json!("sub/new.md"));
    let first = report.file_values.get(&[key("specs"), ValuePathSegment::Index(0)]).expect("the literal item is bound");
    assert_eq!(first.path(), checkout.root.join("sub").join("new.md").as_path());
}

/// R1-F1.8: a nested eager default is inserted and bound before dependents.
#[test]
fn file_value_document_nested_default_is_materialized_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    spec: file(eager; default(../sub/mod.md))
    label: string
paths:
  label: the spec
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R1-F1.9: a frontmatter command's output is materialized before the
/// expressions deferred until it ran.
#[test]
fn file_value_document_shell_output_is_materialized_before_deferred_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  spec: file(required; eager)
spec: \"$(printf '%s' ../sub/mod.md)\"
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
copy: \"{{ spec }}\"
---
ABS={{ absolute(copy) }}
";
    let root = checkout.root.clone();
    let (composed, report) = checkout.compose_with(document, &checkout.root, &[], |options| {
        options
            .with_config_snapshot(crate::request_support::shell_config(&root, &[]))
            .with_shell_working_directory(&root)
            .with_shell_approval_handler(std::sync::Arc::new(AllowAll))
    });
    assert_document_file(&checkout, &composed, &report, &[key("spec")]);
}

/// R1-F1.10: an eager file in the root-union arm a templated discriminator
/// selects is bound once interpolation selects that arm.
#[test]
fn file_value_document_root_union_arm_selected_by_a_template_is_materialized() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  - kind: literal(spec)
    spec: file(required; eager)
  - kind: literal(note)
    spec: string
kind: \"{{ 'sp' + 'ec' }}\"
spec: ../sub/mod.md
dirty: \"{{ kind == 'spec' && contains(ctx.dirty_files, spec) }}\"
copy: \"{{ spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("spec")]);
}

/// A document's own lazy literal keeps its authored text and is bound to
/// nothing, beside an eager value that is.
#[test]
fn file_value_document_lazy_literal_keeps_its_text_and_no_binding() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    out: file
    spec: file(eager)
paths:
  out: ./out/new.md
  spec: ../sub/mod.md
---
{{ paths.out }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_eq!(frontmatter(&composed, "paths")["out"], json!("./out/new.md"));
    assert_eq!(frontmatter(&composed, "paths")["spec"], json!("sub/mod.md"));
    assert!(report.file_values.get(&[key("paths"), key("out")]).is_none());
    assert!(report.file_values.get(&[key("paths"), key("spec")]).is_some());
}

/// Records each command's resolved bytes and approves it once.
#[derive(Default)]
struct Recording(std::sync::Mutex<Vec<String>>);

impl ShellApprovalHandler for Recording {
    fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        self.0.lock().unwrap().push(request.normalized_exact);
        Ok(ShellApprovalDecision::AllowOnce)
    }
}

/// R1-F1.15: a frontmatter command reading an eager file an expression
/// produced is collected for approval as the bytes it runs: the spelling
/// and the selected entry's absolute path, never the authored text or the
/// receiver's neighbor.
#[test]
fn file_value_preflight_approves_the_bytes_a_materialized_file_runs_with() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  spec: file(required; eager)
base: ../sub
spec: \"{{ base + '/mod.md' }}\"
plain: \"$(printf '%s' '{{ spec }}')\"
abs: \"$(printf '%s' '{{ absolute(spec) }}')\"
---
{{ plain }} {{ abs }}
";
    let root = checkout.root.clone();
    let recording = std::sync::Arc::new(Recording::default());
    let shell = |options: ComposeOptions, handler: std::sync::Arc<Recording>| {
        options
            .with_config_snapshot(crate::request_support::shell_config(&root, &[]))
            .with_shell_working_directory(&root)
            .with_shell_approval_handler(handler)
    };
    let (composed, _) = checkout.compose_with(document, &checkout.root, &[], |options| shell(options, recording.clone()));
    // `absolute()` keeps the native spelling (`\` on Windows), unlike the
    // file value's own `/` spelling.
    let selected = checkout.root.join("sub").join("mod.md").to_string_lossy().into_owned();
    assert_eq!(frontmatter(&composed, "plain"), json!("sub/mod.md"));
    assert_eq!(frontmatter(&composed, "abs"), json!(selected));
    let mut executed = recording.0.lock().unwrap().clone();

    let path = checkout.root.join("docs").join("prompt.md");
    let options = shell(
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document)).with_source_file(&path),
        std::sync::Arc::new(Recording::default()),
    );
    let request = request_at(&checkout.root, options);
    let mut collected: Vec<String> = darkmatter::markdown::compose::collect_shell_commands(
        &Markdown::try_from(path.as_path()).unwrap(),
        &request,
    )
    .expect("preflight collects")
    .into_iter()
    .map(|entry| entry.normalized)
    .collect();
    executed.sort();
    collected.sort();
    assert_eq!(collected, executed);
    assert!(collected.iter().any(|command| command.contains("sub/mod.md") && !command.contains("docs/sub")), "{collected:?}");
    // A native Windows path is double-quoted with its backslashes escaped
    // when it is rendered into the command.
    assert!(collected.iter().any(|command| command.replace("\\\\", "\\").contains(&selected)), "{collected:?}");
}

/// R1-F1.19: a caller's value that is itself a template (`spec='{{ … }}'`)
/// resolves once it is evaluated, from the caller's launch directory: the run
/// shows the launch checkout's spelling and keeps the caller's file, never the
/// receiver's neighbor `docs/sub/mod.md`, before `dirty` and `copy` read it.
#[test]
fn file_value_caller_template_is_selected_from_the_launch_directory() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  spec: file(required; eager)
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
copy: \"{{ spec }}\"
---
ABS={{ absolute(copy) }}
";
    let selected = checkout.root.join("sub").join("mod.md");
    let sub = checkout.root.join("sub");
    for (launch, raw) in [
        (checkout.root.as_path(), "{{ 'sub/' + 'mod.md' }}"),
        (sub.as_path(), "{{ 'mod' + '.md' }}"),
    ] {
        let case = format!("`{raw}` from {}", launch.display());
        let (composed, report) = checkout.compose(document, launch, &[("spec", raw)]);
        assert_eq!(frontmatter(&composed, "spec"), json!("sub/mod.md"), "{case}");
        assert_eq!(frontmatter(&composed, "copy"), json!("sub/mod.md"), "{case}");
        assert_eq!(frontmatter(&composed, "dirty"), json!(true), "{case}");
        let bound = report
            .file_values
            .get(&[key("spec")])
            .unwrap_or_else(|| panic!("{case}: spec is bound: {:?}", report.file_values));
        assert_eq!(bound.path(), selected.as_path(), "{case}");
        assert!(bound.supplier().is_some(), "{case}: a caller supplied it");
        let copy = report.file_values.get(&[key("copy")]).expect("the direct copy carries the file");
        assert_eq!(copy.path(), selected.as_path(), "{case}");
        let body = composed.content();
        let shown = biscuit_file::to_forward_slash_string(&selected);
        assert!(
            body.contains(&format!("ABS={}", selected.to_string_lossy())) || body.contains(&format!("ABS={shown}")),
            "{case}: {body}"
        );
    }
}

/// R2-F1.2: an eager default below a list item is inserted at that item's
/// index and bound before `dirty` and `copy` read it.
#[test]
fn file_value_default_inside_a_list_item_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths: \"{ spec: file(eager; default(../sub/mod.md)), label: string }[]\"
paths:
  - label: the spec
dirty: \"{{ contains(ctx.dirty_files, paths[0].spec) }}\"
copy: \"{{ paths[0].spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), ValuePathSegment::Index(0), key("spec")]);
    assert_eq!(frontmatter(&composed, "paths")[0]["label"], json!("the spec"));
}

/// R2-F1.3: the same list through an imported named type.
#[test]
fn file_value_default_inside_an_imported_list_item_is_bound_before_dependents() {
    let checkout = Checkout::new();
    checkout.write(
        "types/types.yaml",
        "kind: schema\ntypes:\n  Paths:\n    spec: file(eager; default(../sub/mod.md))\n    label: string\n",
    );
    let document = "---
$schema:
  paths: \"(Paths@../types/types.yaml)[]\"
paths:
  - label: the spec
dirty: \"{{ contains(ctx.dirty_files, paths[0].spec) }}\"
copy: \"{{ paths[0].spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), ValuePathSegment::Index(0), key("spec")]);
}

/// R2-F1.4: a container an expression produces exposes a default, which is
/// bound before the keys that read it.
#[test]
fn file_value_default_exposed_by_an_evaluated_container_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    spec: file(eager; default(../sub/mod.md))
    label: string
paths: \"{{ {label: 'the spec'} }}\"
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R2-F1.15: a default beside a sibling template in the same container is
/// bound once that container resolves, before its readers.
#[test]
fn file_value_default_beside_a_sibling_template_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths:
    spec: file(eager; default(../sub/mod.md))
    label: string
paths:
  label: \"{{ 'the ' + 'spec' }}\"
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
    assert_eq!(frontmatter(&composed, "paths")["label"], json!("the spec"));
}

const CONTAINER_RECEIVER: &str = "---
$schema:
  paths:
    spec: file(eager; default(../sub/mod.md))
    label: string
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";

/// R2-F1.5: a caller supplies the container and the schema the missing leaf,
/// which resolves from the document's schema, not the caller's launch
/// directory, and is bound before its readers.
#[test]
fn file_value_default_below_a_caller_container_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let sub = checkout.root.join("sub");
    for launch in [checkout.root.as_path(), sub.as_path()] {
        let (composed, report) = checkout.compose_with(CONTAINER_RECEIVER, launch, &[], |options| {
            options.with_set_overrides(json!({ "paths": { "label": "the spec" } }))
        });
        assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
        assert_eq!(frontmatter(&composed, "paths")["label"], json!("the spec"));
    }
}

/// R2-F1.5 (data overrides): the same container supplied as data.
#[test]
fn file_value_default_below_a_data_override_container_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let (composed, report) = checkout.compose_with(CONTAINER_RECEIVER, &checkout.root, &[], |options| {
        options.with_data_overrides(json!({ "paths": { "label": "the spec" } }))
    });
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// A relative default declared in `types/types.yaml`: the declaring
/// folder's `note.md`, never the document's same-named `docs/note.md`.
fn note_types(checkout: &Checkout) {
    checkout.write(
        "types/types.yaml",
        "kind: schema\ntypes:\n  Paths:\n    spec: file(eager; default(./note.md))\n    label: string\n",
    );
    checkout.write("types/note.md", "the declaration's note\n");
    checkout.write("docs/note.md", "the receiver's note\n");
}

/// The declaring file's `types/note.md` at `at`, copied to `copy`.
fn assert_declared_note(checkout: &Checkout, composed: &Markdown, report: &ComposeReport, at: &[ValuePathSegment]) {
    let fm = Value::Object(composed.frontmatter().as_map().clone().into_iter().collect());
    assert_eq!(fm["copy"], json!("types/note.md"), "{fm}");
    let note = checkout.root.join("types").join("note.md");
    let bound = report.file_values.get(at).unwrap_or_else(|| panic!("{at:?} is bound: {:?}", report.file_values));
    assert_eq!(bound.path(), note.as_path());
    let copy = report.file_values.get(&[key("copy")]).expect("the direct copy carries the file");
    assert_eq!(copy.path(), note.as_path());
}

/// R2-F1.11: an imported default inside a list item resolves beside the
/// schema file that declares it.
#[test]
fn file_value_imported_list_item_default_resolves_from_its_declaring_file() {
    let checkout = Checkout::new();
    note_types(&checkout);
    let document = "---
$schema:
  paths: \"(Paths@../types/types.yaml)[]\"
paths:
  - label: the note
copy: \"{{ paths[0].spec }}\"
---
{{ copy }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_declared_note(&checkout, &composed, &report, &[key("paths"), ValuePathSegment::Index(0), key("spec")]);
}

/// R2-F1.11: the same default below a dictionary's pattern key.
#[test]
fn file_value_imported_dictionary_default_resolves_from_its_declaring_file() {
    let checkout = Checkout::new();
    note_types(&checkout);
    let document = "---
$schema:
  paths:
    \"<string>\": Paths@../types/types.yaml
paths:
  main:
    label: the note
copy: \"{{ paths.main.spec }}\"
---
{{ copy }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_declared_note(&checkout, &composed, &report, &[key("paths"), key("main"), key("spec")]);
}

/// R2-F1.20: the same default below a pattern key directly under `$schema`,
/// whose top-level key no literal property names.
#[test]
fn file_value_imported_root_pattern_default_resolves_from_its_declaring_file() {
    for pattern in ["<string>", "<starting::ma>"] {
        let checkout = Checkout::new();
        note_types(&checkout);
        let document = format!(
            "---
$schema:
  copy: string
  \"{pattern}\": Paths@../types/types.yaml
main:
  label: the note
copy: \"{{{{ main.spec }}}}\"
---
{{{{ copy }}}}
"
        );
        let (composed, report) = checkout.compose(&document, &checkout.root, &[]);
        assert_declared_note(&checkout, &composed, &report, &[key("main"), key("spec")]);
    }
}

/// R2-F1.12: an imported default a container exposed only once evaluated
/// still resolves beside its declaring file.
#[test]
fn file_value_imported_default_exposed_by_an_evaluated_container_resolves_from_its_declaring_file() {
    let checkout = Checkout::new();
    note_types(&checkout);
    let document = "---
$schema:
  paths: Paths@../types/types.yaml
paths: \"{{ {label: 'the note'} }}\"
copy: \"{{ paths.spec }}\"
---
{{ copy }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_declared_note(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R2-F1.13: the root-union arm a templated discriminator selects supplies an
/// eager default, bound before the readers of that discriminator.
#[test]
fn file_value_default_of_a_root_union_arm_selected_by_a_template_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  - kind: literal(spec)
    spec: file(eager; default(../sub/mod.md))
  - kind: literal(note)
    spec: string
kind: \"{{ 'sp' + 'ec' }}\"
dirty: \"{{ kind == 'spec' && contains(ctx.dirty_files, spec) }}\"
copy: \"{{ kind == 'spec' ? spec : '' }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("spec")]);
}

/// R2-F1.14: a default every arm of a property union declares alike is one
/// default, bound before its readers.
#[test]
fn file_value_default_declared_by_several_union_arms_is_bound_before_dependents() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths: \"{ spec: file(eager; default(../sub/mod.md)), label: string } | { spec: file(eager; default(../sub/mod.md)), count: number }\"
paths:
  label: the spec
dirty: \"{{ contains(ctx.dirty_files, paths.spec) }}\"
copy: \"{{ paths.spec }}\"
---
ABS={{ absolute(copy) }}
";
    let (composed, report) = checkout.compose(document, &checkout.root, &[]);
    assert_document_file(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// R2-F1.7: a frontmatter command reading a list item's eager default is
/// collected for approval with the bytes it runs.
#[test]
fn file_value_preflight_collects_a_list_item_default() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  paths: \"{ spec: file(eager; default(../sub/mod.md)), label: string }[]\"
paths:
  - label: the spec
copy: \"{{ paths[0].spec }}\"
shown: \"$(printf '%s' '{{ copy }}')\"
---
{{ shown }}
";
    let root = checkout.root.clone();
    let path = checkout.write("docs/prompt.md", document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&root, document))
        .with_source_file(&path)
        .with_config_snapshot(crate::request_support::shell_config(&root, &[]))
        .with_shell_working_directory(&root)
        .with_shell_approval_handler(std::sync::Arc::new(Recording::default()));
    let request = request_at(&root, options);
    let collected: Vec<String> = darkmatter::markdown::compose::collect_shell_commands(
        &Markdown::try_from(path.as_path()).unwrap(),
        &request,
    )
    .expect("preflight collects")
    .into_iter()
    .map(|entry| entry.normalized)
    .collect();
    assert!(
        collected.iter().any(|command| command.contains("sub/mod.md") && !command.contains("docs/sub")),
        "{collected:?}"
    );
}

/// An eager `file` value the document wrote below a root pattern key is
/// materialized like one below a literal property: bound to the entry it
/// selected and spelled for the launch checkout.
#[test]
fn file_value_authored_below_a_root_pattern_key_is_bound() {
    let checkout = Checkout::new();
    note_types(&checkout);
    let document = "---\n$schema:\n  copy: string\n  \"<string>\": Paths@../types/types.yaml\nmain:\n  label: the note\n  spec: ./note.md\ncopy: \"{{ main.spec }}\"\n---\n{{ copy }}\n";

    let (composed, report) = checkout.compose(document, &checkout.root, &[]);

    let note = checkout.root.join("docs").join("note.md");
    assert_eq!(composed.frontmatter().as_map().get("copy"), Some(&json!("docs/note.md")));
    let bound = report.file_values.get(&[key("main"), key("spec")]).expect("the leaf is bound");
    assert_eq!(bound.path(), note.as_path());
}

/// A top-level key a trigger declares literally that the document's root
/// pattern also matches. Both declare `./note.md` for `main.spec`, so the
/// default is one; it resolves beside the literal declaration's file, as
/// validation prefers a literal key over a pattern, even though the document
/// is the higher layer. (A trigger payload cannot declare a root pattern, so
/// the pattern is always the document's.)
#[test]
fn file_value_literal_default_beside_another_layers_root_pattern_resolves_from_the_literal() {
    let inline = "\"{ spec: file(eager; default(./note.md)), label: string }\"";
    let imported = "Paths@../types/types.yaml";
    // (trigger declares, document declares, the literal's note)
    let cases = [(format!("main: {inline}"), format!("\"<string>\": {imported}"), "schemas/note.md")];
    for (trigger, document, expected) in cases {
        let checkout = Checkout::new();
        note_types(&checkout);
        checkout.write("schemas/note.md", "the trigger's note\n");
        checkout.write(
            "schemas/layer.yaml",
            &format!("kind: schema-trigger\nmatch:\n  stage: literal(layered; required)\n$schema:\n  {trigger}\n"),
        );
        let text = format!(
            "---
$schema:
  stage: string
  copy: string
  {document}
stage: layered
main:
  label: the note
copy: \"{{{{ main.spec }}}}\"
---
{{{{ copy }}}}
"
        );
        let (composed, report) = checkout.compose_with(&text, &checkout.root, &[], |options| options.with_trigger_schemas(true));
        let fm = Value::Object(composed.frontmatter().as_map().clone().into_iter().collect());
        assert_eq!(fm["copy"], json!(expected), "trigger {trigger}, document {document}: {fm}");
        let selected = checkout.root.join(expected);
        let bound = report
            .file_values
            .get(&[key("main"), key("spec")])
            .unwrap_or_else(|| panic!("main.spec is bound: {:?}", report.file_values));
        assert_eq!(bound.path(), selected.as_path(), "trigger {trigger}, document {document}");
    }
}

/// How `types/types.yaml` declares `Paths.spec`: a plain eager file, or the
/// same file as one arm of a file-or-literal union.
#[derive(Clone, Copy, Debug)]
enum NoteLeaf {
    Plain,
    Union,
}

/// Which `note.md` files exist and how the default names its file.
#[derive(Clone, Copy, Debug)]
enum NoteLookup {
    /// Only `types/note.md`, beside the declaring schema.
    DeclaringOnly,
    /// `docs/note.md` beside the receiving document too.
    Shadowed,
    /// Only `types/note.md`, named from the repository root (`&/`).
    Rooted,
    /// Only `docs/note.md`, beside the receiving document: the default
    /// selects no file, and the receiver's note never stands in for it.
    ReceiverOnly,
    /// A directory at `types/note.md` and a regular file at `docs/note.md`:
    /// the declaring target is not a regular file.
    DeclaringDirectory,
    /// Nothing at `&/types/note.md`, and a regular file at `docs/note.md`.
    RootedReceiverOnly,
}

impl NoteLookup {
    /// Whether the default selects no regular file from its declaration.
    fn refuses(self) -> bool {
        matches!(self, Self::ReceiverOnly | Self::DeclaringDirectory | Self::RootedReceiverOnly)
    }
}

/// Where the receiving document uses the imported `Paths` type.
#[derive(Clone, Copy, Debug)]
enum NoteShape {
    Mapping,
    List,
    Dictionary,
    RootPattern,
    /// `Paths` against an object arm whose `label` must be `other`.
    ObjectUnion,
    /// A root union whose `kind: note` arm holds `Paths`.
    RootUnion,
}

/// Writes `types/types.yaml` declaring `Paths` with `leaf` and the default
/// `lookup` names, and the note files `lookup` calls for.
fn declared_note_types(checkout: &Checkout, leaf: NoteLeaf, lookup: NoteLookup) {
    let default = match lookup {
        NoteLookup::Rooted | NoteLookup::RootedReceiverOnly => "&/types/note.md",
        NoteLookup::DeclaringOnly | NoteLookup::Shadowed | NoteLookup::ReceiverOnly | NoteLookup::DeclaringDirectory => "./note.md",
    };
    let spec = match leaf {
        NoteLeaf::Plain => format!("file(eager; default({default}))"),
        NoteLeaf::Union => format!("\"file(eager; default({default})) | literal(none)\""),
    };
    checkout.write("types/types.yaml", &format!("kind: schema\ntypes:\n  Paths:\n    spec: {spec}\n    label: string\n"));
    match lookup {
        NoteLookup::DeclaringOnly | NoteLookup::Shadowed | NoteLookup::Rooted => {
            checkout.write("types/note.md", "the declaration's note\n");
        }
        NoteLookup::DeclaringDirectory => fs::create_dir_all(checkout.root.join("types/note.md")).unwrap(),
        NoteLookup::ReceiverOnly | NoteLookup::RootedReceiverOnly => {}
    }
    if matches!(lookup, NoteLookup::Shadowed | NoteLookup::ReceiverOnly | NoteLookup::DeclaringDirectory | NoteLookup::RootedReceiverOnly) {
        checkout.write("docs/note.md", "the receiver's note\n");
    }
}

/// The receiving document for `shape`, and where its default lands.
fn declared_note_document(shape: NoteShape) -> (&'static str, Vec<ValuePathSegment>) {
    match shape {
        NoteShape::Mapping => (
            "---\n$schema:\n  paths: Paths@../types/types.yaml\npaths:\n  label: the note\ncopy: \"{{ paths.spec }}\"\n---\nABS={{ absolute(copy) }}\n",
            vec![key("paths"), key("spec")],
        ),
        NoteShape::List => (
            "---\n$schema:\n  paths: \"(Paths@../types/types.yaml)[]\"\npaths:\n  - label: the note\ncopy: \"{{ paths[0].spec }}\"\n---\nABS={{ absolute(copy) }}\n",
            vec![key("paths"), ValuePathSegment::Index(0), key("spec")],
        ),
        NoteShape::Dictionary => (
            "---\n$schema:\n  paths:\n    \"<string>\": Paths@../types/types.yaml\npaths:\n  main:\n    label: the note\ncopy: \"{{ paths.main.spec }}\"\n---\nABS={{ absolute(copy) }}\n",
            vec![key("paths"), key("main"), key("spec")],
        ),
        NoteShape::RootPattern => (
            "---\n$schema:\n  copy: string\n  \"<string>\": Paths@../types/types.yaml\nmain:\n  label: the note\ncopy: \"{{ main.spec }}\"\n---\nABS={{ absolute(copy) }}\n",
            vec![key("main"), key("spec")],
        ),
        NoteShape::ObjectUnion => (
            "---\n$schema:\n  paths: \"Paths@../types/types.yaml | { label: literal(other), spec: string }\"\npaths:\n  label: the note\ncopy: \"{{ paths.spec }}\"\n---\nABS={{ absolute(copy) }}\n",
            vec![key("paths"), key("spec")],
        ),
        NoteShape::RootUnion => (
            "---\n$schema:\n  - kind: literal(note)\n    paths: Paths@../types/types.yaml\n    copy: string\n  - kind: literal(other)\n    paths: string\n    copy: string\nkind: note\npaths:\n  label: the note\ncopy: \"{{ paths.spec }}\"\n---\nABS={{ absolute(copy) }}\n",
            vec![key("paths"), key("spec")],
        ),
    }
}

/// R3-F1: an imported default reached through `shape` binds the declaring
/// folder's `types/note.md`, whichever arm, branch, or verdict judges it,
/// and its readers see that spelling and identity.
fn assert_declared_note_case(shape: NoteShape, leaf: NoteLeaf, lookup: NoteLookup) {
    let checkout = Checkout::new();
    declared_note_types(&checkout, leaf, lookup);
    let (document, at) = declared_note_document(shape);
    let path = checkout.write("docs/prompt.md", document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document))
        .with_source_file(&path);
    let request = request_at(&checkout.root, options);
    let composed = Markdown::try_from(path.as_path()).unwrap().compose_with(&request);
    if lookup.refuses() {
        let error = composed.expect_err("the default selects no file from its declaration");
        assert_refused_at_default(&checkout, &error, &at, leaf, &format!("{shape:?}/{leaf:?}/{lookup:?}"));
        return;
    }
    let (composed, report) = composed.unwrap_or_else(|error| panic!("{shape:?}/{leaf:?}/{lookup:?} composes: {error:?}"));
    assert_declared_note(&checkout, &composed, &report, &at);
    let fm = Value::Object(composed.frontmatter().as_map().clone().into_iter().collect());
    let pointer: String = at
        .iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => format!("/{key}"),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect();
    assert_eq!(fm.pointer(&pointer), Some(&json!("types/note.md")), "{pointer} in {fm}");
    let note = checkout.root.join("types").join("note.md");
    let body = composed.content();
    let forward = biscuit_file::to_forward_slash_string(&note);
    assert!(
        body.contains(&format!("ABS={}", note.to_string_lossy())) || body.contains(&format!("ABS={forward}")),
        "{body}"
    );
}

/// R4-F1: `error` refuses the imported default at `at` as the default's.
/// A plain leaf's problem is the missing file, looked up beside
/// `types/types.yaml`, never beside the receiving document; a union leaf's is
/// the union's, as when no note exists anywhere.
fn assert_refused_at_default(
    checkout: &Checkout,
    error: &darkmatter::markdown::MarkdownError,
    at: &[ValuePathSegment],
    leaf: NoteLeaf,
    case: &str,
) {
    let darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. } = error else {
        panic!("{case}: {error:?}");
    };
    let pointer: String = at
        .iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => format!("/{key}"),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect();
    let problem = problems
        .iter()
        .find(|problem| problem.path == pointer && problem.default.is_some())
        .unwrap_or_else(|| panic!("{case}: no problem at the default {pointer}: {problems:?}"));
    if matches!(leaf, NoteLeaf::Union) {
        return;
    }
    assert_eq!(problem.code, simplified_schema::ValidationProblemCode::InvalidFileReference, "{case}: {problem:?}");
    let Some(simplified_schema::FileReferenceDiagnostic::NoMatch { resolved_from, .. }) = &problem.file_reference else {
        panic!("{case}: {problem:?}");
    };
    assert_eq!(resolved_from.as_deref(), Some(checkout.root.join("types").as_path()), "{case}: {problem:?}");
}

macro_rules! declared_note_cases {
    ($($name:ident: $shape:ident, $leaf:ident, $lookup:ident;)*) => {
        $(
            #[test]
            fn $name() {
                assert_declared_note_case(NoteShape::$shape, NoteLeaf::$leaf, NoteLookup::$lookup);
            }
        )*
    };
}

// R3-F1.1–.7 (declaring-only), R3-F1.8 (shadowed), R3-F1.9 (rooted), and
// R3-F1.10 (the plain leaves of the four non-union shapes, declaring-only).
declared_note_cases! {
    file_value_declared_note_mapping_plain_declaring_only: Mapping, Plain, DeclaringOnly;
    file_value_declared_note_mapping_union_declaring_only: Mapping, Union, DeclaringOnly;
    file_value_declared_note_list_plain_declaring_only: List, Plain, DeclaringOnly;
    file_value_declared_note_list_union_declaring_only: List, Union, DeclaringOnly;
    file_value_declared_note_dictionary_plain_declaring_only: Dictionary, Plain, DeclaringOnly;
    file_value_declared_note_dictionary_union_declaring_only: Dictionary, Union, DeclaringOnly;
    file_value_declared_note_root_pattern_plain_declaring_only: RootPattern, Plain, DeclaringOnly;
    file_value_declared_note_root_pattern_union_declaring_only: RootPattern, Union, DeclaringOnly;
    file_value_declared_note_object_union_plain_declaring_only: ObjectUnion, Plain, DeclaringOnly;
    file_value_declared_note_object_union_union_declaring_only: ObjectUnion, Union, DeclaringOnly;
    file_value_declared_note_root_union_plain_declaring_only: RootUnion, Plain, DeclaringOnly;
    file_value_declared_note_root_union_union_declaring_only: RootUnion, Union, DeclaringOnly;
    file_value_declared_note_mapping_plain_shadowed: Mapping, Plain, Shadowed;
    file_value_declared_note_mapping_union_shadowed: Mapping, Union, Shadowed;
    file_value_declared_note_list_plain_shadowed: List, Plain, Shadowed;
    file_value_declared_note_list_union_shadowed: List, Union, Shadowed;
    file_value_declared_note_dictionary_plain_shadowed: Dictionary, Plain, Shadowed;
    file_value_declared_note_dictionary_union_shadowed: Dictionary, Union, Shadowed;
    file_value_declared_note_root_pattern_plain_shadowed: RootPattern, Plain, Shadowed;
    file_value_declared_note_root_pattern_union_shadowed: RootPattern, Union, Shadowed;
    file_value_declared_note_object_union_plain_shadowed: ObjectUnion, Plain, Shadowed;
    file_value_declared_note_object_union_union_shadowed: ObjectUnion, Union, Shadowed;
    file_value_declared_note_root_union_plain_shadowed: RootUnion, Plain, Shadowed;
    file_value_declared_note_root_union_union_shadowed: RootUnion, Union, Shadowed;
    file_value_declared_note_mapping_plain_rooted: Mapping, Plain, Rooted;
    file_value_declared_note_mapping_union_rooted: Mapping, Union, Rooted;
    file_value_declared_note_list_plain_rooted: List, Plain, Rooted;
    file_value_declared_note_list_union_rooted: List, Union, Rooted;
    file_value_declared_note_dictionary_plain_rooted: Dictionary, Plain, Rooted;
    file_value_declared_note_dictionary_union_rooted: Dictionary, Union, Rooted;
    file_value_declared_note_root_pattern_plain_rooted: RootPattern, Plain, Rooted;
    file_value_declared_note_root_pattern_union_rooted: RootPattern, Union, Rooted;
    file_value_declared_note_object_union_plain_rooted: ObjectUnion, Plain, Rooted;
    file_value_declared_note_object_union_union_rooted: ObjectUnion, Union, Rooted;
    file_value_declared_note_root_union_plain_rooted: RootUnion, Plain, Rooted;
    file_value_declared_note_root_union_union_rooted: RootUnion, Union, Rooted;
}

// R4-F1.1–.6 (receiver-only note), R4-F1.10 (a directory where the default
// points), and R4-F1.24 (repository-rooted, receiver-only note): refused at
// the default, judged from its declaration.
declared_note_cases! {
    file_value_declared_note_mapping_plain_receiver_only: Mapping, Plain, ReceiverOnly;
    file_value_declared_note_mapping_union_receiver_only: Mapping, Union, ReceiverOnly;
    file_value_declared_note_list_plain_receiver_only: List, Plain, ReceiverOnly;
    file_value_declared_note_list_union_receiver_only: List, Union, ReceiverOnly;
    file_value_declared_note_dictionary_plain_receiver_only: Dictionary, Plain, ReceiverOnly;
    file_value_declared_note_dictionary_union_receiver_only: Dictionary, Union, ReceiverOnly;
    file_value_declared_note_root_pattern_plain_receiver_only: RootPattern, Plain, ReceiverOnly;
    file_value_declared_note_root_pattern_union_receiver_only: RootPattern, Union, ReceiverOnly;
    file_value_declared_note_object_union_plain_receiver_only: ObjectUnion, Plain, ReceiverOnly;
    file_value_declared_note_object_union_union_receiver_only: ObjectUnion, Union, ReceiverOnly;
    file_value_declared_note_root_union_plain_receiver_only: RootUnion, Plain, ReceiverOnly;
    file_value_declared_note_root_union_union_receiver_only: RootUnion, Union, ReceiverOnly;
    file_value_declared_note_mapping_plain_declaring_directory: Mapping, Plain, DeclaringDirectory;
    file_value_declared_note_mapping_union_declaring_directory: Mapping, Union, DeclaringDirectory;
    file_value_declared_note_root_union_union_declaring_directory: RootUnion, Union, DeclaringDirectory;
    file_value_declared_note_mapping_plain_rooted_receiver_only: Mapping, Plain, RootedReceiverOnly;
    file_value_declared_note_mapping_union_rooted_receiver_only: Mapping, Union, RootedReceiverOnly;
}

/// Composes `document` at `docs/prompt.md` from the checkout root, failing
/// with the composition error.
fn compose_note(checkout: &Checkout, document: &str, triggers: bool) -> (Markdown, ComposeReport) {
    let path = checkout.write("docs/prompt.md", document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document))
        .with_source_file(&path)
        .with_trigger_schemas(triggers);
    let request = request_at(&checkout.root, options);
    Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&request)
        .unwrap_or_else(|error| panic!("composes: {error:?}"))
}

/// `relative` bound at `at` and shown there.
fn assert_bound_note(checkout: &Checkout, composed: &Markdown, report: &ComposeReport, at: &[ValuePathSegment], relative: &str) {
    let fm = Value::Object(composed.frontmatter().as_map().clone().into_iter().collect());
    let pointer: String = at
        .iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => format!("/{key}"),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect();
    assert_eq!(fm.pointer(&pointer), Some(&json!(relative)), "{pointer} in {fm}");
    let bound = report.file_values.get(at).unwrap_or_else(|| panic!("{pointer} is bound: {:?}", report.file_values));
    assert_eq!(bound.path(), checkout.root.join(relative).as_path());
}

const TRIGGER_NOTE_LAYER: &str = "kind: schema-trigger
match:
  stage: literal(layered; required)
$schema:
  main:
    spec: file(eager; default(./note.md)) | literal(none)
    label: string
";

/// R3-F1.11: a trigger layer's union-leaf default resolves beside the
/// trigger file through every arm check and the verdict, whether the
/// document wrote the matching value or a document default supplied it
/// (so the trigger matches only once defaults are in).
#[test]
fn file_value_trigger_union_default_resolves_from_the_trigger_file() {
    for stage in ["stage: layered\n", ""] {
        let checkout = Checkout::new();
        checkout.write("schemas/note.md", "the trigger's note\n");
        checkout.write("schemas/layer.yaml", TRIGGER_NOTE_LAYER);
        let document = format!(
            "---\n$schema:\n  stage: string(default(layered))\n  copy: string\n{stage}main:\n  label: the note\n---\n{{{{ main.spec }}}}\n"
        );
        let (composed, report) = compose_note(&checkout, &document, true);
        assert_bound_note(&checkout, &composed, &report, &[key("main"), key("spec")], "schemas/note.md");
    }
}

/// R3-F1.12: a union-leaf default declared in a referenced `$schema` file
/// resolves beside that file, with only its folder holding the note.
#[test]
fn file_value_referenced_schema_union_default_resolves_from_the_referenced_file() {
    let checkout = Checkout::new();
    checkout.write(
        "types/schema.yaml",
        "$schema:\n  paths:\n    spec: file(eager; default(./note.md)) | literal(none)\n    label: string\n  copy: string\n",
    );
    checkout.write("types/note.md", "the declaration's note\n");
    let document = "---\n$schema: ../types/schema.yaml\npaths:\n  label: the note\ncopy: \"{{ paths.spec }}\"\n---\nABS={{ absolute(copy) }}\n";
    let (composed, report) = compose_note(&checkout, document, false);
    assert_declared_note(&checkout, &composed, &report, &[key("paths"), key("spec")]);
}

/// A receiving document whose eager default selects no file beside its
/// declaration, while `docs/note.md` sits beside the document.
#[derive(Clone, Copy, Debug)]
enum RefusedNote {
    /// Declared in a referenced `$schema` file, `types/schema.yaml`.
    Referenced,
    /// Declared in a trigger layer the document matches.
    Trigger,
    /// Declared in a trigger layer that only the document's own default
    /// for the match value makes match.
    NewlyMatchedTrigger,
    /// The imported default replaces a written `null`.
    WrittenNull,
    /// The body transcludes the default's file.
    Transcluded,
}

/// R4-F1: composing `case` refuses the default at its declaration and never
/// reads the receiver's note.
fn assert_refused_note(case: RefusedNote, leaf: NoteLeaf) {
    let checkout = Checkout::new();
    checkout.write("docs/note.md", "the receiver's note\n");
    let spec = match leaf {
        NoteLeaf::Plain => "file(eager; default(./note.md))",
        NoteLeaf::Union => "file(eager; default(./note.md)) | literal(none)",
    };
    let paths = vec![key("paths"), key("spec")];
    let (document, at, triggers) = match case {
        RefusedNote::Referenced => {
            checkout.write("types/schema.yaml", &format!("$schema:\n  paths:\n    spec: \"{spec}\"\n    label: string\n  copy: string\n"));
            ("---\n$schema: ../types/schema.yaml\npaths:\n  label: the note\ncopy: \"{{ paths.spec }}\"\n---\nABS={{ absolute(copy) }}\n".to_string(), paths, false)
        }
        RefusedNote::Trigger | RefusedNote::NewlyMatchedTrigger => {
            checkout.write(
                "schemas/layer.yaml",
                &format!("kind: schema-trigger\nmatch:\n  stage: literal(layered; required)\n$schema:\n  main:\n    spec: \"{spec}\"\n    label: string\n"),
            );
            let stage = if matches!(case, RefusedNote::Trigger) { "stage: layered\n" } else { "" };
            (
                format!("---\n$schema:\n  stage: string(default(layered))\n{stage}main:\n  label: the note\n---\n{{{{ main.spec }}}}\n"),
                vec![key("main"), key("spec")],
                true,
            )
        }
        RefusedNote::WrittenNull | RefusedNote::Transcluded => {
            declared_note_types(&checkout, leaf, NoteLookup::ReceiverOnly);
            let (spec, body) = match case {
                RefusedNote::WrittenNull => ("  spec: null\n", "ABS={{ absolute(paths.spec) }}"),
                _ => ("", "::file {{ paths.spec }}"),
            };
            (format!("---\n$schema:\n  paths: Paths@../types/types.yaml\npaths:\n  label: the note\n{spec}---\n{body}\n"), paths, false)
        }
    };
    let path = checkout.write("docs/prompt.md", &document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document))
        .with_source_file(&path)
        .with_trigger_schemas(triggers);
    let request = request_at(&checkout.root, options);
    let error = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&request)
        .expect_err("the default selects no file from its declaration");
    let declaring = if triggers { "schemas" } else { "types" };
    let darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. } = &error else {
        panic!("{case:?}/{leaf:?}: {error:?}");
    };
    let pointer: String = at.iter().map(|segment| format!("/{}", match segment {
        ValuePathSegment::Key(key) => key.clone(),
        ValuePathSegment::Index(index) => index.to_string(),
    })).collect();
    // A default that replaced a written `null` sits under the author's key,
    // so its problem is located there rather than attributed to the default.
    let attributed = !matches!(case, RefusedNote::WrittenNull);
    let problem = problems
        .iter()
        .find(|problem| problem.path == pointer && problem.default.is_some() == attributed)
        .unwrap_or_else(|| panic!("{case:?}/{leaf:?}: no problem at the default {pointer}: {problems:?}"));
    if let Some(simplified_schema::FileReferenceDiagnostic::NoMatch { resolved_from, .. }) = &problem.file_reference {
        assert_eq!(resolved_from.as_deref(), Some(checkout.root.join(declaring).as_path()), "{case:?}/{leaf:?}: {problem:?}");
    } else {
        assert!(matches!(leaf, NoteLeaf::Union), "{case:?}/{leaf:?}: {problem:?}");
    }
}

macro_rules! refused_note_cases {
    ($($name:ident: $case:ident, $leaf:ident;)*) => {
        $(
            #[test]
            fn $name() {
                assert_refused_note(RefusedNote::$case, NoteLeaf::$leaf);
            }
        )*
    };
}

// R4-F1.7 (referenced schema), R4-F1.8 (trigger), R4-F1.9 (newly matched
// trigger), R4-F1.11 (written null), R4-F1.12 (transclusion).
refused_note_cases! {
    file_value_refused_note_referenced_plain: Referenced, Plain;
    file_value_refused_note_referenced_union: Referenced, Union;
    file_value_refused_note_trigger_plain: Trigger, Plain;
    file_value_refused_note_trigger_union: Trigger, Union;
    file_value_refused_note_newly_matched_trigger_plain: NewlyMatchedTrigger, Plain;
    file_value_refused_note_newly_matched_trigger_union: NewlyMatchedTrigger, Union;
    file_value_refused_note_written_null_plain: WrittenNull, Plain;
    file_value_refused_note_written_null_union: WrittenNull, Union;
    file_value_refused_note_transcluded_plain: Transcluded, Plain;
    file_value_refused_note_transcluded_union: Transcluded, Union;
}

/// R4-F1.13/.14: a document whose imported default selects nothing beside
/// its declaration, with a receiver-side `docs/note.md` that holds a shell
/// command and a broken link, and a body that includes the default's file.
fn receiver_neighbor_request(leaf: NoteLeaf) -> (Checkout, Markdown, darkmatter::markdown::compose::ComposeRequest) {
    let checkout = Checkout::new();
    declared_note_types(&checkout, leaf, NoteLookup::ReceiverOnly);
    checkout.write("docs/note.md", "::shell echo neighbor\n\n[gone](./gone.md)\n");
    let document = "---\n$schema:\n  paths: Paths@../types/types.yaml\npaths:\n  label: the note\n---\n::file {{ paths.spec }}\n";
    let path = checkout.write("docs/prompt.md", document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document))
        .with_source_file(&path);
    let request = request_at(&checkout.root, options);
    let markdown = Markdown::try_from(path.as_path()).unwrap();
    (checkout, markdown, request)
}

/// `result` refuses the imported default at `/paths/spec` as the
/// default's.
fn assert_refused_paths_default<T>(result: Result<T, darkmatter::markdown::MarkdownError>, case: &str) {
    let Err(darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. }) = &result else {
        panic!("{case}: refused as a schema problem, got {:?}", result.err());
    };
    assert!(problems.iter().any(|problem| problem.path == "/paths/spec" && problem.default.is_some()), "{case}: {problems:?}");
}

/// R4-F1.14: shell pre-flight refuses the default before the receiver's
/// note is read, so its command is never offered for approval.
#[test]
fn file_value_refused_default_offers_no_command_from_the_receivers_note() {
    for leaf in [NoteLeaf::Plain, NoteLeaf::Union] {
        let (_checkout, markdown, request) = receiver_neighbor_request(leaf);
        assert_refused_paths_default(markdown.compose_preflight(&request), &format!("{leaf:?}"));
    }
}

/// R4-F1.13: reference validation refuses the default before following it
/// to the receiver's note, whose broken link is never reported.
#[test]
fn file_value_refused_default_is_not_followed_to_the_receivers_note() {
    use darkmatter::markdown::reference::types::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    for leaf in [NoteLeaf::Plain, NoteLeaf::Union] {
        let (_checkout, markdown, request) = receiver_neighbor_request(leaf);
        let validated = markdown.validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)));
        assert_refused_paths_default(validated, &format!("{leaf:?}"));
    }
}

/// R3-F1.17 control: an imported default whose `match()` sits in a nested
/// mapping, where the glob only suggests, binds the declaring file's note.
/// The enforcing root-union cases are `file_value_enforced_match_*`.
#[test]
fn file_value_imported_default_match_is_judged_from_its_declaring_file() {
    for spec in ["file(eager; match(./*.md); default(./note.md))", "\"file(eager; match(./*.md); default(./note.md)) | literal(none)\""] {
        let checkout = Checkout::new();
        checkout.write("types/types.yaml", &format!("kind: schema\ntypes:\n  Paths:\n    spec: {spec}\n    label: string\n"));
        checkout.write("types/note.md", "the declaration's note\n");
        let document = "---\n$schema:\n  paths: Paths@../types/types.yaml\npaths:\n  label: the note\ncopy: \"{{ paths.spec }}\"\n---\nABS={{ absolute(copy) }}\n";
        let (composed, report) = compose_note(&checkout, document, false);
        assert_declared_note(&checkout, &composed, &report, &[key("paths"), key("spec")]);
    }
}

/// R3-F1.21: with no note anywhere, the imported default (plain or union
/// leaf) still fails, and the problem is the default's, not an authored
/// value's.
#[test]
fn file_value_imported_default_selecting_no_file_is_still_attributed_to_the_default() {
    for leaf in [NoteLeaf::Plain, NoteLeaf::Union] {
        let checkout = Checkout::new();
        declared_note_types(&checkout, leaf, NoteLookup::DeclaringOnly);
        std::fs::remove_file(checkout.root.join("types/note.md")).unwrap();
        let (document, _) = declared_note_document(NoteShape::Mapping);
        let path = checkout.write("docs/prompt.md", document);
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document))
            .with_source_file(&path);
        let request = request_at(&checkout.root, options);
        let error = Markdown::try_from(path.as_path()).unwrap().compose_with(&request).expect_err("no note exists");
        let darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. } = &error else {
            panic!("{leaf:?}: {error:?}");
        };
        assert!(
            problems.iter().any(|problem| problem.path == "/paths/spec" && problem.default.is_some()),
            "{leaf:?}: {problems:?}"
        );
    }
}

/// Where a receiving document meets a file-or-text union whose selected text
/// arm takes an imported plain-string default.
#[derive(Clone, Copy, Debug)]
enum TextShape {
    /// A root union discriminated by a top-level `kind`.
    RootUnion,
    /// A property union discriminated by `paths.kind`.
    ObjectUnion,
    /// A union of list items, selected text at item 0.
    List,
    /// A dictionary of unions, selected text below `main`.
    Dictionary,
    /// A root pattern of unions, selected text below `main`.
    RootPattern,
    /// A root union in a referenced `$schema` file, which declares the default.
    Referenced,
    /// An object-union trigger payload, which declares the default.
    Trigger,
    /// Control: an imported text default with no file alternative anywhere.
    NoFileArm,
    /// Control: the same string written in a root-union document.
    Authored,
    /// Control: the root union written with its default inline.
    Inline,
}

/// The eager file arm and the imported text arm of every union below.
const FILE_ARM: &str = "{ kind: literal(file), spec: file(eager) }";

/// Writes the schema files `shape` reads and returns the receiving document
/// and where its text default lands. Each declaration folder holds a
/// `note.md` when `note` is set.
fn text_default_case(checkout: &Checkout, shape: TextShape, note: bool) -> (String, Vec<ValuePathSegment>) {
    checkout.write(
        "types/types.yaml",
        "kind: schema\ntypes:\n  Text:\n    spec: string(max(12); default(./note.md))\n  Tagged:\n    kind: literal(text)\n    spec: string(max(12); default(./note.md))\n",
    );
    if note {
        checkout.write("types/note.md", "the declaration's note\n");
        checkout.write("schemas/note.md", "the trigger's note\n");
        checkout.write("docs/note.md", "the receiver's note\n");
    }
    let tagged = format!("\"{FILE_ARM} | Tagged@../types/types.yaml\"");
    let paths_spec = vec![key("paths"), key("spec")];
    match shape {
        TextShape::RootUnion => (
            "---\n$schema:\n  - kind: literal(file)\n    paths:\n      spec: file(eager)\n  - kind: literal(text)\n    paths: Text@../types/types.yaml\nkind: text\npaths: {}\n---\nbody\n".into(),
            paths_spec,
        ),
        TextShape::ObjectUnion => (format!("---\n$schema:\n  paths: {tagged}\npaths:\n  kind: text\n---\nbody\n"), paths_spec),
        TextShape::List => (
            format!("---\n$schema:\n  paths: \"({FILE_ARM} | Tagged@../types/types.yaml)[]\"\npaths:\n  - kind: text\n---\nbody\n"),
            vec![key("paths"), ValuePathSegment::Index(0), key("spec")],
        ),
        TextShape::Dictionary => (
            format!("---\n$schema:\n  paths:\n    \"<string>\": {tagged}\npaths:\n  main:\n    kind: text\n---\nbody\n"),
            vec![key("paths"), key("main"), key("spec")],
        ),
        TextShape::RootPattern => (
            format!("---\n$schema:\n  \"<string>\": {tagged}\nmain:\n  kind: text\n---\nbody\n"),
            vec![key("main"), key("spec")],
        ),
        TextShape::Referenced => {
            checkout.write(
                "types/schema.yaml",
                "$schema:\n  - kind: literal(file)\n    paths:\n      spec: file(eager)\n  - kind: literal(text)\n    paths:\n      spec: string(max(12); default(./note.md))\n",
            );
            ("---\n$schema: ../types/schema.yaml\nkind: text\npaths: {}\n---\nbody\n".into(), paths_spec)
        }
        TextShape::Trigger => {
            checkout.write(
                "schemas/layer.yaml",
                &format!(
                    "kind: schema-trigger\nmatch:\n  stage: literal(layered; required)\n$schema:\n  main: \"{FILE_ARM} | {{ kind: literal(text), spec: string(max(12); default(./note.md)) }}\"\n"
                ),
            );
            ("---\n$schema:\n  stage: string\nstage: layered\nmain:\n  kind: text\n---\nbody\n".into(), vec![key("main"), key("spec")])
        }
        TextShape::NoFileArm => ("---\n$schema:\n  paths: Text@../types/types.yaml\npaths: {}\n---\nbody\n".into(), paths_spec),
        TextShape::Authored => (
            "---\n$schema:\n  - kind: literal(file)\n    paths:\n      spec: file(eager)\n  - kind: literal(text)\n    paths: Text@../types/types.yaml\nkind: text\npaths:\n  spec: ./note.md\n---\nbody\n".into(),
            paths_spec,
        ),
        TextShape::Inline => (
            "---\n$schema:\n  - kind: literal(file)\n    paths:\n      spec: file(eager)\n  - kind: literal(text)\n    paths:\n      spec: string(max(12); default(./note.md))\nkind: text\npaths: {}\n---\nbody\n".into(),
            paths_spec,
        ),
    }
}

/// R4-F2: the text arm a discriminator selects judges its imported default
/// as the string `./note.md`, whether or not a `note.md` exists beside the
/// declaration; the unselected file arm gives it no file semantics.
fn assert_text_default_case(shape: TextShape, note: bool) {
    let checkout = Checkout::new();
    let (document, at) = text_default_case(&checkout, shape, note);
    let (composed, report) = compose_note(&checkout, &document, matches!(shape, TextShape::Trigger));
    let fm = Value::Object(composed.frontmatter().as_map().clone().into_iter().collect());
    let pointer: String = at
        .iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => format!("/{key}"),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect();
    assert_eq!(fm.pointer(&pointer), Some(&json!("./note.md")), "{shape:?}: {pointer} in {fm}");
    assert!(report.file_values.get(&at).is_none(), "{shape:?}: {:?}", report.file_values);
}

macro_rules! text_default_cases {
    ($($name:ident: $shape:ident, $note:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_text_default_case(TextShape::$shape, $note);
            }
        )*
    };
}

// R4-F2.1–.7 with the declaring note present; R4-F2.13 without it;
// R4-F2.14–.16 controls.
text_default_cases! {
    file_value_text_default_root_union_with_note: RootUnion, true;
    file_value_text_default_object_union_with_note: ObjectUnion, true;
    file_value_text_default_list_with_note: List, true;
    file_value_text_default_dictionary_with_note: Dictionary, true;
    file_value_text_default_root_pattern_with_note: RootPattern, true;
    file_value_text_default_referenced_with_note: Referenced, true;
    file_value_text_default_trigger_with_note: Trigger, true;
    file_value_text_default_root_union_without_note: RootUnion, false;
    file_value_text_default_object_union_without_note: ObjectUnion, false;
    file_value_text_default_list_without_note: List, false;
    file_value_text_default_dictionary_without_note: Dictionary, false;
    file_value_text_default_root_pattern_without_note: RootPattern, false;
    file_value_text_default_referenced_without_note: Referenced, false;
    file_value_text_default_trigger_without_note: Trigger, false;
    file_value_text_default_no_file_arm_with_note: NoFileArm, true;
    file_value_text_default_authored_with_note: Authored, true;
    file_value_text_default_inline_with_note: Inline, true;
}

/// R4-F2.19: an imported eager default at a tuple position binds the
/// declaring folder's note, as a list item's does.
#[test]
fn file_value_imported_tuple_position_default_resolves_from_its_declaring_file() {
    let checkout = Checkout::new();
    declared_note_types(&checkout, NoteLeaf::Plain, NoteLookup::Shadowed);
    let document = "---\n$schema:\n  paths: \"tuple([Paths@../types/types.yaml])\"\npaths:\n  - label: the note\ncopy: \"{{ paths[0].spec }}\"\n---\nABS={{ absolute(copy) }}\n";
    let (composed, report) = compose_note(&checkout, document, false);
    assert_declared_note(&checkout, &composed, &report, &[key("paths"), ValuePathSegment::Index(0), key("spec")]);
}

/// R4-F2.17: the text arm a discriminator selects keeps its own eager
/// `file` leaf bound, though an unselected arm types its text default's
/// position an eager file too.
#[test]
fn file_value_selected_text_arm_keeps_its_other_eager_binding() {
    let checkout = Checkout::new();
    let (_, at) = text_default_case(&checkout, TextShape::RootUnion, true);
    checkout.write("docs/other.md", "the receiver's other note\n");
    let document = "---\n$schema:\n  - kind: literal(file)\n    paths:\n      spec: file(eager)\n  - kind: literal(text)\n    paths: Text@../types/types.yaml\n    other: file(eager)\nkind: text\npaths: {}\nother: ./other.md\n---\nbody\n";
    let (composed, report) = compose_note(&checkout, document, false);
    assert_eq!(frontmatter(&composed, "paths"), json!({ "spec": "./note.md" }));
    assert!(report.file_values.get(&at).is_none(), "{:?}", report.file_values);
    assert_bound_note(&checkout, &composed, &report, &[key("other")], "docs/other.md");
}

/// Where an enforcing (or control) `match(./*.md)` meets an imported eager
/// default whose note sits beside its declaration.
#[derive(Clone, Copy, Debug)]
enum MatchShape {
    /// R3-F1.17: an imported scalar default on a root-union arm property.
    Scalar,
    /// R3-F1.24: an imported file-list default on a root-union arm property.
    List,
    /// R3-F1.25: the root union declared in a referenced `types/schema.yaml`.
    Referenced,
    /// R3-F1.29: the root union with its default inline, beside the receiver.
    Inline,
    /// R3-F1.30: the imported default under a single (non-union) schema.
    Single,
    /// R3-F1.17 control: the imported default nested in a mapping, where its
    /// glob only suggests.
    Nested,
}

/// How a [`MatchShape`] is composed.
#[derive(Clone, Copy, Debug)]
enum MatchRun {
    /// `compose_with` on the original request.
    Direct,
    /// R3-F1.34: `compose_preflight_approvals`, then `compose_with` under the
    /// approvals, as `md compose` and Claudine run it.
    Approved,
}

/// Writes the schema files `shape` reads and returns the receiving document,
/// where its default lands, and the note it must bind.
fn match_case(checkout: &Checkout, shape: MatchShape, glob: &str) -> (String, Vec<ValuePathSegment>, &'static str) {
    checkout.write("types/note.md", "the declaration's note\n");
    checkout.write("docs/note.md", "the receiver's note\n");
    checkout.write(
        "types/types.yaml",
        &format!(
            "kind: schema\ntypes:\n  Note: file(eager; match({glob}); default(./note.md))\n  Notes: \"file(eager; match({glob}))[](default([\\\"./note.md\\\"]))\"\n  Paths:\n    spec: file(eager; match({glob}); default(./note.md))\n    label: string\n"
        ),
    );
    let spec = vec![key("spec")];
    let root_union = |arm: &str| format!("---\n$schema:\n  - spec: {arm}\n  - spec: number(required)\n---\nSPEC={{{{ spec }}}}\n");
    match shape {
        MatchShape::Scalar => (root_union("Note@../types/types.yaml"), spec, "types/note.md"),
        MatchShape::List => (root_union("Notes@../types/types.yaml"), vec![key("spec"), ValuePathSegment::Index(0)], "types/note.md"),
        MatchShape::Referenced => {
            checkout.write(
                "types/schema.yaml",
                &format!("$schema:\n  - spec: file(eager; match({glob}); default(./note.md))\n  - spec: number(required)\n"),
            );
            ("---\n$schema: ../types/schema.yaml\n---\nSPEC={{ spec }}\n".into(), spec, "types/note.md")
        }
        MatchShape::Inline => (root_union(&format!("file(eager; match({glob}); default(./note.md))")), spec, "docs/note.md"),
        MatchShape::Single => ("---\n$schema:\n  spec: Note@../types/types.yaml\n---\nSPEC={{ spec }}\n".into(), spec, "types/note.md"),
        MatchShape::Nested => (
            "---\n$schema:\n  paths: Paths@../types/types.yaml\npaths:\n  label: the note\n---\nSPEC={{ paths.spec }}\n".into(),
            vec![key("paths"), key("spec")],
            "types/note.md",
        ),
    }
}

/// Composes `document` at `docs/prompt.md` from the checkout root as `run`
/// says; a failure, pre-flight's included, as its debug text.
fn compose_match(checkout: &Checkout, document: &str, run: MatchRun) -> Result<(Markdown, ComposeReport), String> {
    let path = checkout.write("docs/prompt.md", document);
    let options =
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document)).with_source_file(&path);
    let request = request_at(&checkout.root, options);
    let markdown = Markdown::try_from(path.as_path()).unwrap();
    let request = match run {
        MatchRun::Direct => request,
        MatchRun::Approved => {
            let approvals = markdown.compose_preflight_approvals(&request, None).map_err(|error| format!("{error:?}"))?;
            assert!(approvals.pre_approved_commands.is_empty(), "no command to approve");
            request.map_options(|options| {
                options.with_pre_approved_commands(approvals.pre_approved_commands).with_preflight_graph(approvals.preflight_graph)
            })
        }
    };
    markdown.compose_with(&request).map_err(|error| format!("{error:?}"))
}

/// The default binds the note its declaration's glob admits, in every run.
fn assert_match_case(shape: MatchShape, run: MatchRun) {
    let checkout = Checkout::new();
    let (document, at, note) = match_case(&checkout, shape, "./*.md");
    let (composed, report) =
        compose_match(&checkout, &document, run).unwrap_or_else(|error| panic!("{shape:?}/{run:?} composes: {error:?}"));
    assert_bound_note(&checkout, &composed, &report, &at, note);
    let body = composed.content();
    if matches!(shape, MatchShape::List) {
        assert!(body.contains(note), "{shape:?}/{run:?}: {body}");
    } else {
        assert!(body.contains(&format!("SPEC={note}")), "{shape:?}/{run:?}: {body}");
    }
}

macro_rules! match_cases {
    ($($name:ident: $shape:ident, $run:ident;)*) => {
        $(
            #[test]
            fn $name() {
                assert_match_case(MatchShape::$shape, MatchRun::$run);
            }
        )*
    };
}

// R3-F1.17, .24, .25 (enforced root unions), .29 (inline), .30 (single
// schema), and the nested suggestion-only control, each composed directly
// (R3-F1.26) and under pre-flight approvals (R3-F1.34).
match_cases! {
    file_value_enforced_match_scalar_direct: Scalar, Direct;
    file_value_enforced_match_scalar_approved: Scalar, Approved;
    file_value_enforced_match_list_direct: List, Direct;
    file_value_enforced_match_list_approved: List, Approved;
    file_value_enforced_match_referenced_direct: Referenced, Direct;
    file_value_enforced_match_referenced_approved: Referenced, Approved;
    file_value_enforced_match_inline_direct: Inline, Direct;
    file_value_enforced_match_inline_approved: Inline, Approved;
    file_value_enforced_match_single_direct: Single, Direct;
    file_value_enforced_match_single_approved: Single, Approved;
    file_value_enforced_match_nested_direct: Nested, Direct;
    file_value_enforced_match_nested_approved: Nested, Approved;
}

/// R3-F1.31: an enforcing glob the declaring note is outside of refuses the
/// default under either run; a nested glob only suggests, so the same
/// default composes there.
#[test]
fn file_value_enforced_match_refuses_a_note_outside_its_glob() {
    for run in [MatchRun::Direct, MatchRun::Approved] {
        for shape in [MatchShape::Scalar, MatchShape::Referenced] {
            let checkout = Checkout::new();
            let (document, _, _) = match_case(&checkout, shape, "./*.txt");
            let error = compose_match(&checkout, &document, run).expect_err("the note is outside the glob");
            assert!(
                error.contains("SchemaValidationFailed") && error.contains("/spec"),
                "{shape:?}/{run:?}: {error}"
            );
        }
        let checkout = Checkout::new();
        let (document, at, note) = match_case(&checkout, MatchShape::Nested, "./*.txt");
        let (composed, report) = compose_match(&checkout, &document, run).unwrap_or_else(|error| panic!("{run:?}: {error:?}"));
        assert_bound_note(&checkout, &composed, &report, &at, note);
    }
}

/// R3-F1.41: a later materialization keeps choosing the root-union arm the
/// bound imported default selected, so an eager leaf resolved only after
/// frontmatter interpolation is still bound beside the receiver.
#[test]
fn file_value_bound_default_keeps_its_arm_for_a_later_eager_leaf() {
    for run in [MatchRun::Direct, MatchRun::Approved] {
        let checkout = Checkout::new();
        match_case(&checkout, MatchShape::Scalar, "./*.md");
        checkout.write("docs/other.md", "the receiver's other note\n");
        let document = "---\n$schema:\n  - spec: Note@../types/types.yaml\n    other: file(eager)\n  - spec: number(required)\n    other: string\nother: \"{{ './other' + '.md' }}\"\n---\nSPEC={{ spec }}\n";
        let (composed, report) = compose_match(&checkout, document, run).unwrap_or_else(|error| panic!("{run:?}: {error}"));
        assert_bound_note(&checkout, &composed, &report, &[key("spec")], "types/note.md");
        assert_bound_note(&checkout, &composed, &report, &[key("other")], "docs/other.md");
    }
}

/// R3-F1.35: a copy of a bound imported default keeps the default's origin,
/// so an enforcing `match()` on the copy judges it from the declaring file
/// in every verdict, as the default itself is judged.
#[test]
fn file_value_copy_of_a_bound_default_is_matched_from_its_declaring_file() {
    for run in [MatchRun::Direct, MatchRun::Approved] {
        let checkout = Checkout::new();
        match_case(&checkout, MatchShape::Scalar, "./*.md");
        let document = "---\n$schema:\n  - spec: Note@../types/types.yaml\n    copy: file(eager; match(./*.md))\n  - spec: number(required)\n    copy: number\ncopy: \"{{ spec }}\"\n---\nCOPY={{ copy }}\n";
        let (composed, report) = compose_match(&checkout, document, run).unwrap_or_else(|error| panic!("{run:?}: {error}"));
        assert_bound_note(&checkout, &composed, &report, &[key("copy")], "types/note.md");
        assert!(composed.content().contains("COPY=types/note.md"), "{run:?}: {}", composed.content());
    }
}

/// R3-F1.40: conversion picks the root-union arm the bound imported default
/// selects, judged from its declaring file, so a sibling converts to that
/// arm's type.
#[test]
fn file_value_bound_default_selects_the_arm_conversion_uses() {
    for run in [MatchRun::Direct, MatchRun::Approved] {
        let checkout = Checkout::new();
        match_case(&checkout, MatchShape::Scalar, "./*.md");
        let document = "---\n$schema:\n  - spec: Note@../types/types.yaml\n    count: number\n  - spec: number(required)\n    count: string\ncount: \"5\"\n---\nSPEC={{ spec }}\n";
        let (composed, report) = compose_match(&checkout, document, run).unwrap_or_else(|error| panic!("{run:?}: {error}"));
        assert_bound_note(&checkout, &composed, &report, &[key("spec")], "types/note.md");
        assert_eq!(frontmatter(&composed, "count"), json!(5), "{run:?}");
    }
}

/// R3-F1.42: when the caller owns the post-shell verdict, the check of a
/// value a result suffix typed still judges the bound imported default from
/// its declaring file, so the default's root-union arm types that value.
#[test]
fn file_value_typed_shell_value_is_judged_under_the_bound_defaults_arm() {
    let checkout = Checkout::new();
    match_case(&checkout, MatchShape::Scalar, "./*.md");
    let document = "---\n$schema:\n  - spec: Note@../types/types.yaml\n    ok: boolean\n  - spec: number(required)\n    ok: string\nok: '$(git rev-parse --is-inside-work-tree)::ok'\n---\nSPEC={{ spec }}\n";
    let path = checkout.write("docs/prompt.md", document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document))
        .with_source_file(&path)
        .with_config_snapshot(crate::request_support::shell_config(&checkout.root, &[]))
        .with_caller_owned_post_shell_verdict(true);
    let request = request_at(&checkout.root, options);
    let markdown = Markdown::try_from(path.as_path()).unwrap();
    let approved: std::collections::HashSet<String> =
        markdown.compose_preflight(&request).unwrap_or_else(|error| panic!("{error:?}")).approval_set().into_iter().collect();
    let request = request.map_options(|options| options.with_pre_approved_commands(approved));
    let (composed, report) = markdown.compose_with(&request).unwrap_or_else(|error| panic!("composes: {error:?}"));
    assert_bound_note(&checkout, &composed, &report, &[key("spec")], "types/note.md");
    assert_eq!(frontmatter(&composed, "ok"), json!(true));
}

/// R3-F1.27: shell pre-flight and reference validation accept the imported
/// scalar default an enforcing root union judges, and offer nothing to
/// approve.
#[test]
fn file_value_enforced_match_default_passes_preflight_and_reference_validation() {
    use darkmatter::markdown::reference::types::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    let checkout = Checkout::new();
    let (document, _, _) = match_case(&checkout, MatchShape::Scalar, "./*.md");
    let path = checkout.write("docs/prompt.md", &document);
    let options =
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document)).with_source_file(&path);
    let request = request_at(&checkout.root, options);
    let markdown = Markdown::try_from(path.as_path()).unwrap();
    let preflight = markdown.compose_preflight(&request).unwrap_or_else(|error| panic!("pre-flight: {error:?}"));
    assert!(preflight.approval_set().is_empty(), "{:?}", preflight.approval_set());
    let references = markdown
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .unwrap_or_else(|error| panic!("references: {error:?}"));
    assert!(references.is_valid(), "{:?}", references.issues);
}

/// Two types of one name, told apart by `kind` (and `Versioned` by a
/// numeric `version`), each defaulting `spec` to the `note.md` beside itself,
/// a `Note` scalar defaulting to it too, a `Nested` type defaulting
/// `options.spec` one object below its `kind`, and the same pairs as whole
/// schema files. Each note's body names its folder.
fn tagged_checkout() -> Checkout {
    let checkout = Checkout::new();
    for (version, folder) in ["first", "second"].into_iter().enumerate() {
        let version = version + 1;
        checkout.write(
            &format!("{folder}/types.yaml"),
            &format!(
                "kind: schema\ntypes:\n  Tagged:\n    kind: literal({folder})\n    spec: file(eager; default(./note.md))\n  \
                 Versioned:\n    version: literal({version})\n    spec: file(eager; default(./note.md))\n  \
                 Note: file(eager; default(./note.md))\n  \
                 Nested:\n    kind: literal({folder})\n    options:\n      spec: file(eager; default(./note.md))\n"
            ),
        );
        checkout.write(
            &format!("{folder}/nested.yaml"),
            &format!("$schema:\n  kind: literal({folder})\n  options:\n    spec: file(eager; default(./note.md))\n"),
        );
        checkout.write(
            &format!("{folder}/schema.yaml"),
            &format!("$schema:\n  kind: literal({folder})\n  spec: file(eager; default(./note.md))\n"),
        );
        checkout.write(&format!("{folder}/note.md"), &format!("the {folder} note\n"));
    }
    checkout.write("docs/note.md", "the receiver's note\n");
    checkout.write(
        "types/union.yaml",
        "kind: schema\n$schema:\n  - ../first/schema.yaml\n  - ../second/schema.yaml\n",
    );
    checkout.write("types/schema.yaml", &format!("$schema:\n  paths: \"{TAGGED}\"\n"));
    checkout.write(
        "types/nested-union.yaml",
        "kind: schema\n$schema:\n  - ../first/nested.yaml\n  - ../second/nested.yaml\n",
    );
    checkout.write("types/nested-schema.yaml", &format!("$schema:\n  paths: \"{}\"\n", nested_union_defaults::NESTED));
    checkout
}

const TAGGED: &str = "Tagged@../first/types.yaml | Tagged@../second/types.yaml";

/// Each union shape, as the frontmatter that selects `{kind}` and the
/// expression and value path of its defaulted `spec`.
fn tagged_shapes(kind: &str) -> Vec<(&'static str, String, &'static str, Vec<ValuePathSegment>)> {
    let index = ValuePathSegment::Index(0);
    vec![
        ("object", format!("$schema:\n  paths: \"{TAGGED}\"\npaths:\n  kind: {kind}"), "paths.spec", vec![key("paths"), key("spec")]),
        (
            "list",
            format!("$schema:\n  paths: \"({TAGGED})[]\"\npaths:\n  - kind: {kind}"),
            "paths[0].spec",
            vec![key("paths"), index.clone(), key("spec")],
        ),
        (
            "dictionary",
            format!("$schema:\n  paths:\n    <string>: \"{TAGGED}\"\npaths:\n  main:\n    kind: {kind}"),
            "paths.main.spec",
            vec![key("paths"), key("main"), key("spec")],
        ),
        ("root pattern", format!("$schema:\n  <string>: \"{TAGGED}\"\nmain:\n  kind: {kind}"), "main.spec", vec![key("main"), key("spec")]),
        (
            "tuple",
            format!("$schema:\n  paths: \"tuple([{TAGGED}])\"\npaths:\n  - kind: {kind}"),
            "paths[0].spec",
            vec![key("paths"), index, key("spec")],
        ),
        (
            "root arms",
            format!(
                "$schema:\n  - kind: literal(first)\n    spec: file(eager; default(./note.md))\n  - ../second/schema.yaml\nkind: {kind}"
            ),
            "spec",
            vec![key("spec")],
        ),
        ("whole files", format!("$schema:\n  - ../first/schema.yaml\n  - ../second/schema.yaml\nkind: {kind}"), "spec", vec![key("spec")]),
        ("union file", format!("$schema: ../types/union.yaml\nkind: {kind}"), "spec", vec![key("spec")]),
        (
            "scalar imports",
            format!(
                "$schema:\n  - kind: literal(first)\n    spec: Note@../first/types.yaml\n  - kind: literal(second)\n    spec: Note@../second/types.yaml\nkind: {kind}"
            ),
            "spec",
            vec![key("spec")],
        ),
        ("referenced root", format!("$schema: ../types/schema.yaml\npaths:\n  kind: {kind}"), "paths.spec", vec![key("paths"), key("spec")]),
    ]
}

/// R5-F1: the matched arm's declaring folder supplies the default, whichever
/// position the arm is listed in.
#[test]
fn file_value_union_default_resolves_beside_the_matched_arms_declaration() {
    let checkout = tagged_checkout();
    for kind in ["first", "second"] {
        for (shape, frontmatter_text, read, at) in tagged_shapes(kind) {
            // The mixed shape's first arm is the document's own declaration.
            let folder = if shape == "root arms" && kind == "first" { "docs" } else { kind };
            let document = format!("---\n{frontmatter_text}\n---\n{{{{ {read} }}}}\n");
            let (_, report) = checkout.compose(&document, &checkout.root, &[]);
            let bound = report.file_values.get(&at).unwrap_or_else(|| panic!("{shape}/{kind}: {:?}", report.file_values));
            assert_eq!(bound.path(), checkout.root.join(folder).join("note.md").as_path(), "{shape}/{kind}");
        }
    }
}

/// R5-F1.12: only the matched arm's note decides acceptance, and a refusal
/// names that arm's declaration.
#[test]
fn file_value_union_default_is_judged_and_attributed_by_the_matched_arm() {
    let checkout = tagged_checkout();
    let document = format!("---\n$schema:\n  paths: \"{TAGGED}\"\npaths:\n  kind: second\n---\n{{{{ paths.spec }}}}\n");
    std::fs::remove_file(checkout.root.join("first/note.md")).unwrap();
    let (composed, _) = checkout.compose(&document, &checkout.root, &[]);
    assert_eq!(composed.content().trim(), "second/note.md");

    checkout.write("first/note.md", "a declared note\n");
    std::fs::remove_file(checkout.root.join("second/note.md")).unwrap();
    let path = checkout.write("docs/prompt.md", &document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document))
        .with_source_file(&path);
    let error = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&request_at(&checkout.root, options))
        .expect_err("the matched arm's note is missing");
    let message = format!("{error}\n{error:?}");
    let declared = |folder: &str| format!("in `{}`", checkout.root.join(folder).join("types.yaml").display());
    let debugged = |folder: &str| declared(folder).replace('\\', "\\\\");
    assert!(message.contains(&declared("second")) || message.contains(&debugged("second")), "{message}");
    assert!(!message.contains(&declared("first")) && !message.contains(&debugged("first")), "{message}");
}

/// The schema location of the default refused at `/paths/spec` when the
/// `kind` arm's note is missing.
fn refused_tagged_pointer(kind: &str) -> String {
    let checkout = tagged_checkout();
    std::fs::remove_file(checkout.root.join(kind).join("note.md")).unwrap();
    let document = format!("---\n$schema:\n  paths: \"{TAGGED}\"\npaths:\n  kind: {kind}\n---\n{{{{ paths.spec }}}}\n");
    let path = checkout.write("docs/prompt.md", &document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document))
        .with_source_file(&path);
    let result = Markdown::try_from(path.as_path()).unwrap().compose_with(&request_at(&checkout.root, options));
    let Err(darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. }) = &result else {
        panic!("{kind}: refused as a schema problem, got {:?}", result.err());
    };
    let problem = problems.iter().find(|problem| problem.path == "/paths/spec").unwrap_or_else(|| panic!("{kind}: {problems:?}"));
    let default = problem.default.as_ref().unwrap_or_else(|| panic!("{kind}: attributed to the default: {problem:?}"));
    assert!(problem.message.contains(&default.pointer), "{kind}: {}", problem.message);
    default.pointer.clone()
}

/// R5-F1.29: a refusal names the schema location of the matched arm's
/// declaration, so each arm's refusal names its own.
#[test]
fn file_value_union_default_refusal_names_the_matched_arms_schema_location() {
    let first = refused_tagged_pointer("first");
    let second = refused_tagged_pointer("second");
    assert_ne!(first, second, "each arm's refusal names its own declaration");
}

/// R5-F1.9/.11: with no `note.md` beside the receiving document, the
/// whole-file and mixed arms still bind the matched arm's note.
#[test]
fn file_value_union_default_binds_the_matched_arms_note_without_a_receiver_note() {
    let checkout = tagged_checkout();
    std::fs::remove_file(checkout.root.join("docs/note.md")).unwrap();
    for kind in ["first", "second"] {
        for (shape, frontmatter_text, read, at) in tagged_shapes(kind) {
            // The mixed shape's first arm is the document's own declaration,
            // whose note is the receiver's.
            if shape == "root arms" && kind == "first" {
                continue;
            }
            let document = format!("---\n{frontmatter_text}\n---\n{{{{ {read} }}}}\n");
            let (composed, report) = checkout.compose(&document, &checkout.root, &[]);
            assert_eq!(composed.content().trim(), format!("{kind}/note.md"), "{shape}/{kind}");
            let bound = report.file_values.get(&at).unwrap_or_else(|| panic!("{shape}/{kind}: {:?}", report.file_values));
            assert_eq!(bound.path(), checkout.root.join(kind).join("note.md").as_path(), "{shape}/{kind}");
        }
    }
}

/// R5-F1.8: a trigger payload's union of imported types defaults beside the
/// matched arm's declaration.
#[test]
fn file_value_trigger_union_default_resolves_beside_the_matched_arms_declaration() {
    let checkout = tagged_checkout();
    checkout.write(
        "schemas/tagged.yaml",
        &format!("kind: schema-trigger\nmatch:\n  stage: literal(tagged; required)\n$schema:\n  paths: \"{TAGGED}\"\n"),
    );
    for kind in ["first", "second"] {
        let document = format!("---\nstage: tagged\npaths:\n  kind: {kind}\n---\n{{{{ paths.spec }}}}\n");
        let (composed, report) = compose_note(&checkout, &document, true);
        assert_bound_note(&checkout, &composed, &report, &[key("paths"), key("spec")], &format!("{kind}/note.md"));
    }
}

/// R5-F1.28: conversion that changes the matched arm (a quoted `version`
/// becoming the number one arm declares) attributes every default by the
/// converted value.
#[test]
fn file_value_union_default_follows_the_arm_conversion_selects() {
    let checkout = tagged_checkout();
    let union = "Versioned@../first/types.yaml | Versioned@../second/types.yaml";
    for (version, folder) in [(1, "first"), (2, "second")] {
        let document = format!("---\n$schema:\n  paths: \"{union}\"\npaths:\n  version: \"{version}\"\n---\n{{{{ paths.spec }}}}\n");
        let (composed, report) = checkout.compose(&document, &checkout.root, &[]);
        assert_eq!(frontmatter(&composed, "paths")["version"], json!(version), "the discriminator converts");
        assert_bound_note(&checkout, &composed, &report, &[key("paths"), key("spec")], &format!("{folder}/note.md"));
    }
}

/// R5-F1.15: shell pre-flight reads the matched arm's note only, so only its
/// command is offered.
#[test]
fn file_value_union_default_preflight_offers_the_matched_arms_command() {
    let checkout = tagged_checkout();
    for folder in ["first", "second"] {
        checkout.write(&format!("{folder}/note.md"), &format!("::shell echo {folder}\n"));
    }
    let document = format!("---\n$schema:\n  paths: \"{TAGGED}\"\npaths:\n  kind: second\n---\n::file {{{{ paths.spec }}}}\n");
    let path = checkout.write("docs/prompt.md", &document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document))
        .with_source_file(&path);
    let request = request_at(&checkout.root, options);
    let preflight = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_preflight(&request)
        .unwrap_or_else(|error| panic!("pre-flight: {error:?}"));
    assert_eq!(preflight.approval_set(), vec!["echo second".to_string()]);
}

/// R5-F1.16: reference validation follows the default to the matched arm's
/// note and reports its broken link only.
#[test]
fn file_value_union_default_reference_validation_visits_the_matched_arms_note() {
    use darkmatter::markdown::reference::types::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    let checkout = tagged_checkout();
    for folder in ["first", "second"] {
        checkout.write(&format!("{folder}/note.md"), &format!("[gone](./{folder}-gone.md)\n"));
    }
    let document = format!("---\n$schema:\n  paths: \"{TAGGED}\"\npaths:\n  kind: second\n---\n::file {{{{ paths.spec }}}}\n");
    let path = checkout.write("docs/prompt.md", &document);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document))
        .with_source_file(&path);
    let request = request_at(&checkout.root, options);
    let references = Markdown::try_from(path.as_path())
        .unwrap()
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .unwrap_or_else(|error| panic!("references: {error:?}"));
    let issues = format!("{:?}", references.issues);
    assert!(issues.contains("second-gone.md"), "{issues}");
    assert!(!issues.contains("first-gone.md"), "{issues}");
}

/// R6-F1: an equal default two union alternatives declare one object below
/// the discriminator (`options.spec` beside a parent `kind`) is attributed to
/// the alternative `kind` selects: its schema location lies under the
/// selected alternative and its declaring file is that alternative's.
mod nested_union_defaults {
    use super::*;
    use darkmatter::markdown::MarkdownError;
    use darkmatter::markdown::compose::expression::SchemaDefaultOrigin;
    use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};
    use simplified_schema::{AppliedDefault, SchemaOriginKind, SchemaSourceId};

    pub(super) const NESTED: &str = "Nested@../first/types.yaml | Nested@../second/types.yaml";

    /// Where the selected alternative of a shape is declared.
    #[derive(Clone, Copy)]
    enum Declared {
        /// `{kind}/types.yaml`, the imported `Nested` type.
        Import,
        /// `{kind}/nested.yaml`, a whole schema file.
        WholeFile,
        /// The document's own inline `$schema`.
        Document,
        /// The document's own alternative for `first`, `second/nested.yaml`
        /// for `second`.
        Mixed,
    }

    /// The frontmatter selecting `kind` in each reader and container shape,
    /// with the path of its defaulted `spec` and where it is declared.
    fn shape(name: &str, kind: &str) -> (String, &'static str, Declared) {
        let options = "options: {}";
        match name {
            "object" => (format!("$schema:\n  paths: \"{NESTED}\"\npaths:\n  kind: {kind}\n  {options}"), "paths.options.spec", Declared::Import),
            "list" => (
                format!("$schema:\n  paths: \"({NESTED})[]\"\npaths:\n  - kind: {kind}\n    {options}"),
                "paths.0.options.spec",
                Declared::Import,
            ),
            "dictionary" => (
                format!("$schema:\n  paths:\n    <string>: \"{NESTED}\"\npaths:\n  main:\n    kind: {kind}\n    {options}"),
                "paths.main.options.spec",
                Declared::Import,
            ),
            "root_pattern" => {
                (format!("$schema:\n  <string>: \"{NESTED}\"\nmain:\n  kind: {kind}\n  {options}"), "main.options.spec", Declared::Import)
            }
            "tuple" => (
                format!("$schema:\n  paths: \"tuple([{NESTED}])\"\npaths:\n  - kind: {kind}\n    {options}"),
                "paths.0.options.spec",
                Declared::Import,
            ),
            "referenced_root" => {
                (format!("$schema: ../types/nested-schema.yaml\npaths:\n  kind: {kind}\n  {options}"), "paths.options.spec", Declared::Import)
            }
            "inline_arms" => (
                format!(
                    "$schema:\n  - kind: literal(first)\n    options:\n      spec: file(eager; default(./note.md))\n  \
                     - kind: literal(second)\n    options:\n      spec: file(eager; default(./note.md))\nkind: {kind}\n{options}"
                ),
                "options.spec",
                Declared::Document,
            ),
            "whole_files" => (
                format!("$schema:\n  - ../first/nested.yaml\n  - ../second/nested.yaml\nkind: {kind}\n{options}"),
                "options.spec",
                Declared::WholeFile,
            ),
            "mixed" => (
                format!(
                    "$schema:\n  - kind: literal(first)\n    options:\n      spec: file(eager; default(./note.md))\n  \
                     - ../second/nested.yaml\nkind: {kind}\n{options}"
                ),
                "options.spec",
                Declared::Mixed,
            ),
            "union_file" => (format!("$schema: ../types/nested-union.yaml\nkind: {kind}\n{options}"), "options.spec", Declared::WholeFile),
            other => panic!("unknown shape {other}"),
        }
    }

    /// The file `declared` names for the alternative `kind` selects; `None`
    /// for the document's own declaration.
    fn declaring_file(checkout: &Checkout, declared: Declared, kind: &str) -> Option<PathBuf> {
        match (declared, kind) {
            (Declared::Import, _) => Some(checkout.root.join(kind).join("types.yaml")),
            (Declared::WholeFile, _) | (Declared::Mixed, "second") => Some(checkout.root.join(kind).join("nested.yaml")),
            (Declared::Document, _) | (Declared::Mixed, _) => None,
        }
    }

    /// The effective schema and validation defaults of `frontmatter_text`
    /// written at `docs/prompt.md`.
    fn validated(checkout: &Checkout, frontmatter_text: &str) -> (EffectiveSchema, Vec<AppliedDefault>) {
        let path = checkout.write("docs/prompt.md", &format!("---\n{frontmatter_text}\n---\nbody\n"));
        let markdown = Markdown::try_from(path.as_path()).unwrap();
        let schemas = DarkmatterSchemas::new(context_at(&checkout.root)).with_trigger_discovery().expect("triggers load");
        let report = schemas.validate(&markdown).unwrap_or_else(|error| panic!("prepares: {error:?}"));
        assert!(report.valid, "{:?}", report.problems);
        let effective = schemas.effective_for(&markdown).expect("prepares").expect("a schema applies");
        (effective, report.defaults)
    }

    /// Asserts `pointer` names a `./note.md` default keyword of `schema`
    /// whose only enclosing `kind` discriminator is `kind`: the declaration
    /// lies under the selected alternative.
    #[track_caller]
    fn assert_under_selected_alternative(schema: &Value, pointer: &str, kind: &str) {
        assert_eq!(schema.pointer(pointer), Some(&json!("./note.md")), "{pointer} names the default keyword");
        let segments: Vec<&str> = pointer.split('/').collect();
        let discriminators: Vec<&Value> = (1..segments.len())
            .filter_map(|end| schema.pointer(&segments[..end].join("/")))
            .filter_map(|node| node.pointer("/properties/kind"))
            .filter_map(|discriminator| {
                discriminator.get("const").or_else(|| {
                    discriminator.get("anyOf")?.as_array()?.iter().find_map(|member| member.get("const"))
                })
            })
            .collect();
        assert_eq!(discriminators, [&json!(kind)], "{pointer} lies under the `{kind}` alternative only");
    }

    /// Asserts `default`'s origin names `expected` (a referenced file) or
    /// the document's own `$schema`.
    #[track_caller]
    fn assert_declared_in(default: &AppliedDefault, expected: Option<&Path>) {
        let origin = default.origin.as_ref().unwrap_or_else(|| panic!("an origin: {default:?}"));
        match expected {
            Some(file) => assert_eq!(origin.source, Some(SchemaSourceId::File(file.to_path_buf())), "{default:?}"),
            None => assert_eq!(origin.kind, SchemaOriginKind::Document, "{default:?}"),
        }
    }

    /// The schema default the composition of `frontmatter_text` refuses at
    /// `/{path}` (slash-separated), with the refusal's message.
    fn refused(checkout: &Checkout, frontmatter_text: &str, path: &str) -> (AppliedDefault, String) {
        let document = format!("---\n{frontmatter_text}\n---\nbody\n");
        let path_on_disk = checkout.write("docs/prompt.md", &document);
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, &document))
            .with_source_file(&path_on_disk)
            .with_trigger_schemas(true);
        let result = Markdown::try_from(path_on_disk.as_path()).unwrap().compose_with(&request_at(&checkout.root, options));
        let Err(MarkdownError::SchemaValidationFailed { problems, .. }) = &result else {
            panic!("refused as a schema problem, got {:?}", result.err());
        };
        let pointer = format!("/{}", path.replace('.', "/"));
        let problem = problems.iter().find(|problem| problem.path == pointer).unwrap_or_else(|| panic!("{pointer}: {problems:?}"));
        let default = problem.default.clone().unwrap_or_else(|| panic!("attributed to the default: {problem:?}"));
        (default, problem.message.clone())
    }

    /// R6-F1.7–.16 and .23: validation reports the default under the
    /// selected alternative with that alternative's file, and each
    /// alternative's location differs from the other's.
    fn reports_the_selected_alternative(name: &str) {
        let checkout = tagged_checkout();
        let mut pointers = Vec::new();
        for kind in ["first", "second"] {
            let (frontmatter_text, path, declared) = shape(name, kind);
            let (effective, defaults) = validated(&checkout, &frontmatter_text);
            let [default] = defaults.as_slice() else { panic!("{name}/{kind}: one default: {defaults:?}") };
            assert_eq!(default.path.to_string(), path, "{name}/{kind}");
            assert_under_selected_alternative(&effective.json_schema, &default.pointer, kind);
            assert_declared_in(default, declaring_file(&checkout, declared, kind).as_deref());
            pointers.push(default.pointer.clone());
        }
        assert_ne!(pointers[0], pointers[1], "{name}: each alternative names its own declaration");
    }

    /// R6-F1.18/.20 (library): with the selected note missing, composition
    /// refuses the default at the location and file validation reports for
    /// it, and the message names that location and file.
    fn refusal_names_the_selected_alternative(name: &str) {
        for kind in ["first", "second"] {
            let checkout = tagged_checkout();
            let (frontmatter_text, path, declared) = shape(name, kind);
            let (_, defaults) = validated(&checkout, &frontmatter_text);
            let selected = defaults[0].pointer.clone();
            // The mixed and inline first alternatives default beside the document.
            let note = declaring_file(&checkout, declared, kind)
                .map_or_else(|| checkout.root.join("docs/note.md"), |file| file.with_file_name("note.md"));
            std::fs::remove_file(&note).unwrap();
            let (default, message) = refused(&checkout, &frontmatter_text, path);
            assert_eq!(default.pointer, selected, "{name}/{kind}: {message}");
            assert!(message.contains(&selected), "{name}/{kind}: {message}");
            let expected = declaring_file(&checkout, declared, kind);
            assert_declared_in(&default, expected.as_deref());
            // R6-F1.28: the data record and the repair text carry the pair.
            let record = SchemaDefaultOrigin::from(&default);
            assert_eq!((record.schema_location.as_str(), record.schema_file.as_deref()), (selected.as_str(), expected.as_deref()));
            let repair = darkmatter::markdown::errors::schema_default_repair(&default);
            assert!(repair.contains(&selected), "{name}/{kind}: {repair}");
            if let Some(file) = &expected {
                assert!(repair.contains(&file.display().to_string()), "{name}/{kind}: {repair}");
            }
            if let Some(file) = expected {
                let other = if kind == "first" { "second" } else { "first" };
                let named = message.replace('\\', "/");
                assert!(named.contains(&file.to_string_lossy().replace('\\', "/")), "{name}/{kind}: {message}");
                assert!(!named.contains(&format!("{other}/")), "{name}/{kind}: {message}");
            }
        }
    }

    /// R6-F1.17: a trigger payload importing the nested union attributes the
    /// default, applied or refused, to the selected definition and its file.
    #[test]
    fn a_trigger_payload_names_the_selected_alternative() {
        let mut pointers = Vec::new();
        for kind in ["first", "second"] {
            let checkout = tagged_checkout();
            checkout.write(
                "schemas/nested.yaml",
                &format!("kind: schema-trigger\nmatch:\n  stage: literal(nested; required)\n$schema:\n  paths: \"{NESTED}\"\n"),
            );
            let frontmatter_text = format!("stage: nested\npaths:\n  kind: {kind}\n  options: {{}}");
            let declaring = checkout.root.join(kind).join("types.yaml");
            let (effective, defaults) = validated(&checkout, &frontmatter_text);
            let [default] = defaults.as_slice() else { panic!("{kind}: one default: {defaults:?}") };
            assert_eq!(default.path.to_string(), "paths.options.spec", "{kind}");
            assert_under_selected_alternative(&effective.json_schema, &default.pointer, kind);
            assert_declared_in(default, Some(&declaring));

            std::fs::remove_file(checkout.root.join(kind).join("note.md")).unwrap();
            let (refused, message) = refused(&checkout, &frontmatter_text, "paths.options.spec");
            assert_eq!(refused.pointer, default.pointer, "{kind}: {message}");
            assert!(message.contains(&default.pointer), "{kind}: {message}");
            assert_declared_in(&refused, Some(&declaring));
            pointers.push(default.pointer.clone());
        }
        assert_ne!(pointers[0], pointers[1], "each alternative names its own declaration");
    }

    /// R6-F1.30: one alternative declares `main` literally and the other
    /// reaches it only through a root pattern, each importing its default
    /// from its own file; the selected alternative decides which layer, and
    /// so which file, declares the default, in either listing order.
    #[test]
    fn a_literal_or_root_pattern_default_follows_the_selected_alternative() {
        let checkout = tagged_checkout();
        let literal = |folder: &str| format!("main: Note@../{folder}/types.yaml");
        let pattern = |folder: &str| format!("\"<pattern::^main$>\": Note@../{folder}/types.yaml");
        for (first_arm, second_arm) in [(literal("first"), pattern("second")), (pattern("first"), literal("second"))] {
            let mut pointers = Vec::new();
            for kind in ["first", "second"] {
                let frontmatter_text = format!(
                    "$schema:\n  - kind: literal(first)\n    {first_arm}\n  - kind: literal(second)\n    {second_arm}\nkind: {kind}\nmain: null"
                );
                let (effective, defaults) = validated(&checkout, &frontmatter_text);
                let [default] = defaults.as_slice() else { panic!("{kind}: one default: {defaults:?}") };
                assert_eq!(default.path.to_string(), "main", "{kind}");
                assert_eq!(effective.json_schema.pointer(&default.pointer), Some(&json!("./note.md")), "{kind}: {default:?}");
                let arm = usize::from(kind == "second");
                assert!(default.pointer.starts_with(&format!("/anyOf/{arm}/")), "{first_arm} | {second_arm}, {kind}: {default:?}");
                assert_declared_in(default, Some(&checkout.root.join(kind).join("types.yaml")));
                pointers.push(default.pointer.clone());
            }
            assert_ne!(pointers[0], pointers[1]);
        }
    }

    macro_rules! nested_shapes {
        ($($shape:ident,)+) => {$(
            mod $shape {
                #[test]
                fn reports_the_selected_alternative() {
                    super::reports_the_selected_alternative(stringify!($shape));
                }

                #[test]
                fn refusal_names_the_selected_alternative() {
                    super::refusal_names_the_selected_alternative(stringify!($shape));
                }
            }
        )+};
    }

    nested_shapes! {
        object,
        list,
        dictionary,
        root_pattern,
        tuple,
        referenced_root,
        inline_arms,
        whole_files,
        mixed,
        union_file,
    }
}
