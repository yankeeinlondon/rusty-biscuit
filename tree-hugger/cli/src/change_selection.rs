//! `--changed` on the declaration commands: the declarations a comparison
//! with the base reports as added or modified, keyed by file and record ID,
//! with the change metadata `--json` and `--jsonl` attach to each.
//!
//! The comparison's captured bytes are handed back to the scan, so the
//! records listed are analyzed from exactly the bytes that were compared.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tree_hugger::change::{ChangeClass, ChangeKind, ChangeReport, ChangeSide, ChangeSideKind};
use tree_hugger::{SourceFile, SymbolId, SymbolRecord, TextSpan, portable_relative};

use crate::report::ReportError;

/// One selected declaration's change, as `changes_by_id` and a `--jsonl`
/// line's `change` write it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChangeMeta {
    pub(crate) kind: ChangeKind,
    pub(crate) classes: Vec<ChangeClass>,
    pub(crate) base: Option<SideMeta>,
    pub(crate) current: Option<SideMeta>,
}

/// One side of a change: its scan-root-relative path, ID and span.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SideMeta {
    pub(crate) path: String,
    pub(crate) id: String,
    pub(crate) span: TextSpan,
}

impl SideMeta {
    fn new(side: &ChangeSide, scan_root: &Path) -> Self {
        Self { path: portable_relative(&side.path, scan_root), id: side.id.0.clone(), span: side.span.clone() }
    }
}

#[derive(Debug)]
struct FileChanges {
    by_id: HashMap<SymbolId, ChangeMeta>,
    /// The bytes the comparison read, taken by the file's one scan.
    source: Mutex<Option<SourceFile>>,
}

/// The added and modified declarations of one comparison.
#[derive(Debug, Default)]
pub(crate) struct ChangeSelection {
    files: HashMap<PathBuf, FileChanges>,
    /// The sources the comparison could not analyze, scan-root relative.
    pub(crate) errors: Vec<ReportError>,
}

impl ChangeSelection {
    /// The added and modified declarations of `report` (removed ones have no
    /// current declaration to list), with paths relative to `scan_root`.
    pub(crate) fn new(report: ChangeReport, scan_root: &Path) -> Self {
        let errors = report
            .errors
            .iter()
            .map(|error| ReportError {
                file: portable_relative(&error.path, scan_root),
                kind: match error.side {
                    ChangeSideKind::Base => "base_unanalyzable",
                    ChangeSideKind::Current => "current_unanalyzable",
                },
                message: error.message.clone(),
            })
            .collect();
        let mut files = HashMap::new();
        for file in report.files {
            let Some(current_path) = file.current_path.clone() else { continue };
            let by_id: HashMap<SymbolId, ChangeMeta> = file
                .changes
                .iter()
                .filter(|change| matches!(change.kind, ChangeKind::Added | ChangeKind::Modified))
                .filter_map(|change| {
                    let current = change.current.as_ref()?;
                    let meta = ChangeMeta {
                        kind: change.kind,
                        classes: change.classes.clone(),
                        base: change.base.as_ref().map(|side| SideMeta::new(side, scan_root)),
                        current: Some(SideMeta::new(current, scan_root)),
                    };
                    Some((current.id.clone(), meta))
                })
                .collect();
            if by_id.is_empty() {
                continue;
            }
            files.insert(current_path, FileChanges { by_id, source: Mutex::new(file.current_source) });
        }
        Self { files, errors }
    }

    /// Whether `file`, a file identity, holds a selected declaration.
    pub(crate) fn contains_file(&self, file: &Path) -> bool {
        self.files.contains_key(file)
    }

    /// The compared bytes of `file`, once.
    pub(crate) fn take_source(&self, file: &Path) -> Option<SourceFile> {
        self.files.get(file)?.source.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    /// The change of `record` in `file`, when it is a selected declaration.
    pub(crate) fn change(&self, file: &Path, record: &SymbolRecord) -> Option<&ChangeMeta> {
        self.files.get(file)?.by_id.get(&record.id)
    }

    /// The `changes_by_id` map of `records` (one file's emitted records):
    /// the selected ones, keyed by their emitted ID. Context-only records
    /// have no entry.
    pub(crate) fn by_id<'a>(
        &'a self,
        file: &Path,
        records: impl IntoIterator<Item = &'a SymbolRecord>,
    ) -> BTreeMap<String, &'a ChangeMeta> {
        records
            .into_iter()
            .filter_map(|record| Some((record.id.0.clone(), self.change(file, record)?)))
            .collect()
    }
}
