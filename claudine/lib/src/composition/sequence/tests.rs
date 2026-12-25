use super::*;
use super::expr::{SourceExpressionLookup, render_interpolated};
use super::grammar::{SequenceSourceSpec, SourceOperator, classify_source};
use super::preflight::runtime_fixture::{load_sequence_fixture, write_sequence_fixture};
use super::source::resolve_sequence_reference as resolve_sequence_reference_in_context;

/// [`resolve_sequence_reference_in_context`] through the launch context of a
/// request started in the referencing document's directory.
fn resolve_sequence_reference(
    raw: &str,
    source_path: &Path,
) -> Result<std::path::PathBuf, CompositionError> {
    resolve_sequence_reference_in_context(raw, ExecutableField::Sequence, source_path, &crate::test_support::context_for(source_path))
}
use biscuit_file::{FileReference, FileReferenceError, FileResolutionContext};
use serde_json::Value;
use crate::composition::error::SequenceLoadCause;
use darkmatter::markdown::compose::{ComposeOptions, TransclusionError};
use darkmatter::markdown::{Frontmatter, Markdown, MarkdownError};
use serde_json::json;
use serial_test::serial;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

use crate::composition::types::ResolvedCompositionSource;

fn make_source(
    dir: &TempDir,
    frontmatter: &[(&str, serde_json::Value)],
    content: &str,
) -> ResolvedCompositionSource {
    let file = dir.path().join("test.md");
    let mut fm = Frontmatter::new();
    for (key, value) in frontmatter {
        fm.insert(key, value.clone()).unwrap();
    }
    let md = Markdown::with_frontmatter(fm, content);
    fs::write(&file, md.as_string()).unwrap();

    let original_text = fs::read_to_string(&file).unwrap();
    let markdown: Markdown = original_text.clone().into();
    ResolvedCompositionSource {
        original_ref: file.to_str().unwrap().to_string(),
        resolved_path: file,
        original_text,
        markdown,
    }
}

fn make_task_source(dir: &TempDir, steps: Value) -> ResolvedCompositionSource {
    let path = write_sequence_fixture(dir.path(), "test.yaml", &[("sequence", steps)]);
    load_sequence_fixture(&path).unwrap()
}

fn init_git_repo(path: &Path) {
    assert!(
        Command::new("git")
            .arg("init")
            .current_dir(path)
            .status()
            .unwrap()
            .success()
    );
}

// -- resolve_sequence_plan: no sequence key --------------------------------

#[test]
fn no_sequence_key_returns_none() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &[("title", json!("Test"))], "Content");
    let result = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap();
    assert!(result.is_none());
}

// -- resolve_sequence_plan: inline scalar list ----------------------------

#[test]
fn inline_scalar_list_normalizes_correctly() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &[("sequence", json!(["one", "two", "three"]))],
        "Prompt: {{seq}}",
    );
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert!(matches!(plan.source, SequenceSource::Inline));
    assert_eq!(plan.steps.len(), 3);
    assert_eq!(plan.steps[0].name, "one");
    assert_eq!(plan.steps[1].name, "two");
    assert_eq!(plan.steps[2].name, "three");
    assert_eq!(plan.steps[0].raw_state, json!("one"));
    assert!(plan.document_fail_fast); // default
}

// -- resolve_sequence_plan: inline object list ----------------------------

#[test]
fn inline_object_list_requires_name() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &[(
            "sequence",
            json!([
                {"name": "one", "color": "red"},
                {"name": "two", "color": "blue"}
            ]),
        )],
        "Prompt",
    );
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].name, "one");
    assert_eq!(
        plan.steps[0].raw_state,
        json!({"name": "one", "color": "red"})
    );
}

#[test]
fn inline_object_step_missing_name_fails() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &[("sequence", json!([{"color": "red"}]))], "Prompt");
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(err, CompositionError::SequenceStepNameMissing { index: 0, .. }),
        "got: {err}"
    );
}

#[test]
fn inline_object_step_name_wrong_type_fails() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &[("sequence", json!([{"name": 42}]))], "Prompt");
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::SequenceStepNameWrongType { index: 0, .. }
        ),
        "got: {err}"
    );
}

// -- resolve_sequence_plan: empty list ------------------------------------

#[test]
fn empty_list_returns_empty_plan() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &[("sequence", json!([]))], "Prompt");
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert!(plan.steps.is_empty());
}

// -- resolve_sequence_plan: invalid type -----------------------------------

#[test]
fn invalid_sequence_type_fails() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &[("sequence", json!(42))], "Prompt");
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(err, CompositionError::SequenceSourceShape { actual_type: "number", .. }),
        "got: {err}"
    );
    assert_eq!(err.sequence_site().and_then(|site| site.property.as_deref()), Some("sequence"));
}

// -- resolve_sequence_plan: fail_fast frontmatter -------------------------

#[test]
fn fail_fast_false_from_frontmatter_is_removed() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &[
            ("sequence", json!(["one", "two"])),
            ("fail_fast", json!(false)),
        ],
        "Prompt",
    );
    let error = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(matches!(error, CompositionError::RemovedGrammar {..}));
}

// -- resolve_sequence_plan: external YAML (sequence: form) ----------------

#[test]
fn external_sequence_form_loads() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("steps.yaml");
    fs::write(
        &yaml_path,
        "sequence:\n  - name: alpha\n    color: red\n  - name: beta\n    color: blue\n",
    )
    .unwrap();

    let source = make_source(
        &dir,
        &[("sequence", json!("steps.yaml"))],
        "Prompt: {{seq.name}}",
    );
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert!(matches!(plan.source, SequenceSource::External { .. }));
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].name, "alpha");
}

// -- resolve_sequence_plan: formal sequence documents + templates ---------

#[test]
fn external_sequence_template_loads_and_applies_templates() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("agents.yaml");
    fs::write(
        &yaml_path,
        r#"kind: sequence
template:
  desc: "{{name}} (site: {{site}})"
sequence:
  - name: Claude Code
    site: https://code.claude.com
  - name: Codex CLI
    site: https://codex.openai.com
"#,
    )
    .unwrap();

    let source = make_source(
        &dir,
        &[("sequence", json!("agents.yaml"))],
        "Research {{seq.name}}",
    );
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].name, "Claude Code");

    // Template should have been applied
    let desc0 = plan.steps[0]
        .raw_state
        .as_object()
        .unwrap()
        .get("desc")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(desc0, "Claude Code (site: https://code.claude.com)");
}

#[test]
fn external_template_with_fallback_default() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("items.yaml");
    fs::write(
        &yaml_path,
        r#"kind: sequence
template:
  summary: "{{name}} - repo: {{repo || 'n/a'}}"
sequence:
  - name: Tool A
    repo: https://github.com/a
  - name: Tool B
"#,
    )
    .unwrap();

    let source = make_source(&dir, &[("sequence", json!("items.yaml"))], "Prompt");
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    let summary0 = plan.steps[0]
        .raw_state
        .as_object()
        .unwrap()
        .get("summary")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(summary0, "Tool A - repo: https://github.com/a");

    let summary1 = plan.steps[1]
        .raw_state
        .as_object()
        .unwrap()
        .get("summary")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(summary1, "Tool B - repo: n/a");
}

#[test]
fn external_template_reserved_key_collision_fails() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("bad.yaml");
    fs::write(
        &yaml_path,
        r#"kind: sequence
template:
  seq: "{{name}}"
sequence:
  - name: One
"#,
    )
    .unwrap();

    let source = make_source(&dir, &[("sequence", json!("bad.yaml"))], "Prompt");
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(err, CompositionError::SequenceReservedTemplateKey { key: ref k, .. } if k == "seq"),
        "got: {err}"
    );
}

#[test]
fn external_template_non_object_fails() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("bad.yaml");
    fs::write(
        &yaml_path,
        "kind: sequence\ntemplate: not-an-object\nsequence:\n  - name: One\n",
    )
    .unwrap();

    let source = make_source(&dir, &[("sequence", json!("bad.yaml"))], "Prompt");
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(err, CompositionError::SequenceDeclarationShape { ref property, ref message, .. }
            if property == "template" && message.contains("must be an object, got string")),
        "got: {err}"
    );
}

/// The retired `list:` form paired `template:` with `kind: sequence`; the
/// ratified single shape pairs it with `sequence:`. A `kind`-less document
/// carrying both is the plainest expression of that — and it must now be
/// accepted, where the pre-Sequence-Plus loader rejected it.
#[test]
fn template_is_supported_without_an_explicit_kind() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("templated.yaml");
    fs::write(
        &yaml_path,
        r#"sequence:
  - name: One
template:
  desc: "{{name}}!"
"#,
    )
    .unwrap();

    let source = make_source(&dir, &[("sequence", json!("templated.yaml"))], "Prompt");
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert_eq!(plan.steps[0].state.extra["desc"], json!("One!"));
}

#[test]
fn fail_fast_wrong_type_fails() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &[
            ("sequence", json!(["one", "two"])),
            ("fail_fast", json!("false")),
        ],
        "Prompt",
    );
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(err, CompositionError::RemovedGrammar { ref removed, .. } if removed == "fail_fast"),
        "got: {err}"
    );
}

#[test]
fn relative_path_resolves_from_source_dir() {
    let dir = TempDir::new().unwrap();
    let sub = dir.path().join("subdir");
    fs::create_dir(&sub).unwrap();
    let yaml_path = sub.join("steps.yaml");
    fs::write(&yaml_path, "sequence:\n  - alpha\n  - beta\n").unwrap();

    // Source file lives in subdir; sequence reference is relative.
    let file = sub.join("doc.md");
    let md_text = "---\nsequence: steps.yaml\n---\nBody\n";
    fs::write(&file, md_text).unwrap();

    let original_text = fs::read_to_string(&file).unwrap();
    let markdown: Markdown = original_text.clone().into();
    let source = ResolvedCompositionSource {
        original_ref: file.to_str().unwrap().to_string(),
        resolved_path: file,
        original_text,
        markdown,
    };

    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].name, "alpha");
}

#[test]
fn absolute_path_is_honored() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("abs.yaml");
    fs::write(&yaml_path, "sequence:\n  - one\n").unwrap();

    // Source file lives in a DIFFERENT directory from the YAML.
    let other = dir.path().join("elsewhere");
    fs::create_dir(&other).unwrap();
    let file = other.join("doc.md");
    let md_text = format!(
        "---\nsequence: {}\n---\nBody\n",
        yaml_path.to_str().unwrap()
    );
    fs::write(&file, &md_text).unwrap();

    let original_text = fs::read_to_string(&file).unwrap();
    let markdown: Markdown = original_text.clone().into();
    let source = ResolvedCompositionSource {
        original_ref: file.to_str().unwrap().to_string(),
        resolved_path: file,
        original_text,
        markdown,
    };

    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    assert_eq!(plan.steps.len(), 1);
    assert_eq!(plan.steps[0].name, "one");
}

#[test]
fn magic_reference_resolves_from_source_git_root() {
    let dir = TempDir::new().unwrap();
    init_git_repo(dir.path());

    let prompts_dir = dir.path().join("prompts");
    fs::create_dir_all(&prompts_dir).unwrap();
    let target = prompts_dir.join("steps.yaml");
    fs::write(&target, "sequence:\n  - alpha\n").unwrap();

    let source_path = dir.path().join("docs/guide.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let resolved = resolve_sequence_reference("@prompts/steps.yaml", &source_path).unwrap();
    assert_eq!(
        resolved.canonicalize().unwrap(),
        target.canonicalize().unwrap()
    );
}

#[test]
fn repository_scoped_reference_resolves_from_current_package_area() {
    let dir = TempDir::new().unwrap();
    init_git_repo(dir.path());

    fs::write(
        dir.path().join("Cargo.toml"),
        r#"[workspace]
resolver = "2"
members = ["claudine/lib"]
"#,
    )
    .unwrap();

    let package_root = dir.path().join("claudine");
    fs::create_dir_all(package_root.join("lib/src")).unwrap();
    fs::write(
        package_root.join("lib/Cargo.toml"),
        r#"[package]
name = "claudine"
version = "0.1.0"
edition = "2024"
"#,
    )
    .unwrap();
    fs::write(package_root.join("lib/src/lib.rs"), "pub fn run() {}\n").unwrap();

    let target = package_root.join("README.md");
    fs::write(&target, "# Claudine\n").unwrap();

    let source_path = package_root.join("lib/docs/guide.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let resolved = resolve_sequence_reference("^README.md", &source_path).unwrap();
    assert_eq!(
        resolved.canonicalize().unwrap(),
        target.canonicalize().unwrap()
    );
}

/// The adapter captures the package area at the request boundary (via `sniff`)
/// and supplies it on the explicit context, so a `^` reference resolves under
/// the package area even when a same-named file also sits at the repository
/// root. A plain repository-root fallback would have selected the root twin;
/// the captured package-area anchor is authoritative (D2).
#[test]
fn repository_scoped_reference_uses_captured_package_area_over_repository_root() {
    let dir = TempDir::new().unwrap();
    init_git_repo(dir.path());

    fs::write(
        dir.path().join("Cargo.toml"),
        r#"[workspace]
resolver = "2"
members = ["claudine/lib"]
"#,
    )
    .unwrap();

    let package_root = dir.path().join("claudine");
    fs::create_dir_all(package_root.join("lib/src")).unwrap();
    fs::write(
        package_root.join("lib/Cargo.toml"),
        r#"[package]
name = "claudine"
version = "0.1.0"
edition = "2024"
"#,
    )
    .unwrap();
    fs::write(package_root.join("lib/src/lib.rs"), "pub fn run() {}\n").unwrap();

    // Same basename at the repository root and the package area. Repository-scoped
    // resolution must select the package-area copy, proving the captured area
    // anchor is used rather than a repository-root fallback.
    fs::write(dir.path().join("steps.yaml"), "sequence:\n  - root\n").unwrap();
    let target = package_root.join("steps.yaml");
    fs::write(&target, "sequence:\n  - pkg\n").unwrap();

    let source_path = package_root.join("lib/docs/guide.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let resolved = resolve_sequence_reference("^steps.yaml", &source_path).unwrap();
    assert_eq!(
        resolved.canonicalize().unwrap(),
        target.canonicalize().unwrap(),
        "a `^` reference must resolve under the captured package area, not the repository root",
    );
}

#[test]
#[serial]
fn vault_reference_uses_vault_environment_roots() {
    let dir = TempDir::new().unwrap();
    let vault_root = dir.path().join("vault");
    let target = vault_root.join("notes/steps.yaml");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "sequence:\n  - alpha\n").unwrap();

    let source_path = dir.path().join("docs/source.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    unsafe {
        std::env::set_var("VAULT", &vault_root);
    }
    let resolved = resolve_sequence_reference("vault:notes/steps.yaml", &source_path).unwrap();
    unsafe {
        std::env::remove_var("VAULT");
    }

    assert_eq!(resolved, target);
}

#[test]
#[serial]
fn env_reference_expands_environment_variables() {
    let dir = TempDir::new().unwrap();
    let target_dir = dir.path().join("shared");
    let target = target_dir.join("steps.yaml");
    fs::create_dir_all(&target_dir).unwrap();
    fs::write(&target, "sequence:\n  - alpha\n").unwrap();

    let source_path = dir.path().join("docs/source.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    unsafe {
        std::env::set_var("SEQ_ROOT", &target_dir);
    }
    let resolved = resolve_sequence_reference("{{SEQ_ROOT}}/steps.yaml", &source_path).unwrap();
    unsafe {
        std::env::remove_var("SEQ_ROOT");
    }

    assert_eq!(resolved, target);
}

/// An external sequence reference reads the map of the document that resolves
/// it: the launch document under its own map, and a document entered later
/// under the map it captured, without disturbing the first. The maps are
/// supplied; the process environment is never read.
#[test]
fn an_external_sequence_reference_resolves_under_each_documents_own_map() {
    const ROOT: &str = "SEQ_DOCUMENT_ROOT";
    assert!(std::env::var_os(ROOT).is_none(), "the process must not carry {ROOT}");
    let dir = TempDir::new().unwrap();
    let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    for (name, step) in [("a", "first"), ("b", "second")] {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(root.join(name).join("steps.yaml"), format!("sequence:\n  - {step}\n")).unwrap();
    }
    let map = |name: &str| {
        crate::invocation_context::DocumentEnvironment::from_iter([(
            ROOT,
            root.join(name).display().to_string(),
        )])
    };
    let source = make_source(&dir, &[("sequence", json!(format!("{{{{{ROOT}}}}}/steps.yaml")))], "Prompt");
    let snapshot = darkmatter::markdown::compose::RequestSnapshot::new(&root)
        .with_home(Some(root.join("home")))
        .with_env(map("a").vars().clone());
    let launch = crate::invocation_context::InvocationContext::capture(&snapshot).unwrap();
    let first_step = |view: &crate::invocation_context::InvocationContext| {
        let context = view.derive_source(&source.resolved_path).unwrap();
        let plan = resolve_sequence_plan_with(
            &source,
            SequenceSourceOptions::new(context.file_resolution_context()),
        )
        .unwrap()
        .expect("sequence plan");
        plan.steps[0].name.clone()
    };

    let later = launch.enter_document(map("b"));

    assert_eq!(first_step(&launch), "first");
    assert_eq!(first_step(&later), "second");
    assert_eq!(first_step(&launch), "first", "the launch document keeps its own map");
}

/// A `~`-prefixed sequence reference now resolves through [`FileReference`]'s
/// shared `Home` kind (D11) rather than a private tilde expansion, so it is
/// home-pinned AND existence-checked: an existing `~/steps.yaml` resolves to
/// the home-relative path.
#[test]
fn tilde_reference_expands_against_home_directory() {
    let dir = TempDir::new().unwrap();
    let home_dir = dir.path().join("home");
    fs::create_dir_all(&home_dir).unwrap();
    // The `Home` kind probes the filesystem: the target must exist to match.
    fs::write(home_dir.join("steps.yaml"), "sequence:\n  - alpha\n").unwrap();

    let source_path = dir.path().join("docs/source.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let request_context = FileResolutionContext::new(source_path.parent().unwrap())
        .with_home_dir(&home_dir);
    let resolved =
        resolve_sequence_reference_in_context("~/steps.yaml", ExecutableField::Sequence, &source_path, &request_context)
            .unwrap();

    assert_eq!(resolved, home_dir.join("steps.yaml"));
}

/// Finalized-reference D3 supersedes ctx-launch-anchor review-3 Finding 4:
/// an implicit document-authored external sequence reference is source-first:
/// with the same basename at the repository root and the source directory, the
/// source-directory copy wins.
#[test]
fn implicit_reference_is_source_first() {
    let dir = TempDir::new().unwrap();
    init_git_repo(dir.path());

    // Same basename at the repo root and the source directory.
    fs::write(dir.path().join("steps.yaml"), "sequence:\n  - repo\n").unwrap();
    let source_path = dir.path().join("docs/guide.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(
        source_path.parent().unwrap().join("steps.yaml"),
        "sequence:\n  - source\n",
    )
    .unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let resolved = resolve_sequence_reference("steps.yaml", &source_path).unwrap();
    assert_eq!(
        resolved.canonicalize().unwrap(),
        source_path
            .parent()
            .unwrap()
            .join("steps.yaml")
            .canonicalize()
            .unwrap(),
        "implicit reference must resolve from the source directory first",
    );
}

/// An explicit `./` external sequence reference is pinned to the source
/// directory with no repository-root fallback — the explicit/implicit
/// distinction the private grammar collapsed.
#[test]
fn explicit_dot_slash_is_source_relative_only() {
    let dir = TempDir::new().unwrap();
    init_git_repo(dir.path());

    // Only the repository root holds the file; the source directory does not.
    fs::write(dir.path().join("steps.yaml"), "sequence:\n  - repo\n").unwrap();
    let source_path = dir.path().join("docs/guide.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let err = resolve_sequence_reference("./steps.yaml", &source_path).unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::SequenceReferenceResolution {
                source: SequenceLoadCause::NotFound { .. },
                ..
            }
        ),
        "explicit `./` must be source-relative only and must not fall back to the repo root: {err:?}",
    );
}

/// `@/x` and `@x` are equivalent spellings in the shared grammar.
#[test]
fn at_slash_normalizes_to_magic_search() {
    let dir = TempDir::new().unwrap();
    init_git_repo(dir.path());

    let prompts_dir = dir.path().join("prompts");
    fs::create_dir_all(&prompts_dir).unwrap();
    fs::write(prompts_dir.join("steps.yaml"), "sequence:\n  - alpha\n").unwrap();
    let source_path = dir.path().join("docs/guide.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    let via_at = resolve_sequence_reference("@prompts/steps.yaml", &source_path).unwrap();
    let via_at_slash = resolve_sequence_reference("@/prompts/steps.yaml", &source_path).unwrap();
    assert_eq!(
        via_at.canonicalize().unwrap(),
        via_at_slash.canonicalize().unwrap(),
        "`@/prompts/...` must resolve identically to `@prompts/...`",
    );
}

#[test]
fn rooted_magic_payload_is_rejected_across_file_sequence_and_transclusion_surfaces() {
    let dir = TempDir::new().unwrap();
    let source_path = dir.path().join("guide.md");
    fs::write(&source_path, "# Guide\n").unwrap();
    let request_context = FileResolutionContext::new(dir.path());

    for raw in ["@//escape.md", "%@//escape.md"] {
        assert!(matches!(
            FileReference::new(raw),
            Err(FileReferenceError::InvalidSyntax(_))
        ));

        let sequence_error = resolve_sequence_reference(raw, &source_path).unwrap_err();
        assert!(matches!(
            sequence_error,
            CompositionError::SequenceReferenceResolution {
                source: SequenceLoadCause::Reference(FileReferenceError::InvalidSyntax(_)),
                ..
            }
        ));

        let contextual_sequence_error =
            resolve_sequence_reference_in_context(raw, ExecutableField::Sequence, &source_path, &request_context).unwrap_err();
        assert!(matches!(
            contextual_sequence_error,
            CompositionError::SequenceReferenceResolution {
                source: SequenceLoadCause::Reference(FileReferenceError::InvalidSyntax(_)),
                ..
            }
        ));

        let markdown: Markdown = format!("::file {raw}\n").into();
        let transclusion_error = markdown
            .compose_with(
                &darkmatter::markdown::compose::ComposeRequest::with_context(
                    ComposeOptions::new().with_source_file(&source_path),
                    crate::test_support::context_for(&source_path),
                )
                .unwrap(),
            )
            .unwrap_err();
        assert!(matches!(
            transclusion_error,
            MarkdownError::Transclusion(inner)
                if matches!(
                    inner.without_site(),
                    TransclusionError::FileReference(FileReferenceError::InvalidSyntax(_))
                )
        ));
    }
}

#[test]
#[serial]
fn missing_environment_variable_surface_is_preserved() {
    let dir = TempDir::new().unwrap();
    let source_path = dir.path().join("docs/source.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();

    unsafe {
        std::env::remove_var("SEQ_ROOT");
    }
    let error =
        resolve_sequence_reference("{{SEQ_ROOT}}/steps.yaml", &source_path).unwrap_err();

    assert!(
        matches!(
            error,
            CompositionError::SequenceReferenceResolution {
                source: SequenceLoadCause::Reference(_),
                ..
            }
        ),
        "expected a typed Reference cause, got: {error:?}"
    );
    assert!(
        error.to_string().contains("SEQ_ROOT"),
        "message should still name the unresolved env var: {error}"
    );
}

/// The specified template shape is `{ '<string>': any }`: a string value is
/// interpolated, and any other value is a literal default. Only a string is
/// expression input — a number, boolean, list, or map is copied verbatim.
#[test]
fn external_template_non_string_values_are_literal_defaults() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("typed.yaml");
    fs::write(
        &yaml_path,
        "kind: sequence\ntemplate:\n  rank: 42\n  active: true\n  tags: [a, b]\n\
         sequence:\n  - name: One\n  - name: Two\n    rank: 7\n",
    )
    .unwrap();

    let source = make_source(&dir, &[("sequence", json!("typed.yaml"))], "Prompt");
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();

    // The typed values survive as themselves, not as rendered strings.
    assert_eq!(plan.steps[0].state.extra["rank"], json!(42));
    assert_eq!(plan.steps[0].state.extra["active"], json!(true));
    assert_eq!(plan.steps[0].state.extra["tags"], json!(["a", "b"]));
    // A default never overwrites a value the item already defines.
    assert_eq!(plan.steps[1].state.extra["rank"], json!(7));
}

/// Scalar shorthand normalizes *before* template defaults merge, so `- One`
/// carries them exactly as `- name: One` does — and its own `name` is in scope
/// for the template's expressions.
#[test]
fn external_template_applies_to_scalar_shorthand_steps() {
    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("scalars.yaml");
    fs::write(
        &yaml_path,
        "kind: sequence\ntemplate:\n  desc: \"{{name}}!\"\n  rank: 1\nsequence:\n  - One\n  - Two\n",
    )
    .unwrap();

    let source = make_source(&dir, &[("sequence", json!("scalars.yaml"))], "Prompt");
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();

    assert_eq!(plan.steps[0].name, "One");
    assert_eq!(plan.steps[0].state.extra["desc"], json!("One!"));
    assert_eq!(plan.steps[0].state.extra["rank"], json!(1));
    assert_eq!(plan.steps[1].state.extra["desc"], json!("Two!"));
}

#[test]
fn external_malformed_yaml_carries_typed_yaml_cause() {
    use std::error::Error as _;

    let dir = TempDir::new().unwrap();
    let yaml_path = dir.path().join("broken.yaml");
    // Unbalanced flow mapping: a YAML parse failure, surfaced by Yaml::new.
    fs::write(&yaml_path, "sequence: [unterminated\n").unwrap();

    let source = make_source(&dir, &[("sequence", json!("broken.yaml"))], "Prompt");
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::SequenceSourceParse {
                source: SequenceLoadCause::Yaml(_),
                ..
            }
        ),
        "expected a typed Yaml cause, got: {err:?}"
    );

    let load_cause = err
        .source()
        .and_then(|s| s.downcast_ref::<SequenceLoadCause>())
        .expect("source must be a SequenceLoadCause");
    assert!(matches!(load_cause, SequenceLoadCause::Yaml(_)));
}

#[test]
#[serial]
fn external_missing_file_reference_yields_not_found() {
    let dir = TempDir::new().unwrap();
    let source_path = dir.path().join("docs/source.md");
    fs::create_dir_all(source_path.parent().unwrap()).unwrap();
    fs::write(&source_path, "---\n---\nbody\n").unwrap();
    init_git_repo(dir.path());

    // A magic reference that resolves to nothing under the source's git
    // scope surfaces the NotFound synthetic.
    let err =
        resolve_sequence_reference("@no-such-dir/missing.yaml", &source_path).unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::SequenceReferenceResolution {
                source: SequenceLoadCause::NotFound { .. },
                ..
            }
        ),
        "expected NotFound, got: {err:?}"
    );
}

#[test]
fn sequence_load_cause_home_dir_display() {
    // Triggering a missing HOME cross-platform is awkward; assert the
    // synthetic cause's Display directly.
    assert_eq!(
        SequenceLoadCause::HomeDir.to_string(),
        "unable to resolve home directory"
    );
    assert_eq!(SequenceLoadCause::NotFound { glob_hint: None }.to_string(), "file not found");
}

/// A sequence source whose text looks like a glob names that file literally;
/// its not-found message carries the literal-glob hint, a plain miss's does
/// not.
#[test]
fn sequence_literal_glob_miss_carries_the_glob_hint() {
    let dir = tempfile::tempdir().unwrap();
    let source_path = dir.path().join("run.md");
    std::fs::write(&source_path, "x").unwrap();

    let glob = resolve_sequence_reference("./steps/*.yaml", &source_path).unwrap_err().to_string();
    assert!(glob.contains("file not found") && glob.contains("::file-links"), "{glob}");
    let plain = resolve_sequence_reference("./steps/missing.yaml", &source_path).unwrap_err().to_string();
    assert!(plain.contains("file not found") && !plain.contains("::file-links"), "{plain}");
}

// -- build_step_overlay ---------------------------------------------------

/// Normalize a list of scalar names into a plan for overlay assertions.
fn scalar_plan(names: &[&str]) -> SequencePlan {
    let items: Vec<serde_json::Value> = names.iter().map(|n| json!(n)).collect();
    normalize::normalize_plan(&items, SequenceSource::Inline, Path::new("/seq/doc.md"), true)
        .expect("scalar plan normalizes")
}

#[test]
fn overlay_for_single_step_sequence() {
    let plan = scalar_plan(&["only"]);
    let overlay = build_step_overlay(&plan, 0);
    assert!(overlay.state.is_first);
    assert!(overlay.state.is_last);
    assert_eq!(overlay.state.index, 1);
    assert_eq!(overlay.state.count, 1);
    // Absent neighbors are `None` (rendered as `null`), never empty-named states.
    assert!(overlay.previous.is_none());
    assert!(overlay.next.is_none());
}

#[test]
fn overlay_for_middle_step() {
    let plan = scalar_plan(&["a", "b", "c"]);
    let overlay = build_step_overlay(&plan, 1);
    assert!(!overlay.state.is_first);
    assert!(!overlay.state.is_last);
    assert_eq!(overlay.state.index, 2);
    assert_eq!(overlay.state.count, 3);
    assert_eq!(overlay.state.name, "b");
    assert_eq!(overlay.previous.as_ref().unwrap().name, "a");
    assert_eq!(overlay.next.as_ref().unwrap().name, "c");
}

// -- Sequence Plus: state normalization, ids, sequence_id, overlay ---------

#[test]
fn scalar_step_normalizes_to_named_state() {
    let plan = scalar_plan(&["alpha", "beta"]);
    let state = &plan.steps[0].state;
    assert_eq!(state.name, "alpha");
    assert_eq!(state.id, "alpha");
    assert_eq!(state.index, 1);
    assert_eq!(state.count, 2);
    assert!(state.is_first);
    assert!(!state.is_last);
    // Authored raw value is preserved verbatim for provenance.
    assert_eq!(plan.steps[0].raw_state, json!("alpha"));
}

#[test]
fn duplicate_names_get_deterministic_id_suffixes() {
    let plan = scalar_plan(&["Build", "build", "build"]);
    // Dasherized bases collide; the first keeps the base, later ones take the
    // lowest free `-<n>` starting at `-2`.
    assert_eq!(plan.steps[0].state.id, "build");
    assert_eq!(plan.steps[1].state.id, "build-2");
    assert_eq!(plan.steps[2].state.id, "build-3");
    // Names are unchanged; only the generated id disambiguates.
    assert_eq!(plan.steps[1].state.name, "build");
}

#[test]
fn dasherize_handles_punctuation_and_empty_fallback() {
    let plan = scalar_plan(&["Claude Code!", "***", "***"]);
    assert_eq!(plan.steps[0].state.id, "claude-code");
    // No alphanumerics → the `state` fallback, then dedup.
    assert_eq!(plan.steps[1].state.id, "state");
    assert_eq!(plan.steps[2].state.id, "state-2");
}

#[test]
fn sequence_id_is_lowercase_hex_and_copied_into_every_state() {
    let plan = scalar_plan(&["a", "b", "c"]);
    assert_eq!(plan.sequence_id.len(), 16);
    assert!(
        plan.sequence_id
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "sequence_id must be lowercase hex: {}",
        plan.sequence_id
    );
    for step in &plan.steps {
        assert_eq!(step.state.sequence_id, plan.sequence_id);
    }
    let overlay = build_step_overlay(&plan, 0);
    assert_eq!(overlay.sequence_id, plan.sequence_id);
}

#[test]
fn separate_invocations_get_distinct_sequence_ids() {
    let a = scalar_plan(&["a", "b"]);
    let b = scalar_plan(&["a", "b"]);
    // The monotonic counter guarantees distinct tokens even for identical input.
    assert_ne!(a.sequence_id, b.sequence_id);
}

#[test]
fn overlay_as_set_overrides_emits_new_root_keys_and_reserves_them() {
    let plan = scalar_plan(&["a", "b"]);
    let user_set = json!({"color": "red", "state": "should-lose", "sequence_id": "nope"});
    let overrides = build_step_overlay(&plan, 0).as_set_overrides(Some(user_set));
    let map = overrides.as_object().unwrap();

    assert_eq!(map["seq"]["name"], json!("a"));
    assert_eq!(map["seq"]["index"], json!(1));
    assert!(map["seq"]["run_id"].is_string());
    assert!(map["seq"]["previous"].is_null());
    assert_eq!(map["seq"]["next"]["name"], json!("b"));
    assert_eq!(map["state"], json!("should-lose"), "authored legacy names are data");
    assert_eq!(map["sequence_id"], json!("nope"));
    assert_eq!(map["color"], json!("red"));
}

#[test]
fn object_step_extracts_state_and_rejects_reserved_state_key() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &[(
            "sequence",
            json!([{"name": "alpha", "id": "hand-picked"}]),
        )],
        "Prompt",
    );
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::SequenceReservedStateKey { index: 0, ref key, .. } if key == "id"
        ),
        "authoring the generated `id` key must be rejected, got: {err:?}"
    );
}

#[test]
fn object_step_rejects_two_executables() {
    let dir = TempDir::new().unwrap();
    let source = make_task_source(
        &dir,
        json!([{"name": "alpha", "shell": "just test", "prompt": "@p.md"}]),
    );
    let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
    assert!(
        matches!(err, CompositionError::SequenceExclusiveExecutable { index: 0, .. }),
        "two executable fields must be rejected, got: {err:?}"
    );
}

/// `with` belongs to the executables whose target reads it: every other
/// executable rejects it by name, including a `task:` reference (put `with`
/// inside the task file).
#[test]
fn with_is_rejected_on_every_executable_that_does_not_read_it() {
    for (executable, step) in [
        (ExecutableField::Shell, json!({"name": "alpha", "shell": "just test", "with": {"x": 1}})),
        (ExecutableField::SideEffect, json!({"name": "alpha", "side_effect": {"stderr": "note"}, "with": {"x": 1}})),
        (ExecutableField::Group, json!({"name": "alpha", "group": {"name": "g", "tasks": [{"name": "leg", "shell": "true"}]}, "with": {"x": 1}})),
        (ExecutableField::Task, json!({"name": "alpha", "task": "./task.yaml", "with": {"x": 1}})),
    ] {
        let dir = TempDir::new().unwrap();
        let source = make_task_source(&dir, json!([step]));
        let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
        assert!(
            matches!(
                &err,
                CompositionError::SequenceTaskOptionInvalid { option, executable: Some(got), site, .. }
                    if option == "with" && *got == executable && site.property.as_deref() == Some("sequence[0].with")
            ),
            "`with` on a {executable:?} task must be rejected, got: {err:?}"
        );
    }
}

#[test]
fn single_executable_step_extracts_executable_and_options() {
    let dir = TempDir::new().unwrap();
    let source = make_task_source(
        &dir,
        json!([{"name": "review", "prompt": "@p.md", "with": {"topic": "x"}, "color": "blue"}]),
    );
    let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
    let step = &plan.steps[0];
    let executable = step.executable.as_ref().expect("executable extracted");
    assert_eq!(executable.field, ExecutableField::Prompt);
    assert_eq!(executable.options.get("with"), Some(&json!({"topic": "x"})));
    // Arbitrary state stays in the generated state; task keys never leak into it.
    assert_eq!(step.state.extra.get("color"), Some(&json!("blue")));
    assert!(!step.state.extra.contains_key("prompt"));
    assert!(!step.state.extra.contains_key("with"));
}

/// `params` is no longer a task option: on any step, with or without an
/// executable, it is ordinary step data.
#[test]
fn params_on_a_step_is_ordinary_step_data() {
    for step in [
        json!({"name": "review", "prompt": "@p.md", "params": {"topic": "x"}}),
        json!({"name": "check", "shell": "true", "params": {"topic": "x"}}),
        json!({"name": "body", "params": {"topic": "x"}}),
    ] {
        let dir = TempDir::new().unwrap();
        let source = if step.get("prompt").is_some() || step.get("shell").is_some() {
            make_task_source(&dir, json!([step]))
        } else {
            make_source(&dir, &[("sequence", json!([step]))], "Prompt")
        };
        let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path))
            .unwrap_or_else(|err| panic!("{step}: {err:?}"))
            .unwrap();
        let state = &plan.steps[0];
        assert_eq!(state.state.extra.get("params"), Some(&json!({"topic": "x"})), "{step}");
        if let Some(executable) = &state.executable {
            assert!(!executable.options.contains_key("params"), "{step}");
        }
    }
}

/// A prompt task's `with` shares every `with`'s shape errors, located at the
/// task in the file that authored it. `{}` is valid and equals no `with`.
#[test]
fn task_with_shape_errors_are_the_with_family_at_the_task() {
    let leg = |with: Value| json!({"name": "g", "group": {"name": "g", "tasks": [{"name": "leg", "prompt": "@p.md", "with": with}]}});
    let top = |with: Value| json!({"name": "review", "prompt": "@p.md", "with": with});
    for (label, step, variant, at) in [
        ("null", top(Value::Null), "NotMapping", "sequence[0].with"),
        ("number", top(json!(42)), "NotMapping", "sequence[0].with"),
        ("string", top(json!("plain")), "NotMapping", "sequence[0].with"),
        ("list", top(json!([{"x": 1}])), "NotMapping", "sequence[0].with"),
        ("whole mapping", top(json!("{{ payload }}")), "WholeMapping", "sequence[0].with"),
        ("dynamic key", top(json!({"{{ key }}": 1})), "DynamicKey", "sequence[0].with"),
        ("shell key", top(json!({"$(echo k)": 1})), "DynamicKey", "sequence[0].with"),
        ("group leg", leg(json!(7)), "NotMapping", "sequence[0].group.tasks[0].with"),
    ] {
        let dir = TempDir::new().unwrap();
        let source = make_task_source(&dir, json!([step]));
        let err = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
        let (got, source_path) = match &err {
            CompositionError::LifecycleWithNotMapping { source_path, .. } => ("NotMapping", source_path),
            CompositionError::LifecycleWithWholeMapping { source_path, .. } => ("WholeMapping", source_path),
            CompositionError::LifecycleWithDynamicKey { source_path, .. } => ("DynamicKey", source_path),
            other => panic!("{label}: expected a `with` shape error, got {other:?}"),
        };
        assert_eq!(got, variant, "{label}: {err}");
        assert_eq!(source_path, &source.resolved_path, "{label}");
        assert!(err.to_string().contains(&format!("`{at}")), "{label}: {err}");
    }

    let dir = TempDir::new().unwrap();
    let source = make_task_source(&dir, json!([top(json!({}))]));
    resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path))
        .expect("`with: {}` is valid");
}

// -- template rendering (Darkmatter expression engine) --------------------
//
// Phase 4 replaced the bespoke `{{key || default}}` placeholder renderer with
// the real expression engine, so these pin the engine's behavior over item
// fields rather than a private helper's.

fn render_template(template: &str, fields: serde_json::Map<String, serde_json::Value>) -> Value {
    let globals = serde_json::Map::new();
    let lookup = SourceExpressionLookup::new(&globals, crate::test_support::process_context(), std::path::Path::new("sequence.md")).with_item(&fields);
    render_interpolated(template, &lookup).unwrap()
}

#[test]
fn template_replaces_known_keys() {
    let mut fields = serde_json::Map::new();
    fields.insert("name".into(), json!("Foo"));
    fields.insert("site".into(), json!("https://example.com"));
    assert_eq!(
        render_template("{{name}} at {{site}}", fields),
        json!("Foo at https://example.com")
    );
}

#[test]
fn template_uses_fallback_for_missing_key() {
    assert_eq!(
        render_template("repo: {{repo || 'n/a'}}", serde_json::Map::new()),
        json!("repo: n/a")
    );
}

#[test]
fn template_uses_fallback_for_null_value() {
    let mut fields = serde_json::Map::new();
    fields.insert("repo".into(), Value::Null);
    assert_eq!(
        render_template("repo: {{ repo || 'none' }}", fields),
        json!("repo: none")
    );
}

/// A template that is exactly one span keeps its typed value — the bespoke
/// renderer it replaced could only ever produce a string.
#[test]
fn whole_span_template_preserves_type() {
    let mut fields = serde_json::Map::new();
    fields.insert("rank".into(), json!(5));
    assert_eq!(render_template("{{ rank }}", fields), json!(5));
}

/// Item fields shadow the invoking document's frontmatter, so an item's
/// `color` wins over a same-named global.
#[test]
fn item_fields_shadow_document_globals() {
    let mut globals = serde_json::Map::new();
    globals.insert("color".into(), json!("global-blue"));
    let mut item = serde_json::Map::new();
    item.insert("color".into(), json!("item-red"));

    let lookup = SourceExpressionLookup::new(&globals, crate::test_support::process_context(), std::path::Path::new("sequence.md")).with_item(&item);
    assert_eq!(
        render_interpolated("{{ color }}", &lookup).unwrap(),
        json!("item-red")
    );

    // Without an item, the global is still visible.
    let bare = SourceExpressionLookup::new(&globals, crate::test_support::process_context(), std::path::Path::new("sequence.md"));
    assert_eq!(
        render_interpolated("{{ color }}", &bare).unwrap(),
        json!("global-blue")
    );
}

// -- Sequence Plus: characterization + clean-break guardrails --------------
//
// These pin the deliberate removals of the Sequence Plus clean break: the
// retired root overlay names and the external `list:` shape, plus the refusal
// of a group `loop` until container loops run. A regression that reinstates
// a retired name or shape, or runs a group loop once, fails `just test`
// rather than passing silently.

mod clean_break {
    use super::*;

    fn two_step_plan() -> SequencePlan {
        scalar_plan(&["a", "b"])
    }

    /// Characterization guardrail (post-Sequence-Plus, Phase 3). The per-step
    /// overlay now emits exactly these five root keys; the retired
    /// `previous_state`/`next_state`/`step`/`total_steps`/`is_first`/`is_last`
    /// names moved inside each `step_state` as `index`/`count`/`is_first`/
    /// `is_last`, and `previous`/`next` carry full `step_state` objects.
    #[test]
    fn characterize_current_overlay_keys() {
        let plan = two_step_plan();
        let overrides = build_step_overlay(&plan, 0).as_set_overrides(None);
        let map = overrides.as_object().expect("overlay is a JSON object");

        assert_eq!(map.len(), 1);
        let seq = map["seq"].as_object().unwrap();
        for inner in ["index", "count", "is_first", "is_last", "id", "run_id", "previous", "next", "outputs"] {
            assert!(seq.contains_key(inner), "seq must carry `{inner}`");
        }
        for retired in ["state", "previous", "next", "sequence_id", "outputs"] {
            assert!(!map.contains_key(retired), "retired root {retired}");
        }
    }

    /// Clean break (RATIFIED 2026-07-12): the legacy overlay names
    /// `previous_state`, `next_state`, `step`, and `total_steps` are retired.
    /// `previous`/`next` carry full `step_state` objects and `index`/`count`
    /// move inside each state; no deprecation aliases are provided.
    #[test]
    fn legacy_overlay_names_removed() {
        let plan = two_step_plan();
        let overrides = build_step_overlay(&plan, 0).as_set_overrides(None);
        let map = overrides.as_object().expect("overlay is a JSON object");

        for retired in ["previous_state", "next_state", "step", "total_steps"] {
            assert!(
                !map.contains_key(retired),
                "retired overlay key `{retired}` must not be emitted",
            );
        }
        // The retired root booleans are also gone (they live inside `state`).
        assert!(!map.contains_key("is_first"));
        assert!(!map.contains_key("is_last"));
    }

    /// Clean break (RATIFIED 2026-07-12): the external-only `kind: sequence` +
    /// `list:` document form is retired. Every sequence YAML uses `sequence:`,
    /// whether invoked directly or referenced. A file carrying only `list:`
    /// must be rejected rather than silently accepted.
    #[test]
    fn external_list_shape_rejected() {
        let dir = TempDir::new().unwrap();
        let yaml_path = dir.path().join("legacy.yaml");
        fs::write(&yaml_path, "kind: sequence\nlist:\n  - name: one\n").unwrap();

        let source = make_source(&dir, &[("sequence", json!("legacy.yaml"))], "Prompt");
        let error = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceExternalWrongType { problem: ref msg, .. } if msg.contains("`sequence:`")
            ),
            "the rejection must name the replacement property, got: {error}",
        );
    }

    /// A valid group `loop` passes plan resolution: the group repeats.
    #[test]
    fn group_loop_is_accepted() {
        let dir = TempDir::new().unwrap();
        let source = make_task_source(
            &dir,
            json!([
                {
                    "name": "one",
                    "group": {
                        "loop": {"while": "true"},
                        "tasks": [{"name": "leg", "prompt": "x"}]
                    }
                }
            ]),
        );
        resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path))
            .expect("a group carrying a valid `loop` resolves");
    }
}

// -- Phase 4: source grammar ----------------------------------------------
//
// The suffix parser is span-aware: an `->` or `::` inside a quoted operator
// argument or a `{{ }}` interpolation segment is literal text belonging to the
// file reference, not a separator.

mod grammar_tests {
    use super::*;

    fn reference(raw: &str) -> super::super::grammar::SequenceReference {
        match classify_source(&json!(raw)).unwrap() {
            SequenceSourceSpec::Reference(reference) => reference,
            other => panic!("expected a reference for `{raw}`, got {other:?}"),
        }
    }

    #[test]
    fn plain_reference_has_no_suffix() {
        let parsed = reference("steps.yaml");
        assert_eq!(parsed.reference, "steps.yaml");
        assert_eq!(parsed.offset, None);
        assert_eq!(parsed.operator, None);
    }

    #[test]
    fn offset_is_parsed_and_reference_is_left_untouched() {
        let parsed = reference("things.yaml -> colors.data");
        assert_eq!(parsed.reference, "things.yaml");
        assert_eq!(parsed.offset.as_deref(), Some("colors.data"));
    }

    #[test]
    fn every_operator_form_parses() {
        assert_eq!(
            reference("t.yaml -> d::map(color, name)").operator,
            Some(SourceOperator::Map {
                from: "color".into(),
                to: "name".into()
            })
        );
        assert_eq!(
            reference("t.yaml::name(color)").operator,
            Some(SourceOperator::Name {
                from: "color".into()
            })
        );
        assert_eq!(
            reference("t.yaml::template(color + '-is-great')").operator,
            Some(SourceOperator::Template {
                expr: "color + '-is-great'".into()
            })
        );
    }

    /// Quoted arguments keep their delimiters: a `,` inside quotes is part of
    /// the argument, not an argument boundary.
    #[test]
    fn quoted_operator_arguments_survive() {
        assert_eq!(
            reference("t.yaml::map('a,b', name)").operator,
            Some(SourceOperator::Map {
                from: "a,b".into(),
                to: "name".into()
            })
        );
    }

    /// A `template` expression is one argument even when it contains commas —
    /// splitting it on commas would corrupt any nested function call.
    #[test]
    fn template_expression_keeps_interior_commas() {
        assert_eq!(
            reference("t.yaml::template(join(first, last))").operator,
            Some(SourceOperator::Template {
                expr: "join(first, last)".into()
            })
        );
    }

    /// The reference families that would break a naive splitter: `@` magic,
    /// `^` repository scope, `~`, `vault:`, spaces, and `{{ }}` interpolation.
    #[test]
    fn reference_families_are_preserved_verbatim() {
        for raw in [
            "@prompts/steps.yaml",
            "^lib/steps.yaml",
            "~/steps.yaml",
            "vault:notes/steps.yaml",
            "./my folder/steps.yaml",
            "steps@v2.yaml",
        ] {
            assert_eq!(reference(raw).reference, raw, "`{raw}` must survive intact");
        }
    }

    /// An interpolation segment may contain the suffix delimiters; they belong
    /// to the reference, not to the grammar.
    #[test]
    fn interpolation_segments_are_not_split() {
        let parsed = reference("{{ env.ROOT }}/steps.yaml -> data");
        assert_eq!(parsed.reference, "{{ env.ROOT }}/steps.yaml");
        assert_eq!(parsed.offset.as_deref(), Some("data"));
    }

    /// A `}}` inside a quoted string does not end a whole-value expression,
    /// so a nested type stays an expression source.
    #[test]
    fn a_quoted_closer_keeps_a_whole_value_expression() {
        let source: serde_json::Map<String, Value> =
            biscuit_file::serde_yaml_ng::from_str("sequence: \"{{ load_data(f, \\\"{a: {b: string}}\\\") }}\"").unwrap();
        assert_eq!(
            classify_source(&source["sequence"]).unwrap(),
            SequenceSourceSpec::Expression(r#"load_data(f, "{a: {b: string}}")"#.into())
        );
        // Prose apostrophes keep the first-`}}` spans, so this is two
        // expressions in a reference, as before.
        let prose = "{{ don't }} it's fine {{ x }} and more }}";
        assert_eq!(reference(prose).reference, prose);
    }

    /// An escaped quote inside an interpolation's string cannot end the
    /// interpolation early and expose its `::` or `->` as a separator.
    #[test]
    fn escaped_quotes_keep_separators_inside_the_interpolation() {
        let parsed = reference(r#"{{ env("a\"}}::b") }}/steps.yaml -> data"#);
        assert_eq!(parsed.reference, r#"{{ env("a\"}}::b") }}/steps.yaml"#);
        assert_eq!(parsed.offset.as_deref(), Some("data"));
        assert_eq!(parsed.operator, None);

        let parsed = reference(r#"{{ env("x\"}} -> y") }}/steps.yaml::name(color)"#);
        assert_eq!(parsed.reference, r#"{{ env("x\"}} -> y") }}/steps.yaml"#);
        assert_eq!(parsed.offset, None);
        assert_eq!(parsed.operator, Some(SourceOperator::Name { from: "color".into() }));
    }

    /// An operator whose first `(` sits inside an interpolation is a typed
    /// error, never an arithmetic overflow.
    #[test]
    fn an_operator_paren_inside_an_interpolation_is_a_typed_error() {
        assert!(classify_source(&json!("t.yaml::{{ f( }})")).is_err());
    }

    #[test]
    fn whole_value_spans_classify_as_dynamic_sources() {
        assert!(matches!(
            classify_source(&json!("{{ ctx.dirty_files }}")).unwrap(),
            SequenceSourceSpec::Expression(ref e) if e == "ctx.dirty_files"
        ));
        assert!(matches!(
            classify_source(&json!("$(ls -la)")).unwrap(),
            SequenceSourceSpec::Shell(ref c) if c == "ls -la"
        ));
    }

    /// A frontmatter shell suffix never reads as a reference operator on a
    /// sequence source.
    #[test]
    fn a_shell_source_with_a_suffix_is_refused_by_name() {
        for value in ["$(ls -la)::ok", "$(ls -la)::result", "$(ls -la)::timeout:5"] {
            let error = classify_source(&json!(value)).unwrap_err().to_string();
            assert!(error.contains("takes no suffix"), "{value}: {error}");
        }
    }

    /// Two adjacent spans are not a *whole-value* span, so the value stays a
    /// file reference rather than becoming an expression source.
    #[test]
    fn adjacent_spans_are_not_a_whole_value_expression() {
        assert!(matches!(
            classify_source(&json!("{{a}}{{b}}.yaml")).unwrap(),
            SequenceSourceSpec::Reference(_)
        ));
    }

    #[test]
    fn typed_arrays_classify_as_inline() {
        assert!(matches!(
            classify_source(&json!(["a", "b"])).unwrap(),
            SequenceSourceSpec::Inline(ref items) if items.len() == 2
        ));
    }

    #[test]
    fn non_list_non_string_values_are_rejected() {
        let error = classify_source(&json!(42)).unwrap_err();
        assert!(matches!(error, CompositionError::SequenceSourceShape { actual_type: "number", .. }), "got: {error}");
    }

    // -- negative suffix syntax --------------------------------------------

    #[test]
    fn more_than_one_operator_is_rejected() {
        let error = classify_source(&json!("t.yaml::name(a)::name(b)")).unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceSourceSyntax { ref problem, .. }
                    if problem.to_string().contains("only one operator")
            ),
            "got: {error}"
        );
    }

    #[test]
    fn trailing_text_after_an_operator_is_rejected() {
        let error = classify_source(&json!("t.yaml::name(a) leftover")).unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceSourceSyntax { ref problem, .. }
                    if problem.to_string().contains("trailing text")
            ),
            "got: {error}"
        );
    }

    #[test]
    fn an_empty_offset_is_rejected() {
        let error = classify_source(&json!("t.yaml ->")).unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceSourceSyntax { .. }),
            "got: {error}"
        );
    }

    #[test]
    fn an_unclosed_operator_is_rejected() {
        let error = classify_source(&json!("t.yaml::name(a")).unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceSourceSyntax { ref problem, .. }
                    if problem.to_string().contains("closing")
            ),
            "got: {error}"
        );
    }

    #[test]
    fn an_unknown_operator_is_rejected() {
        let error = classify_source(&json!("t.yaml::shuffle(a)")).unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceUnknownOperator { operator: ref v, .. } if v == "shuffle"),
            "got: {error}"
        );
    }

    #[test]
    fn operator_arity_is_enforced() {
        for (raw, operator, expected, found) in [
            ("t.yaml::map(a)", "map", 2usize, 1usize),
            ("t.yaml::map(a, b, c)", "map", 2, 3),
            ("t.yaml::name(a, b)", "name", 1, 2),
        ] {
            let error = classify_source(&json!(raw)).unwrap_err();
            assert!(
                matches!(
                    error,
                    CompositionError::SequenceOperatorArity {
                        operator: ref o, expected: e, found: f,
                        ..
                    } if o == operator && e == expected && f == found
                ),
                "`{raw}` got: {error}"
            );
        }
    }
}

// -- Phase 4: format coverage, offsets, operators, strictness -------------

mod source_resolution {
    use super::*;

    /// Resolve a plan from a data file written into a temp dir, referenced by
    /// the given `sequence:` source string.
    fn plan_from(file: &str, contents: &str, sequence: &str) -> Result<SequencePlan, CompositionError> {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(file), contents).unwrap();
        let source = make_source(&dir, &[("sequence", json!(sequence))], "Prompt");
        resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).map(|plan| plan.expect("sequence key present"))
    }

    fn names(plan: &SequencePlan) -> Vec<String> {
        plan.steps.iter().map(|s| s.name.clone()).collect()
    }

    // -- every supported format reaches the same normalized plan -----------

    #[test]
    fn yaml_json_and_json5_offsets_produce_equivalent_plans() {
        let yaml = plan_from(
            "d.yaml",
            "description: x\ndata:\n  - blue\n  - green\n",
            "d.yaml -> data",
        )
        .unwrap();
        let json = plan_from(
            "d.json",
            r#"{"description": "x", "data": ["blue", "green"]}"#,
            "d.json -> data",
        )
        .unwrap();
        let json5 = plan_from(
            "d.json5",
            "{ description: 'x', data: ['blue', 'green'] } ",
            "d.json5 -> data",
        )
        .unwrap();

        for plan in [&yaml, &json, &json5] {
            assert_eq!(names(plan), vec!["blue", "green"]);
            // Reached through an offset, so this is foreign data.
            assert!(matches!(plan.source, SequenceSource::DataFile { .. }));
        }
    }

    #[test]
    fn jsonl_and_ndjson_load_from_their_root() {
        for (file, sequence) in [("d.jsonl", "d.jsonl"), ("d.ndjson", "d.ndjson")] {
            let plan = plan_from(
                file,
                "{\"name\": \"one\"}\n\n{\"name\": \"two\"}\n",
                sequence,
            )
            .unwrap();
            assert_eq!(names(&plan), vec!["one", "two"], "for {file}");
        }
    }

    /// JSONL/NDJSON roots are always the list, so an offset has nothing to
    /// select and must be a typed error rather than a lookup miss.
    #[test]
    fn offsets_are_rejected_for_line_delimited_files() {
        for (file, sequence, label) in [
            ("d.jsonl", "d.jsonl -> data", "JSONL"),
            ("d.ndjson", "d.ndjson -> data", "NDJSON"),
        ] {
            let error = plan_from(file, "{\"name\": \"one\"}\n", sequence).unwrap_err();
            assert!(
                matches!(
                    error,
                    CompositionError::SequenceOffsetUnsupported { ref format, .. }
                        if format == label
                ),
                "for {file} got: {error}"
            );
        }
    }

    #[test]
    fn malformed_jsonl_names_the_offending_line() {
        let error = plan_from("d.jsonl", "{\"name\": \"ok\"}\nnot json\n", "d.jsonl").unwrap_err();
        assert!(
            error.to_string().contains("line 2"),
            "the parse failure must name the line: {error}"
        );
    }

    // -- offsets ----------------------------------------------------------

    #[test]
    fn deep_dot_paths_traverse_nested_structures() {
        let plan = plan_from(
            "t.yaml",
            "colors:\n  data:\n    - color: blue\n    - color: green\n",
            "t.yaml -> colors.data",
        )
        .unwrap();
        // Nameless foreign objects take their one-based ordinal.
        assert_eq!(names(&plan), vec!["1", "2"]);
    }

    #[test]
    fn a_missing_offset_path_reports_where_it_failed() {
        let error = plan_from("t.yaml", "colors:\n  data: [1]\n", "t.yaml -> colors.missing")
            .unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceOffsetMissing { ref path, ref failed_at, .. }
                    if path == "colors.missing" && failed_at == "colors.missing"
            ),
            "got: {error}"
        );
    }

    #[test]
    fn an_offset_to_a_non_list_reports_the_observed_type() {
        let error =
            plan_from("t.yaml", "colors:\n  data: hello\n", "t.yaml -> colors.data").unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceOffsetNotAList { ref path, ref found, .. }
                    if path == "colors.data" && found == "string"
            ),
            "got: {error}"
        );
    }

    // -- operators --------------------------------------------------------

    const NESTED: &str = "colors:\n  data:\n    - color: blue\n    - color: green\n";

    #[test]
    fn map_renames_the_key_and_removes_the_original() {
        let plan = plan_from("t.yaml", NESTED, "t.yaml -> colors.data::map(color, name)").unwrap();
        assert_eq!(names(&plan), vec!["blue", "green"]);
        assert!(
            !plan.steps[0].state.extra.contains_key("color"),
            "map removes the source key: {:?}",
            plan.steps[0].state.extra
        );
    }

    #[test]
    fn name_copies_the_value_and_retains_the_original() {
        let plan = plan_from("t.yaml", NESTED, "t.yaml -> colors.data::name(color)").unwrap();
        assert_eq!(names(&plan), vec!["blue", "green"]);
        assert_eq!(
            plan.steps[0].state.extra.get("color"),
            Some(&json!("blue")),
            "name retains the source key"
        );
    }

    #[test]
    fn template_computes_a_name_from_item_fields() {
        let plan = plan_from(
            "t.yaml",
            NESTED,
            "t.yaml -> colors.data::template(color + '-is-great')",
        )
        .unwrap();
        assert_eq!(names(&plan), vec!["blue-is-great", "green-is-great"]);
    }

    #[test]
    fn operator_failures_name_the_item_index() {
        let missing = plan_from(
            "t.yaml",
            "data:\n  - color: blue\n  - shade: green\n",
            "t.yaml -> data::name(color)",
        )
        .unwrap_err();
        assert!(
            matches!(
                missing,
                CompositionError::SequenceOperatorMissingField { index: 1, ref field, .. }
                    if field == "color"
            ),
            "got: {missing}"
        );

        let scalar = plan_from(
            "t.yaml",
            "data:\n  - color: blue\n  - just-a-string\n",
            "t.yaml -> data::name(color)",
        )
        .unwrap_err();
        assert!(
            matches!(
                scalar,
                CompositionError::SequenceOperatorItemNotObject { index: 1, .. }
            ),
            "got: {scalar}"
        );
    }

    /// A `template` that resolves to nothing is an error: a name must be a
    /// non-empty string, and a silently-blank name would produce an unusable id.
    #[test]
    fn an_empty_template_name_is_rejected() {
        let error = plan_from(
            "t.yaml",
            "data:\n  - color: ''\n",
            "t.yaml -> data::template(color)",
        )
        .unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceOperatorEmptyName { index: 0, .. }),
            "got: {error}"
        );
    }

    // -- strictness split by provenance -----------------------------------

    /// Foreign data coerces number and boolean scalars into string names; the
    /// same list authored inline stays strict and is rejected.
    #[test]
    fn foreign_scalars_coerce_but_inline_scalars_do_not() {
        let lenient = plan_from("d.json", "[1, 2, true]", "d.json").unwrap();
        assert_eq!(names(&lenient), vec!["1", "2", "true"]);

        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &[("sequence", json!([1, 2]))], "Prompt");
        let error = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceInvalid { .. }),
            "an authored numeric step is a typo, got: {error}"
        );
    }

    /// A formal `sequence:` document is authored *for* sequences, so it keeps
    /// the strict contract even though it arrives from a file.
    #[test]
    fn formal_documents_stay_strict() {
        let error = plan_from("s.yaml", "sequence:\n  - color: red\n", "s.yaml").unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceStepNameMissing { index: 0, .. }),
            "got: {error}"
        );
    }

    /// Reading the same formal document through an offset makes it data, and
    /// the missing `name` becomes an ordinal instead of an error.
    #[test]
    fn an_offset_turns_a_formal_document_into_data() {
        let plan = plan_from(
            "s.yaml",
            "sequence:\n  - color: red\n  - color: blue\n",
            "s.yaml -> sequence",
        )
        .unwrap();
        assert_eq!(names(&plan), vec!["1", "2"]);
        assert!(matches!(plan.source, SequenceSource::DataFile { .. }));
    }

    /// `null` is a typed error under *both* contracts: leniency coerces a
    /// value that is something, it does not invent one.
    #[test]
    fn null_items_are_rejected_even_leniently() {
        let error = plan_from("d.json", "[\"ok\", null]", "d.json").unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceNullItem { index: 1, .. }),
            "got: {error}"
        );
    }

    /// Generated names still dasherize into ids exactly as authored names do.
    #[test]
    fn generated_ordinal_names_still_produce_ids() {
        let plan = plan_from("d.json", "[{\"a\": 1}, {\"a\": 2}]", "d.json").unwrap();
        assert_eq!(
            plan.steps.iter().map(|s| s.state.id.clone()).collect::<Vec<_>>(),
            vec!["1", "2"]
        );
    }

    // -- the retired `list:` shape ----------------------------------------

    #[test]
    fn a_root_that_is_neither_a_list_nor_a_sequence_is_rejected() {
        let error = plan_from("d.yaml", "description: nothing here\n", "d.yaml").unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceExternalWrongType { .. }),
            "got: {error}"
        );
    }
}

// -- Phase 4: dynamic sources, list formats, empty-list behavior ----------

mod dynamic_sources {
    use super::*;

    fn plan_from_frontmatter(
        frontmatter: &[(&str, serde_json::Value)],
    ) -> Result<SequencePlan, CompositionError> {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, frontmatter, "Prompt");
        resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).map(|plan| plan.expect("sequence key present"))
    }

    fn names(plan: &SequencePlan) -> Vec<String> {
        plan.steps.iter().map(|s| s.name.clone()).collect()
    }

    /// A whole-value expression yielding a typed array is already a list of
    /// entries — it must bypass `ListFormat` entirely, so an entry containing a
    /// comma stays one entry rather than being re-split as CSV.
    #[test]
    fn typed_expression_arrays_bypass_list_classification() {
        let plan = plan_from_frontmatter(&[
            ("items", json!(["a,b", "c"])),
            ("sequence", json!("{{ items }}")),
        ])
        .unwrap();
        assert_eq!(names(&plan), vec!["a,b", "c"]);
        assert!(matches!(plan.source, SequenceSource::Expression));
    }

    /// An expression yielding a *string* is classified — this is what makes the
    /// CSV-by-default `ctx.*` list variables work without asking the author to
    /// convert them first.
    #[test]
    fn every_list_format_is_accepted_from_a_string_expression() {
        for (label, text) in [
            ("csv", "a, b, c"),
            ("tsv", "a\tb\tc"),
            ("space", "a b c"),
            ("lines", "a\nb\nc"),
            ("crlf lines", "a\r\nb\r\nc"),
            ("markdown unordered", "- a\n- b\n- c"),
            ("markdown ordered", "1. a\n2. b\n3. c"),
        ] {
            let plan = plan_from_frontmatter(&[
                ("raw", json!(text)),
                ("sequence", json!("{{ raw }}")),
            ])
            .unwrap();
            assert_eq!(names(&plan), vec!["a", "b", "c"], "for {label}");
        }
    }

    /// A quoted delimiter inside a CSV entry is literal, not a boundary.
    #[test]
    fn quoted_csv_delimiters_survive_classification() {
        let plan = plan_from_frontmatter(&[
            ("raw", json!("\"a,b\", c")),
            ("sequence", json!("{{ raw }}")),
        ])
        .unwrap();
        assert_eq!(names(&plan), vec!["a,b", "c"]);
    }

    /// A single scalar is a one-item list, not an error.
    #[test]
    fn a_scalar_expression_result_is_a_single_step() {
        let plan =
            plan_from_frontmatter(&[("raw", json!("solo")), ("sequence", json!("{{ raw }}"))])
                .unwrap();
        assert_eq!(names(&plan), vec!["solo"]);
    }

    /// Expression sources are foreign data, so numeric entries coerce.
    #[test]
    fn expression_sources_normalize_leniently() {
        let plan = plan_from_frontmatter(&[
            ("items", json!([1, 2])),
            ("sequence", json!("{{ items }}")),
        ])
        .unwrap();
        assert_eq!(names(&plan), vec!["1", "2"]);
    }

    /// An expression source reads a stored literal token as the text it
    /// holds; the text itself is data, so its `{{ … }}` names a step verbatim.
    #[test]
    fn an_expression_source_reads_a_stored_token_as_its_text() {
        let token = darkmatter::markdown::literal_token::encode("a, see {{ x }}");
        let plan =
            plan_from_frontmatter(&[("raw", json!(token)), ("sequence", json!("{{ raw }}"))])
                .unwrap();
        assert_eq!(names(&plan), vec!["a", "see {{ x }}"]);
    }

    /// A `sequence:` value that is a stored token is refused: read as
    /// `{{ … }}` it would be an expression, and decoded it would be data
    /// choosing the steps.
    #[test]
    fn a_stored_token_is_not_a_sequence_source() {
        for raw in [
            darkmatter::markdown::literal_token::encode("{{ items }}"),
            darkmatter::markdown::literal_token::encode("./steps.yaml"),
        ] {
            let error = classify_source(&json!(raw)).unwrap_err();
            assert!(matches!(error, CompositionError::SequenceInvalid { .. }), "{error}");
        }
    }

    /// An evaluation failure keeps Darkmatter's typed error as the cause, so a
    /// library caller can tell an unknown function from a parse failure.
    #[test]
    fn a_failing_evaluation_keeps_the_typed_darkmatter_cause() {
        use crate::composition::SequenceExpressionCause;
        use darkmatter::markdown::compose::expression::ExpressionError;

        let error = plan_from_frontmatter(&[("sequence", json!("{{ no_such_fn() }}"))]).unwrap_err();
        let CompositionError::SequenceExpressionFailed { source, .. } = &error else {
            panic!("expected SequenceExpressionFailed, got {error:?}");
        };
        assert!(
            matches!(source, SequenceExpressionCause::Evaluate(cause)
                if matches!(cause.as_ref(), ExpressionError::UnknownFunction { .. })),
            "{source:?}"
        );
        let chained = std::error::Error::source(&error)
            .and_then(|cause| cause.downcast_ref::<SequenceExpressionCause>());
        assert!(chained.is_some(), "reachable through Error::source");
    }

    #[test]
    fn a_failing_expression_is_a_typed_error() {
        let error = plan_from_frontmatter(&[("sequence", json!("{{ nope( }}"))]).unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceExpressionFailed { .. }),
            "got: {error}"
        );
    }

    // -- empty static vs empty dynamic ------------------------------------

    /// Both authored and dynamic empty sequences are valid no-ops.
    #[test]
    fn empty_static_and_dynamic_are_no_ops() {
        assert!(plan_from_frontmatter(&[("sequence", json!([]))]).unwrap().steps.is_empty());

        for (label, frontmatter) in [
            (
                "empty typed array",
                vec![("items", json!([])), ("sequence", json!("{{ items }}"))],
            ),
            (
                "empty string",
                vec![("raw", json!("")), ("sequence", json!("{{ raw }}"))],
            ),
            (
                "whitespace-only string",
                vec![("raw", json!("  \n ")), ("sequence", json!("{{ raw }}"))],
            ),
            (
                "null result",
                vec![("sequence", json!("{{ missing_key }}"))],
            ),
        ] {
            let plan = plan_from_frontmatter(&frontmatter).unwrap();
            assert!(
                plan.steps.is_empty(),
                "{label} must resolve to zero steps, got {:?}",
                names(&plan)
            );
        }
    }

    /// An empty *data file* is dynamic too — its emptiness is a runtime fact,
    /// not an authoring mistake.
    #[test]
    fn an_empty_data_file_resolves_to_zero_steps() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("d.json"), "[]").unwrap();
        let source = make_source(&dir, &[("sequence", json!("d.json"))], "Prompt");
        let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
        assert!(plan.steps.is_empty());
    }

    /// Formal sequence documents share the empty-list contract.
    #[test]
    fn an_empty_formal_sequence_document_is_a_no_op() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("s.yaml"), "sequence: []\n").unwrap();
        let source = make_source(&dir, &[("sequence", json!("s.yaml"))], "Prompt");
        let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap();
        assert!(plan.steps.is_empty());
    }

    // -- shell sources ----------------------------------------------------

    /// Without an approval-capable runner a `$( … )` source is a typed error,
    /// never a silent unapproved execution.
    #[test]
    fn shell_sources_require_a_runner() {
        let error = plan_from_frontmatter(&[("sequence", json!("$(ls)"))]).unwrap_err();
        assert!(
            matches!(error, CompositionError::SequenceShellFailed { ref command, .. } if command == "ls"),
            "got: {error}"
        );
    }

    /// With a runner, the command's stdout is classified like any other
    /// textual list and normalized leniently.
    #[test]
    fn shell_output_is_classified_as_a_list() {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &[("sequence", json!("$(echo one two)"))], "Prompt");

        let runner = |command: &str, _: &Path| {
            assert_eq!(command, "echo one two");
            Ok("one\ntwo\n".to_string())
        };
        let plan = resolve_sequence_plan_with(
            &source,
            SequenceSourceOptions::new(crate::test_support::process_context()).with_shell_runner(&runner),
        )
        .unwrap()
        .unwrap();

        assert_eq!(names(&plan), vec!["one", "two"]);
        assert!(matches!(plan.source, SequenceSource::Shell));
        assert!(plan.steps.iter().all(|step| step.executable.is_none()));
    }

    #[test]
    fn an_empty_shell_result_is_a_valid_zero_row_plan() {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &[("sequence", json!("$(emit)"))], "Review.");
        let runner = |command: &str, _: &Path| {
            assert_eq!(command, "emit");
            Ok(" \n".to_string())
        };
        let context = crate::test_support::context_for(&source.resolved_path);
        let plan = resolve_sequence_plan_with(&source, SequenceSourceOptions::new(&context).with_shell_runner(&runner))
            .unwrap().unwrap();
        assert!(plan.steps.is_empty());
        assert!(matches!(plan.source, SequenceSource::Shell));
    }

    /// A runner failure propagates as the typed shell error rather than being
    /// swallowed into an empty sequence.
    #[test]
    fn a_failing_shell_runner_propagates() {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &[("sequence", json!("$(false)"))], "Prompt");
        let runner = |command: &str, _: &Path| {
            Err(CompositionError::SequenceShellFailed {
                command: command.to_string(),
                source: crate::composition::error::SequenceShellCause::Exited {
                    status: "exit status: 1".to_string(),
                    stderr: "boom".to_string(),
                },
                site: Box::new(crate::composition::SequenceSite::unlocated()),
            })
        };
        let error = resolve_sequence_plan_with(
            &source,
            SequenceSourceOptions::new(crate::test_support::process_context()).with_shell_runner(&runner),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                CompositionError::SequenceShellFailed {
                    source: crate::composition::error::SequenceShellCause::Exited { .. },
                    ..
                }
            ),
            "got: {error}"
        );
    }
}

// -- Phase 4: formal `template` + `$state` on step state -----------------

mod formal_documents {
    use super::*;

    fn plan_from(contents: &str) -> Result<SequencePlan, CompositionError> {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("s.yaml"), contents).unwrap();
        let source = make_source(&dir, &[("sequence", json!("s.yaml"))], "Prompt");
        resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).map(|plan| plan.expect("sequence key present"))
    }

    /// Template values land before generated fields, so a templated key is
    /// ordinary authored state by the time ids and positions are made — and it
    /// can be validated by `$state` alongside the authored keys.
    #[test]
    fn templates_apply_before_generated_fields_and_satisfy_the_state_declaration() {
        let plan = plan_from(
            r#"kind: sequence
sequence:
  - name: blue
    color: blue
    rank: 5
  - name: red
    color: red
    rank: 3
template:
  desc: "{{ color }}({{ rank }})"
$state:
  color: string(required)
  rank: number(required)
  desc: string(required)
"#,
        )
        .unwrap();

        assert_eq!(plan.steps[0].state.extra["desc"], json!("blue(5)"));
        assert_eq!(plan.steps[1].state.extra["desc"], json!("red(3)"));
        // Generated fields are present and were not displaced by the template.
        assert_eq!(plan.steps[0].state.index, 1);
        assert_eq!(plan.steps[0].state.count, 2);
        assert_eq!(plan.steps[0].state.id, "blue");
    }

    /// An item that already defines a templated key keeps its own value.
    #[test]
    fn an_item_value_wins_over_the_template() {
        let plan = plan_from(
            r#"sequence:
  - name: one
    desc: authored
  - name: two
template:
  desc: "generated-{{ name }}"
"#,
        )
        .unwrap();
        assert_eq!(plan.steps[0].state.extra["desc"], json!("authored"));
        assert_eq!(plan.steps[1].state.extra["desc"], json!("generated-two"));
    }

    /// A `$state` violation names the step index, its generated id, and the
    /// failing property.
    #[test]
    fn a_state_violation_reports_the_step_and_property() {
        let error = plan_from(
            r#"kind: sequence
sequence:
  - name: blue
    color: blue
  - name: red
$state:
  color: string(required)
"#,
        )
        .unwrap_err();

        let state = crate::test_support::list_failure(&error, darkmatter::markdown::lists::ListErrorCode::State);
        assert_eq!((state.row(), state.id(), state.key()), (Some(2), Some("red"), Some("color")), "got: {error}");
    }

    /// A field missing inside a state value is located by the value's
    /// instance pointer; the message names the field.
    #[test]
    fn a_nested_missing_field_reports_its_instance_path() {
        let error = plan_from(
            r#"kind: sequence
sequence:
  - name: blue
    config: {}
$state:
  config: "{ shade: string(required) }"
"#,
        )
        .unwrap_err();

        let state = crate::test_support::list_failure(&error, darkmatter::markdown::lists::ListErrorCode::State);
        assert_eq!((state.row(), state.property()), (Some(1), "/sequence/0/config"));
        assert!(state.message().contains("shade"), "{}", state.message());
    }

    /// `$state` judges the *state* portion only: executable and task keys
    /// are not state and must not be validated as such.
    #[test]
    fn executable_keys_are_excluded_from_state_validation() {
        let plan = plan_from(
            r#"kind: sequence
sequence:
  - name: one
    color: blue
    shell: just test
$state:
  color: string(required)
"#,
        )
        .unwrap();

        assert!(plan.steps[0].executable.is_some());
        assert!(!plan.steps[0].state.extra.contains_key("shell"));
    }
}

mod container_grammar {
    use super::*;

    #[test]
    fn nested_sequence_and_removed_task_keys() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("sequence.md");
        for key in ["setup", "teardown", "execution", "fail_fast"] {
            for value in [Value::Null, json!(false), json!("serial"), json!([])] {
                let mut item = json!({"name": "work", "shell": "echo untouched"});
                item[key] = value;
                let error = normalize::normalize_plan(&[item], SequenceSource::Inline, &path, true).unwrap_err();
                assert!(matches!(error, CompositionError::RemovedGrammar { .. }), "{key}: {error}");
            }
        }
        let plan = normalize::normalize_plan(&[json!({"name": "nested", "sequence": [], "cancelled": []})], SequenceSource::Inline, &path, true).unwrap();
        assert_eq!(plan.steps[0].executable.as_ref().unwrap().field.key(), "sequence");
        assert!(plan.steps[0].state.extra.is_empty());
    }

    /// The well-formed spelling of every action `cancelled` forbids.
    fn forbidden_in_cancelled() -> [(&'static str, Value); 8] {
        [
            ("retry", json!({"retry": 2})),
            ("resume", json!({"resume": "continue"})),
            ("proxy", json!({"proxy": "@prompts/next.md"})),
            ("prep", json!({"prep": "@prompts/next.md"})),
            ("skip", json!({"skip": null})),
            ("error", json!({"error": "stopped"})),
            ("break", json!({"break": "done"})),
            ("defer", json!({"defer": "5m"})),
        ]
    }

    #[derive(Clone, Copy)]
    enum Container {
        Sequence,
        Group,
    }

    /// One sequence item whose containers nest in `chain` order, outermost
    /// first; the innermost owns `cancelled`.
    fn nested_item(chain: &[Container], cancelled: Value) -> Value {
        let (innermost, outer) = chain.split_last().expect("at least one container");
        let depth = chain.len();
        let wrap = |container: Container, level: usize, child: Option<Value>, cancelled: Option<Value>| {
            let name = format!("level-{level}");
            let children = json!([child.unwrap_or_else(|| json!({"name": "leaf", "sequence": []}))]);
            let mut body = match container {
                Container::Sequence => json!({"name": name, "sequence": children}),
                Container::Group => json!({"name": name, "group": {"name": format!("group-{level}"), "tasks": children}}),
            };
            if let Some(cancelled) = cancelled {
                match container {
                    Container::Sequence => body["cancelled"] = cancelled,
                    Container::Group => body["group"]["cancelled"] = cancelled,
                }
            }
            body
        };
        outer.iter().enumerate().rev().fold(wrap(*innermost, depth, None, Some(cancelled)), |child, (index, container)| {
            wrap(*container, index + 1, Some(child), None)
        })
    }

    /// Every forbidden verb in the innermost `cancelled` of `chain` fails plan
    /// normalization, which runs before the root `initialize` and every task;
    /// `[stop]` and a permitted action are accepted at the same site.
    fn assert_innermost_cancelled_checked(chain: &[Container]) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("sequence.md");
        for (verb, action) in forbidden_in_cancelled() {
            let item = nested_item(chain, json!([action]));
            let error = normalize::normalize_plan(&[item], SequenceSource::Inline, &path, true)
                .expect_err(verb);
            let message = error.to_string();
            assert!(message.contains("cancelled") && message.contains(&format!("`{verb}`")), "{verb}: {message}");
        }
        for permitted in [json!(["stop"]), json!([{"warn": "x"}])] {
            let item = nested_item(chain, permitted.clone());
            normalize::normalize_plan(&[item], SequenceSource::Inline, &path, true)
                .unwrap_or_else(|error| panic!("{permitted}: {error}"));
        }
    }

    /// The shipped schema types `cancelled` on the first two container
    /// levels; the parser judges the `cancelled` stack of a container at the
    /// third level and below.
    macro_rules! deep_cancelled_is_checked {
        ($($name:ident: [$($container:ident),+];)+) => {$(
            #[test]
            fn $name() {
                assert_innermost_cancelled_checked(&[$(Container::$container),+]);
            }
        )+};
    }

    deep_cancelled_is_checked! {
        deep_cancelled_seq_seq_seq: [Sequence, Sequence, Sequence];
        deep_cancelled_seq_seq_group: [Sequence, Sequence, Group];
        deep_cancelled_seq_group_seq: [Sequence, Group, Sequence];
        deep_cancelled_seq_group_group: [Sequence, Group, Group];
        deep_cancelled_group_seq_seq: [Group, Sequence, Sequence];
        deep_cancelled_group_seq_group: [Group, Sequence, Group];
        deep_cancelled_group_group_seq: [Group, Group, Sequence];
        deep_cancelled_group_group_group: [Group, Group, Group];
        deep_cancelled_fourth_level_seq: [Sequence, Sequence, Sequence, Sequence];
        deep_cancelled_fourth_level_mixed: [Group, Sequence, Group, Sequence];
    }

    #[test]
    fn sequence_task_shape_matrix_and_exclusivity() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("sequence.md");
        for (value, valid) in [(json!([]), true), (json!("@steps.yaml -> items::name(label)"), true), (Value::Null, false), (json!(123), false), (json!([{"name":"ok", "shell":"ok"}, 123]), false), (json!([123]), false)] {
            let result = normalize::normalize_plan(&[json!({"name":"nested", "sequence":value})], SequenceSource::Inline, &path, true);
            assert_eq!(result.is_ok(), valid, "{value}: {result:?}");
        }
        for executable in ["prompt", "shell", "side_effect", "group", "task"] {
            let mut item = json!({"name":"nested", "sequence":[]});
            item[executable] = json!("original input");
            assert!(matches!(normalize::normalize_plan(&[item], SequenceSource::Inline, &path, true), Err(CompositionError::SequenceExclusiveExecutable {..})));
        }
        for key in ["id", "index", "count", "is_first", "is_last", "previous", "next", "outputs", "run_id"] {
            let mut item = json!({"name":"work", "shell":"echo untouched"});
            item[key] = json!("authored reserved value");
            assert!(matches!(normalize::normalize_plan(&[item], SequenceSource::Inline, &path, true), Err(CompositionError::SequenceReservedStateKey {..})), "{key}");
        }
        for event in ["initialize", "start", "success", "failure", "blocked", "cancelled", "finalize"] {
            let mut item = json!({"name":"work", "shell":"echo untouched"});
            item[event] = json!([]);
            assert!(matches!(normalize::normalize_plan(&[item], SequenceSource::Inline, &path, true), Err(CompositionError::RemovedGrammar {..})));
        }
    }
}

mod container_yaml_matrix {
    use super::*;

    #[test]
    fn shipped_sequence_corpus_uses_normal_resolution_path() {
        let dir = TempDir::new().unwrap();
        for (name, text) in [
            ("local-runners.yaml", include_str!("../../../../docs/local-runners.yaml")),
            ("providers.yaml", include_str!("../../../../docs/providers.yaml")),
        ] {
            let path = dir.path().join(name);
            fs::write(&path, text).unwrap();
            let source = make_source(&dir, &[("sequence", json!(name))], "Corpus body");
            let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&path)).unwrap().unwrap();
            assert!(!plan.steps.is_empty(), "{name}");
            assert!(plan.steps.iter().all(|step| !step.name.is_empty()));
            crate::composition::lifecycle::bindings::reject_removed_sequence_reads(
                &source.resolved_path,
                crate::composition::lifecycle::bindings::AuthoredDocument {
                    frontmatter: &crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter()),
                    body: source.markdown.content(), body_line_offset: 0,
                }, None, None,
            ).unwrap();
        }
    }

    #[test]
    fn markdown_and_sequence_yaml_fields_matrix() {
        let dir = TempDir::new().unwrap();
        // Each case edits one field of a valid document. Task and lifecycle
        // options belong to YAML. Markdown shares the name and root checks.
        let executable_edits = [
            ("control", "sequence: []", "sequence: []", true),
            ("sequence absent", ", sequence: []", "", true),
            ("sequence null", "sequence: []", "sequence: null", false),
            ("sequence wrong type", "sequence: []", "sequence: 123", false),
            ("sequence bad element", "sequence: []", "sequence: [{name: good, shell: echo}, 123]", false),
            ("sequence all bad", "sequence: []", "sequence: [123]", false),
            ("sequence duplicate", "sequence: []", "sequence: [], sequence: []", false),
            ("sequence invalid", "sequence: []", "sequence: [", false),
            ("cancelled empty", "sequence: []", "sequence: [], cancelled: []", true),
            ("cancelled null", "sequence: []", "sequence: [], cancelled: null", false),
            ("cancelled wrong type", "sequence: []", "sequence: [], cancelled: 123", false),
            ("cancelled bad element", "sequence: []", "sequence: [], cancelled: [{warn: good}, 123]", false),
            ("cancelled all bad", "sequence: []", "sequence: [], cancelled: [123]", false),
            ("cancelled duplicate", "sequence: []", "sequence: [], cancelled: [], cancelled: []", false),
            ("cancelled invalid", "sequence: []", "sequence: [], cancelled: [", false),
            ("setup null regression", "sequence: []", "sequence: [], setup: null", false),
        ];
        let name_edits = [
            ("name absent", "name: nested", "color: red", false),
            ("name empty", "name: nested", "name: ''", false),
            ("name null", "name: nested", "name: null", false),
            ("name wrong type", "name: nested", "name: 123", false),
            ("name duplicate", "name: nested", "name: nested, name: again", false),
            ("name invalid", "name: nested", "name: [", false),
        ];
        for markdown in [true, false] {
            let control = if markdown {
                "sequence: [{name: nested}]\n"
            } else {
                "sequence: [{name: nested, sequence: []}]\n"
            };
            let path = dir.path().join(if markdown {"sequence.md"} else {"sequence.yaml"});
            let context = crate::test_support::context_for(&path);
            let route_edits: &[_] = if markdown {
                &[
                    ("control", "name: nested", "name: nested", true),
                    ("executable null", "name: nested", "name: nested, sequence: null", false),
                ]
            } else {
                &executable_edits
            };
            let mut cases: Vec<_> = route_edits.iter().chain(&name_edits).map(|(label, from, to, valid)| {
                (*label, control.replacen(from, to, 1), *valid)
            }).collect();
            cases.extend([
                ("empty root", "sequence: []\n".into(), true),
                ("root fail_fast native", "sequence: []\nfail_fast: true\n".into(), false),
                ("root fail_fast quoted", "sequence: []\nfail_fast: 'true'\n".into(), false),
                ("root fail_fast null", "sequence: []\nfail_fast: null\n".into(), false),
                ("root duplicate", "sequence: []\nsequence: []\n".into(), false),
                ("invalid trailing content", "sequence: []\ninvalid: [\n".into(), false),
            ]);
            for (label, yaml, valid) in cases {
                let text = if markdown {format!("---\n{yaml}---\nBody\n")} else {format!("kind: sequence\n{yaml}")};
                fs::write(&path, text).unwrap();
                let loaded = if markdown {
                    crate::composition::resolve_fixture_source(path.to_str().unwrap())
                } else {
                    crate::composition::resolve::load_yaml_document(&path).map(|markdown| ResolvedCompositionSource {
                        original_ref: path.display().to_string(), resolved_path: path.clone(),
                        original_text: fs::read_to_string(&path).unwrap(), markdown,
                    })
                };
                let result = loaded.and_then(|source| resolve_sequence_plan(&source, &context));
                assert_eq!(result.is_ok(), valid, "markdown={markdown}: {label}: {yaml}: {result:?}");
                if let Ok(Some(plan)) = result {
                    if label == "empty root" { assert!(plan.steps.is_empty()); }
                    else {
                        assert_eq!(plan.steps.len(), 1);
                        assert_eq!(plan.steps[0].name, "nested");
                        assert_eq!(plan.steps[0].executable.is_none(), markdown || label == "sequence absent");
                    }
                }
            }
        }
    }
}

// -- task `when`, container `loop`, and JSON-family duplicate keys ---------
//
// Grammar ahead of behavior: each construct is fully validated, and a valid
// one is refused with its not-yet-supported error rather than ignored.

mod task_guards_and_container_loops {
    use super::*;
    use crate::composition::LoopOwner;

    fn origin() -> std::path::PathBuf {
        std::path::PathBuf::from("/work/seq.md")
    }

    fn validate(task: Value) -> Result<(), CompositionError> {
        grammar::validate_task_grammar(task.as_object().unwrap(), &origin(), "sequence[1]")
    }

    #[test]
    fn a_valid_task_guard_is_accepted() {
        validate(json!({"name": "a", "shell": "x", "when": "ready && n > 1"})).unwrap();
    }

    #[test]
    fn an_invalid_task_guard_is_a_typed_error_for_every_shape() {
        for (value, says) in [
            (Value::Null, "must be an expression string, got null"),
            (json!(true), "must be an expression string"),
            (json!(3), "must be an expression string"),
            (json!(["x"]), "must be an expression string"),
            (json!({"x": 1}), "must be an expression string"),
            (json!(""), "must not be an empty expression"),
            (json!("   "), "must not be an empty expression"),
            (json!("n >="), "is not a valid expression"),
        ] {
            let error = validate(json!({"name": "a", "shell": "x", "when": value})).unwrap_err();
            assert!(
                matches!(&error, CompositionError::TaskWhenInvalid { property, message, .. }
                    if property == "sequence[1].when" && message.contains(says)),
                "{value}: {error}"
            );
        }
    }

    #[test]
    fn a_misplaced_task_loop_names_where_the_loop_belongs() {
        for (task, hint) in [
            (json!({"name": "a", "shell": "x"}), "shell and side-effect tasks"),
            (json!({"name": "a", "side_effect": {"append_line": ["f", "x"]}}), "shell and side-effect tasks"),
            (json!({"name": "a", "prompt": "p.md"}), "frontmatter `loop:`"),
            (json!({"name": "a", "task": "t.yaml"}), "references a task file"),
            (json!({"name": "a", "group": "g.yaml"}), "that group file's object"),
            (json!({"name": "a", "group": {"name": "g", "tasks": [{"name": "l", "shell": "x"}]}}), "on its group object"),
            (json!({"name": "a", "sequence": "s.yaml"}), "at that document's root"),
            (json!({"name": "a"}), "runs the document body"),
        ] {
            let mut task = task;
            task["loop"] = json!({"until": "true"});
            let error = validate(task.clone()).unwrap_err();
            assert!(
                matches!(&error, CompositionError::SequenceTaskOptionInvalid { option, hint: said, site, .. }
                    if option == "loop" && site.property.as_deref() == Some("sequence[1].loop") && said.contains(hint)),
                "{task}: {error}"
            );
        }
    }

    #[test]
    fn an_inline_sequence_loop_is_validated_and_accepted() {
        let nested = |loop_value: Value| json!({"name": "a", "sequence": [{"name": "b", "shell": "x"}], "loop": loop_value});
        validate(nested(json!({"until": "true"}))).unwrap();
        let error = validate(nested(json!({}))).unwrap_err();
        assert!(matches!(&error, CompositionError::LoopInvalid { property, .. } if property == "sequence[1].loop"), "{error}");
        let error = validate(nested(json!({"until": "true", "on_rate_limit": "pause"}))).unwrap_err();
        assert!(matches!(error, CompositionError::LoopRateLimitPolicyNotAccepted { owner: LoopOwner::Sequence, .. }), "{error}");
    }

    #[test]
    fn a_group_object_loop_is_accepted_and_its_when_is_misplaced() {
        let group = |key: &str, value: Value| {
            let mut group = json!({"name": "g", "tasks": [{"name": "l", "shell": "x"}]});
            group[key] = value;
            json!({"name": "a", "group": group})
        };
        validate(group("loop", json!({"while": "true"}))).unwrap();
        let error = validate(group("loop", json!({"while": "true", "fail_fast": true}))).unwrap_err();
        assert!(matches!(error, CompositionError::RemovedGrammar { .. }), "{error}");
        let error = validate(group("when", json!("true"))).unwrap_err();
        assert!(matches!(&error, CompositionError::WhenMisplaced { property, .. } if property == "sequence[1].group.when"), "{error}");
    }

    #[test]
    fn a_leg_guard_and_a_non_object_leg_are_located_inside_the_group() {
        validate(json!({"name": "a", "group": {"name": "g", "tasks": [{"name": "l", "shell": "x", "when": "true"}]}})).unwrap();
        let error = validate(json!({"name": "a", "group": {"name": "g", "tasks": [{"name": "l", "shell": "x", "when": 1}]}})).unwrap_err();
        assert!(matches!(&error, CompositionError::TaskWhenInvalid { property, .. } if property == "sequence[1].group.tasks[0].when"), "{error}");
        let error = validate(json!({"name": "a", "group": {"name": "g", "tasks": ["l"]}})).unwrap_err();
        assert!(matches!(&error, CompositionError::SequenceGroupInvalid { problem, .. } if problem.contains("task 1 must be an object")), "{error}");
    }

    #[test]
    fn a_sequence_root_rejects_when_and_accepts_a_valid_loop() {
        let root = |key: &str, value: Value| json!({"sequence": [], key: value});
        let error = grammar::validate_sequence_root(root("when", json!("true")).as_object().unwrap(), &origin()).unwrap_err();
        assert!(matches!(&error, CompositionError::WhenMisplaced { property, .. } if property == "when"), "{error}");
        grammar::validate_sequence_root(root("loop", json!({"until": "true"})).as_object().unwrap(), &origin()).unwrap();
        let error = grammar::validate_sequence_root(root("loop", json!({"until": "true", "max": 0})).as_object().unwrap(), &origin()).unwrap_err();
        assert!(matches!(&error, CompositionError::LoopInvalid { property, .. } if property == "loop.max"), "{error}");
        grammar::validate_sequence_root(json!({"sequence": []}).as_object().unwrap(), &origin()).unwrap();
    }

    #[test]
    fn when_is_a_task_option_not_step_state() {
        // A step that runs the document body has no task to guard, so its
        // `when` is never read as step data.
        let error = normalize::normalize_plan(&[json!({"name": "a", "when": "true"})], SequenceSource::Inline, &origin(), true).unwrap_err();
        assert!(matches!(&error, CompositionError::SequenceTaskOptionInvalid { option, executable: None, site, .. }
            if option == "when" && site.property.as_deref().is_some_and(|property| property.ends_with(".when"))), "{error}");
        for field in ExecutableField::ALL {
            assert!(reserved::allowed_task_options(field).contains(&"when"), "{field:?}");
        }
        assert_eq!(
            ExecutableField::ALL
                .into_iter().filter(|field| reserved::allowed_task_options(*field).contains(&"loop")).collect::<Vec<_>>(),
            vec![ExecutableField::Sequence],
        );
    }

    #[test]
    fn a_referenced_list_locates_task_errors_in_its_own_file() {
        let data = std::path::PathBuf::from("/work/tasks.jsonl");
        let error = normalize::normalize_plan_at(
            &[json!({"name": "a", "shell": "x", "when": ""})],
            SequenceSource::DataFile { path: data.clone(), list: String::new(), operator: None }, &origin(), true, "",
        ).unwrap_err();
        assert!(
            matches!(&error, CompositionError::TaskWhenInvalid { source_path, property, .. } if source_path == &data && property == "[0].when"),
            "{error}"
        );
    }
}

mod json_duplicate_keys {
    use super::*;

    fn load(file: &str, contents: &str) -> Result<data::LoadedDocument, CompositionError> {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(file);
        fs::write(&path, contents).unwrap();
        data::load_document(&path)
    }

    fn duplicate(error: CompositionError) -> (String, String, Option<usize>) {
        match error {
            CompositionError::SequenceSourceParse { source: SequenceLoadCause::DuplicateKey { key, path, line }, .. } => (key, path, line),
            other => panic!("expected a duplicate-key load error, got {other}"),
        }
    }

    #[test]
    fn json_and_json5_reject_a_repeated_key_at_any_depth() {
        for file in ["d.json", "d.json5"] {
            let (key, path, line) = duplicate(load(file, r#"{"a": 1, "a": 2}"#).unwrap_err());
            assert_eq!((key.as_str(), path.as_str(), line), ("a", "<root>", None), "{file}");
            let (key, path, _) = duplicate(load(file, r#"{"sequence": [{"name": "x"}, {"group": {"name": "g", "name": "h"}}]}"#).unwrap_err());
            assert_eq!((key.as_str(), path.as_str()), ("name", "sequence[1].group"), "{file}");
        }
    }

    /// Each failure names the operation that failed: a read, or the parse
    /// stage, and a JSON document's repeated key carries its property path.
    #[test]
    fn a_load_failure_names_the_operation_that_failed() {
        use crate::composition::error::SourceParseStage as Stage;
        let stage = |error: CompositionError| match error {
            CompositionError::SequenceSourceParse { stage, site, .. } => (stage, site.property),
            other => panic!("expected a parse failure, got {other:?}"),
        };
        assert_eq!(stage(load("d.yaml", "a: [1, 2\n").unwrap_err()), (Stage::Yaml, None));
        assert_eq!(stage(load("d.json5", "{ a: 1 } trailing").unwrap_err()), (Stage::Json5, None));
        assert_eq!(stage(load("d.jsonl", "{\"a\": 1}\nnot json\n").unwrap_err()), (Stage::JsonLine, None));
        assert_eq!(
            stage(load("d.json", r#"{"sequence": [{"name": "x", "name": "y"}]}"#).unwrap_err()),
            (Stage::DuplicateKey, Some("sequence[0].name".to_string()))
        );
        // A repeated key on one line of a line-delimited file has no
        // document path: the line number locates it.
        assert_eq!(stage(load("d.jsonl", "{\"a\": 1, \"a\": 2}\n").unwrap_err()), (Stage::DuplicateKey, None));

        let dir = TempDir::new().unwrap();
        assert!(
            matches!(data::load_document(dir.path()), Err(CompositionError::SequenceSourceRead { field: None, .. })),
            "a directory is a read failure, not a parse failure"
        );
        // Control: a well-formed document of each kind loads.
        for (file, text) in [("d.yaml", "a: [1, 2]\n"), ("d.json5", "{ a: 1 }"), ("d.jsonl", "{\"a\": 1}\n")] {
            load(file, text).unwrap_or_else(|error| panic!("{file}: {error}"));
        }
    }

    #[test]
    fn equal_keys_in_sibling_objects_and_json5_comments_are_content() {
        load("d.json", r#"{"a": {"name": 1}, "b": {"name": 2}, "c": [{"name": 3}, {"name": 4}]}"#).unwrap();
        let loaded = load("d.json5", "// lead\n{ a: 1, /* inline */ b: { a: 2 }, }\n").unwrap();
        assert_eq!(loaded.value, json!({"a": 1, "b": {"a": 2}}));
    }

    #[test]
    fn line_delimited_formats_name_the_record_line() {
        for file in ["d.jsonl", "d.ndjson"] {
            let (key, path, line) = duplicate(load(file, "{\"name\": \"ok\"}\n\n{\"name\": \"x\", \"v\": {\"k\": 1, \"k\": 2}}\n").unwrap_err());
            assert_eq!((key.as_str(), path.as_str(), line), ("k", "v", Some(3)), "{file}");
            let loaded = load(file, "{\"name\": \"a\"}\n{\"name\": \"b\"}\n").unwrap();
            assert_eq!(loaded.value, json!([{"name": "a"}, {"name": "b"}]), "{file}");
        }
    }

    #[test]
    fn the_rendered_error_names_the_file_key_and_line() {
        let error = load("d.jsonl", "{\"a\": 1, \"a\": 2}\n").unwrap_err();
        let text = error.to_string();
        let cause = std::error::Error::source(&error).map(ToString::to_string).unwrap_or_default();
        assert!(text.contains("d.jsonl"), "{text}");
        assert_eq!(cause, "line 1: duplicate key `a` at `<root>`; each key may appear once per object");
    }

    /// The text loader is what the path loader parses after its read, so a
    /// caller that holds the bytes gets the same value, key order, and error.
    #[test]
    fn the_text_loader_matches_the_path_loader_for_every_data_format() {
        let cases = [
            ("d.json", r#"{"z": 1, "a": {"y": [1, 2], "b": null}}"#),
            ("d.json", r#"{"sequence": [{"group": {"name": "g", "name": "h"}}]}"#),
            ("d.json", r#"{"a": "#),
            ("d.json5", "// lead\n{ z: 1, a: { y: 2, b: 3 }, }\n"),
            ("d.yaml", "z: 1\na:\n  y: [1, 2]\n  b: ~\n"),
            ("d.yaml", "a: 1\na: 2\n"),
            ("d.yaml", "a: [\n"),
            ("d.jsonl", "{\"name\": \"a\"}\n{\"k\": 1, \"k\": 2}\n"),
        ];
        for (file, contents) in cases {
            let dir = TempDir::new().unwrap();
            let path = dir.path().join(file);
            fs::write(&path, contents).unwrap();
            let from_path = data::load_document(&path);
            let from_text = data::load_document_from_text(&path, contents);
            match (from_path, from_text) {
                (Ok(by_path), Ok(by_text)) => {
                    assert_eq!(by_text.value, by_path.value, "{file}: {contents}");
                    assert_eq!(by_text.orders, by_path.orders, "{file}: {contents}");
                }
                (Err(by_path), Err(by_text)) => {
                    assert_eq!(by_text.to_string(), by_path.to_string(), "{file}: {contents}");
                    let cause = |error: &CompositionError| std::error::Error::source(error).map(ToString::to_string);
                    assert_eq!(cause(&by_text), cause(&by_path), "{file}: {contents}");
                }
                (by_path, by_text) => panic!("{file}: path {by_path:?}, text {by_text:?}"),
            }
        }
        let duplicate_json = data::load_document_from_text(Path::new("d.json"), r#"{"a": 1, "a": 2}"#).unwrap_err();
        assert_eq!(duplicate(duplicate_json), ("a".into(), "<root>".into(), None));
    }

    /// The text loader parses the text it is given, never the file's current
    /// content.
    #[test]
    fn the_text_loader_does_not_read_the_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("d.yaml");
        fs::write(&path, "version: disk\n").unwrap();
        let loaded = data::load_document_from_text(&path, "version: held\n").unwrap();
        assert_eq!(loaded.value, json!({"version": "held"}));
    }
}

/// The Input Robustness Matrix rows for the sequence field, the item list,
/// and the template map, observed through the public resolver.
mod robustness_matrix {
    use super::*;

    fn resolve(dir: &TempDir, sequence: Value) -> Result<Option<SequencePlan>, CompositionError> {
        let source = make_source(dir, &[("sequence", sequence)], "Prompt");
        resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path))
    }

    /// The index an item-shape error names.
    fn item_index(error: &CompositionError) -> usize {
        match error {
            CompositionError::SequenceNullItem { index, .. } => *index,
            CompositionError::SequenceInvalid { message, .. } => {
                let rest = message.strip_prefix("step ").unwrap_or_else(|| panic!("{message}"));
                let step: usize = rest.split_whitespace().next().unwrap().parse().unwrap();
                step - 1
            }
            other => panic!("expected an item-shape error, got {other:?}"),
        }
    }

    /// A present `sequence:` must be a list or a source string: `null` and
    /// every other whole-field type fail, while `[]` is a valid empty plan.
    #[test]
    fn a_null_or_wrong_typed_sequence_field_fails() {
        let dir = TempDir::new().unwrap();
        assert!(resolve(&dir, json!([])).unwrap().unwrap().steps.is_empty());
        for value in [json!(null), json!(true), json!(4.5), json!({ "name": "a" })] {
            let error = resolve(&dir, value.clone()).unwrap_err();
            assert!(matches!(error, CompositionError::SequenceSourceShape { .. }), "{value}: {error:?}");
        }
    }

    /// An authored list is strict: a null, number, boolean, or array item is
    /// refused whether it sits among valid items or makes up the whole list,
    /// and the error names the first offending index.
    #[test]
    fn strict_lists_refuse_each_non_step_item_by_index() {
        let dir = TempDir::new().unwrap();
        for bad in [json!(null), json!(7), json!(false), json!(["nested"])] {
            let mixed = resolve(&dir, json!(["ok", { "name": "fine" }, bad.clone()])).unwrap_err();
            assert_eq!(item_index(&mixed), 2, "{bad} among valid items");
            let whole = resolve(&dir, json!([bad.clone(), bad.clone()])).unwrap_err();
            assert_eq!(item_index(&whole), 0, "{bad} as the whole list");
        }
    }

    /// Selected data is lenient: numbers and booleans become names, nothing
    /// is dropped, and an item leniency cannot name still fails by index.
    #[test]
    fn lenient_data_lists_coerce_scalars_but_never_drop_an_item() {
        let dir = TempDir::new().unwrap();
        let data = |contents: &str| {
            fs::write(dir.path().join("d.json"), contents).unwrap();
            resolve(&dir, json!("d.json"))
        };
        let plan = data("[1, true, \"three\", {\"name\": \"four\"}]").unwrap().unwrap();
        let names: Vec<&str> = plan.steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(names, ["1", "true", "three", "four"]);
        assert_eq!(item_index(&data("[\"ok\", [1]]").unwrap_err()), 1);
        assert_eq!(item_index(&data("[[1], [2]]").unwrap_err()), 0);
        assert_eq!(item_index(&data("[null, null]").unwrap_err()), 0);
    }

    /// Template values of any type are data copied into each item; only a
    /// top-level string default is an expression, so a template-looking
    /// string inside a list or a map is copied verbatim.
    #[test]
    fn template_values_are_copied_as_data_and_only_top_level_strings_render() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("s.yaml"),
            "kind: sequence\ntemplate:\n  none: null\n  blank: \"\"\n  list: [\"{{ name }}\"]\n  map:\n    inner: \"{{ name }}\"\n  rendered: \"{{ name }}!\"\nsequence:\n  - one\n",
        )
        .unwrap();
        let plan = resolve(&dir, json!("s.yaml")).unwrap().unwrap();
        let state = &plan.steps[0].state.extra;
        assert_eq!(state["none"], json!(null));
        assert_eq!(state["blank"], json!(""));
        assert_eq!(state["list"], json!(["{{ name }}"]));
        assert_eq!(state["map"], json!({ "inner": "{{ name }}" }));
        assert_eq!(state["rendered"], json!("one!"));
    }
}

/// The shared document loaders' failure shapes: whole-file YAML
/// (`load_yaml_document`, `data::load_document_from_text`), the JSON family,
/// line-delimited records, and Markdown frontmatter at the resolver.
mod loader_matrix {
    use super::*;

    fn write(dir: &TempDir, name: &str, text: &str) -> std::path::PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, text).unwrap();
        path
    }

    /// The YAML cases every whole-file YAML read must refuse: a repeated key
    /// at the root and inside a declaration, trailing invalid syntax, and a
    /// second document.
    const INVALID_YAML: [&str; 4] = [
        "kind: sequence\nkind: task\nsequence: []\n",
        "kind: sequence\n$state:\n  color: string\n  color: number\nsequence: []\n",
        "kind: sequence\nsequence: []\n]\n",
        "kind: sequence\nsequence: []\n---\nkind: sequence\nsequence: [a]\n",
    ];

    #[test]
    fn both_yaml_loaders_refuse_duplicates_trailing_syntax_and_a_second_document() {
        let dir = TempDir::new().unwrap();
        for text in INVALID_YAML {
            let path = write(&dir, "s.yaml", text);
            assert!(
                matches!(crate::composition::resolve::load_yaml_document(&path), Err(CompositionError::MarkdownLoad { .. })),
                "direct: {text}"
            );
            assert!(
                matches!(data::load_document_from_text(&path, text), Err(CompositionError::SequenceSourceParse { source: SequenceLoadCause::Yaml(_), .. })),
                "referenced: {text}"
            );
        }
        // Control: the same document with each edit undone loads.
        let path = write(&dir, "s.yaml", "kind: sequence\n$state:\n  color: string\nsequence: []\n");
        crate::composition::resolve::load_yaml_document(&path).unwrap();
        data::load_document(&path).unwrap();
    }

    /// `key:` with no value is an explicit YAML null, which a declaration
    /// judges as present: it is a shape error, not an absent declaration,
    /// whether the YAML document is run directly or referenced.
    #[test]
    fn a_bare_yaml_key_is_an_explicit_null_on_every_route() {
        let dir = TempDir::new().unwrap();
        let child = write(&dir, "child.yaml", "kind: sequence\n$state:\nsequence: [a]\n");
        let direct = ResolvedCompositionSource {
            original_ref: child.display().to_string(),
            resolved_path: child.clone(),
            original_text: fs::read_to_string(&child).unwrap(),
            markdown: crate::composition::resolve::load_yaml_document(&child).unwrap(),
        };
        let referenced = make_source(&dir, &[("sequence", json!("child.yaml"))], "Prompt");
        for source in [&direct, &referenced] {
            let error = resolve_sequence_plan(source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
            assert!(
                matches!(&error, CompositionError::SequenceDeclarationShape { property, message, .. }
                    if property == "$state" && message.contains("must not be null")),
                "{}: {error:?}",
                source.resolved_path.display()
            );
        }
        // Control: the key removed, both routes resolve.
        fs::write(&child, "kind: sequence\nsequence: [a]\n").unwrap();
        let direct = ResolvedCompositionSource {
            markdown: crate::composition::resolve::load_yaml_document(&child).unwrap(),
            ..direct
        };
        for source in [&direct, &referenced] {
            assert_eq!(resolve_sequence_plan(source, &crate::test_support::context_for(&source.resolved_path)).unwrap().unwrap().steps.len(), 1);
        }
    }

    /// A referenced YAML document's invalid text reaches the resolver as the
    /// loader's typed cause.
    #[test]
    fn a_referenced_yaml_documents_duplicate_key_fails_the_resolver() {
        let dir = TempDir::new().unwrap();
        write(&dir, "child.yaml", INVALID_YAML[1]);
        let source = make_source(&dir, &[("sequence", json!("child.yaml"))], "Prompt");
        let error = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path)).unwrap_err();
        assert!(
            matches!(&error, CompositionError::SequenceSourceParse { path, source: SequenceLoadCause::Yaml(_), .. } if path.ends_with("child.yaml")),
            "{error:?}"
        );
    }

    /// `.json` and `.json5` share one loader: trailing garbage fails, and
    /// comments and trailing commas are accepted under both extensions.
    #[test]
    fn the_json_family_refuses_trailing_garbage_and_accepts_comments_and_trailing_commas() {
        let dir = TempDir::new().unwrap();
        for file in ["d.json", "d.json5"] {
            let path = write(&dir, file, "{\"sequence\": [\"a\"]} trailing\n");
            assert!(
                matches!(data::load_document(&path), Err(CompositionError::SequenceSourceParse { source: SequenceLoadCause::Json5(_), .. })),
                "{file}"
            );
            let path = write(&dir, file, "// lead\n{\"sequence\": [\"a\", /* inline */ \"b\",],}\n");
            assert_eq!(data::load_document(&path).unwrap().value, json!({ "sequence": ["a", "b"] }), "{file}");
        }
    }

    /// Line-delimited records skip blank lines, and a trailing invalid record
    /// fails naming its line. A file of records has no root, so it declares
    /// nothing; a record that writes a declaration key is refused at that
    /// record rather than applied or dropped.
    #[test]
    fn line_delimited_records_skip_blank_lines_and_name_a_trailing_invalid_record() {
        let dir = TempDir::new().unwrap();
        let path = write(&dir, "d.jsonl", "{\"name\": \"a\"}\n\n   \n{\"name\": \"b\", \"template\": 1}\n");
        let source = make_source(&dir, &[("sequence", json!("d.jsonl"))], "Prompt");
        let resolve = || resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path));
        assert!(
            matches!(resolve(), Err(CompositionError::SequenceDeclarationMisplaced { ref property, ref source_path, .. })
                if property == "[1].template" && source_path.ends_with("d.jsonl")),
            "{:?}", resolve()
        );
        fs::write(&path, "{\"name\": \"a\"}\n\n   \n{\"name\": \"b\", \"kept\": 1}\n").unwrap();
        let plan = resolve().unwrap().unwrap();
        let names: Vec<&str> = plan.steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
        assert!(plan.document_scope.is_none(), "a file of records owns no declarations");

        fs::write(&path, "{\"name\": \"a\"}\n{\"name\": \n").unwrap();
        let error = data::load_document(&path).unwrap_err();
        assert!(error.to_string().contains("d.jsonl"), "{error}");
        let cause = std::error::Error::source(&error).map(ToString::to_string).unwrap_or_default();
        assert!(cause.contains("line 2"), "{cause}");
    }

    /// Markdown frontmatter reaches the same rules at the resolver: a bare
    /// `$state:` is a present null, and a repeated frontmatter key fails the
    /// load rather than keeping one of its values.
    #[test]
    fn markdown_frontmatter_nulls_and_duplicates_reach_the_resolver() {
        let dir = TempDir::new().unwrap();
        let resolve = |text: &str| {
            let path = write(&dir, "s.md", text);
            crate::composition::resolve_fixture_source(path.to_str().unwrap())
                .and_then(|source| resolve_sequence_plan(&source, &crate::test_support::context_for(&path)))
        };
        assert_eq!(resolve("---\n$state: {}\nsequence: [a]\n---\nBody\n").unwrap().unwrap().steps.len(), 1);
        assert!(matches!(
            resolve("---\n$state:\nsequence: [a]\n---\nBody\n"),
            Err(CompositionError::SequenceDeclarationShape { ref property, .. }) if property == "$state"
        ));
        for text in ["---\n$state: {}\n$state: { a: string }\nsequence: [a]\n---\nBody\n", "---\n$state:\n  a: string\n  a: number\nsequence: [a]\n---\nBody\n"] {
            let error = resolve(text).unwrap_err();
            assert!(format!("{error:?}").contains("duplicate entry with key"), "{text}: {error:?}");
        }
    }
}

/// A checking walk reads a referenced `kind: list` with its bad rows set
/// aside: each failure keeps its authored position and its shared
/// `dm.list.*` code, and the readable rows still form the plan.
mod list_rows_recovering {
    use super::*;
    use darkmatter::markdown::lists::{ListError, ListErrorCode};

    #[test]
    fn a_bad_list_row_is_set_aside_with_its_list_code() {
        let dir = TempDir::new().unwrap();
        let list = dir.path().join("roster.yaml");
        fs::write(&list, "kind: list\nlist:\n    - one\n    - name: two\n      id: mine\n    - three\n").unwrap();
        let invoking = dir.path().join("run.md");
        fs::write(&invoking, "---\nsequence: ./roster.yaml\n---\nReview.\n").unwrap();
        let owner = crate::composition::resolve_fixture_source(invoking.to_str().unwrap()).unwrap();
        let document = data::load_document(&list).unwrap();
        let reference = grammar::SequenceReference { reference: "./roster.yaml".into(), offset: None, operator: None };
        let options = SequenceSourceOptions::new(crate::test_support::process_context()).for_owner(&owner);

        let (recovered, items) = source::plan_referenced_sequence_recovering(
            &reference, &list, &document.value, std::sync::Arc::new(document.orders),
            &invoking, &serde_json::Map::new(), true, &options, &mut Vec::new(),
        )
        .unwrap();

        let names: Vec<_> = recovered.plan.steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(names, ["one", "three"]);
        assert_eq!(recovered.ordinals, [0, 2]);
        assert_eq!(recovered.failures.len(), 1, "{:?}", recovered.failures);
        assert_eq!(recovered.failures[0].index, 1);
        let error = ListError::find_in(&recovered.failures[0].error).expect("a list error");
        assert_eq!(error.code(), ListErrorCode::ReservedField);
        assert_eq!(items.len(), 3, "the authored rows index the failures");
    }
}

/// A list's exhausted iteration budget, met directly or beneath a template
/// callback, speaks with Darkmatter's `dm.iteration.*` code, never the
/// catch-all `composition.failed`.
#[test]
fn a_list_iteration_limit_keeps_its_iteration_code() {
    use crate::diagnostics::Diagnostic;
    use darkmatter::markdown::compose::expression::ExpressionError;
    use darkmatter::markdown::compose::expression::iteration::{
        IterationError, IterationLimitKind, IterationPath, IterationPosition,
    };
    use darkmatter::markdown::lists::ListFailure;

    let exhausted = IterationError { kind: IterationLimitKind::Visits, limit: 1, used: 1, requested: 1, path: IterationPath::empty() };
    let limit = ExpressionError::IterationLimit(Box::new(exhausted));
    let wrapped =
        ExpressionError::Callback { function: "map".to_string(), position: IterationPosition::Index(0), source: Box::new(limit.clone()) };
    for error in [limit, wrapped] {
        let failure = super::source::list_failure(ListFailure::Expression(Box::new(error)), Path::new("roster.yaml"));
        assert_eq!(failure.code(), "dm.iteration.visit_limit", "{failure:?}");
    }
}
