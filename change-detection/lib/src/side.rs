//! Shared internal interfaces between capture and the analyzers.
//!
//! Capture produces one [`Snapshot`] per compared side; every analyzer reads
//! that side's entries and bytes only through it, so a manifest, document, or
//! source file is always read from the side being analyzed (never from the
//! live checkout) and each distinct object is read at most once per report.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::report::{Analysis, Diagnostic, DiagnosticCode, Entry, GitPath, Limit, Side, TargetKind};

/// Detailed analysis reads at most this many bytes of one file on one side.
pub(crate) const MAX_ANALYZED_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Markdown frontmatter beyond this many bytes is not parsed.
pub(crate) const MAX_FRONTMATTER_BYTES: usize = 1024 * 1024;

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
    fn read(&self, path: &[u8], limit: u64) -> Result<ReadOutcome, ReadError>;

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
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ModuleDecl {
    /// The declared module name.
    pub name: String,
    /// Names of the inline `mod name { ... }` blocks enclosing the
    /// declaration, outermost first.
    pub inline_ancestry: Vec<String>,
    /// The literal `#[path = "..."]` value, when written.
    pub path_attribute: Option<String>,
    /// A `#[path]` (or another attribute affecting the location) that is not
    /// a single string literal: the module location cannot be established.
    pub unsupported_path_attribute: bool,
    /// The declaration is behind a `cfg`/`cfg_attr` attribute.
    pub conditional: bool,
}

/// What side-local Cargo facts say about one Rust source file on one side.
/// Produced by `cargo` and consumed by `source` to assign roles and test
/// identities.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RustFileContext {
    /// The owning package name, when ownership is established.
    pub package: Option<String>,
    /// Every target that may compile this file, each with the module path of
    /// the file inside that target (`None` when unknown).
    pub targets: Vec<TargetModule>,
    /// The file is compiled only as test code (an integration test, bench,
    /// or example target, or a `#[cfg(test)]` module of a library).
    pub test_context: bool,
    /// The file is a Cargo build script.
    pub build_script: bool,
}

/// One target reaching a source file and the file's module path in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TargetModule {
    pub kind: TargetKind,
    pub name: String,
    /// Module path from the target root (`[]` for the root itself), or
    /// `None` when the literal declarations cannot establish it.
    pub module_path: Option<Vec<String>>,
}
