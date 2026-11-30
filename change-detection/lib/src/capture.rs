//! Capture both sides of a comparison once (plan Rules 3–6).
//!
//! `commits` pins two resolved commit trees and reads nothing local.
//! `staged` pins `HEAD` (or an empty base) and the index and reads objects
//! only. `worktree` also captures the final raw bytes of every tracked and
//! nonignored untracked leaf (see `worktree.rs`) and rechecks the `HEAD` and
//! index pins afterwards. Each side becomes a [`Snapshot`] whose entries are
//! complete and whose reads come from captured bytes or the pinned object
//! store, so analyzers never touch the live checkout. Identities follow
//! `docs/report.md`, "Identity generation 1".

mod identity;
mod rows;
mod snapshot;
#[cfg(test)]
mod tests;
mod worktree;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sniff::SniffError;
use sniff::filesystem::git::{
    CommittedTreeSnapshot, GitRepo, IndexError, IndexLeaf, LeafMode, ObjectError, PinnedIndex,
    PinnedObjects, TreeLeaf,
};

pub(crate) use self::identity::bind_path_interpretation;
use self::rows::{Row, StagingFacts, build_rows};
use self::snapshot::{
    DigestTable, GitSnapshot, ObjectCache, Retain, Source, digest_objects, entry_of, object_code, retention,
};
use self::worktree::{DiskResult, Expect, Kept, Worktree};
use crate::AnalysisRequest;
use crate::report::{
    Analysis, CapturedSide, Comparison, ComparisonMode, Diagnostic, DiagnosticCode, Digest, Entry,
    FileChange, GitOid, Outcome, Repository, RepositorySource, Side, SideKind, Staging,
};
use crate::side::{Findings, MemorySnapshot, Snapshot};

/// A hook that receives the worktree root.
pub type RootHook = Arc<dyn Fn(&Path) + Send + Sync>;

/// A hook that receives the worktree root and one raw Git path.
pub type PathHook = Arc<dyn Fn(&Path, &[u8]) + Send + Sync>;

/// Capture-boundary injection for this package's own tests: deterministic
/// mutation and failure injection at the worktree inventory/read boundary,
/// never sleeps. Every hook is inert by default.
#[derive(Default, Clone)]
pub struct CaptureHooks {
    /// Runs once in worktree mode after every inventory leaf's presence and
    /// metadata were observed and before any leaf is opened. A mutation here
    /// is a change between inventory and read; editing the index or `HEAD`
    /// here is a pin change.
    pub after_inventory: Option<RootHook>,
    /// Runs in worktree mode after a leaf's bytes were read and before its
    /// handle and path metadata are rechecked, with the leaf's Git path. A
    /// mutation of that leaf here is a change during read.
    pub after_read: Option<PathHook>,
    /// Git paths whose worktree read fails as if the filesystem refused it
    /// (`capture_failed`), after their metadata was observed.
    pub fail_reads: Vec<Vec<u8>>,
}

impl fmt::Debug for CaptureHooks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CaptureHooks")
            .field("after_inventory", &self.after_inventory.is_some())
            .field("after_read", &self.after_read.is_some())
            .field("fail_reads", &self.fail_reads)
            .finish()
    }
}

/// Both captured sides plus the observed file rows.
pub(crate) struct Captured {
    /// `completed` when both sides were captured completely, `partial` when
    /// some required input could not be captured reliably but other results
    /// are usable, `failed` when the comparison could not be performed.
    pub outcome: Outcome,
    /// Mode, repository, both captured sides with their inventory IDs and the
    /// options/test-input digests. `comparison_id` is filled by capture only
    /// when both sides are complete.
    pub comparison: Comparison,
    pub old: Box<dyn Snapshot>,
    pub new: Box<dyn Snapshot>,
    /// One row per changed path: paths, entries, kind, flags, staging and
    /// rename evidence. `owners` is `None`, `analysis` is `file_level`, and
    /// `unassigned_ranges` is `None`; the join step fills those.
    pub files: Vec<FileChange>,
    pub findings: Findings,
    /// The worktree root of the discovered repository (for normalizing
    /// documentation paths); `None` for a bare repository or when no
    /// repository was found. Never serialized.
    pub repo_root: Option<PathBuf>,
}

/// One leaf as Git records it: its type and mode, and the blob id of its
/// bytes (or the commit id of a gitlink). Two leaves are equal exactly when
/// Git would see no change.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Leaf {
    pub kind: LeafKind,
    pub oid: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum LeafKind {
    Regular,
    Executable,
    Symlink,
    Gitlink,
}

impl LeafKind {
    fn mode(self) -> &'static str {
        match self {
            Self::Regular => "100644",
            Self::Executable => "100755",
            Self::Symlink => "120000",
            Self::Gitlink => "160000",
        }
    }

    fn type_name(self) -> &'static str {
        match self {
            Self::Regular | Self::Executable => "blob",
            Self::Symlink => "symlink",
            Self::Gitlink => "gitlink",
        }
    }

    fn is_blob(self) -> bool {
        matches!(self, Self::Regular | Self::Executable)
    }
}

impl From<LeafMode> for LeafKind {
    fn from(mode: LeafMode) -> Self {
        match mode {
            LeafMode::Executable => Self::Executable,
            LeafMode::Symlink => Self::Symlink,
            LeafMode::Gitlink => Self::Gitlink,
            _ => Self::Regular,
        }
    }
}

impl From<&TreeLeaf> for Leaf {
    fn from(leaf: &TreeLeaf) -> Self {
        Self {
            kind: leaf.mode.into(),
            oid: leaf.object_id.clone(),
        }
    }
}

/// The staged content of an index leaf; `None` for intent-to-add.
fn staged_leaf(leaf: &IndexLeaf) -> Option<Leaf> {
    (!leaf.intent_to_add).then(|| Leaf {
        kind: leaf.mode.into(),
        oid: leaf.object_id.clone(),
    })
}

/// Map `f` over contiguous chunks of `items` on up to eight threads and
/// concatenate the results in input order. Small inputs run inline.
pub(super) fn parallel_chunks<T: Sync, R: Send>(items: &[T], f: impl Fn(&[T]) -> Vec<R> + Sync) -> Vec<R> {
    const INLINE_BELOW: usize = 256;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    if threads <= 1 || items.len() < INLINE_BELOW {
        return f(items);
    }
    let size = items.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let workers: Vec<_> = items.chunks(size).map(|chunk| scope.spawn(|| f(chunk))).collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect()
    })
}

fn capture_error(code: DiagnosticCode, side: Option<Side>) -> Diagnostic {
    let diagnostic = Diagnostic::error(code, Analysis::Capture);
    match side {
        Some(side) => diagnostic.side(side),
        None => diagnostic,
    }
}

/// A failed comparison: no rows, empty sides, and no identity claims beyond
/// what was resolved.
fn failed(mut comparison: Comparison, diagnostics: Vec<Diagnostic>, repo_root: Option<PathBuf>) -> Captured {
    for side in [comparison.base.as_mut(), comparison.head.as_mut()].into_iter().flatten() {
        side.inventory_id = None;
    }
    comparison.options_digest = None;
    comparison.test_input_facts = None;
    comparison.comparison_id = None;
    Captured {
        outcome: Outcome::Failed,
        comparison,
        old: Box::new(MemorySnapshot::new(Side::Old)),
        new: Box::new(MemorySnapshot::new(Side::New)),
        files: Vec::new(),
        findings: Findings {
            limits: Vec::new(),
            diagnostics,
        },
        repo_root,
    }
}

pub(crate) fn capture(request: &AnalysisRequest, hooks: &CaptureHooks) -> Captured {
    let mode = match request.comparison {
        crate::Comparison::Worktree => ComparisonMode::Worktree,
        crate::Comparison::Staged => ComparisonMode::Staged,
        crate::Comparison::Commits { .. } => ComparisonMode::Commits,
    };
    let mut comparison = Comparison::new(mode);
    let repo = match GitRepo::discover(&request.start_dir) {
        Ok(Some(repo)) => repo,
        Ok(None) => {
            return failed(comparison, vec![capture_error(DiagnosticCode::NotARepository, None)], None);
        }
        Err(_) => {
            return failed(comparison, vec![capture_error(DiagnosticCode::CaptureFailed, None)], None);
        }
    };
    comparison.repository = Some(match &request.repository_id {
        Some(id) => Repository {
            source: RepositorySource::Caller,
            id: id.clone(),
        },
        None => Repository {
            source: RepositorySource::Local,
            id: identity::local_repository_id(repo.common_dir()),
        },
    });
    let repo_root = (!repo.is_bare()).then(|| repo.repo_root().to_path_buf());
    let run = Run {
        request,
        hooks,
        repo: &repo,
        comparison,
        repo_root,
    };
    match &request.comparison {
        crate::Comparison::Commits { base, head } => run.commits(base, head),
        crate::Comparison::Staged => run.local(false),
        crate::Comparison::Worktree => run.local(true),
    }
}

struct Run<'a> {
    request: &'a AnalysisRequest,
    hooks: &'a CaptureHooks,
    repo: &'a GitRepo,
    comparison: Comparison,
    repo_root: Option<PathBuf>,
}

/// A pinned commit side: its descriptor, its tree, and its leaves.
struct PinnedSide {
    side: CapturedSide,
    tree: Option<CommittedTreeSnapshot>,
}

impl Run<'_> {
    fn fail(self, diagnostics: Vec<Diagnostic>) -> Captured {
        failed(self.comparison, diagnostics, self.repo_root)
    }

    fn commits(mut self, base_revision: &str, head_revision: &str) -> Captured {
        let mut diagnostics = Vec::new();
        let base_commit = self.resolve(base_revision, Side::Old, &mut diagnostics);
        // The same spelling twice is resolved once, so a ref moving between
        // the two lookups cannot split one revision into two commits.
        let head_commit = if head_revision == base_revision {
            if base_commit.is_none() {
                diagnostics.push(capture_error(diagnostics[0].code, Some(Side::New)));
            }
            base_commit.clone()
        } else {
            self.resolve(head_revision, Side::New, &mut diagnostics)
        };
        let base = self.pin_commit(base_revision, base_commit.as_deref(), Side::Old, &mut diagnostics);
        let head = self.pin_commit(head_revision, head_commit.as_deref(), Side::New, &mut diagnostics);
        self.comparison.base = Some(base.side.clone());
        self.comparison.head = Some(head.side.clone());
        let (Some(base_tree), Some(head_tree)) = (base.tree, head.tree) else {
            return self.fail(diagnostics);
        };
        let old = match tree_leaves(&base_tree, Side::Old) {
            Ok(leaves) => leaves,
            Err(diagnostic) => return self.fail(vec![diagnostic]),
        };
        let new = match tree_leaves(&head_tree, Side::New) {
            Ok(leaves) => leaves,
            Err(diagnostic) => return self.fail(vec![diagnostic]),
        };
        let rows = build_rows(&old, &new, None, &BTreeSet::new());
        let objects = self.repo.pinned_objects();
        let cache = Arc::new(ObjectCache::new(Some(objects.clone())));
        let mut table = DigestTable::new();
        let sides = [(Side::Old, &old), (Side::New, &new)];
        if let Err(diagnostics) = digest_sides(&objects, &sides, &rows, &mut table, &cache) {
            return self.fail(diagnostics);
        }
        let old_snapshot = committed_snapshot(Side::Old, &old, &table, &cache);
        let new_snapshot = committed_snapshot(Side::New, &new, &table, &cache);
        let base_id = commit_side_id(&base.side);
        let head_id = commit_side_id(&head.side);
        self.complete(
            Outcome::Completed,
            (base.side, Some(base_id)),
            (head.side, Some(head_id)),
            (Box::new(old_snapshot), Box::new(new_snapshot)),
            rows.iter().map(|row| row.to_file_change(&table)).collect(),
            Vec::new(),
        )
    }

    fn resolve(&self, revision: &str, side: Side, diagnostics: &mut Vec<Diagnostic>) -> Option<String> {
        match self.repo.resolve_commit(revision) {
            Ok(id) => Some(id),
            Err(error) => {
                let code = match error {
                    SniffError::NonCommitReference { .. } => DiagnosticCode::RevisionNotCommit,
                    _ => DiagnosticCode::RevisionNotFound,
                };
                diagnostics.push(capture_error(code, Some(side)));
                None
            }
        }
    }

    fn pin_commit(
        &self,
        revision: &str,
        commit: Option<&str>,
        side: Side,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> PinnedSide {
        let mut described = CapturedSide::incomplete(SideKind::Commit);
        described.revision = Some(revision.to_owned());
        let Some(commit) = commit else {
            return PinnedSide {
                side: described,
                tree: None,
            };
        };
        described.commit = Some(GitOid(commit.to_owned()));
        match self.repo.pin_commit_tree(commit) {
            Ok(tree) => {
                described.tree = tree.tree_id().map(GitOid);
                described.complete = true;
                PinnedSide {
                    side: described,
                    tree: Some(tree),
                }
            }
            Err(error) => {
                diagnostics.push(capture_error(object_code(&error), Some(side)));
                PinnedSide {
                    side: described,
                    tree: None,
                }
            }
        }
    }

    /// Pin `HEAD` as the base of a local mode: a commit, or the empty side
    /// when unborn.
    fn pin_head(&self) -> Result<(CapturedSide, CommittedTreeSnapshot), Diagnostic> {
        let tree = match self.repo.committed_tree() {
            Ok(tree) => tree,
            Err(_) => {
                // Tell a missing object from an unreadable HEAD when HEAD
                // names a commit at all.
                let code = match self.repo.head_id() {
                    Some(id) => match self.repo.pin_commit_tree(&id) {
                        Err(error) => object_code(&error),
                        Ok(_) => DiagnosticCode::ObjectUnreadable,
                    },
                    None => DiagnosticCode::ObjectUnreadable,
                };
                return Err(capture_error(code, Some(Side::Old)));
            }
        };
        let side = match (tree.commit_id(), tree.tree_id()) {
            (Some(commit), Some(tree_id)) => CapturedSide {
                commit: Some(GitOid(commit)),
                tree: Some(GitOid(tree_id)),
                complete: true,
                ..CapturedSide::incomplete(SideKind::Commit)
            },
            _ => CapturedSide {
                complete: true,
                ..CapturedSide::incomplete(SideKind::Empty)
            },
        };
        Ok((side, tree))
    }

    fn local(mut self, worktree: bool) -> Captured {
        if self.repo.is_bare() {
            return self.fail(vec![capture_error(DiagnosticCode::WorktreeRequired, None)]);
        }
        let (base_side, tree) = match self.pin_head() {
            Ok(head) => head,
            Err(diagnostic) => return self.fail(vec![diagnostic]),
        };
        self.comparison.base = Some(base_side.clone());
        let head_commit = base_side.commit.as_ref().map(|commit| commit.0.clone());
        let mut new_side = CapturedSide::incomplete(if worktree { SideKind::Worktree } else { SideKind::Index });
        new_side.index_head = base_side.commit.clone();
        self.comparison.head = Some(new_side.clone());

        let old = match tree_leaves(&tree, Side::Old) {
            Ok(leaves) => leaves,
            Err(diagnostic) => return self.fail(vec![diagnostic]),
        };
        let index = match self.repo.pinned_index() {
            Ok(index) => index,
            Err(error) => {
                let code = match &error {
                    IndexError::WorktreeRequired => DiagnosticCode::WorktreeRequired,
                    IndexError::Conflicted { .. } => DiagnosticCode::IndexConflicted,
                    IndexError::Object(error) => object_code(error),
                    _ => DiagnosticCode::IndexUnreadable,
                };
                return self.fail(vec![capture_error(code, Some(Side::New))]);
            }
        };
        let index_id = identity::index_side(head_commit.as_deref(), index.entries());
        let objects = self.repo.pinned_objects();
        let cache = Arc::new(ObjectCache::new(Some(objects.clone())));
        let mut table = DigestTable::new();

        let captured = if worktree {
            self.capture_worktree(&old, &index, &objects, &cache, &mut table)
        } else {
            capture_index(&old, &index, &objects, &cache, &mut table)
        };
        let LocalCapture {
            new_snapshot,
            rows,
            failures,
            worktree_entries,
        } = match captured {
            Ok(captured) => captured,
            Err(diagnostics) => return self.fail(diagnostics),
        };
        let old_snapshot = committed_snapshot(Side::Old, &old, &table, &cache);

        let mut diagnostics = failures;
        let pin_changed = self.pins_changed(head_commit.as_deref(), &index);
        diagnostics.extend(pin_changed.iter().map(|side| capture_error(DiagnosticCode::PinChanged, Some(*side))));
        let new_complete = diagnostics.is_empty();
        let base_id = commit_side_id(&base_side);
        let new_id = new_complete.then(|| match worktree_entries {
            Some(entries) => identity::worktree_side(head_commit.as_deref(), &index_id, &entries),
            None => index_id.clone(),
        });
        new_side.complete = new_complete;
        let outcome = if new_complete { Outcome::Completed } else { Outcome::Partial };
        self.complete(
            outcome,
            (base_side, Some(base_id)),
            (new_side, new_id),
            (Box::new(old_snapshot), new_snapshot),
            rows.iter().map(|row| row.to_file_change(&table)).collect(),
            diagnostics,
        )
    }

    /// Which pins moved since capture began: `old` when `HEAD` names a
    /// different commit, `new` when the index entries differ.
    fn pins_changed(&self, head_commit: Option<&str>, index: &PinnedIndex) -> Vec<Side> {
        let mut changed = Vec::new();
        let head_now = self.repo.committed_tree().map(|tree| tree.commit_id());
        if !matches!(head_now, Ok(ref now) if now.as_deref() == head_commit) {
            changed.push(Side::Old);
        }
        let index_now = self.repo.pinned_index();
        if !matches!(index_now, Ok(ref now) if now.entries() == index.entries()) {
            changed.push(Side::New);
        }
        changed
    }

    fn capture_worktree(
        &self,
        old: &BTreeMap<Vec<u8>, Leaf>,
        index: &PinnedIndex,
        objects: &PinnedObjects,
        cache: &Arc<ObjectCache>,
        table: &mut DigestTable,
    ) -> Result<LocalCapture, Vec<Diagnostic>> {
        let walk_failed = || vec![capture_error(DiagnosticCode::CaptureFailed, Some(Side::New))];
        let untracked = self.repo.untracked_leaves(index).map_err(|_| walk_failed())?;
        let caps = self.repo.worktree_capabilities().map_err(|_| walk_failed())?;
        let root = self.repo_root.clone().ok_or_else(walk_failed)?;

        let mut inventory: BTreeMap<Vec<u8>, Expect> = BTreeMap::new();
        for (path, leaf) in old {
            inventory.entry(path.clone()).or_default().head = Some(leaf.clone());
        }
        for (path, leaf) in index.entries() {
            inventory.entry(path.clone()).or_default().index = Some(leaf.clone());
        }
        for (path, _) in &untracked.leaves {
            inventory.entry(path.clone()).or_default();
        }
        let known: HashSet<String> = old
            .values()
            .map(|leaf| leaf.oid.clone())
            .chain(index.entries().values().map(|leaf| leaf.object_id.clone()))
            .collect();
        let disk = worktree::capture(
            &Worktree {
                root: &root,
                caps,
                hooks: self.hooks,
                objects,
                known: &known,
            },
            &inventory,
        );

        let mut new: BTreeMap<Vec<u8>, Leaf> = BTreeMap::new();
        let mut snapshot_sources: BTreeMap<Vec<u8>, Source> = BTreeMap::new();
        let mut failed_paths: BTreeMap<Vec<u8>, DiagnosticCode> = BTreeMap::new();
        for (path, result) in disk {
            let expect = &inventory[&path];
            match result {
                DiskResult::Absent => {}
                DiskResult::Leaf {
                    leaf,
                    digest,
                    size,
                    kept,
                } => {
                    table.entry(leaf.oid.clone()).or_insert((digest, size));
                    let source = match kept {
                        Kept::Bytes(bytes) => {
                            cache.retain(&leaf.oid, bytes.clone());
                            Source::Bytes(bytes)
                        }
                        // A blob id names exactly these bytes, so every side
                        // that reads the id is served the captured copy and
                        // never depends on the object, which may be
                        // unavailable.
                        Kept::Local(bytes) => {
                            cache.retain(&leaf.oid, bytes.clone());
                            Source::Bytes(bytes)
                        }
                        Kept::Header(header) => Source::Header(header),
                        // Only the header is shared when the whole document
                        // was not kept; a full read then reloads the blob.
                        Kept::Pinned { header, whole } => {
                            match whole {
                                Some(whole) => cache.retain_document(&leaf.oid, whole, header),
                                None => cache.retain_header(&leaf.oid, header),
                            }
                            Source::Object { id: leaf.oid.clone(), size }
                        }
                        Kept::Nothing if known.contains(&leaf.oid) => Source::Object {
                            id: leaf.oid.clone(),
                            size,
                        },
                        Kept::Nothing => Source::TooLarge,
                    };
                    snapshot_sources.insert(path.clone(), source);
                    new.insert(path, leaf);
                }
                DiskResult::FromIndex => {
                    if let Some(leaf) = expect.index.as_ref().and_then(staged_leaf) {
                        new.insert(path, leaf);
                    }
                }
                DiskResult::GitlinkDir => {
                    let pointer = expect
                        .index
                        .as_ref()
                        .filter(|leaf| LeafKind::from(leaf.mode) == LeafKind::Gitlink)
                        .map(|leaf| leaf.object_id.clone())
                        .or_else(|| expect.head.as_ref().map(|leaf| leaf.oid.clone()));
                    match self.repo.gitlink_checkout(&path) {
                        Ok(Some(commit)) => {
                            new.insert(path, Leaf { kind: LeafKind::Gitlink, oid: commit });
                        }
                        // Uninitialized: the checkout records the indexed
                        // pointer.
                        Ok(None) => {
                            if let Some(pointer) = pointer {
                                new.insert(path, Leaf { kind: LeafKind::Gitlink, oid: pointer });
                            }
                        }
                        Err(_) => {
                            failed_paths.insert(path, DiagnosticCode::GitlinkUnreadable);
                        }
                    }
                }
                DiskResult::Failed(code) => {
                    failed_paths.insert(path, code);
                }
            }
        }

        let mut staging: BTreeMap<Vec<u8>, StagingFacts> = BTreeMap::new();
        for (path, expect) in &inventory {
            if failed_paths.contains_key(path) {
                continue;
            }
            staging.insert(path.clone(), worktree_staging(expect, new.get(path)));
        }
        let excluded: BTreeSet<Vec<u8>> = failed_paths.keys().cloned().collect();
        let rows = build_rows(old, &new, Some(&staging), &excluded);

        let mut wanted: BTreeMap<String, Retain> = BTreeMap::new();
        want_leaves(&mut wanted, old, &rows, false);
        for row in &rows {
            if let Some(leaf) = row.staging.as_ref().and_then(|facts| facts.staged_leaf.as_ref())
                && leaf.kind != LeafKind::Gitlink
            {
                wanted.entry(leaf.oid.clone()).or_insert(Retain::No);
            }
        }
        // Indexed leaves standing in for absent skip-worktree paths need
        // digests.
        for leaf in new.values() {
            if leaf.kind != LeafKind::Gitlink {
                wanted.entry(leaf.oid.clone()).or_insert(Retain::No);
            }
        }
        let failures = digest_objects(objects, &wanted, table, cache);
        if !failures.is_empty() {
            let mut sides: Vec<(Side, &BTreeMap<Vec<u8>, Leaf>)> = vec![(Side::Old, old), (Side::New, &new)];
            let staged: BTreeMap<Vec<u8>, Leaf> = staging
                .iter()
                .filter_map(|(path, facts)| facts.staged_leaf.clone().map(|leaf| (path.clone(), leaf)))
                .collect();
            sides.push((Side::New, &staged));
            return Err(failure_diagnostics(&failures, &sides));
        }

        let mut snapshot = GitSnapshot::new(Side::New, cache.clone());
        for (path, leaf) in &new {
            let Some(entry) = entry_of(leaf, table) else { continue };
            let source = match snapshot_sources.remove(path) {
                Some(source) => source,
                None if leaf.kind == LeafKind::Gitlink => Source::Gitlink,
                None => Source::Object {
                    id: leaf.oid.clone(),
                    size: table.get(&leaf.oid).map_or(0, |(_, size)| *size),
                },
            };
            snapshot.insert(path.clone(), entry, source);
        }
        for (path, code) in &failed_paths {
            snapshot.fail(path.clone(), *code);
        }

        let mut worktree_entries = WorktreeEntries::new();
        for (path, facts) in &staging {
            let entry = new.get(path).and_then(|leaf| entry_of(leaf, table));
            worktree_entries.insert(path.clone(), (entry, facts.to_staging(table)));
        }
        let failures = failed_paths
            .iter()
            .map(|(path, code)| capture_error(*code, Some(Side::New)).path(path.as_slice().into()))
            .collect();
        Ok(LocalCapture {
            new_snapshot: Box::new(snapshot),
            rows,
            failures,
            worktree_entries: Some(worktree_entries),
        })
    }

    fn complete(
        mut self,
        outcome: Outcome,
        base: (CapturedSide, Option<Digest>),
        head: (CapturedSide, Option<Digest>),
        snapshots: (Box<dyn Snapshot>, Box<dyn Snapshot>),
        files: Vec<FileChange>,
        diagnostics: Vec<Diagnostic>,
    ) -> Captured {
        let (mut base_side, base_id) = base;
        let (mut head_side, head_id) = head;
        base_side.inventory_id = base_id.filter(|_| base_side.complete);
        head_side.inventory_id = head_id.filter(|_| head_side.complete);
        let options = identity::options_digest();
        let facts = identity::facts_summary(self.request.test_input_facts.as_ref());
        self.comparison.comparison_id = match (&base_side.inventory_id, &head_side.inventory_id) {
            (Some(base), Some(head)) => Some(identity::comparison_id(
                self.comparison.mode,
                base,
                head,
                &options,
                facts.digest.as_ref(),
                None,
            )),
            _ => None,
        };
        self.comparison.base = Some(base_side);
        self.comparison.head = Some(head_side);
        self.comparison.options_digest = Some(options);
        self.comparison.test_input_facts = Some(facts);
        Captured {
            outcome,
            comparison: self.comparison,
            old: snapshots.0,
            new: snapshots.1,
            files,
            findings: Findings {
                limits: Vec::new(),
                diagnostics,
            },
            repo_root: self.repo_root,
        }
    }
}

/// Every worktree inventory path's final entry and staging.
type WorktreeEntries = BTreeMap<Vec<u8>, (Option<Entry>, Staging)>;

struct LocalCapture {
    new_snapshot: Box<dyn Snapshot>,
    rows: Vec<Row>,
    /// Path-scoped capture diagnostics; any makes the new side incomplete.
    failures: Vec<Diagnostic>,
    /// The worktree inventory with staging, for the worktree side identity;
    /// `None` in staged mode, whose side identity is the index's.
    worktree_entries: Option<WorktreeEntries>,
}

fn capture_index(
    old: &BTreeMap<Vec<u8>, Leaf>,
    index: &PinnedIndex,
    objects: &PinnedObjects,
    cache: &Arc<ObjectCache>,
    table: &mut DigestTable,
) -> Result<LocalCapture, Vec<Diagnostic>> {
    let new: BTreeMap<Vec<u8>, Leaf> = index
        .entries()
        .iter()
        .filter_map(|(path, leaf)| staged_leaf(leaf).map(|leaf| (path.clone(), leaf)))
        .collect();
    // Staged mode reads no worktree content, so `unstaged` and `untracked`
    // are never claimed.
    let staging: BTreeMap<Vec<u8>, StagingFacts> = old
        .keys()
        .chain(new.keys())
        .filter(|path| old.get(*path) != new.get(*path))
        .map(|path| {
            (
                path.clone(),
                StagingFacts {
                    staged: true,
                    staged_leaf: new.get(path).cloned(),
                    ..StagingFacts::default()
                },
            )
        })
        .collect();
    let rows = build_rows(old, &new, Some(&staging), &BTreeSet::new());
    let sides = [(Side::Old, old), (Side::New, &new)];
    digest_sides(objects, &sides, &rows, table, cache)?;
    Ok(LocalCapture {
        new_snapshot: Box::new(committed_snapshot(Side::New, &new, table, cache)),
        rows,
        failures: Vec::new(),
        worktree_entries: None,
    })
}

/// Staging provenance of one worktree inventory path: staged is `HEAD`
/// versus the index, unstaged is the index versus the final disk entry.
fn worktree_staging(expect: &Expect, disk: Option<&Leaf>) -> StagingFacts {
    let staged_content = expect.index.as_ref().and_then(staged_leaf);
    let intent_to_add = expect.index.as_ref().is_some_and(|leaf| leaf.intent_to_add);
    let staged = expect.head != staged_content;
    let unstaged = match &expect.index {
        // An intent-to-add entry stages nothing, so whatever is on disk
        // (content or a deletion) is unstaged.
        Some(_) if intent_to_add => true,
        Some(_) => staged_content.as_ref() != disk,
        None => false,
    };
    StagingFacts {
        staged,
        unstaged,
        untracked: expect.index.is_none() && disk.is_some(),
        intent_to_add,
        staged_leaf: staged_content.filter(|_| staged),
    }
}

fn tree_leaves(tree: &CommittedTreeSnapshot, side: Side) -> Result<BTreeMap<Vec<u8>, Leaf>, Diagnostic> {
    tree.entries()
        .map(|entries| entries.iter().map(|(path, leaf)| (path.clone(), Leaf::from(leaf))).collect())
        .map_err(|error: ObjectError| capture_error(object_code(&error), Some(side)))
}

fn commit_side_id(side: &CapturedSide) -> Digest {
    match (&side.commit, &side.tree) {
        (Some(commit), Some(tree)) => identity::commit_side(&commit.0, &tree.0),
        _ => identity::empty_side(),
    }
}

/// Record every non-gitlink blob of `leaves` in `wanted` with the strongest
/// [`retention`] any of its paths needs.
fn want_leaves(wanted: &mut BTreeMap<String, Retain>, leaves: &BTreeMap<Vec<u8>, Leaf>, rows: &[Row], include_rust: bool) {
    let changed: BTreeSet<&Vec<u8>> = rows.iter().flat_map(Row::paths).collect();
    for (path, leaf) in leaves {
        if leaf.kind == LeafKind::Gitlink {
            continue;
        }
        let retain = retention(path, changed.contains(path), include_rust);
        let slot = wanted.entry(leaf.oid.clone()).or_insert(Retain::No);
        *slot = (*slot).max(retain);
    }
}

/// Digest every blob of both committed sides once.
fn digest_sides(
    objects: &PinnedObjects,
    sides: &[(Side, &BTreeMap<Vec<u8>, Leaf>)],
    rows: &[Row],
    table: &mut DigestTable,
    cache: &ObjectCache,
) -> Result<(), Vec<Diagnostic>> {
    let mut wanted = BTreeMap::new();
    for (_, leaves) in sides {
        want_leaves(&mut wanted, leaves, rows, false);
    }
    let failures = digest_objects(objects, &wanted, table, cache);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failure_diagnostics(&failures, sides))
    }
}

/// One diagnostic per path (and side) whose blob could not be read.
fn failure_diagnostics(
    failures: &[(String, DiagnosticCode)],
    sides: &[(Side, &BTreeMap<Vec<u8>, Leaf>)],
) -> Vec<Diagnostic> {
    let codes: std::collections::HashMap<&str, DiagnosticCode> =
        failures.iter().map(|(id, code)| (id.as_str(), *code)).collect();
    let mut diagnostics = Vec::new();
    for (side, leaves) in sides {
        for (path, leaf) in leaves.iter() {
            if let Some(code) = codes.get(leaf.oid.as_str()) {
                diagnostics.push(capture_error(*code, Some(*side)).path(path.as_slice().into()));
            }
        }
    }
    diagnostics.sort();
    diagnostics.dedup();
    diagnostics
}

fn committed_snapshot(
    side: Side,
    leaves: &BTreeMap<Vec<u8>, Leaf>,
    table: &DigestTable,
    cache: &Arc<ObjectCache>,
) -> GitSnapshot {
    let mut snapshot = GitSnapshot::new(side, cache.clone());
    for (path, leaf) in leaves {
        let Some(entry) = entry_of(leaf, table) else { continue };
        let source = match leaf.kind {
            LeafKind::Gitlink => Source::Gitlink,
            _ => Source::Object {
                id: leaf.oid.clone(),
                size: table.get(&leaf.oid).map_or(0, |(_, size)| *size),
            },
        };
        snapshot.insert(path.clone(), entry, source);
    }
    snapshot
}
