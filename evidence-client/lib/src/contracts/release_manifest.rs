//! Release documents, all version 1: the request a release check starts
//! from (`release_request`), the immutable prepared manifest
//! (`release_manifest`) and its evidence pages (`pin`), the authorization a
//! publication executor consumes (`release_authorization`), and the
//! appended publication result (`publication_result`).
//!
//! Each reads its `kind` and `schema_version` first, refuses unknown fields,
//! and gives nothing load-bearing a default. The JSON of each is in
//! `evidence-client/docs/release.md`.

use std::collections::BTreeSet;

use crate::canonical::{Json, Object, Problem, canonical, child_pointer, index_pointer};
use crate::keys::CellKey;

use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, Fields, array, count, git_object,
    hex_identity, nested, one_of, positive, problem, sha256, string, string_array,
};
use super::maintenance::PageRef;
use super::original::{ENVIRONMENTS, GATES};

/// One package version a release publishes: `{package}-v{version}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseCandidate {
    pub package: String,
    pub version: String,
    /// Always `{package}-v{version}`.
    pub tag: String,
    /// The package's latest earlier release tag; absent for its first
    /// release. It must be an ancestor of the released head.
    pub previous_tag: Option<String>,
}

impl ReleaseCandidate {
    /// A candidate whose tag is derived from `package` and `version`.
    pub fn new(package: &str, version: &str, previous_tag: Option<&str>) -> Self {
        Self {
            package: package.to_owned(),
            version: version.to_owned(),
            tag: format!("{package}-v{version}"),
            previous_tag: previous_tag.map(str::to_owned),
        }
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let package = fields.required("package", string);
        let version = fields.required("version", string);
        let tag = fields.required("tag", string);
        let previous_tag = fields.optional("previous_tag", string);
        Some(Self {
            package: package?,
            version: version?,
            tag: tag?,
            previous_tag: previous_tag?,
        })
    }

    fn write(&self, object: &mut Object) {
        object
            .insert("package", Json::string(&self.package))
            .insert("version", Json::string(&self.version))
            .insert("tag", Json::string(&self.tag));
        if let Some(previous) = &self.previous_tag {
            object.insert("previous_tag", Json::string(previous));
        }
    }

    fn problems(&self, pointer: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        let name = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
        if !self.package.bytes().all(name) {
            problems.push(problem(
                "invalid-field",
                &child_pointer(pointer, "package"),
                "must be a Cargo package name (ASCII letters, digits, '-', '_')",
            ));
        }
        let semver = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+');
        if !self.version.bytes().all(semver) || !self.version.starts_with(|c: char| c.is_ascii_digit()) {
            problems.push(problem(
                "invalid-field",
                &child_pointer(pointer, "version"),
                "must be a SemVer version",
            ));
        }
        let tag = format!("{}-v{}", self.package, self.version);
        if self.tag != tag {
            problems.push(problem(
                "invalid-field",
                &child_pointer(pointer, "tag"),
                format_args!("must be {tag:?}, the package's tag for this version"),
            ));
        }
        if let Some(previous) = &self.previous_tag {
            let prefix = format!("{}-v", self.package);
            let rest = previous.strip_prefix(&prefix);
            if rest.is_none_or(str::is_empty) || previous == &self.tag {
                problems.push(problem(
                    "invalid-field",
                    &child_pointer(pointer, "previous_tag"),
                    format_args!("must be an earlier {prefix}* tag of this package"),
                ));
            }
        }
        problems
    }
}

/// `true` when `candidates` are sorted by package, without a repeat.
fn sorted_by_package(candidates: &[&ReleaseCandidate]) -> bool {
    candidates.windows(2).all(|pair| pair[0].package < pair[1].package)
}

/// The input of a release check: the head and the candidates the
/// publication inventory reports for it. An empty list is a valid request
/// with nothing to release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseRequestDocument {
    pub repository_id: u64,
    pub head: String,
    /// Sorted by package, one per package.
    pub candidates: Vec<ReleaseCandidate>,
}

impl Document for ReleaseRequestDocument {
    const KIND: &'static str = "release_request";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let head = fields.required("head", git_object);
        let candidates = fields.required("candidates", |value, pointer| {
            array(value, pointer, |item, at| nested(item, at, "release candidate", ReleaseCandidate::read))
        });
        Some(Self {
            repository_id: repository_id?,
            head: head?,
            candidates: candidates?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("head", Json::string(&self.head))
            .insert(
                "candidates",
                Json::Array(
                    self.candidates
                        .iter()
                        .map(|candidate| {
                            let mut item = Object::new();
                            candidate.write(&mut item);
                            Json::Object(item)
                        })
                        .collect(),
                ),
            );
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems: Vec<Problem> = self
            .candidates
            .iter()
            .enumerate()
            .flat_map(|(index, candidate)| candidate.problems(&index_pointer("/candidates", index)))
            .collect();
        if !sorted_by_package(&self.candidates.iter().collect::<Vec<_>>()) {
            problems.push(problem(
                "invalid-field",
                "/candidates",
                "must be sorted by package, one candidate per package",
            ));
        }
        problems
    }
}

/// A document cited by digest: its SHA-256 and byte length.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentRef {
    pub sha256: String,
    pub bytes: u64,
}

impl ContentRef {
    /// The reference to `content`.
    pub fn of(content: &[u8]) -> Self {
        Self {
            sha256: biscuit_hash::sha256_hash_bytes(content),
            bytes: content.len() as u64,
        }
    }

    /// Whether `content` is the document this names.
    pub fn matches(&self, content: &[u8]) -> bool {
        content.len() as u64 == self.bytes && biscuit_hash::sha256_hash_bytes(content) == self.sha256
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "content reference", |fields| {
            let sha256 = fields.required("sha256", sha256);
            let bytes = fields.required("bytes", positive);
            Some(Self {
                sha256: sha256?,
                bytes: bytes?,
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("sha256", Json::string(&self.sha256))
            .insert("bytes", Json::uint(self.bytes));
        Json::Object(object)
    }
}

fn page_ref(value: &Json, pointer: &str) -> Result<PageRef, Vec<Problem>> {
    nested(value, pointer, "page reference", |fields| {
        let sha256 = fields.required("sha256", sha256);
        let bytes = fields.required("bytes", positive);
        let entries = fields.required("entries", positive);
        if bytes.is_some_and(|bytes| bytes > CONTROL_DOCUMENT_LIMIT as u64) {
            fields.problem("bytes", "invalid-field", format_args!("must be at most {CONTROL_DOCUMENT_LIMIT}"));
            return None;
        }
        Some(PageRef {
            sha256: sha256?,
            bytes: bytes?,
            entries: entries?,
        })
    })
}

fn page_ref_json(page: &PageRef) -> Json {
    let mut object = Object::new();
    object
        .insert("sha256", Json::string(&page.sha256))
        .insert("bytes", Json::uint(page.bytes))
        .insert("entries", Json::uint(page.entries));
    Json::Object(object)
}

fn pages(value: &Json, pointer: &str) -> Result<Vec<PageRef>, Vec<Problem>> {
    let pages = array(value, pointer, page_ref)?;
    let distinct: BTreeSet<&str> = pages.iter().map(|page| page.sha256.as_str()).collect();
    if distinct.len() != pages.len() {
        return Err(vec![problem("invalid-field", pointer, "must not name a page twice")]);
    }
    Ok(pages)
}

fn cell_key(value: &Json, pointer: &str) -> Result<CellKey, Vec<Problem>> {
    nested(value, pointer, "cell", |fields| {
        let package = fields.required("package", string);
        let environment = fields.required("environment", one_of(ENVIRONMENTS));
        let gate = fields.required("gate", one_of(GATES));
        Some(CellKey {
            package: package?,
            environment: environment?,
            gate: gate?,
        })
    })
}

fn cell_json(cell: &CellKey) -> Json {
    let mut object = Object::new();
    object
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", Json::string(&cell.gate));
    Json::Object(object)
}

/// A non-empty string that is a full object key of the evidence bucket
/// (`<segment>/...`); this reader checks only that it has two segments.
fn object_key(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    let key = string(value, pointer)?;
    if key.split('/').count() < 2 || key.split('/').any(str::is_empty) {
        return Err(vec![problem("invalid-field", pointer, "must be an object key")]);
    }
    Ok(key)
}

/// One member of a release batch, with the previous tag's commit as the
/// authorization verified it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchMember {
    pub candidate: ReleaseCandidate,
    /// The commit `previous_tag` named when it was verified to be an
    /// ancestor of the head; present exactly when `previous_tag` is.
    pub previous_target: Option<String>,
}

impl BatchMember {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "batch member", |fields| {
            let candidate = ReleaseCandidate::read(fields);
            let previous_target = fields.optional("previous_target", git_object);
            Some(Self {
                candidate: candidate?,
                previous_target: previous_target?,
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        self.candidate.write(&mut object);
        if let Some(target) = &self.previous_target {
            object.insert("previous_target", Json::string(target));
        }
        Json::Object(object)
    }

    fn problems(&self, pointer: &str) -> Vec<Problem> {
        let mut problems = self.candidate.problems(pointer);
        if self.candidate.previous_tag.is_some() != self.previous_target.is_some() {
            problems.push(problem(
                "invalid-field",
                &child_pointer(pointer, "previous_target"),
                "must be present exactly when previous_tag is",
            ));
        }
        problems
    }
}

/// The final check a manifest records: main's tip equaled the head, and
/// every consulted version was unchanged, at `time`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAuthorizationCheck {
    pub main_head: String,
    /// Seconds since the Unix epoch.
    pub time: u64,
    /// Evaluation rounds the authorization took.
    pub rounds: u64,
}

/// The proposal and committed comparison credited by an accepted release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseApproval {
    pub pr: u64,
    pub base: String,
    pub base_tree: String,
    pub guard: ContentRef,
}

impl ReleaseApproval {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "release approval", |fields| {
            let pr = fields.required("pr", positive);
            let base = fields.required("base", git_object);
            let base_tree = fields.required("base_tree", git_object);
            let guard = fields.required("guard", ContentRef::read);
            Some(Self { pr: pr?, base: base?, base_tree: base_tree?, guard: guard? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.insert("pr", Json::uint(self.pr)).insert("base", Json::string(&self.base))
            .insert("base_tree", Json::string(&self.base_tree)).insert("guard", self.guard.to_json());
        Json::Object(object)
    }
}

/// The immutable prepared manifest of one release batch, stored with
/// identical bytes at `releases/<tag>.json` for every tag of the batch.
/// It is created once, after its evidence is pinned and the final check
/// passed, and never edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseManifest {
    pub repository_id: u64,
    /// The proven head every tag of the batch points at.
    pub head: String,
    pub tree: String,
    /// Sorted by tag, one per package.
    pub batch: Vec<BatchMember>,
    /// The tag whose `releases/<tag>/` prefix holds the batch's pinned
    /// record snapshots and pin pages: the first of `batch`.
    pub lead_tag: String,
    /// The canonical release plan, stored at `plans/sha256/<sha256>`.
    pub plan: ContentRef,
    /// `git_inputs::policy_digest()` of the verifier that decided.
    pub policy_digest: String,
    /// How many cells the plan required; one pin each.
    pub required_cells: u64,
    /// Pages of [`PinPage`], at `releases/<lead_tag>/pins/<sha256>.json`.
    pub pins: Vec<PageRef>,
    /// Inventory pages of every index and legacy key the decision consulted,
    /// with the ETag seen (absent: the object did not exist).
    pub consulted: Vec<PageRef>,
    pub authorization: ReleaseAuthorizationCheck,
    pub approval: Option<ReleaseApproval>,
}

impl ReleaseManifest {
    /// The member for `tag`, if the batch has it.
    pub fn member(&self, tag: &str) -> Option<&BatchMember> {
        self.batch.iter().find(|member| member.candidate.tag == tag)
    }
}

impl Document for ReleaseManifest {
    const KIND: &'static str = "release_manifest";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        if self.approval.is_some() { 2 } else { 1 }
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let head = fields.required("head", git_object);
        let tree = fields.required("tree", git_object);
        let batch = fields.required("batch", |value, pointer| array(value, pointer, BatchMember::read));
        let lead_tag = fields.required("lead_tag", string);
        let plan = fields.required("plan", ContentRef::read);
        let policy_digest = fields.required("policy_digest", sha256);
        let required_cells = fields.required("required_cells", positive);
        let pins = fields.required("pins", pages);
        let consulted = fields.required("consulted", pages);
        let approval = fields.optional("approval", ReleaseApproval::read);
        let authorization = fields.required("authorization", |value, pointer| {
            nested(value, pointer, "authorization", |inner| {
                let main_head = inner.required("main_head", git_object);
                let time = inner.required("time", count);
                let rounds = inner.required("rounds", positive);
                Some(ReleaseAuthorizationCheck {
                    main_head: main_head?,
                    time: time?,
                    rounds: rounds?,
                })
            })
        });
        Some(Self {
            repository_id: repository_id?,
            head: head?,
            tree: tree?,
            batch: batch?,
            lead_tag: lead_tag?,
            plan: plan?,
            policy_digest: policy_digest?,
            required_cells: required_cells?,
            pins: pins?,
            consulted: consulted?,
            authorization: authorization?,
            approval: approval?,
        })
    }

    fn body(&self) -> Object {
        let mut authorization = Object::new();
        authorization
            .insert("main_head", Json::string(&self.authorization.main_head))
            .insert("time", Json::uint(self.authorization.time))
            .insert("rounds", Json::uint(self.authorization.rounds));
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("head", Json::string(&self.head))
            .insert("tree", Json::string(&self.tree))
            .insert("batch", Json::Array(self.batch.iter().map(BatchMember::to_json).collect()))
            .insert("lead_tag", Json::string(&self.lead_tag))
            .insert("plan", self.plan.to_json())
            .insert("policy_digest", Json::string(&self.policy_digest))
            .insert("required_cells", Json::uint(self.required_cells))
            .insert("pins", Json::Array(self.pins.iter().map(page_ref_json).collect()))
            .insert("consulted", Json::Array(self.consulted.iter().map(page_ref_json).collect()))
            .insert("authorization", Json::Object(authorization));
        if let Some(approval) = &self.approval {
            object.insert("approval", approval.to_json());
        }
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems: Vec<Problem> = self
            .batch
            .iter()
            .enumerate()
            .flat_map(|(index, member)| member.problems(&index_pointer("/batch", index)))
            .collect();
        if self.batch.is_empty() {
            problems.push(problem("invalid-field", "/batch", "must name at least one release"));
        }
        let tags_sorted = self.batch.windows(2).all(|pair| pair[0].candidate.tag < pair[1].candidate.tag);
        let packages: BTreeSet<&str> = self.batch.iter().map(|member| member.candidate.package.as_str()).collect();
        if !tags_sorted || packages.len() != self.batch.len() {
            problems.push(problem("invalid-field", "/batch", "must be sorted by tag, one release per package"));
        }
        if self.batch.first().is_some_and(|first| first.candidate.tag != self.lead_tag) {
            problems.push(problem("invalid-field", "/lead_tag", "must be the first tag of the batch"));
        }
        if self.authorization.main_head != self.head {
            problems.push(problem(
                "invalid-field",
                "/authorization/main_head",
                "must be the head: a release is authorized only while its head is main's tip",
            ));
        }
        if self.approval.as_ref().is_some_and(|approval| approval.base == self.head) {
            problems.push(problem("invalid-field", "/approval/base", "must precede the accepted head"));
        }
        if self.pins.is_empty() {
            problems.push(problem("invalid-field", "/pins", "must name at least one page"));
        }
        let pinned: u64 = self.pins.iter().map(|page| page.entries).sum();
        if !self.pins.is_empty() && pinned != self.required_cells {
            problems.push(problem(
                "invalid-field",
                "/required_cells",
                format_args!("is {}, and the pin pages hold {pinned} pins", self.required_cells),
            ));
        }
        problems
    }
}

/// The evidence one required cell's pass rests on, pinned for a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub cell: CellKey,
    /// The passing observation (original or command) the cell rests on.
    pub observation: String,
    /// The main cell index the record was read through, and its ETag then.
    pub index: String,
    pub index_etag: String,
    /// Full revision key, independent of the record bytes digest.
    pub revision: Option<String>,
    /// The snapshot key under `releases/<lead_tag>/`: the record's exact
    /// verified bytes.
    pub snapshot: String,
    pub record: ContentRef,
    /// The report and proof blobs the pass rests on, sorted by digest.
    pub blobs: Vec<ContentRef>,
}

impl Pin {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "pin", |fields| {
            let cell = fields.required("cell", cell_key);
            let observation = fields.required("observation", hex_identity);
            let index = fields.required("index", object_key);
            let index_etag = fields.required("index_etag", string);
            let revision = fields.optional("revision", object_key);
            let snapshot = fields.required("snapshot", object_key);
            let record = fields.required("record", ContentRef::read);
            let blobs = fields.required("blobs", |value, pointer| {
                let blobs = array(value, pointer, ContentRef::read)?;
                if blobs.windows(2).any(|pair| pair[0].sha256 >= pair[1].sha256) {
                    return Err(vec![problem("invalid-field", pointer, "must be sorted by digest without duplicates")]);
                }
                Ok(blobs)
            });
            Some(Self {
                cell: cell?,
                observation: observation?,
                index: index?,
                index_etag: index_etag?,
                revision: revision?,
                snapshot: snapshot?,
                record: record?,
                blobs: blobs?,
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("cell", cell_json(&self.cell))
            .insert("observation", Json::string(&self.observation))
            .insert("index", Json::string(&self.index))
            .insert("index_etag", Json::string(&self.index_etag))
            .insert("snapshot", Json::string(&self.snapshot))
            .insert("record", self.record.to_json())
            .insert("blobs", Json::Array(self.blobs.iter().map(ContentRef::to_json).collect()));
        if let Some(revision) = &self.revision {
            object.insert("revision", Json::string(revision));
        }
        Json::Object(object)
    }
}

/// One content-addressed page of a manifest's pins (`kind: pin`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinPage {
    pins: Vec<Pin>,
}

impl PinPage {
    /// # Errors
    ///
    /// No pins, pins out of cell order or repeated, or a page over the bound.
    pub fn new(pins: Vec<Pin>) -> Result<Self, DocumentError> {
        let page = Self { pins };
        page.to_canonical()?;
        Ok(page)
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    /// Splits `pins`, sorted by cell, into pages within the bound.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn paginate(pins: &[Pin]) -> Result<Vec<Self>, DocumentError> {
        const OVERHEAD: usize = 96;
        let mut pages = Vec::new();
        let mut current: Vec<Pin> = Vec::new();
        let mut size = OVERHEAD;
        for pin in pins {
            let length = canonical(&pin.to_json()).len() + 1;
            if !current.is_empty() && size + length > CONTROL_DOCUMENT_LIMIT {
                pages.push(Self::new(std::mem::take(&mut current))?);
                size = OVERHEAD;
            }
            current.push(pin.clone());
            size += length;
        }
        if !current.is_empty() {
            pages.push(Self::new(current)?);
        }
        Ok(pages)
    }

    /// The reference a manifest stores for this page.
    ///
    /// # Errors
    ///
    /// As [`Document::to_canonical`].
    pub fn reference(&self) -> Result<PageRef, DocumentError> {
        let (sha256, bytes) = self.digest()?;
        Ok(PageRef {
            sha256,
            bytes: bytes as u64,
            entries: self.pins.len() as u64,
        })
    }

    /// The page `reference` names, from downloaded `content`.
    ///
    /// # Errors
    ///
    /// `integrity` when the bytes or the pin count differ, or the page's own
    /// problems.
    pub fn verify(reference: &PageRef, content: &[u8]) -> Result<Self, DocumentError> {
        if content.len() as u64 != reference.bytes || biscuit_hash::sha256_hash_bytes(content) != reference.sha256 {
            return Err(DocumentError::one("integrity", "", "names a page whose bytes differ from the ones read"));
        }
        let page = Self::load(content)?;
        if page.pins.len() as u64 != reference.entries {
            return Err(DocumentError::one(
                "integrity",
                "/pins",
                "holds a different number of pins than its reference records",
            ));
        }
        Ok(page)
    }

    /// The snapshot keys this page's pins cite.
    pub fn snapshots(&self) -> impl Iterator<Item = &str> {
        self.pins.iter().map(|pin| pin.snapshot.as_str())
    }

    /// The blob digests this page's pins cite.
    pub fn blobs(&self) -> impl Iterator<Item = &str> {
        self.pins.iter().flat_map(|pin| pin.blobs.iter().map(|blob| blob.sha256.as_str()))
    }
}

impl Document for PinPage {
    const KIND: &'static str = "pin";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let pins = fields.required("pins", |value, pointer| array(value, pointer, Pin::read));
        Some(Self { pins: pins? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert("pins", Json::Array(self.pins.iter().map(Pin::to_json).collect()));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.pins.is_empty() {
            problems.push(problem("invalid-field", "/pins", "must hold at least one pin"));
        }
        if self.pins.windows(2).any(|pair| pair[0].cell >= pair[1].cell) {
            problems.push(problem("invalid-field", "/pins", "must be sorted by cell without duplicates"));
        }
        problems
    }
}

/// What the forge showed for a tag when a result was recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishedState {
    /// The tag points at the head and its GitHub Release is missing: the
    /// publication is recoverable.
    Tagged,
    /// The tag points at the head and a published (non-draft) Release exists.
    Published,
}

impl PublishedState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tagged => "tagged",
            Self::Published => "published",
        }
    }
}

/// One observation of a tag's publication, appended to its result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationEntry {
    pub state: PublishedState,
    pub tag_target: String,
    /// Present exactly when `state` is published.
    pub release_id: Option<u64>,
    /// Seconds since the Unix epoch.
    pub time: u64,
}

impl PublicationEntry {
    /// Whether `other` records the same forge state (the time aside).
    pub fn same_state(&self, other: &Self) -> bool {
        (self.state, &self.tag_target, self.release_id) == (other.state, &other.tag_target, other.release_id)
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "publication entry", |fields| {
            let state = fields.required("state", one_of(&["tagged", "published"]));
            let tag_target = fields.required("tag_target", git_object);
            let release_id = fields.optional("release_id", positive);
            let time = fields.required("time", count);
            Some(Self {
                state: if state? == "published" {
                    PublishedState::Published
                } else {
                    PublishedState::Tagged
                },
                tag_target: tag_target?,
                release_id: release_id?,
                time: time?,
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("state", self.state.as_str())
            .insert("tag_target", Json::string(&self.tag_target))
            .insert("time", Json::uint(self.time));
        if let Some(id) = self.release_id {
            object.insert("release_id", Json::uint(id));
        }
        Json::Object(object)
    }
}

/// `release-results/<tag>.json`: what the forge showed of one tag's
/// publication, appended by conditional writes and never rewritten. It links
/// the prepared manifest to the actual tag and Release; the manifest is not
/// itself a claim that a release exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationResult {
    pub repository_id: u64,
    pub tag: String,
    pub head: String,
    pub manifest: ContentRef,
    /// Oldest first; never empty.
    pub entries: Vec<PublicationEntry>,
}

impl Document for PublicationResult {
    const KIND: &'static str = "publication_result";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let tag = fields.required("tag", string);
        let head = fields.required("head", git_object);
        let manifest = fields.required("manifest", ContentRef::read);
        let entries = fields.required("entries", |value, pointer| array(value, pointer, PublicationEntry::read));
        Some(Self {
            repository_id: repository_id?,
            tag: tag?,
            head: head?,
            manifest: manifest?,
            entries: entries?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("tag", Json::string(&self.tag))
            .insert("head", Json::string(&self.head))
            .insert("manifest", self.manifest.to_json())
            .insert("entries", Json::Array(self.entries.iter().map(PublicationEntry::to_json).collect()));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.entries.is_empty() {
            problems.push(problem("invalid-field", "/entries", "must hold at least one entry"));
        }
        for (index, entry) in self.entries.iter().enumerate() {
            let at = index_pointer("/entries", index);
            if (entry.state == PublishedState::Published) != entry.release_id.is_some() {
                problems.push(problem(
                    "invalid-field",
                    &child_pointer(&at, "release_id"),
                    "must be present exactly when the state is published",
                ));
            }
            if entry.tag_target != self.head {
                problems.push(problem(
                    "invalid-field",
                    &child_pointer(&at, "tag_target"),
                    "must be the head: only a tag at the authorized head is recorded",
                ));
            }
        }
        if self.entries.windows(2).any(|pair| pair[1].time < pair[0].time) {
            problems.push(problem("invalid-field", "/entries", "must be in time order"));
        }
        problems
    }
}

/// Outcomes of a release authorization, as the document spells them.
pub const AUTHORIZATION_OUTCOMES: &[&str] = &[
    "authorized",
    "nothing-to-release",
    "not-ready",
    "stale-prepared-release",
    "main-advanced",
    "refused",
];

/// Why an authorization holds, as the document spells it.
pub const AUTHORIZATION_BASES: &[&str] = &["fresh", "rechecked", "reevaluated", "recovery"];

/// Per-candidate publication states, as the document spells them.
pub const CANDIDATE_STATES: &[&str] = &["new", "recover", "complete", "prepared", "stale", "conflict"];

/// One candidate of an authorization, with its forge state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedCandidate {
    pub candidate: ReleaseCandidate,
    pub previous_target: Option<String>,
    /// One of [`CANDIDATE_STATES`].
    pub state: String,
}

/// What `release authorize` prints: the decision a publication executor
/// acts on. Only `outcome: authorized` permits a tag or Release write, and
/// only for candidates in state `new` or `recover`, at `head`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAuthorization {
    pub repository_id: u64,
    /// One of [`AUTHORIZATION_OUTCOMES`].
    pub outcome: String,
    /// One of [`AUTHORIZATION_BASES`]; present exactly when authorized.
    pub basis: Option<String>,
    pub head: String,
    /// Main's tip as last read; absent when it was not read.
    pub main_tip: Option<String>,
    /// The prepared manifest's bytes; present when authorized, and when a
    /// prepared manifest exists.
    pub manifest: Option<ContentRef>,
    /// Sorted by package.
    pub candidates: Vec<AuthorizedCandidate>,
    /// Why publication may not proceed; empty when authorized.
    pub reasons: Vec<String>,
}

impl ReleaseAuthorization {
    pub fn is_authorized(&self) -> bool {
        self.outcome == "authorized"
    }
}

impl Document for ReleaseAuthorization {
    const KIND: &'static str = "release_authorization";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let outcome = fields.required("outcome", one_of(AUTHORIZATION_OUTCOMES));
        let basis = fields.optional("basis", one_of(AUTHORIZATION_BASES));
        let head = fields.required("head", git_object);
        let main_tip = fields.optional("main_tip", git_object);
        let manifest = fields.optional("manifest", ContentRef::read);
        let candidates = fields.required("candidates", |value, pointer| {
            array(value, pointer, |item, at| {
                nested(item, at, "authorized candidate", |inner| {
                    let candidate = ReleaseCandidate::read(inner);
                    let previous_target = inner.optional("previous_target", git_object);
                    let state = inner.required("state", one_of(CANDIDATE_STATES));
                    Some(AuthorizedCandidate {
                        candidate: candidate?,
                        previous_target: previous_target?,
                        state: state?,
                    })
                })
            })
        });
        let reasons = fields.required("reasons", |value, pointer| array(value, pointer, string));
        Some(Self {
            repository_id: repository_id?,
            outcome: outcome?,
            basis: basis?,
            head: head?,
            main_tip: main_tip?,
            manifest: manifest?,
            candidates: candidates?,
            reasons: reasons?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("outcome", Json::string(&self.outcome))
            .insert("head", Json::string(&self.head))
            .insert(
                "candidates",
                Json::Array(
                    self.candidates
                        .iter()
                        .map(|entry| {
                            let mut item = Object::new();
                            entry.candidate.write(&mut item);
                            if let Some(target) = &entry.previous_target {
                                item.insert("previous_target", Json::string(target));
                            }
                            item.insert("state", Json::string(&entry.state));
                            Json::Object(item)
                        })
                        .collect(),
                ),
            )
            .insert("reasons", string_array(&self.reasons));
        if let Some(basis) = &self.basis {
            object.insert("basis", Json::string(basis));
        }
        if let Some(tip) = &self.main_tip {
            object.insert("main_tip", Json::string(tip));
        }
        if let Some(manifest) = &self.manifest {
            object.insert("manifest", manifest.to_json());
        }
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems: Vec<Problem> = self
            .candidates
            .iter()
            .enumerate()
            .flat_map(|(index, entry)| entry.candidate.problems(&index_pointer("/candidates", index)))
            .collect();
        if !sorted_by_package(&self.candidates.iter().map(|entry| &entry.candidate).collect::<Vec<_>>()) {
            problems.push(problem("invalid-field", "/candidates", "must be sorted by package, one per package"));
        }
        let authorized = self.is_authorized();
        if authorized != self.basis.is_some() {
            problems.push(problem("invalid-field", "/basis", "must be present exactly when the outcome is authorized"));
        }
        if authorized && self.manifest.is_none() {
            problems.push(problem("missing-field", "/manifest", "is required: an authorization cites its manifest"));
        }
        let explained = authorized || self.outcome == "nothing-to-release";
        if explained != self.reasons.is_empty() {
            problems.push(problem(
                "invalid-field",
                "/reasons",
                "must be empty exactly when the outcome is authorized or nothing-to-release",
            ));
        }
        problems
    }
}
