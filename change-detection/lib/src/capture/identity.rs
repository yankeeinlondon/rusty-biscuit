//! Identity generation 1 (`docs/report.md`, "Identity generation 1").
//!
//! Every digest here is a function of captured content and fixed options,
//! plus, in `comparison_id` only, the outcome of interpreting host- or
//! root-sensitive documentation declarations (rooted paths, backslash-bearing
//! paths, and Windows drive prefixes): the one analysis result that depends
//! on the repository root or native path parsing. No clock or host name
//! reaches any input, and no absolute path appears in a report: the local
//! repository identifier digests the normalized common Git directory, and
//! the path interpretation digests declarations and their interpreted target
//! (or rejection).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};
use sniff::filesystem::git::IndexLeaf;

use crate::TestInputFacts;
use crate::documentation::PathInterpretations;
use crate::report::{
    ANALYZER_VERSION, CapturedSide, Comparison, ComparisonMode, Digest, Entry, GitPath, IDENTITY_GENERATION, Staging,
    TestInputFactsSummary,
};
use crate::side::{MAX_ANALYZED_FILE_BYTES, MAX_FRONTMATTER_BYTES, MAX_RELATIONSHIPS_PER_ORIGIN};

fn path_value(path: &[u8]) -> Value {
    serde_json::to_value(GitPath::from(path)).unwrap_or(Value::Null)
}

pub(super) fn commit_side(commit: &str, tree: &str) -> Digest {
    Digest::of_json(&json!({
        "generation": IDENTITY_GENERATION,
        "kind": "commit",
        "commit": commit,
        "tree": tree,
    }))
}

pub(super) fn empty_side() -> Digest {
    Digest::of_json(&json!({"generation": IDENTITY_GENERATION, "kind": "empty"}))
}

/// `[path, mode, oid]` per stage-zero leaf. An intent-to-add entry carries
/// a fourth `"intent_to_add"` element: its oid is the empty blob, and
/// without the marker it would collide with a staged empty file although
/// the two produce different reports.
pub(super) fn index_side(head: Option<&str>, entries: &BTreeMap<Vec<u8>, IndexLeaf>) -> Digest {
    let entries: Vec<Value> = entries
        .iter()
        .map(|(path, leaf)| {
            let mut row = vec![
                path_value(path),
                Value::from(leaf.mode.as_octal()),
                Value::from(leaf.object_id.as_str()),
            ];
            if leaf.intent_to_add {
                row.push(Value::from("intent_to_add"));
            }
            Value::Array(row)
        })
        .collect();
    Digest::of_json(&json!({
        "generation": IDENTITY_GENERATION,
        "kind": "index",
        "head": head,
        "entries": entries,
    }))
}

/// `[path, entry or null, staging]` for every inventory path, in byte order.
pub(super) fn worktree_side(
    head: Option<&str>,
    index: &Digest,
    entries: &BTreeMap<Vec<u8>, (Option<Entry>, Staging)>,
) -> Digest {
    let entries: Vec<Value> = entries
        .iter()
        .map(|(path, (entry, staging))| {
            json!([
                path_value(path),
                serde_json::to_value(entry).unwrap_or(Value::Null),
                serde_json::to_value(staging).unwrap_or(Value::Null),
            ])
        })
        .collect();
    Digest::of_json(&json!({
        "generation": IDENTITY_GENERATION,
        "kind": "worktree",
        "head": head,
        "index": index,
        "entries": entries,
    }))
}

/// The serialized analysis options. The starting directory and output mode
/// are not analysis options.
pub(super) fn options_digest() -> Digest {
    Digest::of_json(&json!({
        "generation": IDENTITY_GENERATION,
        "limits": {
            "file_bytes": MAX_ANALYZED_FILE_BYTES,
            "frontmatter_bytes": MAX_FRONTMATTER_BYTES,
            "relationships_per_origin": MAX_RELATIONSHIPS_PER_ORIGIN,
        },
    }))
}

pub(super) fn facts_summary(facts: Option<&TestInputFacts>) -> TestInputFactsSummary {
    match facts {
        Some(facts) => TestInputFactsSummary {
            supplied: true,
            digest: Some(Digest::of_json(
                &serde_json::to_value(facts).unwrap_or(Value::Null),
            )),
        },
        None => TestInputFactsSummary {
            supplied: false,
            digest: None,
        },
    }
}

/// `path_interpretation` is present only when some host- or root-sensitive
/// documentation declaration was read, so a repository with only portable
/// slash-separated relative declarations keeps one identity everywhere.
pub(super) fn comparison_id(
    mode: ComparisonMode,
    base: &Digest,
    head: &Digest,
    options: &Digest,
    facts: Option<&Digest>,
    path_interpretation: Option<&Digest>,
) -> Digest {
    let mut identity = json!({
        "generation": IDENTITY_GENERATION,
        "mode": mode,
        "analyzer_version": ANALYZER_VERSION,
        "base": base,
        "head": head,
        "options": options,
        "facts": facts,
    });
    if let Some(path_interpretation) = path_interpretation {
        identity["path_interpretation"] = serde_json::to_value(path_interpretation).unwrap_or(Value::Null);
    }
    Digest::of_json(&identity)
}

/// Recompute a captured `comparison_id` to bind how documentation analysis
/// interpreted host- or root-sensitive declarations. A comparison without an
/// identity (an incomplete side) and one with only portable relative
/// declarations are unchanged.
pub(crate) fn bind_path_interpretation(comparison: &mut Comparison, interpreted: &PathInterpretations) {
    if interpreted.is_empty() || comparison.comparison_id.is_none() {
        return;
    }
    let inventory = |side: &Option<CapturedSide>| side.as_ref().and_then(|side| side.inventory_id.clone());
    let (Some(base), Some(head), Some(options)) = (
        inventory(&comparison.base),
        inventory(&comparison.head),
        comparison.options_digest.as_ref(),
    ) else {
        return;
    };
    let records: Vec<Value> = interpreted
        .iter()
        .map(|(side, raw, target)| json!([side, raw, target]))
        .collect();
    let path_interpretation = Digest::of_json(&Value::Array(records));
    let facts = comparison.test_input_facts.as_ref().and_then(|facts| facts.digest.as_ref());
    comparison.comparison_id = Some(comparison_id(
        comparison.mode,
        &base,
        &head,
        options,
        facts,
        Some(&path_interpretation),
    ));
}

/// A digest of the common Git directory, canonicalized and spelled with `/`
/// separators so the same checkout gets the same identifier however it was
/// reached. Remotes are never read.
pub(super) fn local_repository_id(common_dir: &Path) -> String {
    let normalized = common_dir
        .canonicalize()
        .unwrap_or_else(|_| common_dir.to_path_buf());
    let spelled = normalized.to_string_lossy().replace('\\', "/");
    Digest::of_bytes(spelled.as_bytes()).0
}
