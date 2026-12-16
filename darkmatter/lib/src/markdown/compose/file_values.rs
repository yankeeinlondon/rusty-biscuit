//! Selected local files carried beside the text that names them.
//!
//! A resolved `file` value has two channels: its **spelling**, the string a
//! reader sees in frontmatter, prose, comparisons, and shell arguments, and its
//! **identity**, the entry the schema selected and the context that selected
//! it, which a file operand uses. The spelling lives in the ordinary
//! [`serde_json::Value`]; the identity is a [`FileValue`] bound to that
//! string's position by a [`FileValueBindings`] map. An [`EvaluatedValue`]
//! pairs the two.
//!
//! Identity belongs to one occurrence, never to a string: two equal strings
//! can name different files, and a plain string equal to a file's spelling
//! is still a plain string. So every operation that moves a value moves its
//! bindings with it, and every write replaces or removes the bindings of what
//! it overwrote, even when the new text is equal.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use biscuit_file::{FileResolutionContext, SelectedLocalTarget};
use serde_json::Value;

use super::context::effective_state::ConflictWinner;
use super::value_origin::{Supplier, ValuePathSegment};

/// How a [`FileValue`] selected its entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileValueMode {
    /// Resolution found an existing regular file.
    Eager,
    /// The first planned candidate was chosen without probing; the entry may
    /// not exist yet.
    PlannedLazy,
}

/// The identity of one resolved `file` value: the entry a schema selected,
/// the context that selected it, and who supplied it.
///
/// Cheap to clone. Holding one grants no file access: a consumer still
/// applies its own admission checks and
/// [`SelectedLocalTarget::check_containment`] before touching the entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileValue(Arc<FileValueInner>);

#[derive(Debug, PartialEq, Eq)]
struct FileValueInner {
    target: SelectedLocalTarget,
    context: FileResolutionContext,
    property: Vec<ValuePathSegment>,
    supplier: Option<Supplier>,
    mode: FileValueMode,
}

impl FileValue {
    /// The identity of the file `target` selected for the value at `property`
    /// while resolving in `context`. `supplier` is the caller or action that
    /// supplied the value, `None` when the document wrote it.
    pub fn new(
        target: SelectedLocalTarget,
        context: FileResolutionContext,
        property: Vec<ValuePathSegment>,
        supplier: Option<Supplier>,
        mode: FileValueMode,
    ) -> Self {
        Self(Arc::new(FileValueInner { target, context, property, supplier, mode }))
    }

    #[allow(missing_docs)]
    pub fn target(&self) -> &SelectedLocalTarget {
        &self.0.target
    }

    /// The selected entry; see [`SelectedLocalTarget::path`].
    pub fn path(&self) -> &Path {
        self.0.target.path()
    }

    /// The reference as the supplier wrote it.
    pub fn reference(&self) -> &str {
        self.0.target.reference()
    }

    /// The context the reference was resolved in.
    pub fn context(&self) -> &FileResolutionContext {
        &self.0.context
    }

    /// The property, from the frontmatter root, whose schema selected the
    /// file. A copy keeps the property it was selected at, wherever it is
    /// bound now.
    pub fn property(&self) -> &[ValuePathSegment] {
        &self.0.property
    }

    /// The top-level property [`Self::property`] starts at.
    pub fn top_level_property(&self) -> Option<&str> {
        match self.0.property.first() {
            Some(ValuePathSegment::Key(key)) => Some(key),
            _ => None,
        }
    }

    #[allow(missing_docs)]
    pub fn supplier(&self) -> Option<&Supplier> {
        self.0.supplier.as_ref()
    }

    #[allow(missing_docs)]
    pub fn mode(&self) -> FileValueMode {
        self.0.mode
    }
}

/// The [`FileValue`]s bound to the string leaves of one JSON value, keyed by
/// their path from that value's root (the empty path for a scalar).
///
/// Sparse: only leaves a schema selected as files appear, and a value with
/// none (the common case) holds an empty map.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileValueBindings(BTreeMap<Vec<ValuePathSegment>, FileValue>);

impl FileValueBindings {
    #[allow(missing_docs)]
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(missing_docs)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[allow(missing_docs)]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The bindings in path order.
    pub fn iter(&self) -> impl Iterator<Item = (&[ValuePathSegment], &FileValue)> {
        self.0.iter().map(|(path, value)| (path.as_slice(), value))
    }

    /// The bindings keyed by RFC 6901 JSON Pointer (`/a~1b/0` for key
    /// `a/b`, item 0), in path order.
    pub fn pointers(&self) -> impl Iterator<Item = (String, &FileValue)> {
        self.0.iter().map(|(path, value)| (pointer_of(path), value))
    }

    /// The binding of the leaf at `path`.
    pub fn get(&self, path: &[ValuePathSegment]) -> Option<&FileValue> {
        self.0.get(path)
    }

    /// Binds the leaf at `path`, dropping any binding the write displaces: one
    /// at or below `path`, or above it (that position now holds a container).
    pub fn insert(&mut self, path: Vec<ValuePathSegment>, value: FileValue) {
        self.remove_subtree(&path);
        self.remove_ancestors(&path);
        self.0.insert(path, value);
    }

    /// Drops every binding at or below `path`.
    pub fn remove_subtree(&mut self, path: &[ValuePathSegment]) {
        self.0.retain(|bound, _| !bound.starts_with(path));
    }

    /// The bindings at or below `path`, with `path` removed from their keys:
    /// what a member selection or index carries.
    pub fn select(&self, path: &[ValuePathSegment]) -> Self {
        Self(
            self.0
                .iter()
                .filter_map(|(bound, value)| bound.strip_prefix(path).map(|rest| (rest.to_vec(), value.clone())))
                .collect(),
        )
    }

    /// These bindings placed under `prefix`.
    #[must_use]
    pub fn prefixed(self, prefix: &[ValuePathSegment]) -> Self {
        if prefix.is_empty() {
            return self;
        }
        Self(
            self.0
                .into_iter()
                .map(|(path, value)| (prefix.iter().cloned().chain(path).collect(), value))
                .collect(),
        )
    }

    /// Replaces everything bound at or below `path` with `with`, whose keys
    /// are relative to `path`: the bindings of a write at that position.
    pub fn replace(&mut self, path: &[ValuePathSegment], with: Self) {
        self.remove_subtree(path);
        self.remove_ancestors(path);
        self.0.extend(with.prefixed(path).0);
    }

    /// `value` with each string leaf these bindings cover replaced by its
    /// selected entry's absolute path: what a check that must address the
    /// selected file, rather than look its spelling up again, reads.
    pub fn operands<'a>(&self, value: &'a serde_json::Value) -> std::borrow::Cow<'a, serde_json::Value> {
        crate::markdown::compose::context::options::operand_of(value, self)
    }

    /// Keeps the bindings `keep` accepts.
    pub fn retain(&mut self, mut keep: impl FnMut(&[ValuePathSegment], &FileValue) -> bool) {
        self.0.retain(|path, value| keep(path, value));
    }

    /// Renumbers the items of the list at `list` after an operation that built
    /// a new list from it: item `i` of the new list came from old item
    /// `sources[i]`, or is new (`None`) and has no binding from the old list.
    /// Bindings of old items that did not survive are dropped.
    pub fn reindex(&mut self, list: &[ValuePathSegment], sources: &[Option<usize>]) {
        let moved: Vec<(Vec<ValuePathSegment>, FileValue)> = sources
            .iter()
            .enumerate()
            .filter_map(|(new, old)| old.map(|old| (new, old)))
            .flat_map(|(new, old)| {
                let mut from = list.to_vec();
                from.push(ValuePathSegment::Index(old));
                let mut to = list.to_vec();
                to.push(ValuePathSegment::Index(new));
                self.select(&from).prefixed(&to).0
            })
            .collect();
        self.0.retain(|path, _| !(path.len() > list.len() && path.starts_with(list)));
        self.0.extend(moved);
    }

    fn remove_ancestors(&mut self, path: &[ValuePathSegment]) {
        for depth in 0..path.len() {
            self.0.remove(&path[..depth]);
        }
    }
}

/// `path` as an RFC 6901 JSON Pointer (`/a~1b/0` for key `a/b`, item 0),
/// spelled by the schema language's encoder.
pub(crate) fn pointer_of(path: &[ValuePathSegment]) -> String {
    let segments: Vec<simplified_schema::coercion::PathSegment> = path
        .iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => simplified_schema::coercion::PathSegment::Key(key.clone()),
            ValuePathSegment::Index(index) => simplified_schema::coercion::PathSegment::Index(*index),
        })
        .collect();
    simplified_schema::coercion::json_pointer(&segments)
}

/// A JSON value with the [`FileValue`]s bound to its string leaves.
///
/// [`value`](Self::value) is what text and serialization read: a file's
/// spelling is an ordinary string there. [`binding_at`](Self::binding_at) is
/// what a file operand reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EvaluatedValue {
    value: Value,
    bindings: FileValueBindings,
}

impl EvaluatedValue {
    /// `value` with bindings relative to its root. A binding whose path does
    /// not reach a string leaf of `value` is dropped.
    pub fn new(value: Value, mut bindings: FileValueBindings) -> Self {
        bindings.retain(|path, _| matches!(value_at(&value, path), Some(Value::String(_))));
        Self { value, bindings }
    }

    /// A value no file is bound to.
    pub fn plain(value: Value) -> Self {
        Self { value, bindings: FileValueBindings::default() }
    }

    /// The list of `items`, each keeping its files at its position.
    pub fn array(items: Vec<Self>) -> Self {
        let mut bindings = FileValueBindings::default();
        let mut values = Vec::with_capacity(items.len());
        for (index, item) in items.into_iter().enumerate() {
            let (value, item_bindings) = item.into_parts();
            if !item_bindings.is_empty() {
                bindings.0.extend(item_bindings.prefixed(&[ValuePathSegment::Index(index)]).0);
            }
            values.push(value);
        }
        Self { value: Value::Array(values), bindings }
    }

    /// The string `spelling` bound to `file`.
    pub fn file(spelling: impl Into<String>, file: FileValue) -> Self {
        let mut bindings = FileValueBindings::default();
        bindings.insert(Vec::new(), file);
        Self { value: Value::String(spelling.into()), bindings }
    }

    #[allow(missing_docs)]
    pub fn value(&self) -> &Value {
        &self.value
    }

    #[allow(missing_docs)]
    pub fn into_value(self) -> Value {
        self.value
    }

    #[allow(missing_docs)]
    pub fn bindings(&self) -> &FileValueBindings {
        &self.bindings
    }

    #[allow(missing_docs)]
    pub fn into_parts(self) -> (Value, FileValueBindings) {
        (self.value, self.bindings)
    }

    /// The file bound to the leaf at `path`.
    pub fn binding_at(&self, path: &[ValuePathSegment]) -> Option<&FileValue> {
        self.bindings.get(path)
    }

    /// The file bound to this value itself, when it is a bound string.
    pub fn file_value(&self) -> Option<&FileValue> {
        self.bindings.get(&[])
    }

    /// The member or item at `path` with its bindings, or `None` when the
    /// path reaches nothing.
    pub fn select(&self, path: &[ValuePathSegment]) -> Option<Self> {
        let value = value_at(&self.value, path)?.clone();
        Some(Self { value, bindings: self.bindings.select(path) })
    }

    /// Writes `with` at `path`, replacing the value there and every binding
    /// at or below it, even when the new text is equal. The last key of
    /// `path` may be missing from its mapping and is then added; returns
    /// `false`, writing nothing, when any other step is missing, passes
    /// through a scalar, or is past the end of a list.
    pub fn set_at(&mut self, path: &[ValuePathSegment], with: Self) -> bool {
        let slot = match path.split_last() {
            None => &mut self.value,
            Some((last, parent)) => match (slot_at(&mut self.value, parent), last) {
                (Some(Value::Object(map)), ValuePathSegment::Key(key)) => map.entry(key.clone()).or_insert(Value::Null),
                (Some(Value::Array(items)), ValuePathSegment::Index(index)) => match items.get_mut(*index) {
                    Some(slot) => slot,
                    None => return false,
                },
                _ => return false,
            },
        };
        *slot = with.value;
        self.bindings.replace(path, with.bindings);
        true
    }

    /// Removes the member or item at `path` with its bindings; a removed
    /// item renumbers the bindings of the items after it.
    pub fn remove_at(&mut self, path: &[ValuePathSegment]) -> Option<Self> {
        let (last, parent) = path.split_last()?;
        let removed = self.select(path)?;
        match (slot_at(&mut self.value, parent)?, last) {
            (Value::Object(map), ValuePathSegment::Key(key)) => {
                map.shift_remove(key);
                self.bindings.remove_subtree(path);
            }
            (Value::Array(items), ValuePathSegment::Index(index)) => {
                let before = items.len();
                items.remove(*index);
                let sources: Vec<Option<usize>> = (0..before).filter(|old| old != index).map(Some).collect();
                self.bindings.reindex(parent, &sources);
            }
            _ => return None,
        }
        Some(removed)
    }

    /// Appends the items of the list `items` to the list at `path`; `false`,
    /// changing nothing, when either is not a list.
    pub fn append_items(&mut self, path: &[ValuePathSegment], items: Self) -> bool {
        self.splice_items(path, items, false)
    }

    /// Prepends the items of the list `items` to the list at `path`,
    /// renumbering the bindings already there; `false`, changing nothing,
    /// when either is not a list.
    pub fn prepend_items(&mut self, path: &[ValuePathSegment], items: Self) -> bool {
        self.splice_items(path, items, true)
    }

    /// Keeps the items of the list at `path` that `keep` accepts, renumbering
    /// the bindings of the survivors; `false` when there is no list there.
    pub fn filter_items(&mut self, path: &[ValuePathSegment], mut keep: impl FnMut(usize, &Value) -> bool) -> bool {
        let Some(Value::Array(items)) = slot_at(&mut self.value, path) else {
            return false;
        };
        let mut sources = Vec::new();
        let mut kept = Vec::new();
        for (index, item) in std::mem::take(items).into_iter().enumerate() {
            if keep(index, &item) {
                sources.push(Some(index));
                kept.push(item);
            }
        }
        *items = kept;
        self.bindings.reindex(path, &sources);
        true
    }

    fn splice_items(&mut self, path: &[ValuePathSegment], items: Self, front: bool) -> bool {
        let (Value::Array(added), added_bindings) = (items.value, items.bindings) else {
            return false;
        };
        let Some(Value::Array(list)) = slot_at(&mut self.value, path) else {
            return false;
        };
        let (old_len, new_len) = (list.len(), added.len());
        let offset = if front { new_len } else { 0 };
        let added_offset = if front { 0 } else { old_len };
        if front {
            list.splice(0..0, added);
        } else {
            list.extend(added);
        }
        let sources: Vec<Option<usize>> =
            (0..old_len + new_len).map(|new| new.checked_sub(offset).filter(|old| *old < old_len)).collect();
        self.bindings.reindex(path, &sources);
        let mut renumbered = added_bindings;
        renumbered.reindex(&[], &(0..added_offset + new_len).map(|new| new.checked_sub(added_offset)).collect::<Vec<_>>());
        self.bindings.0.extend(renumbered.prefixed(path).0);
        true
    }
}

impl From<Value> for EvaluatedValue {
    fn from(value: Value) -> Self {
        Self::plain(value)
    }
}

/// [`deep_merge`](super::context::effective_state::deep_merge) over evaluated
/// values: the same merged JSON, with each leaf's bindings taken from the side
/// whose value won it.
#[allow(dead_code, reason = "the effective-state merge adopts it when composition binds files")]
pub(crate) fn deep_merge(base: &EvaluatedValue, overlay: &EvaluatedValue, winner: ConflictWinner) -> EvaluatedValue {
    let mut bindings = FileValueBindings::default();
    let value = merge_at(base, overlay, winner, &mut Vec::new(), &mut bindings);
    EvaluatedValue { value, bindings }
}

fn merge_at(
    base: &EvaluatedValue,
    overlay: &EvaluatedValue,
    winner: ConflictWinner,
    path: &mut Vec<ValuePathSegment>,
    bindings: &mut FileValueBindings,
) -> Value {
    let base_value = value_at(&base.value, path).unwrap_or(&Value::Null);
    let overlay_value = value_at(&overlay.value, path).unwrap_or(&Value::Null);
    match (base_value, overlay_value) {
        (Value::Object(base_obj), Value::Object(overlay_obj)) => {
            let mut merged = serde_json::Map::new();
            for key in base_obj.keys().chain(overlay_obj.keys().filter(|key| !base_obj.contains_key(*key))) {
                path.push(ValuePathSegment::Key(key.clone()));
                let next = match (base_obj.contains_key(key), overlay_obj.contains_key(key)) {
                    (true, true) => merge_at(base, overlay, winner, path, bindings),
                    (true, false) => take(base, path, bindings),
                    _ => take(overlay, path, bindings),
                };
                path.pop();
                merged.insert(key.clone(), next);
            }
            Value::Object(merged)
        }
        _ => {
            let (winning, losing) = match winner {
                ConflictWinner::Base => (base, overlay),
                ConflictWinner::Overlay => (overlay, base),
            };
            if value_at(&winning.value, path).is_none_or(Value::is_null) {
                take(losing, path, bindings)
            } else {
                take(winning, path, bindings)
            }
        }
    }
}

fn take(side: &EvaluatedValue, path: &[ValuePathSegment], bindings: &mut FileValueBindings) -> Value {
    bindings.0.extend(side.bindings.select(path).prefixed(path).0);
    value_at(&side.value, path).cloned().unwrap_or(Value::Null)
}

fn value_at<'v>(value: &'v Value, path: &[ValuePathSegment]) -> Option<&'v Value> {
    path.iter().try_fold(value, |current, segment| match (current, segment) {
        (Value::Object(map), ValuePathSegment::Key(key)) => map.get(key),
        (Value::Array(items), ValuePathSegment::Index(index)) => items.get(*index),
        _ => None,
    })
}

fn slot_at<'v>(value: &'v mut Value, path: &[ValuePathSegment]) -> Option<&'v mut Value> {
    path.iter().try_fold(value, |current, segment| match (current, segment) {
        (Value::Object(map), ValuePathSegment::Key(key)) => map.get_mut(key),
        (Value::Array(items), ValuePathSegment::Index(index)) => items.get_mut(*index),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
