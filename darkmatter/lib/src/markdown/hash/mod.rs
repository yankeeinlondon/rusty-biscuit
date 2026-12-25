//! Markdown-aware hashing.
//!
//! Two layers live here:
//!
//! - The historical [`Markdown::hash`] / [`Markdown::hash_frontmatter`] /
//!   [`Markdown::hash_body`] methods, preserved verbatim for the directory
//!   aggregate mode and any external callers.
//! - The explicit, option-driven model ([`MdHashKind`], [`MdHashOptions`],
//!   [`ComputedHash`]) that the new `md hash` surface builds on. The library
//!   reads no environment; every input is passed in by the caller.
//!
//! Design: `darkmatter/features/2026-05-28-darkmatter-hashing/design.md`.

mod baseline;
mod compare;
mod compute;
mod explain;
mod kind;
mod options;
pub(crate) mod node_edit;
mod path_edit;
mod save;
mod stored;
mod write;

pub use baseline::{BaselineStamp, Change};
pub use compare::{ComparisonDetail, HashComparison, IgnorePolicyAdvisory};
pub use compute::{ComputedHash, DetailedValue, FmHashPair, SectionTuple};
pub use explain::HashExplanation;
pub use kind::{KindRelation, MdHashKind, ParseMdHashKindError, select_kind};
pub use options::{DEFAULT_HASH_PROPERTY, LAST_UPDATED_KEY, MdHashOptions, last_updated_stamp};
pub use path_edit::{
    PathEdit, PathEditRefusal, edit_frontmatter_paths, edit_frontmatter_paths_with_indentation,
    edited_document_text, edited_document_text_with_indentation,
};
pub use save::SaveDecision;
pub use stored::{StoredHash, StoredHashFault, StoredHashRule, StoredHashValue};
pub use write::{
    FrontmatterDelta, FrontmatterDeltaEntry, FrontmatterPathSegment, LeafLocateError, LeafSpan,
    RestoredDocument, UnlocatedLeaf, UnlocatedLeafReason, apply_hash_save_text,
    apply_hash_save_text_with_indentation,
    locate_frontmatter_leaves, restore_properties_text,
};
pub(crate) use write::locate_frontmatter_value_range;

use crate::markdown::Markdown;
use crate::markdown::FrontmatterMap;
use biscuit_file::serde_yaml_ng;
use biscuit_hash::{HashVariant, canonical_json, xx_hash, xx_hash_variant};

impl Markdown {
    /// Hash a markdown document's frontmatter and/or body.
    pub fn hash(&self, body_only: bool, frontmatter_only: bool, strict: bool) -> String {
        if body_only {
            format!("{:016x}", self.hash_body(strict))
        } else if frontmatter_only {
            format!("{:016x}", self.hash_frontmatter(strict))
        } else {
            format!(
                "{:016x}-{:016x}",
                self.hash_frontmatter(strict),
                self.hash_body(strict)
            )
        }
    }

    /// Hash a markdown document's frontmatter.
    pub fn hash_frontmatter(&self, strict: bool) -> u64 {
        hash_frontmatter_map(self.frontmatter().as_map(), strict)
    }

    /// Hash a markdown document's body/prose content.
    pub fn hash_body(&self, strict: bool) -> u64 {
        hash_content_with_policy(self.content(), strict)
    }
}

/// Renders a hash component as the canonical 16-digit lowercase hex string.
pub(super) fn hex(value: u64) -> String {
    format!("{value:016x}")
}

/// Hashes a frontmatter map's keys *and* values.
///
/// Empty or absent frontmatter hashes exactly as empty frontmatter
/// (`xx_hash("")`), so a document without a frontmatter block and a document
/// with an empty block produce the same value.
///
/// ## Notes
///
/// Non-strict canonicalization sorts top-level keys and renders each entry as
/// `key:<canonical-json-value>` joined with a literal `\n` two-char sequence.
/// Values render through [`biscuit_hash::canonical_json`], so object key order
/// is ignored at every depth while array order stays significant. The entry
/// shape is historical and must stay stable so the default `md hash` output
/// does not drift for documents that carry no ignored keys.
///
/// Strict hashes the YAML of the map in the author's key order, so reordering
/// keys at any depth changes a strict hash.
pub(super) fn hash_frontmatter_map(map: &FrontmatterMap, strict: bool) -> u64 {
    if map.is_empty() {
        return xx_hash("");
    }
    if strict {
        let yaml = serde_yaml_ng::to_string(map).unwrap_or_default();
        xx_hash(&yaml)
    } else {
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        let canonical: String = keys
            .iter()
            .map(|k| {
                let v = &map[*k];
                format!("{}:{}", k, canonical_json(v))
            })
            .collect::<Vec<_>>()
            .join("\\n");
        xx_hash(&canonical)
    }
}

/// Hashes a frontmatter map's keys only, ignoring values.
///
/// Mirrors [`hash_frontmatter_map`]'s key-ordering policy so the keys-only
/// structure hash stays consistent with the keys+values hash: non-strict sorts
/// the keys, while strict preserves the document's insertion order so that
/// `--strict` performs no key reordering.
pub(super) fn hash_frontmatter_keys(map: &FrontmatterMap, strict: bool) -> u64 {
    if map.is_empty() {
        return xx_hash("");
    }
    let mut keys: Vec<&String> = map.keys().collect();
    if !strict {
        keys.sort();
    }
    let canonical = keys
        .iter()
        .map(|k| k.as_str())
        .collect::<Vec<_>>()
        .join("\\n");
    xx_hash(&canonical)
}

/// Hashes content under the body whitespace policy.
///
/// Strict hashes the bytes verbatim; non-strict ignores leading/trailing
/// whitespace and blank lines so whitespace-only edits do not change the
/// semantic hash. Used for the body, the detailed preamble, and detailed
/// section content so all three share one whitespace policy.
pub(super) fn hash_content_with_policy(content: &str, strict: bool) -> u64 {
    if strict {
        xx_hash(content)
    } else {
        xx_hash_variant(
            content,
            vec![
                HashVariant::LeadingWhitespace,
                HashVariant::TrailingWhitespace,
                HashVariant::BlankLine,
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::markdown::Markdown;

    /// The non-strict frontmatter hash is persisted in documents, so it must
    /// not depend on the written order of nested keys now that maps keep it.
    #[test]
    fn non_strict_frontmatter_hash_ignores_nested_key_order() {
        let written: Markdown = "---\nmeta:\n  z: 1\n  a: 2\n---\nbody\n".into();
        let sorted: Markdown = "---\nmeta:\n  a: 2\n  z: 1\n---\nbody\n".into();
        assert_eq!(written.hash_frontmatter(false), sorted.hash_frontmatter(false));
        assert_ne!(written.hash_frontmatter(true), sorted.hash_frontmatter(true));
    }
}
