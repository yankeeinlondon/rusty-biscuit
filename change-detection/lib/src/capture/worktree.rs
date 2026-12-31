//! Raw worktree capture (plan Rules 5 and 6).
//!
//! Every selected leaf is first observed (presence and metadata), then read
//! once beneath an anchored directory handle: parents are opened with
//! `open_dir_nofollow`, files with a no-follow open, and links with
//! `read_link_contents`, so a symbolic link is never followed and a path
//! cannot escape the worktree. Handle and path metadata are compared with
//! the first observation before and after each read; any difference is a
//! path-scoped `capture_changed`. Bytes are hashed exactly as read: no
//! filter, end-of-line conversion, or Git subprocess runs.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;
use std::sync::Arc;

use cap_primitives::fs::{FollowSymlinks, Metadata, OpenOptions};
use sniff::filesystem::git::{IndexLeaf, PinnedObjects, WorktreeCapabilities};

use super::snapshot::{Retain, retention};
use super::{CaptureHooks, Leaf, LeafKind, parallel_chunks};
use crate::report::{Digest, DiagnosticCode};
use crate::side::{DocumentHeader, MAX_ANALYZED_FILE_BYTES};

/// What the pinned HEAD and index say about one inventory path.
#[derive(Debug, Clone, Default)]
pub(super) struct Expect {
    pub head: Option<Leaf>,
    pub index: Option<IndexLeaf>,
}

impl Expect {
    fn is_gitlink(&self) -> bool {
        self.index
            .as_ref()
            .is_some_and(|leaf| LeafKind::from(leaf.mode) == LeafKind::Gitlink)
            || self.head.as_ref().is_some_and(|leaf| leaf.kind == LeafKind::Gitlink)
    }

    /// The tracked kind Git would check this path out as: the index
    /// entry's, falling back to HEAD's.
    fn tracked_kind(&self) -> Option<LeafKind> {
        self.index
            .as_ref()
            .filter(|leaf| !leaf.intent_to_add)
            .map(|leaf| LeafKind::from(leaf.mode))
            .or_else(|| self.head.as_ref().map(|leaf| leaf.kind))
    }
}

/// What a worktree read keeps for later analysis.
#[derive(Debug, Clone)]
pub(super) enum Kept {
    /// Nothing: content that no worktree reader reads in full and Git names
    /// (equal to HEAD at the same path), or beyond the bound.
    Nothing,
    /// Whole bytes shared by blob id with the other sides.
    Bytes(Arc<[u8]>),
    /// Whole bytes of a non-input path that differs from HEAD, so its row
    /// reads it. Git names the blob, but it may be unavailable, so these
    /// bytes serve every side that reads the same blob id.
    Local(Arc<[u8]>),
    /// Markdown unknown to Git keeps its documentation view
    /// ([`DocumentHeader::of_unpinned`]).
    Header(DocumentHeader),
    /// Markdown whose blob Git names: the whole captured document when
    /// [`DocumentHeader::of_captured`] keeps it for a full read, otherwise
    /// the decisive prefix. Either is shared by blob id with the other sides.
    Pinned { header: DocumentHeader, whole: Option<Arc<[u8]>> },
}

/// The captured state of one inventory path.
#[derive(Debug, Clone)]
pub(super) enum DiskResult {
    /// Nothing tracked-shaped is on disk (missing, a directory, below a
    /// non-directory, or an untrackable special file).
    Absent,
    Leaf {
        leaf: Leaf,
        digest: Digest,
        size: u64,
        kept: Kept,
    },
    /// A directory at a gitlink path: the caller reads its checkout HEAD.
    GitlinkDir,
    /// A skip-worktree entry with nothing tracked-shaped on disk: Git
    /// treats its absence as matching the index. A present skip-worktree
    /// path is captured like any other leaf.
    FromIndex,
    Failed(DiagnosticCode),
}

pub(super) struct Worktree<'a> {
    pub root: &'a Path,
    pub caps: WorktreeCapabilities,
    pub hooks: &'a CaptureHooks,
    pub objects: &'a PinnedObjects,
    /// Every blob id the pinned HEAD and index hold. Naming an id does not
    /// prove its object is readable, so disk content with one of these ids
    /// drops its bytes only where no worktree reader needs them in full.
    pub known: &'a HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    file: bool,
    symlink: bool,
    dir: bool,
    len: u64,
    modified: Option<cap_primitives::time::SystemTime>,
    identity: Option<(u64, u64)>,
    mode: u32,
}

impl Stamp {
    fn of(metadata: &Metadata) -> Self {
        #[cfg(unix)]
        let (identity, mode) = {
            use cap_primitives::fs::MetadataExt as _;
            (Some((metadata.dev(), metadata.ino())), metadata.mode())
        };
        #[cfg(not(unix))]
        let (identity, mode) = (None, 0);
        Self {
            file: metadata.is_file(),
            symlink: metadata.is_symlink(),
            dir: metadata.is_dir(),
            len: metadata.len(),
            modified: metadata.modified().ok(),
            identity,
            mode,
        }
    }

    #[cfg(unix)]
    fn executable(&self) -> bool {
        self.mode & 0o111 != 0
    }

    #[cfg(not(unix))]
    fn executable(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone)]
enum Observed {
    Absent,
    File(Stamp),
    Symlink(Stamp),
    Dir,
    Failed(DiagnosticCode),
}

struct Item<'e> {
    path: Vec<u8>,
    components: Vec<OsString>,
    expect: &'e Expect,
    /// The index marks the entry skip-worktree (outside a sparse checkout
    /// or set by `git update-index --skip-worktree`).
    skipped: bool,
    /// Another inventory path folds to the same name on this
    /// case-insensitive host. Only a skipped item survives this to the
    /// observation, where absence is still decisive.
    ambiguous: bool,
}

/// Capture every path of `inventory` from disk.
pub(super) fn capture(
    worktree: &Worktree<'_>,
    inventory: &BTreeMap<Vec<u8>, Expect>,
) -> BTreeMap<Vec<u8>, DiskResult> {
    let mut results = BTreeMap::new();
    let mut items = Vec::new();
    for (path, expect) in inventory {
        let skipped = expect.index.as_ref().is_some_and(|leaf| leaf.skip_worktree);
        match host_components(path) {
            Some(components) => items.push(Item {
                path: path.clone(),
                components,
                expect,
                skipped,
                ambiguous: false,
            }),
            // This host cannot create the name, so the entry is absent.
            None if skipped => {
                results.insert(path.clone(), DiskResult::FromIndex);
            }
            None => {
                results.insert(path.clone(), DiskResult::Failed(DiagnosticCode::PathNotMaterializable));
            }
        }
    }
    if worktree.caps.ignore_case {
        let mut folded: HashMap<String, usize> = HashMap::new();
        for item in &items {
            *folded.entry(fold(&item.path)).or_default() += 1;
        }
        items.retain_mut(|item| {
            item.ambiguous = folded[&fold(&item.path)] > 1;
            if item.ambiguous && !item.skipped {
                results.insert(item.path.clone(), DiskResult::Failed(DiagnosticCode::PathAmbiguous));
                return false;
            }
            true
        });
    }

    let root = match cap_primitives::fs::open_ambient_dir(worktree.root, cap_primitives::ambient_authority()) {
        Ok(root) => root,
        Err(_) => {
            for item in items {
                results.insert(item.path, DiskResult::Failed(DiagnosticCode::CaptureFailed));
            }
            return results;
        }
    };

    let observed: Vec<Observed> = parallel_chunks(&items, |chunk| {
        let mut dirs = DirStack::new(&root);
        chunk.iter().map(|item| observe(&mut dirs, item)).collect()
    });

    if let Some(after_inventory) = &worktree.hooks.after_inventory {
        after_inventory(worktree.root);
    }

    let pairs: Vec<(&Item<'_>, Observed)> = items.iter().zip(observed).collect();
    let captured: Vec<DiskResult> = parallel_chunks(&pairs, |chunk| {
        let mut dirs = DirStack::new(&root);
        let reader = worktree.objects.reader();
        chunk
            .iter()
            .map(|(item, observed)| read_one(worktree, &mut dirs, &reader, item, observed))
            .collect()
    });
    for ((item, _), result) in pairs.iter().zip(captured) {
        results.insert(item.path.clone(), result);
    }
    results
}

fn fold(path: &[u8]) -> String {
    String::from_utf8_lossy(path).to_lowercase()
}

/// The host spelling of a Git path's components, or `None` when this host
/// cannot create such a name.
fn host_components(path: &[u8]) -> Option<Vec<OsString>> {
    path.split(|byte| *byte == b'/').map(host_component).collect()
}

fn host_component(component: &[u8]) -> Option<OsString> {
    if component.is_empty()
        || component == b"."
        || component == b".."
        || component.contains(&0)
        || component.eq_ignore_ascii_case(b".git")
    {
        return None;
    }
    #[cfg(windows)]
    {
        let text = std::str::from_utf8(component).ok()?;
        if text
            .chars()
            .any(|ch| (ch as u32) < 0x20 || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\'))
            || text.ends_with(['.', ' '])
        {
            return None;
        }
        let stem = text.split('.').next().unwrap_or(text).trim_end().to_ascii_uppercase();
        let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit()
                && stem.as_bytes()[3] != b'0');
        if reserved {
            return None;
        }
        Some(OsString::from(text))
    }
    #[cfg(unix)]
    {
        // APFS and HFS+ store names as UTF-8 and refuse other bytes.
        #[cfg(target_os = "macos")]
        std::str::from_utf8(component).ok()?;
        use std::os::unix::ffi::OsStrExt as _;
        Some(std::ffi::OsStr::from_bytes(component).to_os_string())
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::str::from_utf8(component).ok().map(OsString::from)
    }
}

/// Open parent-directory handles, reused across consecutive paths. Inputs
/// arrive in byte order, so paths sharing a directory are adjacent and at
/// most one handle per depth is open.
struct DirStack<'r> {
    root: &'r File,
    open: Vec<(OsString, File)>,
}

enum ParentError {
    /// A parent is missing or is not a directory (a file or a link): Git
    /// sees nothing at the leaf.
    Absent,
    Failed(DiagnosticCode),
}

impl<'r> DirStack<'r> {
    fn new(root: &'r File) -> Self {
        Self { root, open: Vec::new() }
    }

    fn parent(&mut self, components: &[OsString]) -> Result<&File, ParentError> {
        let common = self
            .open
            .iter()
            .zip(components)
            .take_while(|((name, _), component)| name == *component)
            .count();
        self.open.truncate(common);
        for component in &components[common..] {
            let opened = {
                let dir = self.open.last().map_or(self.root, |(_, file)| file);
                cap_primitives::fs::open_dir_nofollow(dir, Path::new(component))
                    .map_err(|error| classify_parent_error(dir, component, &error))
            };
            self.open.push((component.clone(), opened?));
        }
        Ok(self.open.last().map_or(self.root, |(_, file)| file))
    }
}

fn classify_parent_error(dir: &File, component: &OsString, error: &io::Error) -> ParentError {
    if is_absence(error) {
        return ParentError::Absent;
    }
    match cap_primitives::fs::stat(dir, Path::new(component), FollowSymlinks::No) {
        Ok(metadata) if !metadata.is_dir() => ParentError::Absent,
        Err(error) if is_absence(&error) => ParentError::Absent,
        _ => ParentError::Failed(DiagnosticCode::CaptureFailed),
    }
}

fn is_absence(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}

fn split<'i>(item: &'i Item<'_>) -> (&'i [OsString], &'i Path) {
    let (name, parents) = item
        .components
        .split_last()
        .expect("a Git path has at least one component");
    (parents, Path::new(name))
}

fn observe(dirs: &mut DirStack<'_>, item: &Item<'_>) -> Observed {
    let (parents, name) = split(item);
    let dir = match dirs.parent(parents) {
        Ok(dir) => dir,
        Err(ParentError::Absent) => return Observed::Absent,
        Err(ParentError::Failed(code)) => return Observed::Failed(code),
    };
    match cap_primitives::fs::stat(dir, name, FollowSymlinks::No) {
        Ok(metadata) if metadata.is_file() => Observed::File(Stamp::of(&metadata)),
        Ok(metadata) if metadata.is_symlink() => Observed::Symlink(Stamp::of(&metadata)),
        Ok(metadata) if metadata.is_dir() => Observed::Dir,
        // A socket, FIFO, or device cannot be a Git leaf.
        Ok(_) => Observed::Absent,
        Err(error) if is_absence(&error) => Observed::Absent,
        Err(error) if error.kind() == io::ErrorKind::InvalidFilename => {
            Observed::Failed(DiagnosticCode::PathNotMaterializable)
        }
        Err(_) => Observed::Failed(DiagnosticCode::CaptureFailed),
    }
}

fn read_one(
    worktree: &Worktree<'_>,
    dirs: &mut DirStack<'_>,
    reader: &sniff::filesystem::git::ObjectReader,
    item: &Item<'_>,
    observed: &Observed,
) -> DiskResult {
    let absent = match observed {
        Observed::Absent => true,
        Observed::Dir => !item.expect.is_gitlink(),
        Observed::Failed(code) => return DiskResult::Failed(*code),
        Observed::File(_) | Observed::Symlink(_) => false,
    };
    if absent {
        // Only verified absence keeps a skip-worktree entry's indexed
        // content; a present one is read like any other leaf.
        return if item.skipped { DiskResult::FromIndex } else { DiskResult::Absent };
    }
    if item.ambiguous {
        return DiskResult::Failed(DiagnosticCode::PathAmbiguous);
    }
    let stamp = match observed {
        Observed::File(stamp) | Observed::Symlink(stamp) => stamp,
        _ => return DiskResult::GitlinkDir,
    };
    if worktree.hooks.fail_reads.contains(&item.path) {
        return DiskResult::Failed(DiagnosticCode::CaptureFailed);
    }
    let (parents, name) = split(item);
    let dir = match dirs.parent(parents) {
        Ok(dir) => dir,
        Err(ParentError::Absent) => return DiskResult::Failed(DiagnosticCode::CaptureChanged),
        Err(ParentError::Failed(code)) => return DiskResult::Failed(code),
    };
    let read = match observed {
        Observed::File(_) => read_file(worktree, dir, name, item, stamp),
        _ => read_link(worktree, dir, name, item, stamp),
    };
    let (bytes, is_link) = match read {
        Ok(read) => read,
        Err(code) => return DiskResult::Failed(code),
    };

    let tracked = item.expect.tracked_kind();
    let kind = if is_link {
        LeafKind::Symlink
    } else if !worktree.caps.symlinks && tracked == Some(LeafKind::Symlink) {
        // `core.symlinks=false` checks a link out as a file holding the
        // link text.
        LeafKind::Symlink
    } else if worktree.caps.executable_bit && cfg!(unix) {
        if stamp.executable() {
            LeafKind::Executable
        } else {
            LeafKind::Regular
        }
    } else {
        // The host or `core.fileMode` ignores the executable bit: keep the
        // index mode, then HEAD's, then nonexecutable.
        let blob_mode = |kind: Option<LeafKind>| kind.filter(|kind| kind.is_blob());
        blob_mode(item.expect.index.as_ref().filter(|leaf| !leaf.intent_to_add).map(|leaf| LeafKind::from(leaf.mode)))
            .or_else(|| blob_mode(item.expect.head.as_ref().map(|leaf| leaf.kind)))
            .unwrap_or(LeafKind::Regular)
    };
    let oid = reader.blob_id(&bytes);
    let size = bytes.len() as u64;
    let digest = Digest::of_bytes(&bytes);
    // Content unknown to Git cannot be read back later, so it is kept
    // whether or not this path is an analysis input.
    let changed = !worktree.known.contains(&oid);
    // Only a path equal to HEAD is in no row that reads it.
    let as_head = item.expect.head.as_ref().is_some_and(|head| head.oid == oid && head.kind == kind);
    let kept = match retention(&item.path, changed, true) {
        Retain::Header if changed => Kept::Header(DocumentHeader::of_unpinned(bytes)),
        Retain::Header => {
            let (header, whole) = DocumentHeader::of_captured(bytes);
            Kept::Pinned { header, whole }
        }
        Retain::Full if size <= MAX_ANALYZED_FILE_BYTES => Kept::Bytes(Arc::from(bytes)),
        Retain::No if !as_head && size <= MAX_ANALYZED_FILE_BYTES => Kept::Local(Arc::from(bytes)),
        Retain::Full | Retain::No => Kept::Nothing,
    };
    DiskResult::Leaf {
        leaf: Leaf { kind, oid },
        digest,
        size,
        kept,
    }
}

fn read_file(
    worktree: &Worktree<'_>,
    dir: &File,
    name: &Path,
    item: &Item<'_>,
    stamp: &Stamp,
) -> Result<(Vec<u8>, bool), DiagnosticCode> {
    let mut options = OpenOptions::new();
    options.read(true);
    options._cap_fs_ext_follow(FollowSymlinks::No);
    let mut file = match cap_primitives::fs::open(dir, name, &options) {
        Ok(file) => file,
        Err(error) => return Err(changed_or_failed(dir, name, stamp, &error)),
    };
    let opened = Metadata::from_file(&file).map_err(|_| DiagnosticCode::CaptureFailed)?;
    let opened = Stamp::of(&opened);
    if opened != *stamp {
        return Err(DiagnosticCode::CaptureChanged);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(opened.len).unwrap_or(0));
    file.read_to_end(&mut bytes).map_err(|_| DiagnosticCode::CaptureFailed)?;
    if bytes.len() as u64 != opened.len {
        return Err(DiagnosticCode::CaptureChanged);
    }
    if let Some(after_read) = &worktree.hooks.after_read {
        after_read(worktree.root, &item.path);
    }
    let handle_after = Metadata::from_file(&file).map(|metadata| Stamp::of(&metadata));
    let path_after = cap_primitives::fs::stat(dir, name, FollowSymlinks::No).map(|metadata| Stamp::of(&metadata));
    match (handle_after, path_after) {
        (Ok(handle), Ok(path)) if handle == opened && path == opened => Ok((bytes, false)),
        _ => Err(DiagnosticCode::CaptureChanged),
    }
}

fn read_link(
    worktree: &Worktree<'_>,
    dir: &File,
    name: &Path,
    item: &Item<'_>,
    stamp: &Stamp,
) -> Result<(Vec<u8>, bool), DiagnosticCode> {
    let target = match cap_primitives::fs::read_link_contents(dir, name) {
        Ok(target) => target,
        Err(error) => return Err(changed_or_failed(dir, name, stamp, &error)),
    };
    let bytes = link_bytes(&target).ok_or(DiagnosticCode::CaptureFailed)?;
    if let Some(after_read) = &worktree.hooks.after_read {
        after_read(worktree.root, &item.path);
    }
    match cap_primitives::fs::stat(dir, name, FollowSymlinks::No) {
        Ok(metadata) if Stamp::of(&metadata) == *stamp => Ok((bytes, true)),
        _ => Err(DiagnosticCode::CaptureChanged),
    }
}

#[cfg(unix)]
fn link_bytes(target: &Path) -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt as _;
    Some(target.as_os_str().as_bytes().to_vec())
}

/// Git for Windows stores link text with `/` separators.
#[cfg(not(unix))]
fn link_bytes(target: &Path) -> Option<Vec<u8>> {
    target.to_str().map(|text| text.replace('\\', "/").into_bytes())
}

/// A failed open or link read of a leaf observed earlier: `capture_changed`
/// when the leaf is gone or no longer matches its observation, otherwise a
/// plain `capture_failed`.
fn changed_or_failed(dir: &File, name: &Path, stamp: &Stamp, error: &io::Error) -> DiagnosticCode {
    if is_absence(error) {
        return DiagnosticCode::CaptureChanged;
    }
    match cap_primitives::fs::stat(dir, name, FollowSymlinks::No) {
        Ok(metadata) if Stamp::of(&metadata) == *stamp => DiagnosticCode::CaptureFailed,
        _ => DiagnosticCode::CaptureChanged,
    }
}
