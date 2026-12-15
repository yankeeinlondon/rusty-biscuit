//! Which operations carry a value's files ([`evaluate_with_bindings`]).

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::{EvaluationLookup, evaluate, evaluate_with_bindings, parse};
use crate::markdown::compose::{FileValue, FileValueBindings, FileValueMode, value_origin::ValuePathSegment};

/// A document whose bound leaves are listed by dotted path.
struct BoundLookup {
    values: HashMap<String, Value>,
    files: FileValueBindings,
}

impl EvaluationLookup for BoundLookup {
    fn get(&self, path: &str) -> Option<Value> {
        let mut segments = path.strip_prefix("fm.").unwrap_or(path).split('.');
        let mut current = self.values.get(segments.next()?)?;
        for segment in segments {
            current = current.get(segment)?;
        }
        Some(current.clone())
    }

    fn file_bindings(&self, path: &str) -> FileValueBindings {
        super::document_file_bindings(&self.files, path)
    }
}

fn root() -> PathBuf {
    std::env::temp_dir().join("tracked-evaluation")
}

/// The file `reference` selects from [`root`], recorded at `property`.
fn file(reference: &str, property: &[ValuePathSegment]) -> FileValue {
    let context = biscuit_file::FileResolutionContext::new(root());
    let target = biscuit_file::FileReference::new(reference).unwrap().plan_local_target(&context).unwrap();
    FileValue::new(target, context, property.to_vec(), None, FileValueMode::PlannedLazy)
}

fn key(name: &str) -> ValuePathSegment {
    ValuePathSegment::Key(name.to_string())
}

fn index(at: usize) -> ValuePathSegment {
    ValuePathSegment::Index(at)
}

/// `spec` and `copy` both read `a.md` but only `spec` is bound;
/// `inputs` holds two equal strings, only the second bound (to `b.md`);
/// `nested.inner.path` is bound.
fn lookup() -> BoundLookup {
    let mut files = FileValueBindings::default();
    files.insert(vec![key("spec")], file("a.md", &[key("spec")]));
    files.insert(vec![key("inputs"), index(1)], file("b.md", &[key("inputs"), index(1)]));
    files.insert(vec![key("nested"), key("inner"), key("path")], file("c.md", &[key("nested")]));
    BoundLookup {
        values: HashMap::from([
            ("spec".to_string(), json!("a.md")),
            ("copy".to_string(), json!("a.md")),
            ("inputs".to_string(), json!(["same.md", "same.md"])),
            ("nested".to_string(), json!({"inner": {"path": "c.md", "label": "c"}})),
            ("pick".to_string(), json!(1)),
            ("on".to_string(), json!(true)),
        ]),
        files,
    }
}

/// The file bound to the whole result of `source`, as a path below [`root`].
fn bound(source: &str) -> Option<PathBuf> {
    let lookup = lookup();
    let result = evaluate_with_bindings(&parse(source).unwrap(), &lookup).unwrap();
    result.file_value().map(|file| file.path().strip_prefix(root()).unwrap().to_path_buf())
}

fn evaluated(source: &str) -> crate::markdown::compose::EvaluatedValue {
    evaluate_with_bindings(&parse(source).unwrap(), &lookup()).unwrap()
}

#[test]
fn a_property_read_carries_its_file_and_an_equal_plain_string_does_not() {
    assert_eq!(bound("spec"), Some(PathBuf::from("a.md")));
    assert_eq!(bound("fm.spec"), Some(PathBuf::from("a.md")));
    assert_eq!(bound("copy"), None);
    assert_eq!(bound("'a.md'"), None);
}

#[test]
fn plain_evaluation_returns_the_spelling() {
    let lookup = lookup();
    assert_eq!(evaluate(&parse("spec").unwrap(), &lookup).unwrap(), json!("a.md"));
    assert_eq!(evaluate(&parse("inputs[1]").unwrap(), &lookup).unwrap(), json!("same.md"));
}

#[test]
fn members_and_computed_indices_select_the_file_of_their_occurrence() {
    assert_eq!(bound("nested.inner.path"), Some(PathBuf::from("c.md")));
    assert_eq!(bound("nested['inner'].path"), Some(PathBuf::from("c.md")));
    assert_eq!(bound("(nested.inner).path"), Some(PathBuf::from("c.md")));
    assert_eq!(bound("nested.inner.label"), None);
    // Two equal strings: only the bound occurrence carries a file.
    assert_eq!(bound("inputs[0]"), None);
    assert_eq!(bound("inputs[1]"), Some(PathBuf::from("b.md")));
    assert_eq!(bound("inputs[pick]"), Some(PathBuf::from("b.md")));
    assert_eq!(bound("inputs[-1]"), Some(PathBuf::from("b.md")));
    assert_eq!(bound("inputs[2]"), None);
}

#[test]
fn a_chosen_branch_passes_its_file_on() {
    assert_eq!(bound("on ? spec : copy"), Some(PathBuf::from("a.md")));
    assert_eq!(bound("!on ? spec : copy"), None);
    assert_eq!(bound("missing || spec"), Some(PathBuf::from("a.md")));
    assert_eq!(bound("copy || spec"), None);
    assert_eq!(bound("try(spec, copy)"), Some(PathBuf::from("a.md")));
}

#[test]
fn new_text_is_bound_to_nothing() {
    assert_eq!(bound("spec + ''"), None);
    assert_eq!(bound("lower(spec)"), None);
    assert_eq!(evaluated("spec + ''").value(), &json!("a.md"));
}

#[test]
fn constructors_and_spreads_place_files_at_their_new_positions() {
    let array = evaluated("[copy, spec, inputs[1]]");
    assert_eq!(array.value(), &json!(["a.md", "a.md", "same.md"]));
    assert!(array.binding_at(&[index(0)]).is_none());
    assert!(array.binding_at(&[index(1)]).is_some_and(|file| file.path().ends_with("a.md")));
    assert!(array.binding_at(&[index(2)]).is_some_and(|file| file.path().ends_with("b.md")));

    let object = evaluated("{ first: spec, ...nested.inner, label: 'x' }");
    assert!(object.binding_at(&[key("first")]).is_some_and(|file| file.path().ends_with("a.md")));
    assert!(object.binding_at(&[key("path")]).is_some_and(|file| file.path().ends_with("c.md")));
    assert!(object.binding_at(&[key("label")]).is_none());

    // A later entry replaces an earlier one's value and its file.
    let replaced = evaluated("{ ...nested.inner, path: 'c.md' }");
    assert_eq!(replaced.value()["path"], json!("c.md"));
    assert!(replaced.bindings().is_empty());
}

#[test]
fn map_and_filter_keep_each_item_file_at_its_output_index() {
    let mapped = evaluated("map(inputs, item => item)");
    assert!(mapped.binding_at(&[index(0)]).is_none());
    assert!(mapped.binding_at(&[index(1)]).is_some_and(|file| file.path().ends_with("b.md")));

    let kept = evaluated("filter(inputs, item => item == 'same.md')");
    assert_eq!(kept.value(), &json!(["same.md", "same.md"]));
    assert!(kept.binding_at(&[index(0)]).is_none());
    assert!(kept.binding_at(&[index(1)]).is_some_and(|file| file.path().ends_with("b.md")));

    // A mapped string transform builds new text.
    let transformed = evaluated("map(inputs, item => upper(item))");
    assert!(transformed.bindings().is_empty());
}

#[test]
fn a_filter_renumbers_the_items_it_keeps() {
    let mut files = FileValueBindings::default();
    files.insert(vec![key("list"), index(2)], file("z.md", &[key("list"), index(2)]));
    let lookup = BoundLookup {
        values: HashMap::from([("list".to_string(), json!(["x.md", "drop", "z.md"]))]),
        files,
    };
    let kept = evaluate_with_bindings(&parse("filter(list, item => item != 'drop')").unwrap(), &lookup).unwrap();
    assert_eq!(kept.value(), &json!(["x.md", "z.md"]));
    assert!(kept.binding_at(&[index(0)]).is_none());
    assert!(kept.binding_at(&[index(1)]).is_some_and(|file| file.path().ends_with("z.md")));
}

#[test]
fn a_lexical_local_shadows_the_document_file_it_hides() {
    // `spec` the callback parameter is an unbound item, not the document's file.
    let shadowed = evaluated("map(['a.md'], spec => spec)");
    assert!(shadowed.bindings().is_empty());
    // A destructured field of a bound object item keeps its file.
    let mut files = FileValueBindings::default();
    files.insert(vec![key("rows"), index(0), key("path")], file("r.md", &[key("rows")]));
    let lookup = BoundLookup {
        values: HashMap::from([("rows".to_string(), json!([{"path": "r.md"}]))]),
        files,
    };
    let fields = evaluate_with_bindings(&parse("map(rows, { path } => path)").unwrap(), &lookup).unwrap();
    assert!(fields.binding_at(&[index(0)]).is_some_and(|file| file.path().ends_with("r.md")));
}
