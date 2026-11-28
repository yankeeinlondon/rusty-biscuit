//! File rows from two leaf inventories (plan Rules 2 and 6).

use std::collections::{BTreeMap, BTreeSet};

use super::Leaf;
use super::LeafKind;
use super::snapshot::{DigestTable, entry_of};
use crate::report::{FileAnalysis, FileChange, FileKind, GitPath, RenameEvidence, Staging};

/// Where one path's change was observed, before digests are attached.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct StagingFacts {
    pub staged: bool,
    pub unstaged: bool,
    pub untracked: bool,
    pub intent_to_add: bool,
    /// The staged index leaf, when the path is staged and the index holds
    /// content for it.
    pub staged_leaf: Option<Leaf>,
}

impl StagingFacts {
    pub(super) fn to_staging(&self, table: &DigestTable) -> Staging {
        Staging {
            staged: self.staged,
            unstaged: self.unstaged,
            untracked: self.untracked,
            intent_to_add: self.intent_to_add.then_some(true),
            staged_entry: self.staged_leaf.as_ref().and_then(|leaf| entry_of(leaf, table)),
        }
    }

    fn merged(deleted: &StagingFacts, added: &StagingFacts) -> StagingFacts {
        StagingFacts {
            staged: deleted.staged || added.staged,
            unstaged: deleted.unstaged || added.unstaged,
            untracked: added.untracked,
            intent_to_add: added.intent_to_add,
            staged_leaf: added.staged_leaf.clone(),
        }
    }
}

/// One file row with leaves instead of entry descriptors.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub old_path: Option<Vec<u8>>,
    pub new_path: Option<Vec<u8>>,
    pub old: Option<Leaf>,
    pub new: Option<Leaf>,
    pub kind: FileKind,
    pub content_changed: bool,
    pub mode_changed: bool,
    pub type_changed: bool,
    pub rename_evidence: Option<RenameEvidence>,
    pub staging: Option<StagingFacts>,
}

impl Row {
    /// Every path the row names.
    pub(super) fn paths(&self) -> impl Iterator<Item = &Vec<u8>> {
        self.old_path.iter().chain(self.new_path.iter())
    }

    pub(super) fn to_file_change(&self, table: &DigestTable) -> FileChange {
        FileChange {
            old_path: self.old_path.as_deref().map(GitPath::from),
            new_path: self.new_path.as_deref().map(GitPath::from),
            old_entry: self.old.as_ref().and_then(|leaf| entry_of(leaf, table)),
            new_entry: self.new.as_ref().and_then(|leaf| entry_of(leaf, table)),
            kind: self.kind,
            content_changed: self.content_changed,
            mode_changed: self.mode_changed,
            type_changed: self.type_changed,
            rename_evidence: self.rename_evidence,
            staging: self.staging.as_ref().map(|facts| facts.to_staging(table)),
            owners: None,
            analysis: FileAnalysis::FileLevel,
            unassigned_ranges: None,
        }
    }
}

/// Rows for every path whose leaf differs between `old` and `new`, plus an
/// `unchanged_on_disk` row for each `staged` path whose leaves are equal
/// (a staged change undone on disk). Paths in `excluded` (whose capture
/// failed) get no row. Removed and added leaves of the same entry type and
/// identical Git object id pair as renames when the pairing is one-to-one.
pub(super) fn build_rows(
    old: &BTreeMap<Vec<u8>, Leaf>,
    new: &BTreeMap<Vec<u8>, Leaf>,
    staging: Option<&BTreeMap<Vec<u8>, StagingFacts>>,
    excluded: &BTreeSet<Vec<u8>>,
) -> Vec<Row> {
    let paths: BTreeSet<&Vec<u8>> = old.keys().chain(new.keys()).collect();
    let staged_paths = staging
        .into_iter()
        .flat_map(|facts| facts.iter())
        .filter(|(_, facts)| facts.staged)
        .map(|(path, _)| path);
    let paths: BTreeSet<&Vec<u8>> = paths.into_iter().chain(staged_paths).collect();

    let mut rows = Vec::new();
    for path in paths {
        if excluded.contains(path) {
            continue;
        }
        let (before, after) = (old.get(path), new.get(path));
        let facts = staging.and_then(|facts| facts.get(path)).cloned();
        if before == after {
            if facts.as_ref().is_some_and(|facts| facts.staged) {
                // Both paths even when neither side has an entry: an undone
                // staged addition keeps its path and staged descriptor.
                rows.push(Row {
                    old_path: Some(path.clone()),
                    new_path: Some(path.clone()),
                    old: before.cloned(),
                    new: after.cloned(),
                    kind: FileKind::UnchangedOnDisk,
                    content_changed: false,
                    mode_changed: false,
                    type_changed: false,
                    rename_evidence: None,
                    staging: facts,
                });
            }
            continue;
        }
        let (kind, content_changed, mode_changed, type_changed) = match (before, after) {
            (None, Some(_)) => (FileKind::Added, true, false, false),
            (Some(_), None) => (FileKind::Deleted, true, false, false),
            (Some(before), Some(after)) => {
                let content = before.oid != after.oid;
                let mode = before.kind.mode() != after.kind.mode();
                if before.kind.type_name() == after.kind.type_name() {
                    (FileKind::Modified, content, mode, false)
                } else {
                    (FileKind::TypeChanged, content, mode, true)
                }
            }
            (None, None) => unreachable!("equal leaves were handled above"),
        };
        rows.push(Row {
            old_path: before.map(|_| path.clone()),
            new_path: after.map(|_| path.clone()),
            old: before.cloned(),
            new: after.cloned(),
            kind,
            content_changed,
            mode_changed,
            type_changed,
            rename_evidence: None,
            staging: facts,
        });
    }
    pair_renames(rows)
}

/// Merge each one-to-one group of a `deleted` and an `added` row with the
/// same entry type and object id into one `renamed` row. Groups with more
/// than one candidate on either side stay as separate rows.
fn pair_renames(rows: Vec<Row>) -> Vec<Row> {
    type Key = (&'static str, String);
    let mut groups: BTreeMap<Key, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        match (row.kind, &row.old, &row.new) {
            (FileKind::Deleted, Some(leaf), None) => groups
                .entry((leaf.kind.type_name(), leaf.oid.clone()))
                .or_default()
                .0
                .push(index),
            (FileKind::Added, None, Some(leaf)) => groups
                .entry((leaf.kind.type_name(), leaf.oid.clone()))
                .or_default()
                .1
                .push(index),
            _ => {}
        }
    }
    let mut consumed = vec![false; rows.len()];
    let mut renamed = Vec::new();
    for (deleted, added) in groups.values() {
        let ([deleted], [added]) = (deleted.as_slice(), added.as_slice()) else {
            continue;
        };
        let (gone, new) = (&rows[*deleted], &rows[*added]);
        let (Some(before), Some(after)) = (&gone.old, &new.new) else {
            continue;
        };
        consumed[*deleted] = true;
        consumed[*added] = true;
        let evidence = if before.kind == LeafKind::Gitlink {
            RenameEvidence::IdenticalPointer
        } else {
            RenameEvidence::IdenticalContent
        };
        let staging = match (&gone.staging, &new.staging) {
            (Some(gone), Some(new)) => Some(StagingFacts::merged(gone, new)),
            (gone, new) => new.clone().or_else(|| gone.clone()),
        };
        renamed.push(Row {
            old_path: gone.old_path.clone(),
            new_path: new.new_path.clone(),
            old: Some(before.clone()),
            new: Some(after.clone()),
            kind: FileKind::Renamed,
            content_changed: false,
            mode_changed: before.kind.mode() != after.kind.mode(),
            type_changed: false,
            rename_evidence: Some(evidence),
            staging,
        });
    }
    rows.into_iter()
        .zip(consumed)
        .filter_map(|(row, consumed)| (!consumed).then_some(row))
        .chain(renamed)
        .collect()
}
