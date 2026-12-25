//! The immutable manifest whose canonical bytes name an inbox ref.

use std::collections::BTreeMap;

use crate::canonical::{Json, Object, Problem, child_pointer};
use crate::contracts::{
    AttemptProof, COLLECTION_SIZE_LIMIT, CONTROL_DOCUMENT_LIMIT, Document, ENVIRONMENTS, Fields,
    GATES, MEMBER_LIMIT, array, git_object, nested, one_of, positive, read_proofs, string,
};
use crate::git_inputs::ObjectId;
use crate::hosted::{ARCHIVE_LIMIT, MEMBER_COUNT_LIMIT};
use crate::keys::{CellKey, InputDescriptor};
use crate::pending::{MemberRef, SourceContext};
use crate::plan_contract::transport::LOOKUP_SIZE_LIMIT;
use crate::qualification::PLAN_SIZE_LIMIT;

/// The full ref prefix reserved for immutable submissions.
pub const REF_PREFIX: &str = "refs/heads/evidence/inbox/";

/// One planned cell and the exact input descriptor under which it claims proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxCell {
    pub cell: CellKey,
    pub inputs: String,
    /// The producer's selected listing for a hook cell. Other producers cite
    /// a listing in their original observation proof instead.
    pub expected_listing: Option<MemberRef>,
    /// A version-1 hook cell's staged case listing, which its maintenance
    /// case results are read against. A version-1 record has no attempt
    /// proof to cite it, so the manifest binds it; a version-2 submission's
    /// attempt proof cites it instead, and the member is then refused.
    pub case_listing: Option<MemberRef>,
}

impl InboxCell {
    pub(super) fn sort_key(&self) -> (&CellKey, &str) {
        (&self.cell, &self.inputs)
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "inbox cell", |fields| {
            let cell = fields.required("cell", |value, pointer| {
                nested(value, pointer, "cell", |fields| {
                    let package = fields.required("package", string)?;
                    let environment = fields.required("environment", one_of(ENVIRONMENTS))?;
                    let gate = fields.required("gate", one_of(GATES))?;
                    Some(CellKey { package, environment, gate })
                })
            })?;
            let inputs = fields.required("inputs", string)?;
            let expected_listing = fields.optional("expected_listing", MemberRef::read)?;
            let case_listing = fields.optional("case_listing", MemberRef::read)?;
            Some(Self { cell, inputs, expected_listing, case_listing })
        })
    }

    fn to_json(&self) -> Json {
        let mut cell = Object::new();
        cell.insert("package", self.cell.package.as_str())
            .insert("environment", self.cell.environment.as_str())
            .insert("gate", self.cell.gate.as_str());
        let mut value = Object::new();
        value.insert("cell", cell).insert("inputs", self.inputs.as_str());
        if let Some(listing) = &self.expected_listing {
            value.insert("expected_listing", listing.to_json());
        }
        if let Some(listing) = &self.case_listing {
            value.insert("case_listing", listing.to_json());
        }
        Json::Object(value)
    }
}

/// A selection-carrying submission's two attachments: the producer's
/// [`crate::plan_contract::transport::SelectionClaim`] and the pristine
/// selection bytes it names. Readable in either generation; a submission
/// that carries one carries no cells or collections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxSelection {
    pub claim: MemberRef,
    pub selection: MemberRef,
}

impl InboxSelection {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "inbox selection", |fields| {
            let claim = fields.required("claim", MemberRef::read);
            let selection = fields.required("selection", MemberRef::read);
            Some(Self { claim: claim?, selection: selection? })
        })
    }

    fn to_json(&self) -> Json {
        let mut value = Object::new();
        value.insert("claim", self.claim.to_json()).insert("selection", self.selection.to_json());
        Json::Object(value)
    }
}

/// The submission generation without attempt proofs.
pub const FIRST_SUBMISSION_GENERATION: u32 = 1;
/// The submission generation that carries `attempt_proofs`.
pub const PROOF_SUBMISSION_GENERATION: u32 = 2;

/// An inbox manifest. Member lists are ordered by unique digest and cells by
/// unique coordinates and inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxManifest {
    pub source: SourceContext,
    pub environment: String,
    pub collections: Vec<MemberRef>,
    pub cells: Vec<InboxCell>,
    pub attachments: Vec<MemberRef>,
    /// `None` is version 1, which has no such member. `Some` is version 2:
    /// an attempt proof per original observation ID that has one, with each
    /// byte it cites among [`Self::attachments`]. An empty map, or an ID
    /// without an entry, carries no supplemental proof.
    pub attempt_proofs: Option<BTreeMap<String, AttemptProof>>,
    /// A selection-only submission's claim and selection. `None` keeps every
    /// result-submission rule, and the member is then absent on the wire, so
    /// a result-only submission's bytes and ID are unchanged.
    pub selection: Option<InboxSelection>,
}

impl InboxManifest {
    pub fn reference(&self) -> Result<String, crate::contracts::DocumentError> {
        let (digest, _) = self.digest()?;
        Ok(format!("{REF_PREFIX}{digest}"))
    }
}

impl Document for InboxManifest {
    const KIND: &'static str = "inbox_submission";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        if self.attempt_proofs.is_some() { PROOF_SUBMISSION_GENERATION } else { FIRST_SUBMISSION_GENERATION }
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        // Version 1 never reads `attempt_proofs`, so the member there is an
        // unknown field.
        let proofs = fields.schema_version() != Some(u64::from(FIRST_SUBMISSION_GENERATION));
        let repository_id = fields.required("repository_id", positive)?;
        let reference = fields.required("tested_ref", string)?;
        let head = ObjectId(fields.required("head", git_object)?);
        let tree = ObjectId(fields.required("tree", git_object)?);
        let environment = fields.required("environment", one_of(ENVIRONMENTS))?;
        let collections = fields.required("collections", |value, pointer| array(value, pointer, MemberRef::read))?;
        let cells = fields.required("cells", |value, pointer| array(value, pointer, InboxCell::read))?;
        let attachments = fields.required("attachments", |value, pointer| array(value, pointer, MemberRef::read))?;
        let attempt_proofs = if proofs { Some(fields.required("attempt_proofs", read_proofs)?) } else { None };
        let selection = fields.optional("selection", InboxSelection::read)?;
        Some(Self {
            source: SourceContext { repository_id, reference, head, tree }, environment, collections, cells, attachments, attempt_proofs,
            selection,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert("repository_id", Json::uint(self.source.repository_id))
            .insert("tested_ref", self.source.reference.as_str())
            .insert("head", self.source.head.0.as_str())
            .insert("tree", self.source.tree.0.as_str())
            .insert("environment", self.environment.as_str())
            .insert("collections", Json::Array(self.collections.iter().map(MemberRef::to_json).collect()))
            .insert("cells", Json::Array(self.cells.iter().map(InboxCell::to_json).collect()))
            .insert("attachments", Json::Array(self.attachments.iter().map(MemberRef::to_json).collect()));
        if let Some(proofs) = &self.attempt_proofs {
            let proofs: Object = proofs.iter().map(|(id, proof)| (id.clone(), proof.to_json())).collect();
            object.insert("attempt_proofs", proofs);
        }
        if let Some(selection) = &self.selection {
            object.insert("selection", selection.to_json());
        }
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut require = |valid: bool, pointer: &str, why: &str| {
            if !valid {
                problems.push(Problem::new("invalid-field", pointer, why.to_owned()));
            }
        };
        require(self.source.repository_id > 0, "/repository_id", "must be a positive repository ID");
        require(source_ref(&self.source.reference), "/tested_ref", "must be a canonical source branch ref");
        require(self.source.head.to_raw().is_some(), "/head", "must be a full object ID");
        require(self.source.tree.to_raw().is_some(), "/tree", "must be a full object ID");
        require(ENVIRONMENTS.contains(&self.environment.as_str()), "/environment", "must be a known environment");
        match &self.selection {
            None => require(!self.cells.is_empty(), "/cells", "must name at least one planned cell"),
            Some(selection) => {
                require(self.cells.is_empty(), "/cells", "must be empty in a selection-only submission");
                require(self.collections.is_empty(), "/collections", "must be empty in a selection-only submission");
                for (name, member, limit) in [("claim", &selection.claim, LOOKUP_SIZE_LIMIT), ("selection", &selection.selection, PLAN_SIZE_LIMIT)] {
                    let at = format!("/selection/{name}");
                    require(self.attachments.binary_search(member).is_ok(), &at, "must name an exact attachment");
                    require((1..=limit as u64).contains(&member.bytes), &format!("{at}/bytes"), "is empty or over its size bound");
                }
                require(selection.claim.sha256 != selection.selection.sha256, "/selection/selection", "must differ from the claim");
            }
        }
        require(self.cells.windows(2).all(|pair| pair[0].sort_key() < pair[1].sort_key()), "/cells", "must be sorted with unique coordinates and inputs");
        for (index, cell) in self.cells.iter().enumerate() {
            let at = format!("/cells/{index}");
            require(safe_package(&cell.cell.package), &format!("{at}/cell/package"), "must be a Cargo package name");
            require(cell.cell.environment == self.environment, &format!("{at}/cell/environment"), "must match the submission environment");
            require(GATES.contains(&cell.cell.gate.as_str()), &format!("{at}/cell/gate"), "must be a known gate");
            let inputs = InputDescriptor::from_segments(&cell.inputs.split('/').collect::<Vec<_>>());
            require(match inputs {
                Some(InputDescriptor::Tree(tree) | InputDescriptor::Narrowed { tree, .. }) => tree == self.source.tree,
                Some(InputDescriptor::Identity(_)) => true,
                None => false,
            }, &format!("{at}/inputs"), "must be an input descriptor of the tested tree or a gate-input identity");
            require(cell.expected_listing.as_ref().is_none_or(|listing| self.attachments.binary_search(listing).is_ok()), &format!("{at}/expected_listing"), "must name an exact attachment");
            if let Some(listing) = &cell.case_listing {
                let at = format!("{at}/case_listing");
                require(self.attempt_proofs.is_none(), &at, "is a version-1 member; a version-2 submission's attempt proof cites the case listing");
                require(self.attachments.binary_search(listing).is_ok(), &at, "must name an exact attachment");
                require(cell.expected_listing.as_ref() != Some(listing), &at, "must differ from the selected listing");
            }
        }
        require(self.selection.is_some() || !self.collections.is_empty(), "/collections", "must contain original evidence");
        require(self.collections.len().saturating_add(self.attachments.len()) < MEMBER_COUNT_LIMIT,
            "/attachments", "exceeds the member-count bound including manifest.json");
        for (name, members, limit) in [
            ("collections", &self.collections, COLLECTION_SIZE_LIMIT),
            ("attachments", &self.attachments, MEMBER_LIMIT),
        ] {
            require(members.windows(2).all(|pair| pair[0].sha256 < pair[1].sha256), &format!("/{name}"), "must be sorted by unique digest");
            for (index, member) in members.iter().enumerate() {
                require(lower_hex(&member.sha256, 64), &format!("/{name}/{index}/sha256"), "must be lowercase SHA-256");
                require((1..=limit as u64).contains(&member.bytes), &format!("/{name}/{index}/bytes"), "is empty or over the member size bound");
            }
        }
        let total = self.collections.iter().chain(&self.attachments).fold(0_u64, |total, member| total.saturating_add(member.bytes));
        require(total <= ARCHIVE_LIMIT, "/attachments", "exceeds the aggregate payload size bound");
        // A read map already passed these rules; a built one has not.
        for (id, proof) in self.attempt_proofs.iter().flatten() {
            let at = child_pointer("/attempt_proofs", id);
            if lower_hex(id, 64) {
                problems.extend(proof.problems(&at));
            } else {
                problems.push(Problem::new("invalid-field", &at, "is not an observation ID (64 lowercase hex digits)".to_owned()));
            }
        }
        problems
    }
}

pub(super) fn lower_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) fn safe_package(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn source_ref(reference: &str) -> bool {
    if !reference.starts_with("refs/heads/") { return false; }
    !reference.starts_with(REF_PREFIX)
        && reference != REF_PREFIX.trim_end_matches('/')
        && gix::validate::reference::branch_name(reference.into()).is_ok()
        && reference.split('/').all(|part| !part.is_empty())
}
