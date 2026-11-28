//! Rust declaration and test comparison from captured bytes (Rules 10–11).
//!
//! Each side's bytes are analyzed by Tree Hugger under the neutral identity
//! `captured.rs`, never under the real path, so the facts depend on content
//! alone and identical bytes are parsed once per report ([`RustCache`]).
//! Every location is computed from that side's own text and reported against
//! the side's actual Git path. Only spans, names, kinds and flags leave this
//! module: extractor records, source text and diagnostic messages are
//! compared internally and never serialized.
//!
//! The report semantics are `docs/report.md` ("Declarations", "Rust
//! analysis limits", "Test changes", "Relationships").

mod compare;
mod facts;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::report::{
    Analysis, Declaration, GitPath, Limit, LimitCode, Relationship, Side, TestChange, UnassignedRange,
};
use crate::side::{Findings, MAX_ANALYZED_FILE_BYTES, ModuleDecl, RustFileContext};

use facts::FileFacts;

/// One side of a changed Rust file: its bytes and what side-local Cargo
/// facts say about it.
pub(crate) struct RustSide<'a> {
    pub side: Side,
    pub path: &'a GitPath,
    pub bytes: &'a [u8],
    pub context: &'a RustFileContext,
}

/// What comparing one changed Rust file's sides established.
#[derive(Debug, Default)]
pub(crate) struct RustFileComparison {
    /// Every declaration on either side: added, removed, modified, unchanged.
    pub declarations: Vec<Declaration>,
    /// Added, removed and modified test declarations, as candidate
    /// identities.
    pub test_changes: Vec<TestChange>,
    /// Lines of changed text outside every declaration, and recovered
    /// syntax.
    pub unassigned_ranges: Vec<UnassignedRange>,
    /// `file_local` and `candidate` effects of the changed declarations.
    pub relationships: Vec<Relationship>,
    /// `false` when the file gets file-level reporting only (a side is not
    /// UTF-8, too large, or could not be analyzed); the reason is a limit.
    pub analyzed: bool,
}

/// Parsed Rust facts by content digest, shared by every reader of one
/// report: Cargo module discovery on both sides and declaration comparison.
/// Entries hold content facts only; target and module context stays with
/// the caller.
#[derive(Debug, Default)]
pub(crate) struct RustCache {
    entries: Mutex<HashMap<[u8; 32], Arc<Option<FileFacts>>>>,
}

impl RustCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The facts of `text`, parsed on first request; `None` when Tree Hugger
    /// could not analyze it.
    fn facts(&self, text: &str) -> Arc<Option<FileFacts>> {
        let digest = biscuit_hash::blake3_hash_bytes(text.as_bytes());
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries
            .entry(digest)
            .or_insert_with(|| Arc::new(FileFacts::analyze(text)))
            .clone()
    }

    /// Literal out-of-line module declarations in one Rust file's bytes, or
    /// `None` when the bytes are not UTF-8 or cannot be analyzed at all. A
    /// file with syntax errors still yields the declarations the parser
    /// recovered.
    pub(crate) fn module_declarations(&self, bytes: &[u8]) -> Option<Vec<ModuleDecl>> {
        let text = std::str::from_utf8(bytes).ok()?;
        self.facts(text).as_ref().as_ref().map(|facts| facts.modules.clone())
    }
}

/// Compare the sides of one changed Rust file. `old` is `None` for an added
/// file and `new` for a deleted one. Limits go to `findings`.
pub(crate) fn compare_rust_file(
    old: Option<RustSide<'_>>,
    new: Option<RustSide<'_>>,
    cache: &RustCache,
    findings: &mut Findings,
) -> RustFileComparison {
    let mut analyzable = true;
    let mut texts: [Option<&str>; 2] = [None, None];
    for (slot, side) in [&old, &new].into_iter().enumerate() {
        let Some(side) = side else { continue };
        if side.bytes.len() as u64 > MAX_ANALYZED_FILE_BYTES {
            findings.limit(file_limit(LimitCode::AnalysisLimitReached, side));
            analyzable = false;
            continue;
        }
        match std::str::from_utf8(side.bytes) {
            Ok(text) => texts[slot] = Some(text),
            Err(_) => {
                findings.limit(file_limit(LimitCode::InvalidUtf8Source, side));
                analyzable = false;
            }
        }
    }
    if !analyzable {
        return RustFileComparison::default();
    }

    let old_facts = texts[0].map(|text| cache.facts(text));
    let new_facts = texts[1].map(|text| cache.facts(text));
    let mut views = [None, None];
    for (slot, (side, facts)) in [(&old, &old_facts), (&new, &new_facts)].into_iter().enumerate() {
        let (Some(side), Some(facts), Some(text)) = (side, facts, texts[slot]) else { continue };
        match facts.as_ref() {
            Some(facts) => views[slot] = Some(compare::SideView::new(side, text, facts)),
            None => {
                findings.limit(file_limit(LimitCode::StructuredComparisonUnavailable, side));
                return RustFileComparison::default();
            }
        }
    }
    let [old_view, new_view] = views;
    compare::compare(old_view, new_view, findings)
}

fn file_limit(code: LimitCode, side: &RustSide<'_>) -> Limit {
    Limit::new(code, Analysis::Source).side(side.side).path(side.path.clone())
}
