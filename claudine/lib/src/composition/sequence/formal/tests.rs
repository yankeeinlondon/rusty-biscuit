//! Formal lists rendered through Darkmatter's shared list renderer: ordered
//! template defaults, isolated keys, explicit `null`, a legacy `$state` that
//! reads `sequence_id`, Claudine's row refusals ahead of every template, and
//! the recovering render's numbering. A prepared setter and an `initialize`
//! write reaching a template are covered by `document/tests.rs` and the
//! CLI's `sequence_sources_cli.rs`.

use std::fs;
use std::path::{Path, PathBuf};

use darkmatter::markdown::lists::{ListErrorCode, ListReason};
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use super::{FormalKeys, FormalOwner, FormalRender, render_formal_plan};
use crate::composition::error::CompositionError;
use crate::composition::sequence::model::{SequencePlan, SequenceSource};
use crate::composition::sequence::resolve_sequence_plan;
use crate::composition::types::ResolvedCompositionSource;
use crate::diagnostics::Diagnostic as _;

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn plan(path: &Path) -> Result<SequencePlan, CompositionError> {
    let source = if path.extension().is_some_and(|extension| extension == "md") {
        crate::composition::resolve_fixture_source(path.to_str().unwrap())?
    } else {
        ResolvedCompositionSource {
            original_ref: path.display().to_string(),
            resolved_path: path.to_path_buf(),
            original_text: fs::read_to_string(path).unwrap(),
            markdown: crate::composition::resolve::load_yaml_document(path).unwrap(),
        }
    };
    let resolution = crate::test_support::context_for(&source.resolved_path);
    resolve_sequence_plan(&source, &resolution).map(|plan| plan.expect("declares a sequence"))
}

/// The same frontmatter as an inline Markdown list and a YAML sequence.
fn both_forms(dir: &Path, yaml: &str) -> [PathBuf; 2] {
    [write(dir, "seq.md", &format!("---\n{yaml}---\nBody.\n")), write(dir, "seq.yaml", &format!("kind: sequence\n{yaml}"))]
}

#[test]
fn a_later_default_reads_an_earlier_one_in_both_forms() {
    let dir = TempDir::new().unwrap();
    let yaml = "template:\n  slug: \"{{ name }}-x\"\n  file: \"{{ slug }}.md\"\nsequence:\n  - one\n  - name: two\n    slug: own\n";
    for path in both_forms(dir.path(), yaml) {
        let plan = plan(&path).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        let files: Vec<_> = plan.steps.iter().map(|step| step.state.extra["file"].clone()).collect();
        assert_eq!(files, [json!("one-x.md"), json!("own.md")], "{}", path.display());
    }
}

#[test]
fn a_key_the_document_isolates_never_reaches_a_template() {
    let dir = TempDir::new().unwrap();
    let yaml = "$schema:\n  audience: string(isolated)\naudience: secret\ntone: plain\ntemplate:\n  seen: \"{{ audience || 'hidden' }}\"\n  toned: \"{{ tone }}\"\nsequence:\n  - one\n";
    for path in both_forms(dir.path(), yaml) {
        let plan = plan(&path).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        assert_eq!(plan.steps[0].state.extra["seen"], json!("hidden"), "{}", path.display());
        assert_eq!(plan.steps[0].state.extra["toned"], json!("plain"), "{}: the control", path.display());
    }
}

#[test]
fn an_explicit_null_is_kept_over_a_default() {
    let dir = TempDir::new().unwrap();
    let yaml = "template:\n  note: filled\nsequence:\n  - name: one\n    note: null\n  - two\n";
    for path in both_forms(dir.path(), yaml) {
        let plan = plan(&path).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        assert_eq!(plan.steps[0].state.extra.get("note"), Some(&Value::Null), "{}", path.display());
        assert_eq!(plan.steps[1].state.extra["note"], json!("filled"), "{}", path.display());
    }
}

#[test]
fn a_legacy_state_requiring_the_sequence_id_validates_against_the_runs_token() {
    let dir = TempDir::new().unwrap();
    let yaml = "$state:\n  sequence_id: string(required)\nsequence:\n  - one\n  - two\n";
    let [markdown, sequence] = both_forms(dir.path(), yaml);
    let plan = plan(&sequence).unwrap();
    assert_eq!(plan.steps.len(), 2);
    assert!(!plan.steps[0].state.sequence_id.is_empty());
    assert!(!plan.steps[0].state.extra.contains_key("sequence_id"));

    let error = self::plan(&markdown).unwrap_err();
    assert!(matches!(&error, CompositionError::SequenceList { error, .. }
        if error.code() == ListErrorCode::State && error.reason() == Some(ListReason::ExecutionOnly)), "{error:?}");
}

/// A template whose evaluation fails on every row, so any template run
/// would be the reported failure.
const FAILING_TEMPLATE: &str = "template:\n  boom: \"{{ no_such_function() }}\"\n";

#[test]
fn a_reserved_row_key_is_reported_before_any_template_runs() {
    let dir = TempDir::new().unwrap();
    for path in both_forms(dir.path(), &format!("{FAILING_TEMPLATE}sequence:\n  - one\n  - name: two\n    index: 3\n")) {
        let error = plan(&path).unwrap_err();
        assert!(
            matches!(&error, CompositionError::SequenceReservedStateKey { index: 1, key, .. } if key == "index"),
            "{}: {error:?}",
            path.display()
        );
    }
}

#[test]
fn a_retired_row_key_is_reported_before_any_template_runs() {
    let dir = TempDir::new().unwrap();
    for path in both_forms(dir.path(), &format!("{FAILING_TEMPLATE}sequence:\n  - one\n  - name: two\n    fail_fast: true\n")) {
        let error = plan(&path).unwrap_err();
        assert!(
            matches!(&error, CompositionError::RemovedGrammar { removed, .. } if removed == "fail_fast"),
            "{}: {error:?}",
            path.display()
        );
    }
}

#[test]
fn a_reserved_template_key_is_reported_before_any_template_runs() {
    let dir = TempDir::new().unwrap();
    for path in both_forms(dir.path(), "template:\n  boom: \"{{ no_such_function() }}\"\n  index: 3\nsequence:\n  - one\n") {
        let error = plan(&path).unwrap_err();
        assert!(
            !matches!(&error, CompositionError::SequenceList { error: list, .. } if list.code() == ListErrorCode::TemplateExpression),
            "{}: a template ran: {error:?}",
            path.display()
        );
        assert!(error.to_string().contains("index"), "{}: {error}", path.display());
    }
}

/// A recovering render sets each failing row aside at its authored
/// position, Claudine's refusals and the renderer's alike. Numbering is
/// compact over the structurally valid rows and fixed before a `$state`
/// failure is pruned, so the rows kept number 1, 3, 4 of 4.
#[test]
fn a_recovering_render_keeps_authored_ordinals_and_compact_numbering() {
    let dir = TempDir::new().unwrap();
    let path = write(dir.path(), "seq.md", "---\n---\n");
    let state = json!({"rank": "number(required)"});
    let template = Map::from_iter([("desc".to_string(), json!("{{ name }}!"))]);
    let items = vec![
        json!({"name": "a", "rank": 1}),
        json!({"name": "b"}),
        json!({"name": "c", "rank": 3}),
        Value::Null,
        json!({"name": "e", "rank": 5}),
    ];
    let resolution = crate::test_support::context_for(&path);
    let values = Map::new();
    let owner = FormalOwner {
        keys: FormalKeys { template: Some(&template), state_schema: Some(&state) },
        declaring_path: &path,
        list_property: "sequence",
        values: &values,
    };
    let render = FormalRender { recover: true, ..FormalRender::new(&resolution) };
    let recovered = render_formal_plan(items, owner, SequenceSource::Inline, &path, true, render).unwrap();

    assert_eq!(recovered.ordinals, [0, 2, 4]);
    let kept: Vec<_> = recovered.plan.steps.iter().map(|step| (step.state.index, step.state.count, step.state.extra["desc"].clone())).collect();
    assert_eq!(kept, [(1, 4, json!("a!")), (3, 4, json!("c!")), (4, 4, json!("e!"))]);
    let failures: Vec<_> = recovered.failures.iter().map(|failure| (failure.index, failure.error.code().to_string())).collect();
    assert_eq!(failures, [(1, "dm.list.state".to_string()), (3, "composition.failed".to_string())]);
}
