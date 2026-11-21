//! Retention's durable documents: sweep manifests (`sweep_manifest`), the
//! sweep pointer (`sweep_pointer`), retention certificates
//! (`retention_certificate`), and the content-addressed inventory pages
//! (`inventory_page`) their lists are partitioned into.
//!
//! A list that could outgrow the 1 MiB control-document bound (every key a
//! sweep consulted, every unreferenced blob) is never inlined: it is split
//! into pages of at most [`CONTROL_DOCUMENT_LIMIT`] canonical bytes, each
//! stored under its own SHA-256, and the root names the pages in order. The
//! entries of a list, page after page, are sorted by key without
//! duplicates. See `evidence-client/docs/retention.md`.

use crate::canonical::{Json, Object, Problem, canonical, index_pointer};

use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, Fields, array, count, nested, one_of,
    positive, problem, sha256, string,
};

/// One object of an inventory: its key, and its ETag when it existed.
/// `etag: None` records that the object was absent when consulted.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InventoryEntry {
    pub key: String,
    pub etag: Option<String>,
}

impl InventoryEntry {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "inventory entry", |fields| {
            let key = fields.required("key", string);
            let etag = fields.optional("etag", string);
            Some(Self { key: key?, etag: etag? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.insert("key", Json::string(&self.key));
        if let Some(etag) = &self.etag {
            object.insert("etag", Json::string(etag));
        }
        Json::Object(object)
    }
}

/// One content-addressed page of an inventory, at
/// `maintenance/pages/<sha256>.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryPage {
    entries: Vec<InventoryEntry>,
}

impl InventoryPage {
    /// # Errors
    ///
    /// No entries, entries out of key order or repeated, or a canonical form
    /// over the control-document bound.
    pub fn new(entries: Vec<InventoryEntry>) -> Result<Self, DocumentError> {
        let page = Self { entries };
        page.to_canonical()?;
        Ok(page)
    }

    pub fn entries(&self) -> &[InventoryEntry] {
        &self.entries
    }

    /// Splits sorted, unique `entries` into pages that each fit the bound,
    /// in order. No entries make no pages.
    ///
    /// # Errors
    ///
    /// Entries out of order, or one entry too large for a page of its own.
    pub fn paginate(entries: &[InventoryEntry]) -> Result<Vec<Self>, DocumentError> {
        // The page's fixed members, with room to spare.
        const OVERHEAD: usize = 96;
        let mut pages = Vec::new();
        let mut current: Vec<InventoryEntry> = Vec::new();
        let mut size = OVERHEAD;
        for entry in entries {
            let length = canonical(&entry.to_json()).len() + 1;
            if !current.is_empty() && size + length > CONTROL_DOCUMENT_LIMIT {
                pages.push(Self::new(std::mem::take(&mut current))?);
                size = OVERHEAD;
            }
            current.push(entry.clone());
            size += length;
        }
        if !current.is_empty() {
            pages.push(Self::new(current)?);
        }
        if pages
            .windows(2)
            .any(|pair| pair[0].entries.last() >= pair[1].entries.first())
        {
            return Err(DocumentError::one(
                "invalid-field",
                "/entries",
                "must be sorted by key without duplicates",
            ));
        }
        Ok(pages)
    }
}

impl Document for InventoryPage {
    const KIND: &'static str = "inventory_page";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let entries = fields.required("entries", |value, pointer| {
            array(value, pointer, InventoryEntry::read)
        });
        Some(Self { entries: entries? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert(
            "entries",
            Json::Array(self.entries.iter().map(InventoryEntry::to_json).collect()),
        );
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.entries.is_empty() {
            problems.push(problem(
                "invalid-field",
                "/entries",
                "must name at least one object; an empty list has no pages",
            ));
        }
        if self
            .entries
            .windows(2)
            .any(|pair| pair[0].key >= pair[1].key)
        {
            problems.push(problem(
                "invalid-field",
                "/entries",
                "must be sorted by key without duplicates",
            ));
        }
        problems
    }
}

/// A root document's reference to one of its pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRef {
    /// SHA-256 of the page's canonical bytes, which also names its key.
    pub sha256: String,
    pub bytes: u64,
    /// How many entries the page holds.
    pub entries: u64,
}

impl PageRef {
    /// The reference to `page`.
    ///
    /// # Errors
    ///
    /// As [`Document::to_canonical`].
    pub fn of(page: &InventoryPage) -> Result<Self, DocumentError> {
        let (sha256, bytes) = page.digest()?;
        Ok(Self {
            sha256,
            bytes: bytes as u64,
            entries: page.entries.len() as u64,
        })
    }

    /// Whether `content` is the page this names, holding as many entries.
    ///
    /// # Errors
    ///
    /// `integrity` when the bytes or the entry count differ, or the page's
    /// own problems.
    pub fn verify(&self, content: &[u8]) -> Result<InventoryPage, DocumentError> {
        if content.len() as u64 != self.bytes
            || biscuit_hash::sha256_hash_bytes(content) != self.sha256
        {
            return Err(DocumentError::one(
                "integrity",
                "",
                "names a page whose bytes differ from the ones read",
            ));
        }
        let page = InventoryPage::load(content)?;
        if page.entries.len() as u64 != self.entries {
            return Err(DocumentError::one(
                "integrity",
                "/entries",
                "holds a different number of entries than its reference records",
            ));
        }
        Ok(page)
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "page reference", |fields| {
            let sha256 = fields.required("sha256", sha256);
            let bytes = fields.required("bytes", count);
            let entries = fields.required("entries", positive);
            if bytes.is_some_and(|bytes| bytes == 0 || bytes > CONTROL_DOCUMENT_LIMIT as u64) {
                fields.problem(
                    "bytes",
                    "invalid-field",
                    format_args!("must be between 1 and {CONTROL_DOCUMENT_LIMIT}"),
                );
                return None;
            }
            Some(Self {
                sha256: sha256?,
                bytes: bytes?,
                entries: entries?,
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("sha256", Json::string(&self.sha256))
            .insert("bytes", Json::uint(self.bytes))
            .insert("entries", Json::uint(self.entries));
        Json::Object(object)
    }
}

fn pages(fields: &mut Fields<'_>, name: &'static str) -> Option<Vec<PageRef>> {
    fields.required(name, |value, pointer| array(value, pointer, PageRef::read))
}

fn pages_json(pages: &[PageRef]) -> Json {
    Json::Array(pages.iter().map(PageRef::to_json).collect())
}

/// Seconds since the Unix epoch, UTC, as the injected clock read them.
fn time(fields: &mut Fields<'_>) -> Option<u64> {
    fields.required("time", count)
}

/// One complete maintenance sweep, at `maintenance/sweeps/<sha256>.json`
/// where the digest is that of this document's canonical bytes. The next
/// sweep, at least 24 hours later, deletes only what this one already found
/// unindexed or unreferenced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepManifest {
    pub(crate) version: u32,
    pub repository_id: u64,
    pub time: u64,
    /// The sweep this one compared against; absent for the first.
    pub previous: Option<String>,
    /// The digest of the certificate this sweep acted on.
    pub certificate: String,
    /// Revisions no index named when the sweep ended, with their ETags.
    pub unindexed: Vec<PageRef>,
    /// Blobs nothing referenced when the sweep ended, with their ETags.
    pub unreferenced: Vec<PageRef>,
}

impl Document for SweepManifest {
    const KIND: &'static str = "sweep_manifest";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        self.version
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let time = time(fields);
        let previous = fields.optional("previous", sha256);
        let certificate = fields.required("certificate", sha256);
        let unindexed = pages(fields, "unindexed");
        let unreferenced = pages(fields, "unreferenced");
        Some(Self {
            version: if fields.schema_version() == Some(1) { 1 } else { 2 },
            repository_id: repository_id?,
            time: time?,
            previous: previous?,
            certificate: certificate?,
            unindexed: unindexed?,
            unreferenced: unreferenced?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("time", Json::uint(self.time))
            .insert("certificate", Json::string(&self.certificate))
            .insert("unindexed", pages_json(&self.unindexed))
            .insert("unreferenced", pages_json(&self.unreferenced));
        if let Some(previous) = &self.previous {
            object.insert("previous", Json::string(previous));
        }
        object
    }
}

/// `maintenance/sweeps/latest.json`: names the last complete sweep. Created
/// only if absent and replaced only by ETag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepPointer {
    pub(crate) version: u32,
    /// The manifest's SHA-256, which names its key.
    pub sweep: String,
    pub bytes: u64,
    /// The manifest's `time`.
    pub time: u64,
}

impl SweepPointer {
    /// # Errors
    ///
    /// An `integrity` problem when `content` is not the named manifest.
    pub fn verify(&self, content: &[u8]) -> Result<SweepManifest, DocumentError> {
        if content.len() as u64 != self.bytes
            || biscuit_hash::sha256_hash_bytes(content) != self.sweep
        {
            return Err(DocumentError::one(
                "integrity",
                "",
                "names a sweep manifest whose bytes differ from the ones read",
            ));
        }
        let manifest = SweepManifest::load(content)?;
        if manifest.version != self.version {
            return Err(DocumentError::one("integrity", "/schema_version", "differs from the sweep manifest it names"));
        }
        if manifest.time != self.time {
            return Err(DocumentError::one(
                "integrity",
                "/time",
                "differs from the time of the sweep manifest it names",
            ));
        }
        Ok(manifest)
    }
}

impl Document for SweepPointer {
    const KIND: &'static str = "sweep_pointer";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        self.version
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let sweep = fields.required("sweep", sha256);
        let bytes = fields.required("bytes", positive);
        let time = time(fields);
        Some(Self {
            version: if fields.schema_version() == Some(1) { 1 } else { 2 },
            sweep: sweep?,
            bytes: bytes?,
            time: time?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("sweep", Json::string(&self.sweep))
            .insert("bytes", Json::uint(self.bytes))
            .insert("time", Json::uint(self.time));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        if self.bytes > CONTROL_DOCUMENT_LIMIT as u64 {
            vec![problem(
                "invalid-field",
                "/bytes",
                format_args!("must be at most {CONTROL_DOCUMENT_LIMIT}"),
            )]
        } else {
            Vec::new()
        }
    }
}

/// What a retention request asked for, as its certificate records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertifiedRequest {
    /// A full maintenance sweep.
    Sweep,
    /// Cleanup of one closed pull request's prefixes.
    PullRequestClosed { number: u64, merged: bool },
}

const REQUEST_KINDS: &[&str] = &["sweep", "pull_request_closed"];

impl CertifiedRequest {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "request", |fields| {
            let kind = fields.required("kind", one_of(REQUEST_KINDS));
            let number = fields.optional("number", positive);
            let merged = fields.optional("merged", boolean);
            let (kind, number, merged) = (kind?, number?, merged?);
            match (kind.as_str(), number, merged) {
                ("sweep", None, None) => Some(Self::Sweep),
                ("pull_request_closed", Some(number), Some(merged)) => {
                    Some(Self::PullRequestClosed { number, merged })
                }
                ("sweep", ..) => {
                    fields.problem(
                        "kind",
                        "invalid-field",
                        "a sweep names no pull request: number and merged must be absent",
                    );
                    None
                }
                _ => {
                    fields.problem(
                        "kind",
                        "invalid-field",
                        "a pull_request_closed request needs both number and merged",
                    );
                    None
                }
            }
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        match self {
            Self::Sweep => {
                object.insert("kind", "sweep");
            }
            Self::PullRequestClosed { number, merged } => {
                object
                    .insert("kind", "pull_request_closed")
                    .insert("number", Json::uint(*number))
                    .insert("merged", Json::Bool(*merged));
            }
        }
        Json::Object(object)
    }
}

/// `true` or `false`; never a number or a string.
fn boolean(value: &Json, pointer: &str) -> Result<bool, Vec<Problem>> {
    value.as_bool().ok_or_else(|| {
        vec![problem(
            "invalid-field",
            pointer,
            "must be true or false",
        )]
    })
}

/// The stored form of a retention certificate (`retention_certificate`
/// version 1), at `maintenance/certificates/<sha256>.json`: what one
/// request decided and every version that decision rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCertificate {
    pub repository_id: u64,
    pub request: CertifiedRequest,
    pub time: u64,
    /// Calculation rounds used; each stale recheck adds one.
    pub rounds: u64,
    /// Every listing was exhausted and every root it found was validated.
    pub complete: bool,
    /// Why nothing was deleted, sorted; empty when deletion went ahead.
    pub cancelled: Vec<String>,
    /// Every key the decision rests on, with its ETag or its absence.
    pub consulted: Vec<PageRef>,
    /// What retention keeps: indexed and retained revisions, referenced
    /// blobs, and release snapshots.
    pub preserved: Vec<PageRef>,
    /// Indexes compacted, with the ETag the compaction wrote.
    pub compacted: Vec<PageRef>,
    /// Grace copies written under `superseded/`.
    pub sealed: Vec<PageRef>,
    /// Objects deleted, with the ETag rechecked just before.
    pub deleted: Vec<PageRef>,
}

impl Document for StoredCertificate {
    const KIND: &'static str = "retention_certificate";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let request = fields.required("request", CertifiedRequest::read);
        let time = time(fields);
        let rounds = fields.required("rounds", positive);
        let complete = fields.required("complete", boolean);
        let cancelled = fields.required("cancelled", |value, pointer| {
            array(value, pointer, string)
        });
        let consulted = pages(fields, "consulted");
        let preserved = pages(fields, "preserved");
        let compacted = pages(fields, "compacted");
        let sealed = pages(fields, "sealed");
        let deleted = pages(fields, "deleted");
        Some(Self {
            repository_id: repository_id?,
            request: request?,
            time: time?,
            rounds: rounds?,
            complete: complete?,
            cancelled: cancelled?,
            consulted: consulted?,
            preserved: preserved?,
            compacted: compacted?,
            sealed: sealed?,
            deleted: deleted?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("request", self.request.to_json())
            .insert("time", Json::uint(self.time))
            .insert("rounds", Json::uint(self.rounds))
            .insert("complete", Json::Bool(self.complete))
            .insert(
                "cancelled",
                Json::Array(self.cancelled.iter().map(|reason| Json::string(reason)).collect()),
            )
            .insert("consulted", pages_json(&self.consulted))
            .insert("preserved", pages_json(&self.preserved))
            .insert("compacted", pages_json(&self.compacted))
            .insert("sealed", pages_json(&self.sealed))
            .insert("deleted", pages_json(&self.deleted));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.cancelled.windows(2).any(|pair| pair[0] >= pair[1]) {
            problems.push(problem(
                "invalid-field",
                "/cancelled",
                "must be sorted without duplicates",
            ));
        }
        if !self.complete && self.cancelled.is_empty() {
            problems.push(problem(
                "invalid-field",
                "/cancelled",
                "must say why an incomplete scan deleted nothing",
            ));
        }
        if !self.cancelled.is_empty() && !self.deleted.is_empty() {
            problems.push(problem(
                "invalid-field",
                "/deleted",
                "must be empty when deletion was cancelled",
            ));
        }
        for (name, list) in [
            ("consulted", &self.consulted),
            ("preserved", &self.preserved),
            ("compacted", &self.compacted),
            ("sealed", &self.sealed),
            ("deleted", &self.deleted),
        ] {
            let mut seen = std::collections::BTreeSet::new();
            for (index, page) in list.iter().enumerate() {
                if !seen.insert(&page.sha256) {
                    problems.push(problem(
                        "invalid-field",
                        &index_pointer(&format!("/{name}"), index),
                        "names a page already listed",
                    ));
                }
            }
        }
        problems
    }
}
