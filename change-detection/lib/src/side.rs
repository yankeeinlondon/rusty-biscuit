//! Shared internal interfaces between capture and the analyzers.
//!
//! Capture produces one [`Snapshot`] per compared side; every analyzer reads
//! that side's entries and bytes only through it, so a manifest, document, or
//! source file is always read from the side being analyzed (never from the
//! live checkout) and each distinct object is read at most once per report.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use tree_hugger::{RustInlineModule, RustPathAttribute};

use crate::report::{Analysis, Diagnostic, DiagnosticCode, Entry, GitPath, Limit, Side, TargetKind, TestTarget};

/// Detailed analysis reads at most this many bytes of one file on one side.
pub(crate) const MAX_ANALYZED_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Markdown frontmatter beyond this many bytes is not parsed.
pub(crate) const MAX_FRONTMATTER_BYTES: usize = 1024 * 1024;

/// Bytes beyond [`MAX_FRONTMATTER_BYTES`] scanned for the two fence lines.
pub(crate) const FENCE_SLACK: usize = 4 * 1024;

/// The most leading bytes of a Markdown document the documentation reader
/// sees. The body past this point never affects a report, whatever the
/// document's size.
pub(crate) const MAX_DOCUMENT_HEADER_BYTES: usize = MAX_FRONTMATTER_BYTES + FENCE_SLACK;

/// At most this many relationship records are emitted per origin endpoint,
/// after deterministic ordering.
pub(crate) const MAX_RELATIONSHIPS_PER_ORIGIN: usize = 10_000;

/// The result of reading one leaf's bytes from a side.
#[derive(Debug, Clone)]
pub(crate) enum ReadOutcome {
    /// The bytes of a blob, or a symlink's link text.
    Bytes(Arc<[u8]>),
    /// The side has no blob or symlink at this path (absent, or a gitlink).
    Absent,
    /// The leaf exists but is larger than the requested bound.
    TooLarge,
}

/// The leading bytes of a Markdown blob that the documentation reader needs.
#[derive(Debug, Clone)]
pub(crate) struct DocumentHeader {
    pub bytes: Arc<[u8]>,
    /// `bytes` is the whole document, so a missing closing fence is the end
    /// of the file rather than the cut, and a full read can be served from
    /// `bytes`.
    pub complete: bool,
    /// The [`crate::documentation::header_len`] of `bytes`, selected once
    /// when the view was made. It is `bytes.len()` unless the whole document
    /// is kept for a full reader past the prefix that decides its
    /// frontmatter.
    pub selected: usize,
}

impl DocumentHeader {
    /// The documentation view of a pinned blob: only the
    /// [`crate::documentation::header_len`] prefix, at any size. A full read
    /// of the path (a `#[path]` module at a `.md` path) reloads the blob
    /// instead.
    pub(crate) fn of(bytes: &Arc<[u8]>) -> Self {
        let kept = crate::documentation::header_len(bytes);
        if kept == bytes.len() {
            Self { bytes: bytes.clone(), complete: true, selected: kept }
        } else {
            Self { bytes: Arc::from(&bytes[..kept]), complete: false, selected: kept }
        }
    }

    /// [`DocumentHeader::of`] for owned bytes.
    pub(crate) fn of_vec(mut bytes: Vec<u8>) -> Self {
        let len = bytes.len();
        let kept = crate::documentation::header_len(&bytes);
        bytes.truncate(kept);
        Self { complete: kept == len, bytes: Arc::from(bytes), selected: kept }
    }

    /// The leading bytes that decide the frontmatter, and whether they are
    /// the whole document.
    pub(crate) fn prefix(&self) -> (&[u8], bool) {
        (&self.bytes[..self.selected], self.complete && self.selected == self.bytes.len())
    }

    /// The views of Markdown bytes captured from the worktree: the decisive
    /// prefix, as [`DocumentHeader::of_vec`] keeps it, and the whole
    /// document when it is within [`MAX_DOCUMENT_HEADER_BYTES`] and its
    /// prefix is empty (no fence opens it) or already the whole document.
    /// Such a document may be Rust source behind a `#[path]` attribute,
    /// and the captured copy is the only one capture can rely on: a blob Git
    /// names for the same bytes may be unavailable. A document opening with
    /// a closed `---` or near-miss dash fence keeps only the prefix; Rust
    /// source cannot open with either.
    pub(crate) fn of_captured(mut bytes: Vec<u8>) -> (Self, Option<Arc<[u8]>>) {
        let len = bytes.len();
        let kept = crate::documentation::header_len(&bytes);
        if kept == len {
            let whole: Arc<[u8]> = Arc::from(bytes);
            return (Self { bytes: whole.clone(), complete: true, selected: kept }, Some(whole));
        }
        if kept == 0 && len <= MAX_DOCUMENT_HEADER_BYTES {
            return (Self { bytes: Arc::from(&[][..]), complete: false, selected: 0 }, Some(Arc::from(bytes)));
        }
        bytes.truncate(kept);
        (Self { bytes: Arc::from(bytes), complete: false, selected: kept }, None)
    }

    /// The view of worktree bytes unknown to Git, which nothing can reload:
    /// the whole document when [`DocumentHeader::of_captured`] keeps it,
    /// otherwise only its decisive prefix.
    pub(crate) fn of_unpinned(bytes: Vec<u8>) -> Self {
        match Self::of_captured(bytes) {
            (header, Some(whole)) => Self { bytes: whole, complete: true, selected: header.selected },
            (header, None) => header,
        }
    }
}

/// Whether `path` is a Markdown document. Capture retention, changed-row
/// dispatch, and documentation matching must agree on this.
pub(crate) fn is_markdown_path(path: &[u8]) -> bool {
    path.len() > 3 && path[path.len() - 3..].eq_ignore_ascii_case(b".md")
}

/// A read that failed for a reason the report must disclose. `code` is one
/// of the `capture` diagnostic codes (`object_missing`, `object_unreadable`,
/// `capture_changed`, `capture_failed`, ...). Never carries engine text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadError {
    pub code: DiagnosticCode,
}

/// One captured side of a comparison.
///
/// Implementations are pinned: every call describes the same captured state,
/// and reads are cached so a path's bytes are fetched once per report.
pub(crate) trait Snapshot: Send + Sync {
    /// Which side this is.
    fn side(&self) -> Side;

    /// Every leaf on this side (blobs, symlinks, gitlinks), keyed by raw
    /// Git path bytes, in byte order.
    fn entries(&self) -> &BTreeMap<Vec<u8>, Entry>;

    /// The bytes at `path`, if at most `limit` bytes long.
    ///
    /// Markdown documents are read through [`Snapshot::read_header`]; a
    /// full read of a Markdown path exists for a `#[path]` module there.
    /// Worktree bytes that [`DocumentHeader::of_captured`] keeps whole are
    /// served from the captured copy, on every side that reads the same
    /// blob id. Otherwise a pinned blob is reloaded, and worktree bytes
    /// unknown to Git report [`ReadOutcome::TooLarge`]. Every source is held
    /// to `limit`, so a pinned module past it is [`ReadOutcome::TooLarge`]
    /// too. These bytes may be fenced Markdown; module discovery, not this
    /// read, declines a Markdown path that opens with a frontmatter envelope
    /// closed within [`MAX_DOCUMENT_HEADER_BYTES`]
    /// (`crate::documentation::opens_closed_envelope`). An envelope closed
    /// later is not recognized, and the path is held to this read's limits.
    fn read(&self, path: &[u8], limit: u64) -> Result<ReadOutcome, ReadError>;

    /// The header of the blob or symlink text at `path`, of any size;
    /// `None` when the side has no bytes there.
    fn read_header(&self, path: &[u8]) -> Result<Option<DocumentHeader>, ReadError>;

    /// Paths that exist on this side but whose capture failed. They are not
    /// in [`Snapshot::entries`], and [`Snapshot::read`] returns the failure,
    /// so an analyzer must not read one as absent.
    fn failed(&self) -> Vec<&[u8]> {
        Vec::new()
    }
}

/// An in-memory [`Snapshot`] for analyzer unit tests and for sides that are
/// fully materialized during capture.
#[derive(Debug, Clone)]
pub(crate) struct MemorySnapshot {
    side: Side,
    entries: BTreeMap<Vec<u8>, Entry>,
    bytes: BTreeMap<Vec<u8>, Arc<[u8]>>,
}

impl MemorySnapshot {
    pub(crate) fn new(side: Side) -> Self {
        Self {
            side,
            entries: BTreeMap::new(),
            bytes: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    /// Add a regular, nonexecutable file.
    pub(crate) fn with_file(mut self, path: &str, content: impl AsRef<[u8]>) -> Self {
        self.insert_blob(path.as_bytes(), content.as_ref(), false);
        self
    }

    #[cfg(test)]
    /// Add a blob at raw `path`.
    pub(crate) fn insert_blob(&mut self, path: &[u8], content: &[u8], executable: bool) {
        let digest = crate::report::Digest::of_bytes(content);
        self.entries.insert(path.to_vec(), Entry::Blob { executable, digest });
        self.bytes.insert(path.to_vec(), Arc::from(content));
    }

    #[cfg(test)]
    /// Add any entry with optional bytes (a symlink's text, or none for a
    /// gitlink).
    pub(crate) fn insert_entry(&mut self, path: &[u8], entry: Entry, bytes: Option<&[u8]>) {
        self.entries.insert(path.to_vec(), entry);
        match bytes {
            Some(bytes) => {
                self.bytes.insert(path.to_vec(), Arc::from(bytes));
            }
            None => {
                self.bytes.remove(path);
            }
        }
    }
}

impl Snapshot for MemorySnapshot {
    fn side(&self) -> Side {
        self.side
    }

    fn entries(&self) -> &BTreeMap<Vec<u8>, Entry> {
        &self.entries
    }

    fn read(&self, path: &[u8], limit: u64) -> Result<ReadOutcome, ReadError> {
        match self.bytes.get(path) {
            Some(bytes) if bytes.len() as u64 > limit => Ok(ReadOutcome::TooLarge),
            Some(bytes) => Ok(ReadOutcome::Bytes(bytes.clone())),
            None => Ok(ReadOutcome::Absent),
        }
    }

    fn read_header(&self, path: &[u8]) -> Result<Option<DocumentHeader>, ReadError> {
        Ok(self.bytes.get(path).map(DocumentHeader::of))
    }
}

/// Limits and diagnostics collected by one analyzer. The report sorts and
/// deduplicates them, so push order does not matter.
#[derive(Debug, Default, Clone)]
pub(crate) struct Findings {
    pub limits: Vec<Limit>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Findings {
    pub(crate) fn limit(&mut self, limit: Limit) {
        self.limits.push(limit);
    }

    pub(crate) fn diagnostic(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    pub(crate) fn extend(&mut self, other: Findings) {
        self.limits.extend(other.limits);
        self.diagnostics.extend(other.diagnostics);
    }

    /// Record a failed read of `path` on `side` as an error diagnostic.
    pub(crate) fn read_failed(&mut self, error: ReadError, side: Side, path: &[u8]) {
        self.diagnostic(
            Diagnostic::error(error.code, Analysis::Capture)
                .side(side)
                .path(GitPath::from(path)),
        );
    }
}

/// One literal out-of-line module declaration (`mod name;`) found in a Rust
/// file, produced by `source::RustCache::module_declarations` and consumed
/// by Cargo target/module resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModuleDecl {
    pub name: String,
    /// Inline ancestors in order from the file to this declaration.
    pub inline_ancestry: Vec<RustInlineModule>,
    pub path: RustPathAttribute,
    /// The declaration is behind a `cfg`/`cfg_attr` attribute.
    pub conditional: bool,
    /// A literal `cfg(test)` predicate guards the declaration.
    pub test_only: bool,
}

/// What side-local Cargo facts say about one Rust source file on one side.
/// Source analysis uses them for roles, test identities, and limits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RustFileContext {
    /// Owner used for the unknown-target candidate when no route is established.
    pub package: Option<String>,
    pub package_manifest: Option<GitPath>,
    /// Every target that may compile this file, each with the module path of
    /// the file inside that target (`None` when unknown).
    pub targets: Vec<TargetModule>,
    /// Target evidence keyed by consuming manifest, shared across one side.
    pub packages: Rc<BTreeMap<GitPath, PackageTargetEvidence>>,
    pub build_scripts: BTreeSet<BuildScriptModule>,
}

impl RustFileContext {
    pub(crate) fn owner(&self) -> PlacementPackage {
        PlacementPackage { manifest: self.package_manifest.clone(), name: self.package.clone() }
    }

    pub(crate) fn conditional_route(&self) -> bool {
        self.targets.iter().any(|target| target.conditional)
            || self.build_scripts.iter().any(|route| route.conditional)
    }

    /// A file used as a root and as a module cannot establish a universal
    /// crate-root reference by its text alone.
    pub(crate) fn is_crate_root(&self) -> bool {
        (!self.targets.is_empty() || !self.build_scripts.is_empty())
            && self.targets.iter().all(|target| target.module_path.as_ref().is_some_and(Vec::is_empty))
            && self.build_scripts.iter().all(|route| route.root)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PlacementPackage {
    /// The manifest distinguishes same-named packages.
    pub manifest: Option<GitPath>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PackageTargetEvidence {
    pub name: Option<String>,
    /// `None` if the manifest cannot establish targets of any kind.
    pub uncertainty: Option<TargetUncertainty>,
    /// Known targets whose module walks are incomplete. These can supply a
    /// fallback identity for otherwise unplaced files owned by this package.
    pub incomplete_walks: BTreeSet<TestTarget>,
}

/// A build-script placement contributes roles and limits, without producing
/// an ordinary test target.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BuildScriptModule {
    pub root: bool,
    pub conditional: bool,
    pub test_only: bool,
}

/// Incomplete discovery or placement can hide a target by name or leave an
/// entire target kind uncertain when the name itself could not be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TargetUncertainty {
    pub kinds: BTreeSet<TargetKind>,
    pub names: BTreeSet<TestTarget>,
}

/// One route from a target to a source file and its module path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TargetModule {
    pub package: PlacementPackage,
    pub kind: TargetKind,
    pub name: String,
    /// Module path from the target root (`[]` for the root itself), or
    /// `None` when the literal declarations cannot establish it.
    pub module_path: Option<Vec<String>>,
    /// A module import on this placement's route is conditional.
    pub conditional: bool,
    /// A literal `cfg(test)` predicate gates this placement's route.
    pub test_only: bool,
}

impl TargetModule {
    pub(crate) fn is_test(&self) -> bool {
        self.test_only || matches!(self.kind, TargetKind::Test | TargetKind::Bench | TargetKind::Example)
    }

    pub(crate) fn identity(&self) -> (&PlacementPackage, TargetKind, &str, Option<&[String]>) {
        (&self.package, self.kind, &self.name, self.module_path.as_deref())
    }
}
