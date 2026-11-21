//! Attachments: where the bytes an observation cites now live.
//!
//! An observation's references (report paths, proof digests, command
//! status and completion artifacts) are never rewritten: that would change
//! its ID. An attachment maps one reference to a content-addressed blob, or
//! records that its bytes are unavailable. Only an available attachment
//! whose blob digest is the original digest can help prove a pass;
//! [`Attachment::proof`] is the one way to ask.

use std::cmp::Ordering;

use crate::canonical::{Json, Object, Problem};

use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, Fields, array, count, hex_identity, nested, one_of, problem,
    sha256, string,
};

/// The kind of reference an attachment resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReferenceKind {
    /// An entry of an observation's `reports`; `original_reference` is its path.
    Report,
    /// An observation's `proof.expected_listing_digest`.
    ExpectedListing,
    /// An observation's `proof.completion_record_digest`.
    CompletionRecord,
    /// A command observation's original `status.json`.
    CommandStatus,
    /// A command observation's original completion record.
    CommandCompletion,
    /// A byte reference of the observation's attempt proof in a version-2
    /// cell record; `original_reference` is the reference's name.
    AttemptProofMember,
}

const REFERENCE_KINDS: &[&str] = &[
    "report",
    "expected-listing",
    "completion-record",
    "command-status",
    "command-completion",
    "attempt-proof-member",
];

impl ReferenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Report => "report",
            Self::ExpectedListing => "expected-listing",
            Self::CompletionRecord => "completion-record",
            Self::CommandStatus => "command-status",
            Self::CommandCompletion => "command-completion",
            Self::AttemptProofMember => "attempt-proof-member",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "report" => Self::Report,
            "expected-listing" => Self::ExpectedListing,
            "completion-record" => Self::CompletionRecord,
            "command-status" => Self::CommandStatus,
            "command-completion" => Self::CommandCompletion,
            "attempt-proof-member" => Self::AttemptProofMember,
            _ => return None,
        })
    }
}

/// A content-addressed blob. Invariant: `key` is `blobs/sha256/{sha256}`,
/// relative to the repository segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobRef {
    pub key: String,
    pub sha256: String,
    pub bytes: u64,
}

impl BlobRef {
    /// The blob holding `content`.
    pub fn of(content: &[u8]) -> Self {
        let sha256 = biscuit_hash::sha256_hash_bytes(content);
        Self {
            key: blob_key(&sha256),
            sha256,
            bytes: content.len() as u64,
        }
    }

    /// Whether downloaded `content` is exactly this blob.
    pub fn matches(&self, content: &[u8]) -> bool {
        content.len() as u64 == self.bytes
            && biscuit_hash::sha256_hash_bytes(content) == self.sha256
    }
}

/// The repository-relative key of the blob with digest `sha256`.
pub fn blob_key(sha256: &str) -> String {
    format!("blobs/sha256/{sha256}")
}

/// Whether an attachment's bytes were retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Available(BlobRef),
    /// The bytes were not retained (an imported reference whose host
    /// directory or artifact is gone). Audit metadata survives; no pass
    /// rests on it.
    Unavailable {
        reason: String,
    },
}

/// One reference of one observation, and where its bytes are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The original or command observation's ID: a hex identity string.
    pub observation_id: String,
    pub reference_kind: ReferenceKind,
    /// The reference as the observation spells it: a report path, or the
    /// file or artifact member a proof digest was taken from.
    pub original_reference: String,
    /// The digest the observation records. Historic proof digests need not
    /// be hex; such a reference can only be unavailable.
    pub original_digest: String,
    pub availability: Availability,
}

impl Attachment {
    /// The blob that can help prove a pass: present only when the bytes are
    /// available and their digest is the original digest. Callers still
    /// verify downloaded bytes with [`BlobRef::matches`].
    pub fn proof(&self) -> Option<&BlobRef> {
        match &self.availability {
            Availability::Available(blob) if blob.sha256 == self.original_digest => Some(blob),
            _ => None,
        }
    }

    pub fn is_available(&self) -> bool {
        matches!(self.availability, Availability::Available(_))
    }

    /// The order and identity of attachments within a document.
    pub(crate) fn key(&self) -> (&str, ReferenceKind, &str, &str) {
        (
            &self.observation_id,
            self.reference_kind,
            &self.original_reference,
            &self.original_digest,
        )
    }

    pub(crate) fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "attachment", |fields| {
            let observation_id = fields.required("observation_id", hex_identity);
            let reference_kind = fields.required("reference_kind", one_of(REFERENCE_KINDS));
            let original_reference = fields.required("original_reference", string);
            let original_digest = fields.required("original_digest", string);
            let state = fields.required("availability", one_of(&["available", "unavailable"]));
            let blob = fields.optional("blob", read_blob);
            let reason = fields.optional("reason", string);
            let availability = match (state?.as_str(), blob?, reason?) {
                ("available", Some(blob), None) => Availability::Available(blob),
                ("unavailable", None, Some(reason)) => Availability::Unavailable { reason },
                ("available", _, _) => {
                    fields.problem(
                        "blob",
                        "invalid-field",
                        "is required, and `reason` forbidden, on an available attachment",
                    );
                    return None;
                }
                _ => {
                    fields.problem(
                        "reason",
                        "invalid-field",
                        "is required, and `blob` forbidden, on an unavailable attachment",
                    );
                    return None;
                }
            };
            let attachment = Self {
                observation_id: observation_id?,
                reference_kind: ReferenceKind::parse(&reference_kind?)?,
                original_reference: original_reference?,
                original_digest: original_digest?,
                availability,
            };
            if let Availability::Available(blob) = &attachment.availability
                && blob.sha256 != attachment.original_digest
            {
                fields.problem(
                    "blob",
                    "integrity",
                    "has a digest other than the original digest; bytes that do not match the observation prove nothing",
                );
                return None;
            }
            Some(attachment)
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("observation_id", Json::string(&self.observation_id))
            .insert("reference_kind", self.reference_kind.as_str())
            .insert("original_reference", Json::string(&self.original_reference))
            .insert("original_digest", Json::string(&self.original_digest));
        match &self.availability {
            Availability::Available(blob) => {
                let mut entry = Object::new();
                entry
                    .insert("key", Json::string(&blob.key))
                    .insert("sha256", Json::string(&blob.sha256))
                    .insert("bytes", Json::uint(blob.bytes));
                object
                    .insert("availability", "available")
                    .insert("blob", entry);
            }
            Availability::Unavailable { reason } => {
                object
                    .insert("availability", "unavailable")
                    .insert("reason", Json::string(reason));
            }
        }
        Json::Object(object)
    }
}

fn read_blob(value: &Json, pointer: &str) -> Result<BlobRef, Vec<Problem>> {
    nested(value, pointer, "blob", |fields| {
        let key = fields.required("key", string);
        let sha256 = fields.required("sha256", sha256);
        let bytes = fields.required("bytes", count);
        let (key, sha256, bytes) = (key?, sha256?, bytes?);
        if key != blob_key(&sha256) {
            fields.problem(
                "key",
                "integrity",
                format_args!("must be {}, the key its digest names", blob_key(&sha256)),
            );
            return None;
        }
        Some(BlobRef { key, sha256, bytes })
    })
}

/// Sorts attachments and merges duplicates: identical entries collapse, an
/// available entry supersedes an unavailable one for the same reference
/// (bytes recovered later), and two different available entries conflict.
pub(crate) fn merge_attachments(
    attachments: Vec<Attachment>,
    pointer: &str,
) -> Result<Vec<Attachment>, Vec<Problem>> {
    let mut sorted = attachments;
    sorted.sort_by(|left, right| left.key().cmp(&right.key()));
    let mut merged: Vec<Attachment> = Vec::with_capacity(sorted.len());
    let mut problems = Vec::new();
    for attachment in sorted {
        match merged.last_mut() {
            Some(last) if last.key() == attachment.key() => match (
                last.is_available(),
                attachment.is_available(),
            ) {
                _ if *last == attachment => {}
                (false, true) => *last = attachment,
                (true, false) => {}
                _ => problems.push(problem(
                    "conflict",
                    pointer,
                    format_args!(
                        "lists the {} reference {} of observation {} twice with different contents",
                        attachment.reference_kind.as_str(),
                        attachment.original_reference,
                        attachment.observation_id
                    ),
                )),
            },
            _ => merged.push(attachment),
        }
    }
    if problems.is_empty() {
        Ok(merged)
    } else {
        Err(problems)
    }
}

/// Problems with a loaded attachment list's order: it must already be
/// sorted and unique, so a document has one canonical spelling.
pub(crate) fn order_problems(attachments: &[Attachment], pointer: &str) -> Vec<Problem> {
    let unordered = attachments
        .windows(2)
        .any(|pair| pair[0].key().cmp(&pair[1].key()) != Ordering::Less);
    if unordered {
        vec![problem(
            "invalid-field",
            pointer,
            "must be sorted by observation, reference kind, reference, and digest, without duplicates",
        )]
    } else {
        Vec::new()
    }
}

/// A standalone list of attachments (`attachment_manifest` version 1), for
/// documents that carry attachments outside a cell record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentManifest {
    attachments: Vec<Attachment>,
}

impl AttachmentManifest {
    /// Sorts and merges `attachments` as [`merge_attachments`] does.
    ///
    /// # Errors
    ///
    /// A `conflict` problem for two different available entries of one
    /// reference.
    pub fn new(attachments: Vec<Attachment>) -> Result<Self, super::DocumentError> {
        let attachments = merge_attachments(attachments, "/attachments")
            .map_err(super::DocumentError::Invalid)?;
        Ok(Self { attachments })
    }

    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }
}

impl Document for AttachmentManifest {
    const KIND: &'static str = "attachment_manifest";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let attachments = fields.required("attachments", |value, pointer| {
            array(value, pointer, Attachment::read)
        })?;
        Some(Self { attachments })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert(
            "attachments",
            Json::Array(self.attachments.iter().map(Attachment::to_json).collect()),
        );
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = order_problems(&self.attachments, "/attachments");
        for (index, attachment) in self.attachments.iter().enumerate() {
            if !super::original::is_identity(&attachment.observation_id) {
                problems.push(problem(
                    "invalid-field",
                    &format!("/attachments/{index}/observation_id"),
                    "must be a hex identity string",
                ));
            }
            // Version 1 predates attempt proofs; older readers refuse the kind.
            if attachment.reference_kind == ReferenceKind::AttemptProofMember {
                problems.push(problem(
                    "invalid-field",
                    &format!("/attachments/{index}/reference_kind"),
                    "is attempt-proof-member, which only a version-2 cell record binds",
                ));
            }
        }
        problems
    }
}
