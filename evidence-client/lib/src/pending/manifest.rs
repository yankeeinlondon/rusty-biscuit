//! The two documents of a pending bundle: its manifest (`pending_bundle`
//! version 1), whose canonical SHA-256 is the bundle ID, and its
//! acknowledgment state (`pending_acknowledgments` version 1), the one file
//! of a bundle that is ever replaced.

use crate::canonical::{Json, Object, Problem};
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, Document, ENVIRONMENTS, Fields, GATES, MEMBER_LIMIT, array, count,
    git_object, nested, one_of, positive, sha256, string,
};
use crate::git_inputs::ObjectId;
use crate::keys::CellKey;

/// A problem whose message begins with its code, as every document
/// reader's do.
fn problem(code: &str, pointer: &str, detail: &str) -> Problem {
    let place = if pointer.is_empty() { "the document" } else { pointer };
    Problem::new(code, pointer, format!("{code}: {place} {detail}"))
}

fn is_hex(text: &str, lengths: std::ops::RangeInclusive<usize>) -> bool {
    lengths.contains(&text.len()) && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `main`, `prs/{number}` without a leading zero, or `branches/{sha256}`:
/// the scope as a cell record's header spells it.
pub(crate) fn is_scope(scope: &str) -> bool {
    if scope == "main" {
        return true;
    }
    if let Some(number) = scope.strip_prefix("prs/") {
        return !number.starts_with('0') && number.parse::<u64>().is_ok_and(|number| number > 0);
    }
    scope.strip_prefix("branches/").is_some_and(|digest| is_hex(digest, 64..=64))
}

/// A gate-input identity, `tree-{tree}`, or `narrowed/{filter-digest}/tree-{tree}`.
pub(crate) fn is_inputs(inputs: &str) -> bool {
    let tree = |rest: &str| rest.strip_prefix("tree-").is_some_and(|tree| is_hex(tree, 40..=40));
    let narrowed = inputs
        .strip_prefix("narrowed/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(digest, rest)| is_hex(digest, 64..=64) && tree(rest));
    is_hex(inputs, 8..=64) || tree(inputs) || narrowed
}

/// One staged file, named in the bundle by its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemberRef {
    pub sha256: String,
    pub bytes: u64,
}

impl MemberRef {
    pub fn of(content: &[u8]) -> Self {
        Self { sha256: biscuit_hash::sha256_hash_bytes(content), bytes: content.len() as u64 }
    }

    pub(crate) fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "member", |fields| {
            let sha256 = fields.required("sha256", sha256);
            let bytes = fields.required("bytes", count);
            if bytes.is_some_and(|bytes| bytes > MEMBER_LIMIT as u64) {
                fields.problem("bytes", "document-too-large", format_args!("exceeds the {MEMBER_LIMIT}-byte member limit"));
                return None;
            }
            Some(Self { sha256: sha256?, bytes: bytes? })
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.insert("sha256", Json::string(&self.sha256)).insert("bytes", Json::uint(self.bytes));
        Json::Object(object)
    }
}

/// Where the observations of a bundle were made: the repository the source
/// branch lives in (a fork's own ID for a fork), its full ref, and the
/// observed head and tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceContext {
    pub repository_id: u64,
    /// The full ref, `refs/heads/{branch}` for a branch.
    pub reference: String,
    pub head: ObjectId,
    pub tree: ObjectId,
}

impl SourceContext {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "source", |fields| {
            let repository_id = fields.required("repository_id", positive);
            let reference = fields.required("ref", string);
            let head = fields.required("head", git_object);
            let tree = fields.required("tree", git_object);
            if reference.as_deref().is_some_and(|reference| !reference.starts_with("refs/")) {
                fields.problem("ref", "invalid-field", "must be a full ref beginning with refs/");
                return None;
            }
            Some(Self {
                repository_id: repository_id?,
                reference: reference?,
                head: ObjectId(head?),
                tree: ObjectId(tree?),
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("ref", Json::string(&self.reference))
            .insert("head", Json::string(&self.head.0))
            .insert("tree", Json::string(&self.tree.0));
        Json::Object(object)
    }
}

/// One cell record to publish: its cell, its input-key descriptor, and the
/// member holding its canonical bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleTarget {
    pub cell: CellKey,
    /// The input-key descriptor as a record header spells it.
    pub inputs: String,
    pub record: MemberRef,
}

impl BundleTarget {
    fn sort_key(&self) -> (&CellKey, &str) {
        (&self.cell, &self.inputs)
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "target", |fields| {
            let cell = fields.required("cell", |value, pointer| {
                nested(value, pointer, "cell", |fields| {
                    let package = fields.required("package", string);
                    let environment = fields.required("environment", one_of(ENVIRONMENTS));
                    let gate = fields.required("gate", one_of(GATES));
                    Some(CellKey { package: package?, environment: environment?, gate: gate? })
                })
            });
            let inputs = fields.required("inputs", string);
            let record = fields.required("record", MemberRef::read);
            if inputs.as_deref().is_some_and(|inputs| !is_inputs(inputs)) {
                fields.problem(
                    "inputs",
                    "invalid-field",
                    "must be a gate-input identity, tree-{tree}, or narrowed/{filter-digest}/tree-{tree}",
                );
                return None;
            }
            Some(Self { cell: cell?, inputs: inputs?, record: record? })
        })
    }

    fn to_json(&self) -> Json {
        let mut cell = Object::new();
        cell.insert("package", Json::string(&self.cell.package))
            .insert("environment", Json::string(&self.cell.environment))
            .insert("gate", Json::string(&self.cell.gate));
        let mut object = Object::new();
        object
            .insert("cell", cell)
            .insert("inputs", Json::string(&self.inputs))
            .insert("record", self.record.to_json());
        Json::Object(object)
    }
}

/// What one recorded run publishes: the repository it is for, the scope it
/// was recorded under, its source context, the original collection, one
/// target per cell and input key, and every staged member.
///
/// Every byte a target needs is a member: the original collection, each
/// record's canonical bytes, and every report or proof blob an available
/// attachment cites. The bundle ID is the SHA-256 of the canonical manifest,
/// so the same run recorded twice is the same bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingManifest {
    /// The repository segment of every key (`rb`).
    pub segment: String,
    pub repository_id: u64,
    /// `main`, `prs/{number}`, or `branches/{branch-digest}`.
    pub scope: String,
    pub source: SourceContext,
    /// The original version-3 collection bytes exactly as the producer
    /// wrote them.
    pub collection: MemberRef,
    /// Sorted by cell, then inputs, without duplicates.
    pub targets: Vec<BundleTarget>,
    /// Sorted by digest, without duplicates.
    pub members: Vec<MemberRef>,
}

impl PendingManifest {
    pub fn member(&self, sha256: &str) -> Option<&MemberRef> {
        self.members
            .binary_search_by(|member| member.sha256.as_str().cmp(sha256))
            .ok()
            .map(|index| &self.members[index])
    }
}

impl Document for PendingManifest {
    const KIND: &'static str = "pending_bundle";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let segment = fields.required("segment", string);
        let repository_id = fields.required("repository_id", positive);
        let scope = fields.required("scope", string);
        let source = fields.required("source", SourceContext::read);
        let collection = fields.required("collection", MemberRef::read);
        let targets = fields.required("targets", |value, pointer| array(value, pointer, BundleTarget::read));
        let members = fields.required("members", |value, pointer| array(value, pointer, MemberRef::read));
        Some(Self {
            segment: segment?,
            repository_id: repository_id?,
            scope: scope?,
            source: source?,
            collection: collection?,
            targets: targets?,
            members: members?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("segment", Json::string(&self.segment))
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("scope", Json::string(&self.scope))
            .insert("source", self.source.to_json())
            .insert("collection", self.collection.to_json())
            .insert("targets", Json::Array(self.targets.iter().map(BundleTarget::to_json).collect()))
            .insert("members", Json::Array(self.members.iter().map(MemberRef::to_json).collect()));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if !is_scope(&self.scope) {
            problems.push(problem("invalid-field", "/scope", "must be main, prs/{number}, or branches/{branch-digest}"));
        }
        if self.targets.windows(2).any(|pair| pair[0].sort_key() >= pair[1].sort_key()) {
            problems.push(problem("invalid-field", "/targets", "must be sorted by cell and inputs without duplicates"));
        }
        if self.members.windows(2).any(|pair| pair[0].sha256 >= pair[1].sha256) {
            problems.push(problem("invalid-field", "/members", "must be sorted by digest without duplicates"));
            // Membership is a binary search, meaningless over an unsorted list.
            return problems;
        }
        if self.member(&self.collection.sha256) != Some(&self.collection) {
            problems.push(problem("missing-field", "/collection", "is not one of the bundle's members"));
        }
        for (index, target) in self.targets.iter().enumerate() {
            if self.member(&target.record.sha256) != Some(&target.record) {
                problems.push(problem(
                    "missing-field",
                    &format!("/targets/{index}/record"),
                    "is not one of the bundle's members",
                ));
            }
        }
        problems
    }
}

/// One target whose publication was reconciled: the index that now names a
/// revision holding the target's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acknowledgment {
    /// The full index key, `rb/...`.
    pub index: String,
    /// The full revision key the index named after the append.
    pub revision: String,
    /// The index's entity tag after the append, exactly as the store
    /// returned it; informational, never a precondition.
    pub etag: String,
}

impl Acknowledgment {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "acknowledgment", |fields| {
            let index = fields.required("index", string);
            let revision = fields.required("revision", string);
            let etag = fields.required("etag", string);
            Some(Self { index: index?, revision: revision?, etag: etag? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("index", Json::string(&self.index))
            .insert("revision", Json::string(&self.revision))
            .insert("etag", Json::string(&self.etag));
        Json::Object(object)
    }
}

/// The targets of one bundle already published. Replaced atomically after
/// each acknowledgment, so a crash leaves the previous complete state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acknowledgments {
    /// The bundle ID this state belongs to.
    pub bundle: String,
    /// Sorted by index key, without duplicates.
    pub acknowledged: Vec<Acknowledgment>,
}

impl Acknowledgments {
    pub fn contains(&self, index: &str) -> bool {
        self.acknowledged.iter().any(|acknowledgment| acknowledgment.index == index)
    }

    /// Adds `acknowledgment`, keeping the list sorted; a second
    /// acknowledgment of one index replaces the first.
    pub fn insert(&mut self, acknowledgment: Acknowledgment) {
        match self
            .acknowledged
            .binary_search_by(|known| known.index.cmp(&acknowledgment.index))
        {
            Ok(found) => self.acknowledged[found] = acknowledgment,
            Err(at) => self.acknowledged.insert(at, acknowledgment),
        }
    }
}

impl Document for Acknowledgments {
    const KIND: &'static str = "pending_acknowledgments";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let bundle = fields.required("bundle", sha256);
        let acknowledged =
            fields.required("acknowledged", |value, pointer| array(value, pointer, Acknowledgment::read));
        Some(Self { bundle: bundle?, acknowledged: acknowledged? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert("bundle", Json::string(&self.bundle)).insert(
            "acknowledged",
            Json::Array(self.acknowledged.iter().map(Acknowledgment::to_json).collect()),
        );
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        if self.acknowledged.windows(2).any(|pair| pair[0].index >= pair[1].index) {
            vec![problem("invalid-field", "/acknowledged", "must be sorted by index without duplicates")]
        } else {
            Vec::new()
        }
    }
}
