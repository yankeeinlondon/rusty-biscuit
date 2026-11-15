//! The small documents that name record revisions: a cell index
//! (`cell_index` version 1) per input key, and main's pointer
//! (`main_pointer` version 1, `latest.json`) per cell.
//!
//! An index is the stable entry point a reader point-reads and a writer
//! replaces conditionally; it names one immutable revision by its exact key,
//! canonical SHA-256, and byte count, so a reader can check the revision it
//! fetched is the one named.

use crate::canonical::{Json, Object, Problem};

use super::cell_record::is_input_descriptor;
use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, Fields, RECORD_SIZE_LIMIT, count, git_object,
    problem, sha256, string,
};

/// Checks a revision binding: the key ends in `/{sha256}.json` (revisions
/// are named by their content), and the size is within the record bound.
fn revision_problems(revision: &str, digest: &str, bytes: u64) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !revision.ends_with(&format!("/{digest}.json")) {
        problems.push(problem(
            "integrity",
            "/revision",
            "must end with /{sha256}.json: a revision is named by its canonical SHA-256",
        ));
    }
    if bytes == 0 || bytes > RECORD_SIZE_LIMIT as u64 {
        problems.push(problem(
            "invalid-field",
            "/bytes",
            format_args!("must be between 1 and {RECORD_SIZE_LIMIT}"),
        ));
    }
    problems
}

/// Whether `content` is the revision a binding names.
fn verify(digest: &str, bytes: u64, content: &[u8]) -> Result<(), DocumentError> {
    if content.len() as u64 == bytes && biscuit_hash::sha256_hash_bytes(content) == digest {
        Ok(())
    } else {
        Err(DocumentError::one(
            "integrity",
            "",
            "names a revision whose bytes differ from the ones read",
        ))
    }
}

/// Names the current revision of one cell at one input key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellIndex {
    /// The exact revision key, relative to the repository segment.
    pub revision: String,
    /// SHA-256 of the revision's canonical bytes.
    pub sha256: String,
    pub bytes: u64,
}

impl CellIndex {
    /// # Errors
    ///
    /// An `integrity` problem when `content` is not the named revision.
    pub fn verify(&self, content: &[u8]) -> Result<(), DocumentError> {
        verify(&self.sha256, self.bytes, content)
    }
}

impl Document for CellIndex {
    const KIND: &'static str = "cell_index";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let revision = fields.required("revision", string);
        let sha256 = fields.required("sha256", sha256);
        let bytes = fields.required("bytes", count);
        Some(Self {
            revision: revision?,
            sha256: sha256?,
            bytes: bytes?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("revision", Json::string(&self.revision))
            .insert("sha256", Json::string(&self.sha256))
            .insert("bytes", Json::uint(self.bytes));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        revision_problems(&self.revision, &self.sha256, self.bytes)
    }
}

/// `latest.json`: the revision current for main at one cell, and the head
/// it certifies. A maintenance hint, not retention authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainPointer {
    /// The certification head; advanced only to an equal or descendant head.
    pub head: String,
    /// The input-key descriptor of the index the revision is current under.
    pub inputs: String,
    pub revision: String,
    pub sha256: String,
    pub bytes: u64,
}

impl MainPointer {
    /// # Errors
    ///
    /// An `integrity` problem when `content` is not the named revision.
    pub fn verify(&self, content: &[u8]) -> Result<(), DocumentError> {
        verify(&self.sha256, self.bytes, content)
    }
}

impl Document for MainPointer {
    const KIND: &'static str = "main_pointer";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let head = fields.required("head", git_object);
        let inputs = fields.required("inputs", string);
        let revision = fields.required("revision", string);
        let sha256 = fields.required("sha256", sha256);
        let bytes = fields.required("bytes", count);
        Some(Self {
            head: head?,
            inputs: inputs?,
            revision: revision?,
            sha256: sha256?,
            bytes: bytes?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("head", Json::string(&self.head))
            .insert("inputs", Json::string(&self.inputs))
            .insert("revision", Json::string(&self.revision))
            .insert("sha256", Json::string(&self.sha256))
            .insert("bytes", Json::uint(self.bytes));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if !is_input_descriptor(&self.inputs) {
            problems.push(problem(
                "invalid-field",
                "/inputs",
                "must be a gate-input identity, tree-{tree}, or narrowed/{filter-digest}/tree-{tree}",
            ));
        }
        problems.extend(revision_problems(&self.revision, &self.sha256, self.bytes));
        problems
    }
}
