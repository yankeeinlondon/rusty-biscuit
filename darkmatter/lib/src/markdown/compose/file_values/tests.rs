use std::collections::HashMap;
use std::path::PathBuf;

use biscuit_file::{FileReference, FileResolutionContext};
use serde_json::json;

use super::*;
use crate::markdown::compose::context::effective_state;

fn key(name: &str) -> ValuePathSegment {
    ValuePathSegment::Key(name.to_string())
}

fn index(at: usize) -> ValuePathSegment {
    ValuePathSegment::Index(at)
}

/// A planned file under a fixed absolute root, distinct per `name`. Planning
/// probes nothing, so the root need not exist.
fn file(name: &str) -> FileValue {
    let root = if cfg!(windows) { PathBuf::from(r"C:\work\repo") } else { PathBuf::from("/work/repo") };
    let context = FileResolutionContext::from_snapshot(&root, None, HashMap::new());
    let target = FileReference::new(name).unwrap().plan_local_target(&context).unwrap();
    FileValue::new(target, context, vec![key("spec")], None, FileValueMode::PlannedLazy)
}

fn bound(value: serde_json::Value, bindings: &[(Vec<ValuePathSegment>, &FileValue)]) -> EvaluatedValue {
    let mut map = FileValueBindings::new();
    for (path, file) in bindings {
        map.insert(path.clone(), (*file).clone());
    }
    EvaluatedValue::new(value, map)
}

fn paths(value: &EvaluatedValue) -> Vec<(Vec<ValuePathSegment>, PathBuf)> {
    value.bindings().iter().map(|(path, file)| (path.to_vec(), file.path().to_path_buf())).collect()
}

#[test]
fn a_file_value_keeps_its_selection_and_supplier_apart_from_the_text() {
    let spec = file("sub/mod.md");

    assert!(spec.path().ends_with("sub/mod.md"));
    assert_eq!(spec.reference(), "sub/mod.md");
    assert_eq!(spec.property(), [key("spec")]);
    assert_eq!(spec.mode(), FileValueMode::PlannedLazy);
    assert!(spec.supplier().is_none());

    let value = EvaluatedValue::file("sub/mod.md", spec.clone());
    assert_eq!(value.value(), &json!("sub/mod.md"));
    assert_eq!(value.file_value(), Some(&spec));
    assert!(EvaluatedValue::plain(json!("sub/mod.md")).file_value().is_none());
}

#[test]
fn json_pointers_escape_tilde_and_slash_in_nested_keys() {
    assert_eq!(pointer_of(&[]), "");
    assert_eq!(pointer_of(&[key("a/b"), key("c~d"), index(2), key("")]), "/a~1b/c~0d/2/");

    let spec = file("x.md");
    let value = bound(json!({"a/b": {"c~d": ["", "", "x.md"]}}), &[(vec![key("a/b"), key("c~d"), index(2)], &spec)]);
    let pointers: Vec<_> = value.bindings().pointers().map(|(pointer, file)| (pointer, file.clone())).collect();
    assert_eq!(pointers, [("/a~1b/c~0d/2".to_string(), spec)]);
}

#[test]
fn bindings_are_kept_only_at_string_leaves() {
    let spec = file("x.md");
    let value = bound(
        json!({"text": "x.md", "number": 1, "list": ["x.md"], "nested": {"k": "x.md"}}),
        &[
            (vec![key("text")], &spec),
            (vec![key("number")], &spec),
            (vec![key("list")], &spec),
            (vec![key("missing")], &spec),
            (vec![key("nested"), key("k")], &spec),
        ],
    );

    assert_eq!(
        value.bindings().iter().map(|(path, _)| path.to_vec()).collect::<Vec<_>>(),
        [vec![key("nested"), key("k")], vec![key("text")]]
    );
    assert!(EvaluatedValue::default().bindings().is_empty());
}

#[test]
fn selecting_a_member_or_item_carries_its_descendants() {
    let (a, b) = (file("a.md"), file("b.md"));
    let value = bound(
        json!({"files": [{"path": "a.md"}, {"path": "b.md"}], "other": "a.md"}),
        &[(vec![key("files"), index(0), key("path")], &a), (vec![key("files"), index(1), key("path")], &b)],
    );

    let second = value.select(&[key("files"), index(1)]).unwrap();
    assert_eq!(second.value(), &json!({"path": "b.md"}));
    assert_eq!(second.binding_at(&[key("path")]), Some(&b));
    let leaf = value.select(&[key("files"), index(0), key("path")]).unwrap();
    assert_eq!(leaf.file_value(), Some(&a));
    assert!(value.select(&[key("other")]).unwrap().file_value().is_none());
    assert!(value.select(&[key("files"), index(5)]).is_none());
}

/// Equal text is not the same occurrence: an ordinary write clears the
/// identity it replaces, and a bound write installs its own.
#[test]
fn a_write_replaces_the_binding_even_with_equal_text() {
    let (old, new) = (file("sub/mod.md"), file("docs/sub/mod.md"));
    let mut state = bound(json!({"spec": "sub/mod.md", "nested": {"spec": "sub/mod.md"}}), &[
        (vec![key("spec")], &old),
        (vec![key("nested"), key("spec")], &old),
    ]);

    assert!(state.set_at(&[key("spec")], EvaluatedValue::plain(json!("sub/mod.md"))));
    assert_eq!(state.value()["spec"], json!("sub/mod.md"));
    assert!(state.binding_at(&[key("spec")]).is_none());

    assert!(state.set_at(&[key("nested")], EvaluatedValue::new(json!({"spec": "sub/mod.md"}), {
        let mut bindings = FileValueBindings::new();
        bindings.insert(vec![key("spec")], new.clone());
        bindings
    })));
    assert_eq!(state.binding_at(&[key("nested"), key("spec")]), Some(&new));

    assert!(state.set_at(&[key("added")], EvaluatedValue::file("x.md", old.clone())));
    assert_eq!(state.binding_at(&[key("added")]), Some(&old));
}

#[test]
fn a_write_that_cannot_land_changes_nothing() {
    let spec = file("x.md");
    let mut state = bound(json!({"spec": "x.md", "list": []}), &[(vec![key("spec")], &spec)]);
    let before = state.clone();

    assert!(!state.set_at(&[key("missing"), key("deep")], EvaluatedValue::plain(json!(1))));
    assert!(!state.set_at(&[key("spec"), key("deep")], EvaluatedValue::plain(json!(1))));
    assert!(!state.set_at(&[key("list"), index(0)], EvaluatedValue::plain(json!(1))));
    assert_eq!(state, before);
}

#[test]
fn writing_a_container_over_a_bound_leaf_drops_that_leafs_binding() {
    let spec = file("x.md");
    let mut bindings = FileValueBindings::new();
    bindings.insert(vec![key("spec")], spec.clone());
    bindings.insert(vec![key("spec"), key("inner")], spec.clone());

    assert_eq!(bindings.iter().map(|(path, _)| path.to_vec()).collect::<Vec<_>>(), [vec![key("spec"), key("inner")]]);
    bindings.insert(vec![key("spec")], spec);
    assert_eq!(bindings.iter().map(|(path, _)| path.to_vec()).collect::<Vec<_>>(), [vec![key("spec")]]);
}

#[test]
fn removing_a_member_or_item_drops_and_renumbers_bindings() {
    let (a, b, c) = (file("a.md"), file("b.md"), file("c.md"));
    let mut state = bound(json!({"list": ["a.md", "b.md", "c.md"], "spec": "a.md"}), &[
        (vec![key("list"), index(0)], &a),
        (vec![key("list"), index(1)], &b),
        (vec![key("list"), index(2)], &c),
        (vec![key("spec")], &a),
    ]);

    let removed = state.remove_at(&[key("list"), index(1)]).unwrap();
    assert_eq!(removed.file_value(), Some(&b));
    assert_eq!(state.value()["list"], json!(["a.md", "c.md"]));
    assert_eq!(state.binding_at(&[key("list"), index(1)]), Some(&c));
    assert!(state.binding_at(&[key("list"), index(2)]).is_none());

    state.remove_at(&[key("spec")]).unwrap();
    assert!(state.value().get("spec").is_none());
    assert!(state.binding_at(&[key("spec")]).is_none());
    assert!(state.remove_at(&[key("spec")]).is_none());
}

#[test]
fn append_and_prepend_renumber_by_input_position() {
    let (a, b, x, y) = (file("a.md"), file("b.md"), file("x.md"), file("y.md"));
    let mut state = bound(json!({"list": ["a.md", "b.md"]}), &[
        (vec![key("list"), index(0)], &a),
        (vec![key("list"), index(1)], &b),
    ]);

    assert!(state.prepend_items(&[key("list")], bound(json!(["x.md", "plain"]), &[(vec![index(0)], &x)])));
    assert!(state.append_items(&[key("list")], bound(json!(["plain", "y.md"]), &[(vec![index(1)], &y)])));

    assert_eq!(state.value()["list"], json!(["x.md", "plain", "a.md", "b.md", "plain", "y.md"]));
    let list = [key("list")];
    assert_eq!(
        paths(&state),
        [
            (vec![list[0].clone(), index(0)], x.path().to_path_buf()),
            (vec![list[0].clone(), index(2)], a.path().to_path_buf()),
            (vec![list[0].clone(), index(3)], b.path().to_path_buf()),
            (vec![list[0].clone(), index(5)], y.path().to_path_buf()),
        ]
    );
    assert!(!state.append_items(&[key("missing")], EvaluatedValue::plain(json!([]))));
    assert!(!state.append_items(&list, EvaluatedValue::plain(json!("not a list"))));
}

/// Equal strings at different positions keep their own files through a
/// filter and a reorder.
#[test]
fn filtering_and_reordering_keep_each_items_own_file() {
    let (first, second) = (file("one/same.md"), file("two/same.md"));
    let mut state = bound(json!(["same.md", "drop", "same.md"]), &[(vec![index(0)], &first), (vec![index(2)], &second)]);

    assert!(state.filter_items(&[], |_, item| item != "drop"));
    assert_eq!(state.value(), &json!(["same.md", "same.md"]));
    assert_eq!(state.binding_at(&[index(0)]), Some(&first));
    assert_eq!(state.binding_at(&[index(1)]), Some(&second));

    let (value, mut bindings) = state.into_parts();
    bindings.reindex(&[], &[Some(1), None, Some(0)]);
    let reordered = EvaluatedValue::new(json!(["same.md", "new", "same.md"]), bindings);
    assert_eq!(reordered.binding_at(&[index(0)]), Some(&second));
    assert!(reordered.binding_at(&[index(1)]).is_none());
    assert_eq!(reordered.binding_at(&[index(2)]), Some(&first));
    assert_eq!(value, json!(["same.md", "same.md"]));
}

/// The tracked merge produces exactly the untracked merge's JSON and takes
/// each leaf's file from the side that won it.
#[test]
fn a_merge_takes_each_leafs_binding_from_its_winner() {
    let (base_spec, base_deep, over_spec, over_only) = (file("b/spec.md"), file("b/deep.md"), file("o/spec.md"), file("o/only.md"));
    let base = bound(json!({"spec": "spec.md", "nested": {"deep": "deep.md", "keep": "deep.md"}, "unset": null}), &[
        (vec![key("spec")], &base_spec),
        (vec![key("nested"), key("deep")], &base_deep),
        (vec![key("nested"), key("keep")], &base_deep),
    ]);
    let overlay = bound(json!({"spec": "spec.md", "nested": {"deep": null}, "only": "only.md", "unset": "only.md"}), &[
        (vec![key("spec")], &over_spec),
        (vec![key("only")], &over_only),
        (vec![key("unset")], &over_only),
    ]);

    for winner in [ConflictWinner::Base, ConflictWinner::Overlay] {
        let merged = deep_merge(&base, &overlay, winner);
        assert_eq!(merged.value(), &effective_state::deep_merge(base.value(), overlay.value(), winner), "{winner:?}");
        // A null on either side yields to the other side's value and file.
        assert_eq!(merged.binding_at(&[key("nested"), key("deep")]), Some(&base_deep), "{winner:?}");
        assert_eq!(merged.binding_at(&[key("unset")]), Some(&over_only), "{winner:?}");
        assert_eq!(merged.binding_at(&[key("nested"), key("keep")]), Some(&base_deep), "{winner:?}");
        assert_eq!(merged.binding_at(&[key("only")]), Some(&over_only), "{winner:?}");
    }
    assert_eq!(deep_merge(&base, &overlay, ConflictWinner::Base).binding_at(&[key("spec")]), Some(&base_spec));
    assert_eq!(deep_merge(&base, &overlay, ConflictWinner::Overlay).binding_at(&[key("spec")]), Some(&over_spec));

    // A winning plain value clears the loser's file even with equal text.
    let plain = EvaluatedValue::plain(json!({"spec": "spec.md"}));
    assert!(deep_merge(&base, &plain, ConflictWinner::Overlay).binding_at(&[key("spec")]).is_none());
}
