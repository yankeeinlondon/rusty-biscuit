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

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tree_hugger::{ProgrammingLanguage, SourceFile, TreeFile};

use crate::report::{
    Analysis, Declaration, Digest, Entry, FileChange, FileKind, GitPath, Limit, LimitCode,
    Relationship, Side, TestChange, UnassignedRange,
};
use crate::side::{Findings, MAX_ANALYZED_FILE_BYTES, ModuleDecl, RustFileContext};

use facts::FileFacts;

/// A neutral file identity keeps captured facts independent of Git paths.
const NEUTRAL_IDENTITY: &str = "captured.rs";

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
    /// `file_local` and `candidate` effects of changed declarations and
    /// written forwarding edits.
    pub relationships: Vec<Relationship>,
    /// `false` when the file gets file-level reporting only (a side is not
    /// UTF-8, too large, or could not be analyzed); the reason is a limit.
    pub analyzed: bool,
}

/// One parse per distinct captured Rust text. A placement-only entry keeps
/// its literal modules and releases its tree. A digest listed for detailed
/// comparison keeps the tree even if placement first finds those same
/// bytes at another path or on another side.
#[derive(Debug, Default)]
pub(crate) struct RustCache {
    changed: HashSet<Digest>,
    entries: Mutex<HashMap<Digest, ParsedRust>>,
}

#[derive(Debug)]
struct ParsedRust {
    tree: Option<TreeFile>,
    modules: Option<Vec<ModuleDecl>>,
    facts: Option<Arc<Option<FileFacts>>>,
}

impl RustCache {
    pub(crate) fn for_comparison(files: &[FileChange]) -> Self {
        let changed = files
            .iter()
            .filter(|file| file.kind != FileKind::UnchangedOnDisk)
            .flat_map(|file| {
                [Side::Old, Side::New].into_iter().filter_map(|side| {
                    let (Some(path), Some(Entry::Blob { digest, .. })) = (file.path(side), file.entry(side)) else {
                        return None;
                    };
                    matches!(crate::classify_path(path.as_bytes()), crate::PathDomain::Rust).then(|| digest.clone())
                })
            })
            .collect();
        Self { changed, entries: Mutex::default() }
    }

    /// Detailed facts for declaration comparison, using any tree already
    /// parsed by the placement reader.
    fn facts(&self, text: &str) -> Arc<Option<FileFacts>> {
        let digest = Digest::of_bytes(text.as_bytes());
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = entries.entry(digest).or_insert_with(|| ParsedRust::parse(text));
        entry.facts
            .get_or_insert_with(|| Arc::new(entry.tree.as_ref().and_then(FileFacts::analyze)))
            .clone()
    }

    /// Literal out-of-line module declarations in one Rust file's bytes, or
    /// `None` when the bytes are not UTF-8 or cannot be parsed at all. A file
    /// with syntax errors still yields recovered declarations.
    pub(crate) fn module_declarations(&self, bytes: &[u8]) -> Option<Vec<ModuleDecl>> {
        let text = std::str::from_utf8(bytes).ok()?;
        let digest = Digest::of_bytes(bytes);
        let retain_tree = self.changed.contains(&digest);
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = entries.entry(digest).or_insert_with(|| ParsedRust::parse(text));
        if entry.modules.is_none() {
            let modules = entry.tree.as_ref()?.captured_rust_module_declarations().ok()?;
            entry.modules = Some(modules.into_iter().map(|module| ModuleDecl {
                name: module.name,
                inline_ancestry: module.inline_ancestry,
                path: module.path,
                conditional: module.conditional,
                test_only: module.test_only,
            }).collect());
            if !retain_tree {
                entry.tree = None;
            }
        }
        entry.modules.clone()
    }
}

impl ParsedRust {
    fn parse(text: &str) -> Self {
        #[cfg(feature = "test-fixtures")]
        crate::testing::record(crate::testing::Parser::Rust, text.as_bytes());
        let tree = SourceFile::from_identified_source(
            PathBuf::from(NEUTRAL_IDENTITY),
            ProgrammingLanguage::Rust,
            text.to_owned(),
        ).parse().ok();
        Self { tree, modules: None, facts: None }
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
