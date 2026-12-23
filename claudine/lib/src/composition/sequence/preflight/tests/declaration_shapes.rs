//! The shapes a `default-values:` or `with:` declaration may take, judged by
//! the sequence check ([`check_sequence_tree`]) and, for a value only the
//! receiving document's `$schema` can judge, by that document's preparation
//! ([`prepare_direct`]), which alone reads a prompt document's own
//! declarations.
//!
//! Every cell is one edit of a sequence that passes. An invalid shape is a
//! typed failure at the property that wrote it; an omitted or empty mapping
//! and a null entry are none. No cell writes a file.

use std::fs;
use std::path::Path;

use darkmatter::markdown::compose::ContextRequirements;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use super::runtime_fixture::load_sequence_fixture;
use crate::composition::{PrepareOptions, ResolvedCompositionSource, prepare_direct};
use crate::invocation_context::InvocationContext;

/// `(owner, code, reason, file, property)`: the task or root a failure
/// belongs to, its registered code and `detail.reason`, and the file name and
/// `detail.property` it is located at.
type Finding = (String, String, String, String, String);

fn finding(owner: &str, error: &CompositionError) -> Finding {
    let occurrence = error.user_event_occurrence().unwrap_or_else(|| panic!("a typed failure: {error:?}"));
    let facts = occurrence.facts();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let file = facts.location.as_ref().and_then(|location| Path::new(&location.file).file_name())
        .map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    (owner.to_string(), facts.classification.as_str().to_string(), text(&facts.detail()["reason"]), file, text(&facts.detail()["property"]))
}

fn files_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(dir).unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), fs::read(&path).unwrap()))
        .collect();
    files.sort();
    files
}

/// Checks the first of `files` as the root, in a folder of its own, and
/// returns every failure the check holds, the root's first.
fn findings(files: &[(&str, String)]) -> Vec<Finding> {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    let written = files_in(dir.path());
    let source = load_sequence_fixture(&dir.path().join(files[0].0).display().to_string()).unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), dir.path()).unwrap();
    let source_context = invocation.derive_composition_source(&source).unwrap();
    let compose_context = invocation.capture_launch_context(&ContextRequirements::for_document(&source.markdown));
    let check = check_sequence_tree(SequenceCheckRequest {
        source: &source,
        compose_context,
        invocation: &invocation,
        source_context: &source_context,
        caller_layers: None,
        launch_dir: Some(dir.path()),
        session: None, completion: crate::composition::CompletionCheck::Off, root_initialize_ran: true,
    });
    assert_eq!(files_in(dir.path()), written, "the check wrote a file");
    let mut found: Vec<Finding> = check.root_failures.iter().map(|failure| finding("root", &failure.error)).collect();
    for task in &check.tasks {
        found.extend(task.failures.iter().map(|failure| finding(&format!("task {}", task.site.name), &failure.error)));
    }
    found.extend(check.owner_failures.iter().map(|owner| finding("document", &owner.failure.error)));
    found
}

fn assert_findings(files: &[(&str, String)], expected: &[(&str, &str, &str, &str, &str)]) {
    let expected: Vec<Finding> = expected.iter()
        .map(|(owner, code, reason, file, property)| (owner.to_string(), code.to_string(), reason.to_string(), file.to_string(), property.to_string()))
        .collect();
    assert_eq!(findings(files), expected);
}

const PROMPT: &str = "---\nagent: claude\n---\nReview {{ topic }} for {{ region }}.\n";

/// The control: a prompt row with both declarations, which passes.
const ROW: &str = "kind: sequence\nsequence:\n  - name: one\n    prompt: ./p.md\n    with: { topic: auth }\n    default-values: { region: west }\n";

/// [`ROW`] with its `key` line written as `shape`, or removed for `None`.
fn row(key: &str, shape: Option<&str>) -> Vec<(&'static str, String)> {
    let authored = match key {
        "with" => "    with: { topic: auth }\n",
        _ => "    default-values: { region: west }\n",
    };
    assert!(ROW.contains(authored));
    let line = shape.map(|shape| format!("    {key}: {shape}\n")).unwrap_or_default();
    vec![("seq.yaml", ROW.replace(authored, &line)), ("p.md", PROMPT.to_string())]
}

macro_rules! cells {
    ($($name:ident: $files:expr => [$($expected:expr),* $(,)?];)+) => {
        $(#[test] fn $name() { assert_findings(&$files, &[$($expected),*]); })+
    };
}

const NOT_A_MAPPING: (&str, &str, &str, &str, &str) =
    ("task one", "sequence/invalid-type", "default_values_not_mapping", "seq.yaml", "sequence[0].default-values");

/// The `kind: sequence` file contract types the option as a mapping too, so
/// a list or scalar is also the root's own schema failure.
const CONTRACT_REFUSES_DEFAULT_VALUES: (&str, &str, &str, &str, &str) =
    ("root", "parameters/invalid-type", "type_mismatch", "seq.yaml", "/sequence/0/default-values");

cells! {
    the_control_row_passes: row("default-values", Some("{ region: west }")) => [];
    omitted_default_values_pass: row("default-values", None) => [];
    empty_default_values_pass: row("default-values", Some("{}")) => [];
    a_null_default_values_entry_passes: row("default-values", Some("{ region: null }")) => [];
    null_default_values_are_refused_at_the_option: row("default-values", Some("null")) => [NOT_A_MAPPING];
    list_default_values_are_refused_at_the_option: row("default-values", Some("[west]"))
        => [CONTRACT_REFUSES_DEFAULT_VALUES, NOT_A_MAPPING];
    scalar_default_values_are_refused_at_the_option: row("default-values", Some("west"))
        => [CONTRACT_REFUSES_DEFAULT_VALUES, NOT_A_MAPPING];
    a_reserved_default_values_key_is_refused_at_the_key: row("default-values", Some("{ seq: 1 }"))
        => [("task one", "sequence/not-allowed", "default_values_reserved_key", "seq.yaml", "sequence[0].default-values.seq")];
}

/// Each place a `default-values:` may be written, as the files of a sequence
/// declaring `shape` there.
fn route(route: &str, shape: &str) -> Vec<(&'static str, String)> {
    let prompt = ("p.md", PROMPT.to_string());
    let calling = |row: &str| format!("kind: sequence\nsequence:\n  - name: one\n    {row}\n");
    match route {
        "root" => vec![("seq.yaml", format!("kind: sequence\ndefault-values: {shape}\nsequence:\n  - name: one\n    prompt: ./p.md\n")), prompt],
        "markdown root" => vec![("seq.md", format!("---\nagent: claude\ndefault-values: {shape}\nsequence: [one]\n---\nReview {{{{ region }}}}.\n"))],
        "inline container" => vec![
            ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: box\n    default-values: {shape}\n    sequence:\n      - name: one\n        prompt: ./p.md\n")),
            prompt,
        ],
        "group leg" => vec![
            ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: fan\n    group:\n      tasks:\n        - name: leg\n          prompt: ./p.md\n          default-values: {shape}\n")),
            prompt,
        ],
        "task file" => vec![
            ("seq.yaml", calling("task: ./t.yaml")), ("t.yaml", format!("kind: task\nprompt: ./p.md\ndefault-values: {shape}\n")), prompt,
        ],
        "called document" => vec![
            ("seq.yaml", calling("sequence: ./child.yaml")),
            ("child.yaml", format!("kind: sequence\ndefault-values: {shape}\nsequence:\n  - name: leaf\n    prompt: ./p.md\n")),
            prompt,
        ],
        other => unreachable!("{other}"),
    }
}

const VALID: &str = "{ region: west }";

cells! {
    root_default_values_pass: route("root", VALID) => [];
    null_root_default_values_are_refused: route("root", "null")
        => [("root", "sequence/invalid-type", "default_values_not_mapping", "seq.yaml", "default-values")];
    markdown_root_default_values_pass: route("markdown root", VALID) => [];
    null_markdown_root_default_values_are_refused: route("markdown root", "null")
        => [("root", "sequence/invalid-type", "default_values_not_mapping", "seq.md", "default-values")];
    inline_container_default_values_pass: route("inline container", VALID) => [];
    null_inline_container_default_values_are_refused: route("inline container", "null")
        => [("task box", "sequence/invalid-type", "default_values_not_mapping", "seq.yaml", "sequence[0].default-values")];
    group_leg_default_values_pass: route("group leg", VALID) => [];
    null_group_leg_default_values_are_refused: route("group leg", "null")
        => [("task leg", "sequence/invalid-type", "default_values_not_mapping", "seq.yaml", "sequence[0].group.tasks[0].default-values")];
    task_file_default_values_pass: route("task file", VALID) => [];
    null_task_file_default_values_are_refused: route("task file", "null")
        => [("task one", "sequence/invalid-type", "default_values_not_mapping", "t.yaml", "default-values")];
    called_document_default_values_pass: route("called document", VALID) => [];
    null_called_document_default_values_are_refused: route("called document", "null")
        => [("task one", "sequence/invalid-type", "default_values_not_mapping", "child.yaml", "default-values")];
}

const WITH_NOT_A_MAPPING: (&str, &str, &str, &str, &str) =
    ("task one", "lifecycle/invalid-type", "with_not_mapping", "seq.yaml", "sequence[0].with");

cells! {
    an_omitted_task_with_passes: row("with", None) => [];
    an_empty_task_with_passes: row("with", Some("{}")) => [];
    a_null_task_with_entry_passes: row("with", Some("{ topic: null }")) => [];
    a_null_task_with_is_refused_at_the_option: row("with", Some("null")) => [WITH_NOT_A_MAPPING];
    a_scalar_task_with_is_refused_at_the_option: row("with", Some("auth"))
        => [("root", "parameters/invalid-type", "type_mismatch", "seq.yaml", "/sequence/0/with"), WITH_NOT_A_MAPPING];
}

/// A sequence whose `initialize` hands off with a `proxy` whose `with:` is
/// `shape`, or has none for `None`.
fn handoff(shape: Option<&str>) -> Vec<(&'static str, String)> {
    let with = shape.map(|shape| format!(", with: {shape}")).unwrap_or_default();
    vec![
        ("seq.yaml", format!("kind: sequence\ninitialize:\n  - proxy: {{ target: ./p.md{with} }}\nsequence:\n  - name: one\n    prompt: ./p.md\n")),
        ("p.md", PROMPT.to_string()),
    ]
}

const ACTION_WITH_NOT_A_MAPPING: (&str, &str, &str, &str, &str) =
    ("root", "lifecycle/invalid-type", "with_not_mapping", "seq.yaml", "initialize[0].proxy.with");

/// The `kind: sequence` file contract types the action's `with` as a mapping
/// too, which the root reports and the document's own preparation repeats.
const CONTRACT_REFUSES_ACTION_WITH: [(&str, &str, &str, &str, &str); 2] = [
    ("root", "parameters/invalid-type", "type_mismatch", "seq.yaml", "/initialize/0/proxy/with"),
    ("document", "parameters/invalid-type", "type_mismatch", "seq.yaml", "/initialize/0/proxy/with"),
];

cells! {
    an_action_with_passes: handoff(Some("{ topic: auth }")) => [];
    an_omitted_action_with_passes: handoff(None) => [];
    an_empty_action_with_passes: handoff(Some("{}")) => [];
    a_null_action_with_entry_passes: handoff(Some("{ topic: null }")) => [];
    a_null_action_with_is_refused_at_the_option: handoff(Some("null")) => [ACTION_WITH_NOT_A_MAPPING];
    a_scalar_action_with_is_refused_at_the_option: handoff(Some("auth"))
        => [ACTION_WITH_NOT_A_MAPPING, CONTRACT_REFUSES_ACTION_WITH[0], CONTRACT_REFUSES_ACTION_WITH[1]];
}

/// A sequence document requiring a list of numbers, called with `ranks` as
/// its `with.ranks`.
fn typed_call(ranks: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: one\n    sequence: ./child.yaml\n    with: {{ ranks: {ranks} }}\n")),
        ("child.yaml", "kind: sequence\n$schema:\n  ranks: 'number[](required)'\nsequence:\n  - name: leaf\n    prompt: ./p.md\n".to_string()),
        ("p.md", PROMPT.to_string()),
    ]
}

const MIXED_RANKS: (&str, &str, &str, &str, &str) = ("document", "parameters/invalid-type", "type_mismatch", "child.yaml", "/ranks/1");
const NO_NUMBER_IN_RANKS: (&str, &str, &str, &str, &str) = ("document", "parameters/invalid-type", "type_mismatch", "child.yaml", "/ranks/0");

cells! {
    a_typed_list_of_valid_elements_is_accepted: typed_call("[1, 2]") => [];
    an_empty_typed_list_is_accepted: typed_call("[]") => [];
    one_invalid_element_is_refused_at_that_element: typed_call("[1, x]") => [MIXED_RANKS];
    a_list_of_invalid_elements_is_refused_at_its_first: typed_call("[x, y]") => [NO_NUMBER_IN_RANKS];
}

/// A prompt whose `$schema` types `ranks` as a list of numbers.
const TYPED_PROMPT: &str = "---\nagent: claude\n$schema:\n  ranks: 'number[]'\n---\nRanks {{ ranks }}.\n";

/// The `ranks` [`TYPED_PROMPT`] holds once prepared with `ranks` as its
/// call's `with.ranks`, or the failure of that preparation.
fn prepared_ranks(prompt: &str, ranks: Value) -> Result<Value, CompositionError> {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("p.md");
    fs::write(&path, prompt).unwrap();
    let written = files_in(dir.path());
    let source = ResolvedCompositionSource {
        original_ref: path.display().to_string(),
        resolved_path: path,
        original_text: prompt.to_string(),
        markdown: prompt.to_string().into(),
    };
    let layers = crate::test_support::call_inputs([("ranks", ranks)]);
    let prepared = prepare_direct(&source, layers.apply_to(PrepareOptions::new(crate::test_support::context_at(dir.path()))));
    assert_eq!(files_in(dir.path()), written, "the preparation wrote a file");
    prepared.map(|prepared| prepared.effective_frontmatter["ranks"].clone())
}

fn refused_ranks(ranks: Value) -> (Finding, String) {
    let error = prepared_ranks(TYPED_PROMPT, ranks).expect_err("the receiving schema refuses the list");
    let detail = error.user_event_occurrence().unwrap().facts().detail().to_string();
    (finding("document", &error), detail)
}

fn wrong_type_at(property: &str) -> Finding {
    ("document".into(), "parameters/invalid-type".into(), "type_mismatch".into(), "p.md".into(), property.into())
}

#[test]
fn preparation_accepts_a_typed_list_of_valid_elements() {
    assert_eq!(prepared_ranks(TYPED_PROMPT, json!([1, 2])).unwrap(), json!([1, 2]));
}

#[test]
fn preparation_accepts_an_empty_typed_list() {
    assert_eq!(prepared_ranks(TYPED_PROMPT, json!([])).unwrap(), json!([]));
}

#[test]
fn preparation_refuses_one_invalid_element_at_that_element() {
    assert_eq!(refused_ranks(json!([1, "x"])).0, wrong_type_at("/ranks/1"));
}

#[test]
fn preparation_refuses_a_list_of_invalid_elements_and_names_each() {
    let (found, detail) = refused_ranks(json!(["x", "y"]));
    assert_eq!(found, wrong_type_at("/ranks/0"));
    assert!(detail.contains("/ranks/1"), "{detail}");
}

/// A prompt document's own action is outside the sequence check; its
/// preparation judges the action's `with`.
#[test]
fn preparation_refuses_a_null_action_with_at_the_option() {
    let router = "---\nagent: claude\ninitialize:\n  - proxy: { target: ./p.md, with: null }\n---\nRouter.\n";
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("r.md");
    fs::write(&path, router).unwrap();
    let written = files_in(dir.path());
    let source = ResolvedCompositionSource {
        original_ref: path.display().to_string(),
        resolved_path: path,
        original_text: router.to_string(),
        markdown: router.to_string().into(),
    };
    let error = prepare_direct(&source, PrepareOptions::new(crate::test_support::context_at(dir.path()))).expect_err("a refused shape");
    assert_eq!(files_in(dir.path()), written, "the preparation wrote a file");
    let expected: Finding = ("document".into(), "lifecycle/invalid-type".into(), "with_not_mapping".into(), "r.md".into(), "initialize[0].proxy.with".into());
    assert_eq!(finding("document", &error), expected);
}

/// A prompt document's own `default-values`, written as `shape`, judged by
/// that document's preparation: the fallback it fills `region` with, or the
/// failure. An empty `shape` writes no declaration.
fn prepared_prompt_defaults(shape: &str) -> Result<Value, CompositionError> {
    let declaration = if shape.is_empty() { String::new() } else { format!("default-values: {shape}\n") };
    let prompt = format!("---\nagent: claude\n{declaration}---\nRegion {{{{ region }}}}.\n");
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("p.md");
    fs::write(&path, &prompt).unwrap();
    let written = files_in(dir.path());
    let source = ResolvedCompositionSource {
        original_ref: path.display().to_string(),
        resolved_path: path,
        original_text: prompt.clone(),
        markdown: prompt.into(),
    };
    let prepared = prepare_direct(&source, PrepareOptions::new(crate::test_support::context_at(dir.path())));
    assert_eq!(files_in(dir.path()), written, "the preparation wrote a file");
    prepared.map(|prepared| prepared.effective_frontmatter["region"].clone())
}

#[test]
fn preparation_fills_a_prompts_own_fallback() {
    assert_eq!(prepared_prompt_defaults("{ region: west }").unwrap(), json!("west"));
}

#[test]
fn preparation_takes_no_fallback_from_an_absent_empty_or_null_entry() {
    assert_eq!(prepared_prompt_defaults("").unwrap(), Value::Null);
    assert_eq!(prepared_prompt_defaults("{}").unwrap(), Value::Null);
    assert_eq!(prepared_prompt_defaults("{ region: null }").unwrap(), Value::Null);
}

/// A malformed whole declaration is refused by the document's preparation,
/// at the property that wrote it, as the sequence grammar refuses it.
macro_rules! refused_prompt_defaults {
    ($($name:ident: $shape:expr => ($code:expr, $reason:expr, $property:expr);)*) => {$(
        #[test]
        fn $name() {
            let error = prepared_prompt_defaults($shape).expect_err("a refused declaration");
            let expected: Finding = ("document".into(), $code.into(), $reason.into(), "p.md".into(), $property.into());
            assert_eq!(finding("document", &error), expected);
        }
    )*};
}

refused_prompt_defaults! {
    preparation_refuses_a_prompts_null_default_values: "null"
        => ("sequence/invalid-type", "default_values_not_mapping", "default-values");
    preparation_refuses_a_prompts_list_default_values: "[west]"
        => ("sequence/invalid-type", "default_values_not_mapping", "default-values");
    preparation_refuses_a_prompts_scalar_default_values: "west"
        => ("sequence/invalid-type", "default_values_not_mapping", "default-values");
    preparation_refuses_a_reserved_entry_in_a_prompts_default_values: "{ seq: 1 }"
        => ("sequence/not-allowed", "default_values_reserved_key", "default-values.seq");
}
