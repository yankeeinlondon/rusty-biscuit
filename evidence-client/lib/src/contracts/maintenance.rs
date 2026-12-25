//! Retention's durable documents: sweep manifests (`sweep_manifest`), the
//! sweep pointer (`sweep_pointer`), retention certificates
//! (`retention_certificate`), and the content-addressed pages their lists
//! are partitioned into: inventory pages (`inventory_page`) and the plan
//! supersessions a sweep observed (`plan_supersession_page`).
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

impl PageRef {
    /// The reference to a supersession `page`.
    ///
    /// # Errors
    ///
    /// As [`Document::to_canonical`].
    pub fn of_supersessions(page: &PlanSupersessionPage) -> Result<Self, DocumentError> {
        let (sha256, bytes) = page.digest()?;
        Ok(Self { sha256, bytes: bytes as u64, entries: page.entries.len() as u64 })
    }

    /// Whether `content` is the supersession page this names.
    ///
    /// # Errors
    ///
    /// As [`Self::verify`].
    pub fn verify_supersessions(&self, content: &[u8]) -> Result<PlanSupersessionPage, DocumentError> {
        if content.len() as u64 != self.bytes || biscuit_hash::sha256_hash_bytes(content) != self.sha256 {
            return Err(DocumentError::one("integrity", "", "names a page whose bytes differ from the ones read"));
        }
        let page = PlanSupersessionPage::load(content)?;
        if page.entries.len() as u64 != self.entries {
            return Err(DocumentError::one(
                "integrity",
                "/entries",
                "holds a different number of entries than its reference records",
            ));
        }
        Ok(page)
    }
}

/// A lookup record a sweep found superseded: the planning context it is
/// stored under, the earliest-started strict descendant in its group, and
/// that descendant's verified start (`producer.started_at`), from which the
/// 14-day period runs. Carried from sweep to sweep, so deleting the
/// successor never resets or extends the period.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanSupersession {
    pub context: String,
    pub successor: String,
    pub started_at: u64,
}

impl PlanSupersession {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "plan supersession", |fields| {
            let context = fields.required("context", sha256);
            let successor = fields.required("successor", sha256);
            let started_at = fields.required("started_at", positive);
            Some(Self { context: context?, successor: successor?, started_at: started_at? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("context", Json::string(&self.context))
            .insert("successor", Json::string(&self.successor))
            .insert("started_at", Json::uint(self.started_at));
        Json::Object(object)
    }
}

/// One content-addressed page of supersessions (`plan_supersession_page`),
/// at `maintenance/pages/<sha256>.json` beside the inventory pages, sorted
/// by context without duplicates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSupersessionPage {
    entries: Vec<PlanSupersession>,
}

impl PlanSupersessionPage {
    pub fn entries(&self) -> &[PlanSupersession] {
        &self.entries
    }

    /// Splits sorted, unique `entries` into pages that each fit the bound.
    ///
    /// # Errors
    ///
    /// Entries out of order or repeated.
    pub fn paginate(entries: &[PlanSupersession]) -> Result<Vec<Self>, DocumentError> {
        const OVERHEAD: usize = 96;
        let mut pages = Vec::new();
        let mut current: Vec<PlanSupersession> = Vec::new();
        let mut size = OVERHEAD;
        for entry in entries {
            let length = canonical(&entry.to_json()).len() + 1;
            if !current.is_empty() && size + length > CONTROL_DOCUMENT_LIMIT {
                pages.push(Self { entries: std::mem::take(&mut current) });
                size = OVERHEAD;
            }
            current.push(entry.clone());
            size += length;
        }
        if !current.is_empty() {
            pages.push(Self { entries: current });
        }
        for page in &pages {
            page.to_canonical()?;
        }
        if pages.windows(2).any(|pair| pair[0].entries.last().map(|entry| &entry.context) >= pair[1].entries.first().map(|entry| &entry.context)) {
            return Err(DocumentError::one("invalid-field", "/entries", "must be sorted by context without duplicates"));
        }
        Ok(pages)
    }
}

impl Document for PlanSupersessionPage {
    const KIND: &'static str = "plan_supersession_page";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let entries = fields.required("entries", |value, pointer| array(value, pointer, PlanSupersession::read));
        Some(Self { entries: entries? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert("entries", Json::Array(self.entries.iter().map(PlanSupersession::to_json).collect()));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.entries.is_empty() {
            problems.push(problem("invalid-field", "/entries", "must name at least one supersession; an empty list has no pages"));
        }
        if self.entries.windows(2).any(|pair| pair[0].context >= pair[1].context) {
            problems.push(problem("invalid-field", "/entries", "must be sorted by context without duplicates"));
        }
        for (index, entry) in self.entries.iter().enumerate() {
            if entry.successor == entry.context {
                problems.push(problem(
                    "invalid-field",
                    &format!("{}/successor", index_pointer("/entries", index)),
                    "must name another context: a lookup never supersedes itself",
                ));
            }
        }
        problems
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

/// What a version-3 sweep found under `plans/`, for the next sweep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepPlans {
    /// Plan bytes (`plans/sha256/<sha256>`) nothing referenced when the
    /// sweep ended, with their ETags. Empty when a reference was unknown.
    pub unreferenced: Vec<PageRef>,
    /// [`PlanSupersessionPage`]s: every remaining lookup found superseded.
    pub superseded: Vec<PageRef>,
}

impl SweepPlans {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "plan sweep", |fields| {
            let unreferenced = pages(fields, "unreferenced");
            let superseded = pages(fields, "superseded");
            Some(Self { unreferenced: unreferenced?, superseded: superseded? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("unreferenced", pages_json(&self.unreferenced))
            .insert("superseded", pages_json(&self.superseded));
        Json::Object(object)
    }
}

/// One complete maintenance sweep, at `maintenance/sweeps/<sha256>.json`
/// where the digest is that of this document's canonical bytes. The next
/// sweep, at least 24 hours later, deletes only what this one already found
/// unindexed or unreferenced. Version 3 adds `plans`; version 2 is still
/// read (it covered no plans) and version 1 is history.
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
    /// Present exactly in version 3.
    pub plans: Option<SweepPlans>,
}

impl Document for SweepManifest {
    const KIND: &'static str = "sweep_manifest";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;
    const READS_EARLIER: &'static [u32] = &[2];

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
        let version = match fields.schema_version() {
            Some(1) => 1,
            Some(2) => 2,
            _ => 3,
        };
        let plans = if version == 3 { fields.required("plans", SweepPlans::read).map(Some) } else { Some(None) };
        Some(Self {
            version,
            repository_id: repository_id?,
            time: time?,
            previous: previous?,
            certificate: certificate?,
            unindexed: unindexed?,
            unreferenced: unreferenced?,
            plans: plans?,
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
        if let Some(plans) = &self.plans {
            object.insert("plans", plans.to_json());
        }
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        if self.plans.is_some() != (self.version == 3) {
            vec![problem("invalid-field", "/plans", "is given exactly in version 3")]
        } else {
            Vec::new()
        }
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
        // A version-2 pointer names a version-2 or version-3 manifest; a
        // version-1 pointer only a version-1 one.
        if (manifest.version == 1) != (self.version == 1) {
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

/// How a sweep classified the lookup records under `plans/context/`. Every
/// listed lookup is counted once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LookupCounts {
    /// Valid and not superseded.
    pub retained: u64,
    /// Superseded less than 14 days ago, so kept.
    pub superseded: u64,
    /// Kept because they could not be classified, or were due for deletion
    /// and the sweep withheld it.
    pub protected: u64,
    pub deleted: u64,
}

/// How a sweep classified the plan bytes under `plans/sha256/`. Every
/// listed plan is counted once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanByteCounts {
    /// Cited by an anchor, a historical certification, a run record, a
    /// promotion boundary, a release manifest, or a retained lookup.
    pub cited: u64,
    /// Unreferenced, and not yet unreferenced for two sweeps a day apart.
    pub unreferenced: u64,
    /// Kept because a reference was unknown, or because they were due for
    /// deletion and the sweep withheld it.
    pub protected: u64,
    pub deleted: u64,
}

/// A sweep's coverage of `plans/`: present on every version-2 sweep
/// certificate, which classified every object there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanCoverage {
    /// Why plan deletions were withheld, sorted; empty when none were.
    pub withheld: Vec<String>,
    pub lookups: LookupCounts,
    pub bytes: PlanByteCounts,
    /// Conflict markers, which are never deleted.
    pub conflicts: u64,
}

impl PlanCoverage {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "plan coverage", |fields| {
            let withheld = fields.required("withheld", |value, pointer| array(value, pointer, string));
            let lookups = fields.required("lookups", |value, pointer| {
                nested(value, pointer, "lookup counts", |fields| {
                    let retained = fields.required("retained", count);
                    let superseded = fields.required("superseded", count);
                    let protected = fields.required("protected", count);
                    let deleted = fields.required("deleted", count);
                    Some(LookupCounts { retained: retained?, superseded: superseded?, protected: protected?, deleted: deleted? })
                })
            });
            let bytes = fields.required("bytes", |value, pointer| {
                nested(value, pointer, "plan byte counts", |fields| {
                    let cited = fields.required("cited", count);
                    let unreferenced = fields.required("unreferenced", count);
                    let protected = fields.required("protected", count);
                    let deleted = fields.required("deleted", count);
                    Some(PlanByteCounts { cited: cited?, unreferenced: unreferenced?, protected: protected?, deleted: deleted? })
                })
            });
            let conflicts = fields.required("conflicts", count);
            Some(Self { withheld: withheld?, lookups: lookups?, bytes: bytes?, conflicts: conflicts? })
        })
    }

    fn to_json(&self) -> Json {
        let mut lookups = Object::new();
        lookups
            .insert("retained", Json::uint(self.lookups.retained))
            .insert("superseded", Json::uint(self.lookups.superseded))
            .insert("protected", Json::uint(self.lookups.protected))
            .insert("deleted", Json::uint(self.lookups.deleted));
        let mut bytes = Object::new();
        bytes
            .insert("cited", Json::uint(self.bytes.cited))
            .insert("unreferenced", Json::uint(self.bytes.unreferenced))
            .insert("protected", Json::uint(self.bytes.protected))
            .insert("deleted", Json::uint(self.bytes.deleted));
        let mut object = Object::new();
        object
            .insert("withheld", Json::Array(self.withheld.iter().map(|reason| Json::string(reason)).collect()))
            .insert("lookups", Json::Object(lookups))
            .insert("bytes", Json::Object(bytes))
            .insert("conflicts", Json::uint(self.conflicts));
        Json::Object(object)
    }

    fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.withheld.windows(2).any(|pair| pair[0] >= pair[1]) {
            problems.push(problem("invalid-field", "/plans/withheld", "must be sorted without duplicates"));
        }
        problems
    }
}

/// The stored form of a retention certificate (`retention_certificate`
/// version 2, which still reads version 1), at
/// `maintenance/certificates/<sha256>.json`: what one request decided and
/// every version that decision rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCertificate {
    pub(crate) version: u32,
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
    /// The sweep's coverage of `plans/`: given exactly on a version-2
    /// sweep certificate.
    pub plans: Option<PlanCoverage>,
}

impl Document for StoredCertificate {
    const KIND: &'static str = "retention_certificate";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        self.version
    }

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
        let version = if fields.schema_version() == Some(1) { 1 } else { 2 };
        let plans = if version == 1 { Some(None) } else { fields.optional("plans", PlanCoverage::read) };
        Some(Self {
            version,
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
            plans: plans?,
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
        if let Some(plans) = &self.plans {
            object.insert("plans", plans.to_json());
        }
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
        let sweep = self.request == CertifiedRequest::Sweep;
        match &self.plans {
            Some(_) if self.version == 1 => {
                problems.push(problem("invalid-field", "/plans", "is not part of version 1"));
            }
            Some(_) if !sweep => {
                problems.push(problem("invalid-field", "/plans", "is given only for a sweep, which classifies plans"));
            }
            None if self.version == 2 && sweep => {
                problems.push(problem("missing-field", "/plans", "is required: a version-2 sweep covers plans"));
            }
            Some(plans) => problems.extend(plans.problems()),
            None => {}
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
