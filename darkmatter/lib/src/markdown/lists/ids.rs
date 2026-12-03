//! Row identity: the five fields Darkmatter generates onto every rendered
//! row (`id`, `index`, `count`, `is_first`, `is_last`) and the ID rule they
//! share with Claudine's foreign-data normalization.
//!
//! An ID is the row name dasherized: lowercase alphanumerics, every run of
//! anything else one `-`, no leading or trailing `-`, and `state` for a name
//! with no alphanumerics. A later row whose ID is taken gets the first free
//! `-2`, `-3`, … suffix, so `[a, a-2, a]` is `[a, a-2, a-3]`.

use std::collections::HashSet;

use serde_json::{Map, Value};

/// The keys Darkmatter generates onto every rendered row, in the order they
/// are added. No row or template may author one of them.
pub const GENERATED_KEYS: [&str; 5] = ["id", "index", "count", "is_first", "is_last"];

/// Whether `key` is one of [`GENERATED_KEYS`].
#[must_use]
pub fn is_generated_key(key: &str) -> bool {
    GENERATED_KEYS.contains(&key)
}

/// A row name's ID token, before any collision suffix.
#[must_use]
pub fn dasherize(name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.extend(ch.to_lowercase());
        } else {
            pending_dash = true;
        }
    }
    if out.is_empty() { "state".to_string() } else { out }
}

/// Collision-free IDs for `names`, in order.
#[must_use]
pub fn allocate_ids<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut used: HashSet<String> = HashSet::new();
    names
        .into_iter()
        .map(|name| {
            let base = dasherize(name);
            let mut candidate = base.clone();
            let mut suffix = 2u64;
            while used.contains(&candidate) {
                candidate = format!("{base}-{suffix}");
                suffix += 1;
            }
            used.insert(candidate.clone());
            candidate
        })
        .collect()
}

/// The generated fields of one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowMetadata {
    pub id: String,
    /// One-based position among the rows the metadata was allocated for.
    pub index: usize,
    pub count: usize,
    pub is_first: bool,
    pub is_last: bool,
}

impl RowMetadata {
    /// Adds the five generated fields to `row`, after its other keys.
    pub fn write_into(&self, row: &mut Map<String, Value>) {
        row.insert("id".into(), Value::String(self.id.clone()));
        row.insert("index".into(), Value::from(self.index));
        row.insert("count".into(), Value::from(self.count));
        row.insert("is_first".into(), Value::Bool(self.is_first));
        row.insert("is_last".into(), Value::Bool(self.is_last));
    }
}

/// The generated fields of rows named `names`, in order.
#[must_use]
pub fn allocate_row_metadata<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<RowMetadata> {
    let ids = allocate_ids(names);
    let count = ids.len();
    ids.into_iter()
        .enumerate()
        .map(|(position, id)| RowMetadata {
            id,
            index: position + 1,
            count,
            is_first: position == 0,
            is_last: position + 1 == count,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collisions_take_the_first_free_suffix() {
        assert_eq!(allocate_ids(["a", "a-2", "a"]), ["a", "a-2", "a-3"]);
        assert_eq!(allocate_ids(["A b", "a  B", "a-b"]), ["a-b", "a-b-2", "a-b-3"]);
    }

    #[test]
    fn punctuation_only_falls_back_and_unicode_lowercases() {
        assert_eq!(dasherize("!!!"), "state");
        assert_eq!(dasherize(""), "state");
        assert_eq!(dasherize("  Ünïcode — Näme  "), "ünïcode-näme");
        assert_eq!(dasherize("日本 語"), "日本-語");
        assert_eq!(allocate_ids(["?", "!"]), ["state", "state-2"]);
    }
}
