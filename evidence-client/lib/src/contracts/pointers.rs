//! The small documents that name record revisions: a cell index
//! (`cell_index`) per input key, and main's pointer
//! (`main_pointer`, `latest.json`) per cell. Version 2 cites attempt keys.
//!
//! An index is the stable entry point a reader point-reads and a writer
//! replaces conditionally; it names one immutable revision by its exact key,
//! canonical SHA-256, and byte count, so a reader can check the revision it
//! fetched is the one named.

use crate::canonical::{Json, Object, Problem};
use crate::error::EvidenceError;
use crate::keys::{CellKey, InputDescriptor, Keys, Scope, is_revision_attempt};
use crate::storage::ObjectKey;

use super::cell_record::{CellRecord, is_input_descriptor};
use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, Fields, RECORD_SIZE_LIMIT, count, git_object,
    problem, sha256, string,
};

fn revision_version(revision: &str) -> u32 {
    match Keys::parse_relative_revision(revision) {
        Some((_, name)) if is_revision_attempt(name) => 2,
        _ => 1,
    }
}

pub(super) fn valid_revision_binding(revision: &str, digest: &str) -> bool {
    Keys::parse_relative_revision(revision)
        .is_some_and(|(_, name)| is_revision_attempt(name) || name == digest)
}

fn revision_problems(revision: &str, digest: &str, bytes: u64) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !valid_revision_binding(revision, digest) {
        problems.push(problem(
            "integrity",
            "/revision",
            "must name a revision using a UUIDv4 attempt ID or its historical SHA-256",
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
    pub(crate) fn revision_key(
        &self,
        keys: &Keys,
        scope: &Scope,
        cell: &CellKey,
        inputs: &InputDescriptor,
        index_key: &ObjectKey,
    ) -> Result<ObjectKey, EvidenceError> {
        keys.bound_revision(&self.revision, scope, cell, inputs)
            .ok_or_else(|| EvidenceError::Malformed {
                key: index_key.0.clone(),
                reason: format!("names revision {}, which is not this cell's revision", self.revision),
            })
    }

    pub(crate) fn verify_record(
        &self,
        bytes: &[u8],
        repository_id: u64,
        scope: &Scope,
        cell: &CellKey,
        inputs: &InputDescriptor,
    ) -> Result<CellRecord, DocumentError> {
        self.verify(bytes)?;
        let record = CellRecord::load(bytes)?;
        let header = record.header();
        if header.repository_id != repository_id
            || header.scope != scope.label()
            || header.cell != *cell
            || !inputs.segments().is_ok_and(|parts| header.inputs == parts.join("/"))
        {
            return Err(DocumentError::one("integrity", "", "describes another repository, scope, cell, or input key"));
        }
        Ok(record)
    }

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
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        revision_version(&self.revision)
    }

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
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        revision_version(&self.revision)
    }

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
        if let Some((coordinates, name)) = Keys::parse_relative_revision(&self.revision)
            && is_revision_attempt(name)
            && is_input_descriptor(&self.inputs)
            && (coordinates.scope != Scope::Main || coordinates.inputs.segments().is_ok_and(|parts| parts.join("/") != self.inputs))
        {
            problems.push(problem("integrity", "/revision", "must name a main revision at the pointer's inputs"));
        }
        problems
    }
}
