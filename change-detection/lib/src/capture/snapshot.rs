//! The captured sides handed to analyzers, and the shared object cache that
//! makes each distinct blob load at most once per report.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use sniff::filesystem::git::{ObjectError, PinnedObjects};

use super::{Leaf, LeafKind, parallel_chunks};
use crate::report::{Digest, DiagnosticCode, Entry, GitOid, Side};
use crate::side::{MAX_ANALYZED_FILE_BYTES, ReadError, ReadOutcome, Snapshot};

/// BLAKE3 digest and byte size per Git blob id.
pub(super) type DigestTable = HashMap<String, (Digest, u64)>;

/// Blob bytes shared by both sides, keyed by Git blob id.
pub(super) struct ObjectCache {
    objects: Option<PinnedObjects>,
    bytes: Mutex<HashMap<String, Arc<[u8]>>>,
}

impl ObjectCache {
    pub(super) fn new(objects: Option<PinnedObjects>) -> Self {
        Self {
            objects,
            bytes: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn retain(&self, id: &str, bytes: Arc<[u8]>) {
        self.lock().insert(id.to_owned(), bytes);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<[u8]>>> {
        self.bytes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, id: &str, size: u64, limit: u64) -> Result<ReadOutcome, ReadError> {
        if size > limit {
            return Ok(ReadOutcome::TooLarge);
        }
        if let Some(bytes) = self.lock().get(id) {
            return Ok(ReadOutcome::Bytes(bytes.clone()));
        }
        let Some(objects) = &self.objects else {
            return Err(ReadError {
                code: DiagnosticCode::CaptureFailed,
            });
        };
        let bytes: Arc<[u8]> = objects
            .reader()
            .read_blob(id)
            .map_err(|error| ReadError {
                code: object_code(&error),
            })?
            .into();
        // The pinned id names these exact bytes; a different length means
        // the object store changed under the report.
        if bytes.len() as u64 != size {
            return Err(ReadError {
                code: DiagnosticCode::ObjectUnreadable,
            });
        }
        self.retain(id, bytes.clone());
        Ok(ReadOutcome::Bytes(bytes))
    }
}

pub(super) fn object_code(error: &ObjectError) -> DiagnosticCode {
    match error {
        ObjectError::Missing { .. } => DiagnosticCode::ObjectMissing,
        _ => DiagnosticCode::ObjectUnreadable,
    }
}

/// Read every blob in `wanted` once (in parallel), recording its digest and
/// size, and keep the bytes of those flagged for retention that are within
/// the analysis bound. Ids already in `table` are skipped. Returns the ids
/// that could not be read, with their diagnostic codes, in id order.
pub(super) fn digest_objects(
    objects: &PinnedObjects,
    wanted: &BTreeMap<String, bool>,
    table: &mut DigestTable,
    cache: &ObjectCache,
) -> Vec<(String, DiagnosticCode)> {
    let todo: Vec<(&String, bool)> = wanted
        .iter()
        .filter(|(id, _)| !table.contains_key(id.as_str()))
        .map(|(id, retain)| (id, *retain))
        .collect();
    let results = parallel_chunks(&todo, |chunk| {
        let reader = objects.reader();
        chunk
            .iter()
            .map(|(id, retain)| match reader.read_blob(id) {
                Ok(bytes) => {
                    let digest = Digest::of_bytes(&bytes);
                    let size = bytes.len() as u64;
                    if *retain && size <= MAX_ANALYZED_FILE_BYTES {
                        cache.retain(id, Arc::from(bytes));
                    }
                    ((*id).clone(), Ok((digest, size)))
                }
                Err(error) => ((*id).clone(), Err(object_code(&error))),
            })
            .collect()
    });
    let mut failures = Vec::new();
    for (id, result) in results {
        match result {
            Ok(found) => {
                table.insert(id, found);
            }
            Err(code) => failures.push((id, code)),
        }
    }
    failures.sort();
    failures
}

/// The descriptor of `leaf`, or `None` when its blob has no digest (it
/// could not be read).
pub(super) fn entry_of(leaf: &Leaf, table: &DigestTable) -> Option<Entry> {
    match leaf.kind {
        LeafKind::Gitlink => Some(Entry::Gitlink {
            commit: GitOid(leaf.oid.clone()),
        }),
        LeafKind::Symlink => table.get(&leaf.oid).map(|(digest, _)| Entry::Symlink {
            digest: digest.clone(),
        }),
        LeafKind::Regular | LeafKind::Executable => {
            table.get(&leaf.oid).map(|(digest, _)| Entry::Blob {
                executable: leaf.kind == LeafKind::Executable,
                digest: digest.clone(),
            })
        }
    }
}

/// Where a leaf's bytes come from.
pub(super) enum Source {
    /// A pinned blob, read through the shared cache.
    Object { id: String, size: u64 },
    /// Bytes captured from disk.
    Bytes(Arc<[u8]>),
    /// Captured bytes too large to keep for detailed analysis.
    TooLarge,
    /// A gitlink: it has no bytes on this side.
    Gitlink,
}

/// One captured side: complete entries, how to read each, and the paths
/// whose capture failed (reads of those return the failure).
pub(super) struct GitSnapshot {
    side: Side,
    entries: BTreeMap<Vec<u8>, Entry>,
    sources: HashMap<Vec<u8>, Source>,
    failed: HashMap<Vec<u8>, DiagnosticCode>,
    cache: Arc<ObjectCache>,
}

impl GitSnapshot {
    pub(super) fn new(side: Side, cache: Arc<ObjectCache>) -> Self {
        Self {
            side,
            entries: BTreeMap::new(),
            sources: HashMap::new(),
            failed: HashMap::new(),
            cache,
        }
    }

    pub(super) fn insert(&mut self, path: Vec<u8>, entry: Entry, source: Source) {
        self.sources.insert(path.clone(), source);
        self.entries.insert(path, entry);
    }

    pub(super) fn fail(&mut self, path: Vec<u8>, code: DiagnosticCode) {
        self.failed.insert(path, code);
    }
}

impl Snapshot for GitSnapshot {
    fn side(&self) -> Side {
        self.side
    }

    fn entries(&self) -> &BTreeMap<Vec<u8>, Entry> {
        &self.entries
    }

    fn read(&self, path: &[u8], limit: u64) -> Result<ReadOutcome, ReadError> {
        if let Some(code) = self.failed.get(path) {
            return Err(ReadError { code: *code });
        }
        match self.sources.get(path) {
            None | Some(Source::Gitlink) => Ok(ReadOutcome::Absent),
            Some(Source::Object { id, size }) => self.cache.read(id, *size, limit),
            Some(Source::Bytes(bytes)) if bytes.len() as u64 > limit => Ok(ReadOutcome::TooLarge),
            Some(Source::Bytes(bytes)) => Ok(ReadOutcome::Bytes(bytes.clone())),
            Some(Source::TooLarge) => Ok(ReadOutcome::TooLarge),
        }
    }

    fn failed(&self) -> Vec<&[u8]> {
        let mut paths: Vec<&[u8]> = self.failed.keys().map(Vec::as_slice).collect();
        paths.sort();
        paths
    }
}

/// Whether later analysis reads this path on every side, not only when it
/// changed: Cargo manifests and lockfiles, other TOML/JSON/YAML data,
/// Markdown, and (for a worktree) Rust sources used for module lookup.
pub(super) fn analysis_input(path: &[u8], include_rust: bool) -> bool {
    let name = path.rsplit(|byte| *byte == b'/').next().unwrap_or(path);
    let ends_with = |suffix: &[u8]| {
        name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    };
    name == b"Cargo.lock"
        || ends_with(b".toml")
        || ends_with(b".json")
        || ends_with(b".yaml")
        || ends_with(b".yml")
        || ends_with(b".md")
        || (include_rust && ends_with(b".rs"))
}
