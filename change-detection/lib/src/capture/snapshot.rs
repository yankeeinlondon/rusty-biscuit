//! The captured sides handed to analyzers, and the shared object cache that
//! makes each distinct blob load at most once per report.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use sniff::filesystem::git::{ObjectError, PinnedObjects};

use super::{Leaf, LeafKind, parallel_chunks};
use crate::report::{Digest, DiagnosticCode, Entry, GitOid, Side};
use crate::side::{DocumentHeader, MAX_ANALYZED_FILE_BYTES, ReadError, ReadOutcome, Snapshot, is_markdown_path};

/// BLAKE3 digest and byte size per Git blob id.
pub(super) type DigestTable = HashMap<String, (Digest, u64)>;

/// How much of a blob capture keeps for later analysis. Ordered so that the
/// strongest need of any path sharing a blob id wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Retain {
    No,
    /// Markdown: only the documentation reader reads it, through its header.
    Header,
    Full,
}

/// How much of `path` later analysis reads: the header of Markdown, the
/// whole of changed files and data, manifest, and (for a worktree) Rust
/// inputs, and nothing otherwise.
pub(super) fn retention(path: &[u8], changed: bool, include_rust: bool) -> Retain {
    if is_markdown_path(path) {
        Retain::Header
    } else if changed || analysis_input(path, include_rust) {
        Retain::Full
    } else {
        Retain::No
    }
}

/// Blob bytes kept by the shared cache.
enum Cached {
    /// The whole blob, and its documentation view once a Markdown path
    /// has read it (or capture selected it, or a header entry it replaced
    /// held it).
    Full { bytes: Arc<[u8]>, header: OnceLock<DocumentHeader> },
    Header(DocumentHeader),
}

/// Blob bytes shared by both sides, keyed by Git blob id.
pub(super) struct ObjectCache {
    objects: Option<PinnedObjects>,
    bytes: Mutex<HashMap<String, Cached>>,
}

impl ObjectCache {
    pub(super) fn new(objects: Option<PinnedObjects>) -> Self {
        Self {
            objects,
            bytes: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn retain(&self, id: &str, bytes: Arc<[u8]>) {
        self.retain_full(id, bytes, OnceLock::new());
    }

    /// Keep the whole blob together with the documentation view already
    /// selected from it, so a Markdown read does not select it again.
    pub(super) fn retain_document(&self, id: &str, bytes: Arc<[u8]>, header: DocumentHeader) {
        self.retain_full(id, bytes, OnceLock::from(header));
    }

    fn retain_full(&self, id: &str, bytes: Arc<[u8]>, header: OnceLock<DocumentHeader>) {
        let mut cached = self.lock();
        // The id names exactly these bytes, so a view already selected from
        // them (a Markdown path's header, before a full reader of the same
        // blob) stays their view.
        let header = match cached.get(id) {
            _ if header.get().is_some() => header,
            Some(Cached::Header(selected)) => OnceLock::from(selected.clone()),
            Some(Cached::Full { header: selected, .. }) => selected.get().cloned().map_or(header, OnceLock::from),
            None => header,
        };
        cached.insert(id.to_owned(), Cached::Full { bytes, header });
    }

    /// Keep `header` unless the whole blob is already kept.
    pub(super) fn retain_header(&self, id: &str, header: DocumentHeader) {
        self.lock().entry(id.to_owned()).or_insert(Cached::Header(header));
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Cached>> {
        self.bytes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, id: &str, size: u64, limit: u64) -> Result<ReadOutcome, ReadError> {
        if size > limit {
            return Ok(ReadOutcome::TooLarge);
        }
        if let Some(Cached::Full { bytes, .. }) = self.lock().get(id) {
            return Ok(ReadOutcome::Bytes(bytes.clone()));
        }
        let bytes = self.load(id, size)?;
        self.retain(id, bytes.clone());
        Ok(ReadOutcome::Bytes(bytes))
    }

    /// The documentation view of blob `id`, selected at most once per id
    /// while the cache keeps it; the whole blob, when kept, stays available
    /// to [`ObjectCache::read`].
    fn read_header(&self, id: &str, size: u64) -> Result<DocumentHeader, ReadError> {
        match self.lock().get(id) {
            Some(Cached::Full { bytes, header }) => return Ok(header.get_or_init(|| DocumentHeader::of(bytes)).clone()),
            Some(Cached::Header(header)) => return Ok(header.clone()),
            None => {}
        }
        let header = DocumentHeader::of(&self.load(id, size)?);
        self.retain_header(id, header.clone());
        Ok(header)
    }

    /// Decode the pinned blob `id`, whose recorded size is `size`.
    fn load(&self, id: &str, size: u64) -> Result<Arc<[u8]>, ReadError> {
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
        Ok(bytes)
    }
}

pub(super) fn object_code(error: &ObjectError) -> DiagnosticCode {
    match error {
        ObjectError::Missing { .. } => DiagnosticCode::ObjectMissing,
        _ => DiagnosticCode::ObjectUnreadable,
    }
}

/// Read every blob in `wanted` once (in parallel), recording its digest and
/// size, and keep what its [`Retain`] asks for: the whole blob within the
/// analysis bound, otherwise its header when one is wanted. Ids already in
/// `table` are skipped. Returns the ids
/// that could not be read, with their diagnostic codes, in id order.
pub(super) fn digest_objects(
    objects: &PinnedObjects,
    wanted: &BTreeMap<String, Retain>,
    table: &mut DigestTable,
    cache: &ObjectCache,
) -> Vec<(String, DiagnosticCode)> {
    let todo: Vec<(&String, Retain)> = wanted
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
                    match retain {
                        Retain::Full if size <= MAX_ANALYZED_FILE_BYTES => cache.retain(id, Arc::from(bytes)),
                        // An oversized blob also named by a Markdown path
                        // still serves that path's header.
                        Retain::Full | Retain::Header => cache.retain_header(id, DocumentHeader::of_vec(bytes)),
                        Retain::No => {}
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
    /// The documentation view of Markdown captured from disk and unknown to
    /// Git; whole only when `complete`.
    Header(DocumentHeader),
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
            // A `#[path]` module can live at a Markdown path. Capture keeps
            // such unpinned bytes whole when they are within the header
            // window and either open with no fence or end at the closing
            // line. Module discovery, not this read, declines Markdown whose
            // fence closes within that window, so both extents reach the
            // same decision; a fence closing past it is not recognized and
            // these bytes are `TooLarge` like any other unpinned document.
            Some(Source::Header(header)) if header.complete && header.bytes.len() as u64 <= limit => {
                Ok(ReadOutcome::Bytes(header.bytes.clone()))
            }
            Some(Source::Header(_) | Source::TooLarge) => Ok(ReadOutcome::TooLarge),
        }
    }

    fn read_header(&self, path: &[u8]) -> Result<Option<DocumentHeader>, ReadError> {
        if let Some(code) = self.failed.get(path) {
            return Err(ReadError { code: *code });
        }
        match self.sources.get(path) {
            None | Some(Source::Gitlink) => Ok(None),
            Some(Source::Object { id, size }) => self.cache.read_header(id, *size).map(Some),
            Some(Source::Bytes(bytes)) => Ok(Some(DocumentHeader::of(bytes))),
            Some(Source::Header(header)) => Ok(Some(header.clone())),
            // Worktree capture keeps a header for every Markdown path, so
            // only non-Markdown content lands here.
            Some(Source::TooLarge) => Err(ReadError { code: DiagnosticCode::CaptureFailed }),
        }
    }

    fn failed(&self) -> Vec<&[u8]> {
        let mut paths: Vec<&[u8]> = self.failed.keys().map(Vec::as_slice).collect();
        paths.sort();
        paths
    }
}

/// Whether later analysis reads the whole of this path on every side, not
/// only when it changed: Cargo manifests and lockfiles, other TOML/JSON/YAML
/// data, and (for a worktree) Rust sources used for module lookup. Markdown
/// is read through its header (see [`retention`]).
fn analysis_input(path: &[u8], include_rust: bool) -> bool {
    let name = path.rsplit(|byte| *byte == b'/').next().unwrap_or(path);
    let ends_with = |suffix: &[u8]| {
        name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    };
    name == b"Cargo.lock"
        || ends_with(b".toml")
        || ends_with(b".json")
        || ends_with(b".yaml")
        || ends_with(b".yml")
        || (include_rust && ends_with(b".rs"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDE: &[u8] = b"---\nblast_radius: [src/lib.rs]\n---\n# Guide\n";
    const PREFIX: usize = 35;

    /// A blob kept whole for a full reader serves Markdown paths through
    /// one documentation view, selected once, and stays fully readable.
    #[test]
    fn capture_full_blob_header_view_is_selected_once() {
        let cache = ObjectCache::new(None);
        let size = GUIDE.len() as u64;
        cache.retain("guide", Arc::from(GUIDE));

        let first = cache.read_header("guide", size).expect("cached header");
        let second = cache.read_header("guide", size).expect("cached header");

        assert_eq!((&*first.bytes, first.complete), (&GUIDE[..PREFIX], false));
        assert!(Arc::ptr_eq(&first.bytes, &second.bytes));
        let Ok(ReadOutcome::Bytes(full)) = cache.read("guide", size, MAX_ANALYZED_FILE_BYTES) else {
            panic!("the whole blob stays readable");
        };
        assert_eq!(&*full, GUIDE);
    }

    /// Worktree capture hands over the view it already selected with the
    /// whole document.
    #[test]
    fn capture_retained_document_reuses_the_selected_view() {
        let cache = ObjectCache::new(None);
        let whole: Arc<[u8]> = Arc::from(b"# Notes\n".as_slice());
        let selected = DocumentHeader { bytes: whole.clone(), complete: true, selected: 0 };
        cache.retain_document("notes", whole.clone(), selected);

        let header = cache.read_header("notes", 8).expect("cached header");

        assert!(header.complete && Arc::ptr_eq(&header.bytes, &whole));
        assert!(matches!(cache.read("notes", 8, MAX_ANALYZED_FILE_BYTES), Ok(ReadOutcome::Bytes(bytes)) if Arc::ptr_eq(&bytes, &whole)));
    }
}
