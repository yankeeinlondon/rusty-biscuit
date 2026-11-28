//! Immutable public Git evidence submissions. Both producer and consumer
//! walk the same bounded object tree before any submission can be used.

mod manifest;
mod payload;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use async_trait::async_trait;

use crate::contracts::{CONTROL_DOCUMENT_LIMIT, Document, MEMBER_LIMIT, PROOF_GENERATION, merge_proof};
use crate::error::EvidenceError;
use crate::git_inputs::{CommitFields, GitObjects, GixObjects, ObjectId, ObjectKind, RawTreeEntry};
use crate::hosted::{ARCHIVE_LIMIT, MEMBER_COUNT_LIMIT};
use crate::pending::{MemberRef, PendingBundle, SourceContext};
use crate::plan_contract::transport::SelectionClaim;
use crate::recording::public_staging::PublicListings;

pub use manifest::{FIRST_SUBMISSION_GENERATION, InboxCell, InboxManifest, InboxSelection, PROOF_SUBMISSION_GENERATION, REF_PREFIX};
pub(crate) use payload::safe_metadata as public_metadata;

/// Git's object database, with bounded preflight reads in addition to the
/// normal committed-input APIs.
#[async_trait]
pub trait InboxObjects: GitObjects {
    async fn inbox_commit(&self, id: &ObjectId) -> Result<Option<CommitFields>, EvidenceError>;
    async fn inbox_header(&self, id: &ObjectId) -> Result<Option<(ObjectKind, u64)>, EvidenceError>;
}

/// A validated source and its immutable members. Consumers read by protocol
/// path or digest and never pass Git-supplied paths to the filesystem.
#[derive(Debug, Clone)]
pub struct ValidatedSubmission {
    reference: String,
    commit: ObjectId,
    tree: ObjectId,
    manifest: InboxManifest,
    members: Arc<BTreeMap<String, Vec<u8>>>,
    selection: Option<SelectionClaim>,
}

impl ValidatedSubmission {
    pub fn reference(&self) -> &str { &self.reference }
    pub fn commit(&self) -> &ObjectId { &self.commit }
    pub fn manifest(&self) -> &InboxManifest { &self.manifest }
    pub fn member(&self, path: &str) -> Option<&[u8]> { self.members.get(path).map(Vec::as_slice) }
    pub fn collection(&self, digest: &str) -> Option<&[u8]> { self.member(&collection_path(digest)) }
    pub fn attachment(&self, digest: &str) -> Option<&[u8]> { self.member(&attachment_path(digest)) }

    /// A selection-only submission's claim and the selection bytes it names,
    /// validated together ([`crate::plan_publication::check_selection`]) and
    /// against the submission's repository, head, and tree.
    pub fn selection_claim(&self) -> Option<(&SelectionClaim, &[u8])> {
        let selection = self.manifest.selection.as_ref()?;
        Some((self.selection.as_ref()?, self.attachment(&selection.selection.sha256)?))
    }
}

fn invalid(detail: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(detail.into())
}

fn collection_path(digest: &str) -> String { format!("collections/{digest}") }
fn attachment_path(digest: &str) -> String { format!("blobs/sha256/{digest}") }

/// Validate a complete submission at the stated ref and commit.
///
/// # Errors
///
/// Invalid shape, context, proof or object bytes. A Git access error is
/// reported separately from an invalid submission.
pub async fn validate(
    git: &dyn InboxObjects, repository_id: u64, reference: &str, commit: &ObjectId,
) -> Result<ValidatedSubmission, EvidenceError> {
    validate_with_budget(git, repository_id, reference, commit, |_| Ok(())).await
}

/// Charge manifest and member bytes to a caller's shared budget before
/// reading their bodies. Charges survive refused inputs.
pub async fn validate_with_budget(
    git: &dyn InboxObjects, repository_id: u64, reference: &str, commit: &ObjectId,
    mut charge: impl FnMut(u64) -> Result<(), EvidenceError>,
) -> Result<ValidatedSubmission, EvidenceError> {
    let Some(submission_id) = reference.strip_prefix(REF_PREFIX).filter(|digest| manifest::lower_hex(digest, 64)) else {
        return Err(invalid("the inbox ref must name a lowercase SHA-256 submission ID"));
    };
    let commit_size = bounded_header(git, commit, ObjectKind::Commit, CONTROL_DOCUMENT_LIMIT as u64, "submission commit").await?;
    charge(commit_size)?;
    let commit_fields = git.inbox_commit(commit).await?.ok_or_else(|| invalid("the submission commit is missing"))?;
    let tree = commit_fields.tree;
    let mut files = BTreeMap::new();
    collect_tree(git, &tree, "", &mut files, &mut charge).await?;
    let manifest_object = files.remove("manifest.json").ok_or_else(|| invalid("manifest.json is absent"))?;
    let manifest_size = bounded_header(git, &manifest_object, ObjectKind::Blob, CONTROL_DOCUMENT_LIMIT as u64, "manifest.json").await?;
    charge(manifest_size)?;
    let manifest_bytes = read_member(git, &manifest_object, "manifest.json", manifest_size).await?;
    if biscuit_hash::sha256_hash_bytes(&manifest_bytes) != submission_id {
        return Err(invalid("manifest.json does not match the inbox ref digest"));
    }
    let manifest = InboxManifest::load(&manifest_bytes).map_err(|error| error.into_input_error("manifest.json"))?;
    let canonical = manifest.to_canonical().map_err(|error| error.into_input_error("manifest.json"))?;
    if manifest_bytes != canonical.as_bytes() || manifest.source.repository_id != repository_id {
        return Err(invalid("manifest.json must use canonical bytes and name the canonical repository"));
    }
    if commit_fields.parents.as_slice() != std::slice::from_ref(&manifest.source.head) {
        return Err(invalid("the tested head must be the submission commit's sole parent"));
    }
    let parent_size = bounded_header(git, &manifest.source.head, ObjectKind::Commit, CONTROL_DOCUMENT_LIMIT as u64, "tested head").await?;
    charge(parent_size)?;
    if git.inbox_commit(&manifest.source.head).await?.map(|parent| parent.tree) != Some(manifest.source.tree.clone())
        || git.inbox_header(&manifest.source.tree).await?.map(|(kind, _)| kind) != Some(ObjectKind::Tree)
    {
        return Err(invalid("manifest.json names the wrong tested tree or the tree is missing"));
    }

    let expected = member_paths(&manifest);
    if !files.keys().eq(expected.keys()) {
        return Err(invalid("the submission tree contains extra or missing member paths"));
    }
    let mut ids = BTreeSet::new();
    let mut total = manifest_size;
    for (path, member) in &expected {
        let id = &files[path];
        let size = bounded_header(git, id, ObjectKind::Blob, MEMBER_LIMIT as u64, path).await?;
        if size != member.bytes || !ids.insert(id) {
            return Err(invalid(format!("{path}: wrong member size or a repeated Git object ID")));
        }
        total = total.saturating_add(size);
    }
    if total > ARCHIVE_LIMIT {
        return Err(invalid("the manifest and its payload exceed the aggregate size bound"));
    }
    let mut members = BTreeMap::from([("manifest.json".to_owned(), manifest_bytes)]);
    for (path, member) in expected {
        charge(member.bytes)?;
        let bytes = read_member(git, &files[&path], &path, member.bytes).await?;
        if biscuit_hash::sha256_hash_bytes(&bytes) != member.sha256 {
            return Err(invalid(format!("{path}: member bytes do not match the manifest digest")));
        }
        members.insert(path, bytes);
    }
    let selection = payload::validate(&manifest, &members)?;
    Ok(ValidatedSubmission {
        reference: reference.to_owned(), commit: commit.clone(), tree, manifest, members: Arc::new(members), selection,
    })
}

fn member_paths(manifest: &InboxManifest) -> BTreeMap<String, &MemberRef> {
    manifest.collections.iter().map(|item| (collection_path(&item.sha256), item))
        .chain(manifest.attachments.iter().map(|item| (attachment_path(&item.sha256), item))).collect()
}

async fn bounded_header(
    git: &dyn InboxObjects, id: &ObjectId, expected: ObjectKind, limit: u64, path: &str,
) -> Result<u64, EvidenceError> {
    let Some((kind, size)) = git.inbox_header(id).await? else {
        return Err(invalid(format!("{path}: Git object is absent")));
    };
    if kind != expected || size > limit {
        return Err(invalid(format!("{path}: wrong Git object type or exceeds the {limit}-byte bound")));
    }
    Ok(size)
}

async fn read_member(git: &dyn InboxObjects, object: &ObjectId, path: &str, size: u64) -> Result<Vec<u8>, EvidenceError> {
    git.blob(object).await?.filter(|body| body.len() as u64 == size)
        .ok_or_else(|| invalid(format!("{path}: member bytes are absent or changed size")))
}

async fn collect_tree(
    git: &dyn InboxObjects, root: &ObjectId, prefix: &str,
    files: &mut BTreeMap<String, ObjectId>,
    charge: &mut impl FnMut(u64) -> Result<(), EvidenceError>,
) -> Result<(), EvidenceError> {
    let size = bounded_header(git, root, ObjectKind::Tree, CONTROL_DOCUMENT_LIMIT as u64, "submission tree").await?;
    charge(size)?;
    let entries = git.tree(root).await?.ok_or_else(|| invalid("an inbox tree object is missing"))?;
    // The writer always writes `collections/`, which is empty in a
    // selection-only submission; every other subtree has members.
    if entries.len() > MEMBER_COUNT_LIMIT || (entries.is_empty() && !matches!(prefix, "" | "collections/")) {
        return Err(invalid("an inbox tree is empty or exceeds its entry count limit"));
    }
    let mut seen = BTreeSet::new();
    for RawTreeEntry { mode, name, id } in entries {
        let name = std::str::from_utf8(&name).map_err(|_| invalid("a submission path is not UTF-8"))?;
        if !seen.insert(name.to_owned()) {
            return Err(invalid("a submission tree has a repeated entry"));
        }
        let path = format!("{prefix}{name}");
        match (prefix, name, mode) {
            ("", "collections" | "blobs", 0o040000) | ("blobs/", "sha256", 0o040000) => {
                Box::pin(collect_tree(git, &id, &format!("{path}/"), files, charge)).await?;
            }
            ("", "manifest.json", 0o100644) => { files.insert(path, id); }
            ("collections/" | "blobs/sha256/", name, 0o100644) if manifest::lower_hex(name, 64) => {
                files.insert(path, id);
            }
            _ => return Err(invalid("the submission tree contains a forbidden member path or mode")),
        }
        if files.len() > MEMBER_COUNT_LIMIT {
            return Err(invalid("the submission has too many members"));
        }
    }
    Ok(())
}

/// Stage the safe, previously recorded bytes of the bundle in Git objects.
pub async fn prepare(git: &GixObjects, bundle: &PendingBundle) -> Result<ValidatedSubmission, EvidenceError> {
    prepare_with_listings(git, bundle, &PublicListings::default()).await
}

/// Stage a pending bundle with explicit selected listings for hook cells.
/// The supplied bytes must already be public projections because changing
/// cited bytes after recording would change the original observation IDs.
///
/// The submission is version 1 unless a staged record is a version-2 cell
/// record; it is then version 2 with the union of the records' attempt
/// proofs, whose bytes travel as attachments, and those proofs cite each
/// case listing. A version-1 submission has no proof to cite one, so each
/// cell with a supplied case listing names it in its manifest cell.
///
/// # Errors
///
/// As [`prepare_members`]; an `Integrity` error when two records hold
/// different proofs of one observation.
pub async fn prepare_with_listings(
    git: &GixObjects, bundle: &PendingBundle, listings: &PublicListings,
) -> Result<ValidatedSubmission, EvidenceError> {
    let pending = bundle.manifest();
    let mut collections = BTreeMap::from([(pending.collection.clone(), None)]);
    let mut attachments = BTreeMap::new();
    let mut cells = Vec::new();
    let mut attempt_proofs: Option<BTreeMap<_, _>> = None;
    let mut collection_bytes = pending.collection.bytes;
    for target in &pending.targets {
        let listing = listings.selected.get(&target.cell).map(|bytes| MemberRef::of(bytes));
        if let Some((reference, bytes)) = listing.as_ref().zip(listings.selected.get(&target.cell)) {
            attachments.insert(reference.clone(), Some(bytes.as_slice()));
        }
        let record = bundle.record(target)?;
        if record.generation() >= PROOF_GENERATION {
            let proofs = attempt_proofs.get_or_insert_with(BTreeMap::new);
            for (id, proof) in record.attempt_proofs() {
                merge_proof(proofs, id.clone(), proof.clone()).map_err(|_| {
                    EvidenceError::Integrity(format!("two staged records hold different attempt proofs of observation {id}"))
                })?;
            }
        }
        for group in record.command_groups() {
            for observation in group.observations() {
                let bytes = observation.canonical().into_bytes();
                let full = collections.len() >= MEMBER_COUNT_LIMIT;
                if let std::collections::btree_map::Entry::Vacant(entry) = collections.entry(MemberRef::of(&bytes)) {
                    collection_bytes = collection_bytes.saturating_add(bytes.len() as u64);
                    if collection_bytes > ARCHIVE_LIMIT || full {
                        return Err(invalid("the original collections exceed public inbox limits"));
                    }
                    entry.insert(Some(bytes));
                }
            }
        }
        for attachment in record.attachments() {
            if let Some(reference) = attachment.proof() {
                let member = MemberRef { sha256: reference.sha256.clone(), bytes: reference.bytes };
                attachments.entry(member).or_insert(None);
            }
        }
        cells.push(InboxCell { cell: target.cell.clone(), inputs: target.inputs.clone(), expected_listing: listing, case_listing: None });
    }
    if attempt_proofs.is_none() {
        for cell in &mut cells {
            if let Some(bytes) = listings.cases.get(&cell.cell) {
                let reference = MemberRef::of(bytes);
                attachments.insert(reference.clone(), Some(bytes.as_slice()));
                cell.case_listing = Some(reference);
            }
        }
    }
    let environment = cells.first().ok_or_else(|| invalid("a submission must have planned cells"))?.cell.environment.clone();
    cells.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    let manifest = InboxManifest {
        source: pending.source.clone(), environment, cells,
        collections: collections.keys().cloned().collect(), attachments: attachments.keys().cloned().collect(),
        attempt_proofs, selection: None,
    };
    manifest.to_canonical().map_err(|error| error.into_input_error("manifest.json"))?;
    let mut members = BTreeMap::new();
    for (member, supplied) in collections {
        let bytes = match supplied {
            Some(bytes) => bytes,
            None => bundle.member(&member)?,
        };
        members.insert(collection_path(&member.sha256), bytes);
    }
    for (member, supplied) in attachments {
        let bytes = match supplied {
            Some(bytes) => bytes.to_vec(),
            None => bundle.member(&member)?,
        };
        members.insert(attachment_path(&member.sha256), bytes);
    }
    prepare_members(git, &manifest, members).await
}

/// Stage a selection-only submission: `claim` and the `selection` bytes it
/// names, for `source` as tested in `environment`, with no cells or
/// collections. It is a version-1 submission and has its own ID, so results
/// for the same head are submitted separately.
///
/// # Errors
///
/// As [`prepare_members`]: a claim that does not name `source`'s
/// repository, head, and tree, or bytes it does not admit, is refused
/// before any object is written.
pub async fn prepare_selection(
    git: &GixObjects, source: &SourceContext, environment: &str, claim: &SelectionClaim, selection: &[u8],
) -> Result<ValidatedSubmission, EvidenceError> {
    let claim_bytes = claim.to_canonical().map_err(|error| error.into_input_error("selection claim"))?.into_bytes();
    let (claim_ref, selection_ref) = (MemberRef::of(&claim_bytes), MemberRef::of(selection));
    let mut attachments = vec![claim_ref.clone(), selection_ref.clone()];
    attachments.sort();
    let manifest = InboxManifest {
        source: source.clone(), environment: environment.to_owned(), collections: Vec::new(), cells: Vec::new(),
        attachments, attempt_proofs: None, selection: Some(InboxSelection { claim: claim_ref.clone(), selection: selection_ref.clone() }),
    };
    let members = BTreeMap::from([
        (attachment_path(&claim_ref.sha256), claim_bytes),
        (attachment_path(&selection_ref.sha256), selection.to_vec()),
    ]);
    prepare_members(git, &manifest, members).await
}

/// Write the synthetic commit and its trees to the local object database.
/// Payload errors are reported before any transport is called.
pub async fn prepare_members(
    git: &GixObjects, manifest: &InboxManifest, mut members: BTreeMap<String, Vec<u8>>,
) -> Result<ValidatedSubmission, EvidenceError> {
    let canonical = manifest.to_canonical().map_err(|error| error.into_input_error("manifest.json"))?;
    let reference = manifest.reference().map_err(|error| error.into_input_error("manifest.json"))?;
    let expected = member_paths(manifest);
    if !members.keys().eq(expected.keys()) {
        return Err(invalid("the producer's member set differs from its manifest"));
    }
    for (path, member) in expected {
        if MemberRef::of(&members[&path]) != *member {
            return Err(invalid(format!("{path}: staged member does not match its digest and size")));
        }
    }
    payload::validate(manifest, &members)?;
    members.insert("manifest.json".to_owned(), canonical.into_bytes());
    let commit = git.write_inbox_objects(&manifest.source.head, &members)?;
    drop(members);
    validate(git, manifest.source.repository_id, &reference, &commit).await
}

/// Exact ref operations supplied by a Git transport. The implementation
/// fetches the tip's objects before returning a present ID. Ref creation
/// uses an explicit empty expectation for that single full ref.
#[async_trait]
pub trait InboxTransport: Send + Sync {
    async fn tip(&self, reference: &str) -> Result<Option<ObjectId>, EvidenceError>;
    async fn create(&self, reference: &str, commit: &ObjectId) -> Result<(), EvidenceError>;
}

/// What a successful submission result establishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmissionState {
    /// The exact ref names a commit with this submission's tree and
    /// manifest. Nothing durable has read it yet.
    Submitted,
    /// A protected durable read verified the submission's ingestion.
    Stored,
}

impl SubmissionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Submitted => "submitted",
            Self::Stored => "stored",
        }
    }
}

/// A submission's ref, the commit accepted for it, and what is known about
/// it. A failed or uncertain transport is an error instead, and the pending
/// bundle stays for an explicit retry of the same immutable submission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitReceipt {
    pub reference: String,
    pub commit: ObjectId,
    pub state: SubmissionState,
}

/// Submit once using a create-only lease. An existing matching commit or a
/// racing writer that installed the same tree and manifest is success, which
/// is [`SubmissionState::Submitted`]. Any other result keeps the local
/// submission available for replay.
pub async fn submit(
    transport: &dyn InboxTransport, git: &dyn InboxObjects, submission: &ValidatedSubmission,
) -> Result<ObjectId, EvidenceError> {
    let reference = submission.reference();
    let mut current = transport.tip(reference).await?;
    if current.is_none() {
        let created = transport.create(reference, submission.commit()).await;
        current = transport.tip(reference).await?;
        if current.is_none() {
            return Err(created.err().unwrap_or_else(|| EvidenceError::Unavailable("the inbox ref is absent after creation".to_owned())));
        }
    }
    let current = current.expect("ref present");
    let accepted = validate(git, submission.manifest.source.repository_id, reference, &current).await?;
    if accepted.tree != submission.tree || accepted.member("manifest.json") != submission.member("manifest.json") {
        return Err(invalid("the existing inbox ref names a different tree or manifest"));
    }
    Ok(current)
}
