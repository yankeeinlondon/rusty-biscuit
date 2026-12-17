//! The `InputReads` section: a file's [`InputReadFact`]s in positional
//! form. Path-free like every section: each path is relative to its
//! anchor, and resolving it against a checkout happens when it is read.

use serde::{Deserialize, Serialize};

use super::DecodeError;
use super::records::StoredSpan;
use crate::package::references::input_reads::{InputReadFact, ReadAnchor, ReadKind};
use crate::shared::TextSpan;

/// The revision of the read extraction a stored section was made by. A
/// change to which spellings are recognized or how a path is recorded bumps
/// it, so a section from earlier code is refused and recomputed: the
/// analysis key covers the source and the grammar, not this extraction.
pub(crate) const INPUT_READS_REVISION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct StoredInputReads {
    pub(crate) revision: u32,
    pub(crate) reads: Vec<StoredRead>,
}

/// Postcard writes [`ReadAnchor`] and [`ReadKind`] by variant index:
/// reordering either changes stored meaning and needs a revision bump.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct StoredRead {
    span: StoredSpan,
    path: String,
    anchor: ReadAnchor,
    kind: ReadKind,
    directory_prefix: bool,
    test_context: bool,
    owner_name_start: Option<u32>,
}

impl StoredInputReads {
    pub(crate) fn encode(reads: &[InputReadFact]) -> Self {
        let reads = reads
            .iter()
            .map(|read| StoredRead {
                span: StoredSpan::from(&read.span),
                path: read.path.clone(),
                anchor: read.anchor,
                kind: read.kind,
                directory_prefix: read.directory_prefix,
                test_context: read.test_context,
                owner_name_start: read.owner_name_start,
            })
            .collect();
        Self { revision: INPUT_READS_REVISION, reads }
    }

    /// The facts, after the checks that need no source: the revision, a
    /// path of normal components after any leading `..` (none above the
    /// repository root or in a listed literal), a directory read only on a
    /// root join, and source order.
    pub(crate) fn decode(self) -> Result<Vec<InputReadFact>, DecodeError> {
        if self.revision != INPUT_READS_REVISION {
            return Err(DecodeError::new("an input reads section of another revision"));
        }
        let mut decoded: Vec<InputReadFact> = Vec::with_capacity(self.reads.len());
        for stored in self.reads {
            let span = TextSpan::from(stored.span);
            if span.start_byte > span.end_byte {
                return Err(DecodeError::new("an input read span that ends before it starts"));
            }
            if decoded.last().is_some_and(|last| (last.span.start_byte, last.span.end_byte) > (span.start_byte, span.end_byte)) {
                return Err(DecodeError::new("input reads out of source order"));
            }
            if stored.owner_name_start.is_some_and(|owner| owner >= span.start_byte) {
                return Err(DecodeError::new("an input read owner named after the read"));
            }
            if !canonical(&stored.path, stored.anchor) {
                return Err(DecodeError::new("an input read path that is not canonical for its anchor"));
            }
            if stored.directory_prefix && !matches!(stored.anchor, ReadAnchor::ManifestRoot | ReadAnchor::RepositoryRoot) {
                return Err(DecodeError::new("a directory read that is not a root join"));
            }
            if stored.kind == ReadKind::Embed && !matches!(stored.anchor, ReadAnchor::DeclaringFile | ReadAnchor::ManifestRoot) {
                return Err(DecodeError::new("an embed that is not anchored to its file or manifest"));
            }
            decoded.push(InputReadFact {
                span,
                path: stored.path,
                anchor: stored.anchor,
                kind: stored.kind,
                directory_prefix: stored.directory_prefix,
                test_context: stored.test_context,
                owner_name_start: stored.owner_name_start,
            });
        }
        Ok(decoded)
    }
}

/// What extraction writes: `/`-separated, no empty or `.` component, every
/// `..` leading and allowed only where the anchor can be climbed above, and
/// at least one normal component.
fn canonical(path: &str, anchor: ReadAnchor) -> bool {
    let climbs = matches!(anchor, ReadAnchor::DeclaringFile | ReadAnchor::ManifestRoot);
    let mut normal = false;
    for component in path.split('/') {
        match component {
            "" | "." => return false,
            ".." if !climbs || normal => return false,
            ".." => {}
            _ => normal = true,
        }
    }
    normal
}
