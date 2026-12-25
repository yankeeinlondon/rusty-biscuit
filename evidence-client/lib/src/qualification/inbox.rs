use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;

use crate::canonical::{Json, load_strict};
use crate::contracts::{
    Attachment, Availability, AttemptProof, BlobRef, COLLECTION_SIZE_LIMIT, CellRecord, CellRecordHeader,
    CommandGroup, CommandObservation, Document, ParsedCollection, ReferenceKind, parse_collection,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::inbox::ValidatedSubmission;
use crate::keys::{CellKey, InputDescriptor, RepositoryContext, Scope, branch_digest};
use crate::promotion::Forge;
use crate::provenance::{DiscoveryBudget, VerifiedProvenance};
use crate::recording::CollectionRecords;
use crate::storage::ObjectStore;

use super::{CommandArtifacts, ProofFile, SourceOutage};

pub struct VerifiedInbox {
    pub provenance: VerifiedProvenance,
    pub submission: ValidatedSubmission,
}

/// One inbox ref at the commit it named when listed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InboxRefVersion {
    pub reference: String,
    pub commit: ObjectId,
}

/// A relisting of the eligible inbox refs, without verifying them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboxSnapshot {
    Listed(BTreeSet<InboxRefVersion>),
    /// The listing could not be completed; the reason is prose.
    Unavailable(String),
}

/// One discovery round's result. The default is a complete, empty listing.
#[derive(Default)]
pub struct InboxRound {
    pub verified: Vec<VerifiedInbox>,
    pub diagnostics: Vec<String>,
    pub refused: Vec<(VerifiedProvenance, String)>,
    pub changed: bool,
    /// Every ref the round listed, whatever its verification outcome. The
    /// evaluator compares it with [`InboxReader::snapshot`] before its last
    /// index check.
    pub snapshot: BTreeSet<InboxRefVersion>,
    /// Set when the round could not list or read the inbox in full; a
    /// [`SourceOutage::NotConfigured`] reader consulted no inbox at all.
    pub unavailable: Option<SourceOutage>,
}

/// Discovers and attributes inbox candidates before durable point reads.
#[async_trait]
pub trait InboxReader: Sync {
    async fn discover(&self, budget: &mut DiscoveryBudget) -> InboxRound;

    /// Relists the eligible refs and their commits, so an evaluation can see
    /// an addition, removal, or move after it discovered them. `None` when
    /// the reader cannot relist; its discovered round then stands alone.
    async fn snapshot(&self, budget: &mut DiscoveryBudget) -> Option<InboxSnapshot> {
        let _ = budget;
        None
    }
}

impl VerifiedInbox {
    pub(crate) fn verify_binding(&self, repository: &RepositoryContext) -> Result<(), EvidenceError> {
        let candidate = self.provenance.candidate();
        if self.provenance.repository_id() == repository.repository_id
            && self.submission.manifest().source.repository_id == repository.repository_id
            && candidate.reference == self.submission.reference()
            && &candidate.commit == self.submission.commit()
        {
            Ok(())
        } else {
            Err(EvidenceError::Integrity("inbox payload and provenance name different ref lifetimes".to_owned()))
        }
    }

    /// The storage scope the submission's tested commit has landed in, or
    /// `None` while it has landed nowhere eligible. A tested commit the
    /// canonical `main` reaches is main-scope evidence whatever source ref
    /// the submission names, so a branch submission whose branch and `main`
    /// both hold it needs no merged pull request. Otherwise the source
    /// branch's tip must reach it, or complete merged pull-request facts must
    /// prove a same-repository landed context after the branch advanced or
    /// disappeared (a squash or rebase merge leaves the tested commit off
    /// `main`); both keep the branch scope, from which promotion, with its
    /// own merge and input checks, is the route onto `main`.
    ///
    /// # Errors
    ///
    /// `Unavailable` when the ancestry that decides the scope cannot be
    /// read: the scope is never narrowed on an outage, since what is stored
    /// under a branch is never read by `main`.
    pub async fn landed_scope(
        &self, repository: &RepositoryContext, forge: &dyn Forge, git: &dyn GitObjects,
    ) -> Result<Option<Scope>, EvidenceError> {
        self.verify_binding(repository)?;
        let source = &self.submission.manifest().source;
        match on_main(forge, git, &source.head).await? {
            Some(true) => return Ok(Some(Scope::Main)),
            Some(false) => {}
            None => return Err(EvidenceError::Unavailable("the canonical main ancestry is unavailable".to_owned())),
        }
        let branch = source.reference.strip_prefix("refs/heads/").expect("validated source ref");
        if branch == "main" {
            return Ok(None);
        }
        let scope = Scope::Branch { digest: branch_digest(repository.repository_id, branch) };
        let reachable = if let Some(tip) = forge.branch_head(branch).await? {
            git.is_ancestor(&source.head, &tip).await?
        } else {
            Some(false)
        };
        if reachable == Some(true) {
            return Ok(Some(scope));
        }
        if merged_context(forge, git, repository, &source.reference, &source.head, None).await? {
            return Ok(Some(scope));
        }
        if reachable.is_none() {
            return Err(EvidenceError::Unavailable("the tested branch ancestry is unavailable".to_owned()));
        }
        Ok(None)
    }

    /// Whether a reader of `wanted` may use the open submission now: when
    /// it has landed in a wanted scope, when it has landed anywhere and its
    /// own branch is wanted, or, for a `main` reader, when a merged
    /// same-repository pull request whose merge `head` reaches carried its
    /// tested commit.
    pub(super) async fn eligible(
        &self, repository: &RepositoryContext, forge: &dyn Forge, git: &dyn GitObjects, wanted: &[Scope],
        head: &ObjectId,
    ) -> Result<bool, EvidenceError> {
        self.verify_binding(repository)?;
        let source = &self.submission.manifest().source;
        let branch = source.reference.strip_prefix("refs/heads/").expect("validated source ref");
        let own = (branch != "main").then(|| Scope::Branch { digest: branch_digest(repository.repository_id, branch) });
        if own.as_ref().is_some_and(|own| wanted.contains(own)) {
            return Ok(self.landed_scope(repository, forge, git).await?.is_some());
        }
        if !wanted.contains(&Scope::Main) {
            return Ok(false);
        }
        match on_main(forge, git, &source.head).await? {
            Some(true) => return Ok(true),
            Some(false) => {}
            None => return Err(EvidenceError::Unavailable("the canonical main ancestry is unavailable".to_owned())),
        }
        if own.is_some() && wanted == [Scope::Main] {
            return merged_context(forge, git, repository, &source.reference, &source.head, Some(head)).await;
        }
        Ok(false)
    }
}

/// Whether the canonical `main` reaches `tested`; `Some(false)` when there
/// is no `main` branch, `None` when the ancestry cannot be read.
async fn on_main(forge: &dyn Forge, git: &dyn GitObjects, tested: &ObjectId) -> Result<Option<bool>, EvidenceError> {
    match forge.branch_head("main").await? {
        Some(tip) => git.is_ancestor(tested, &tip).await,
        None => Ok(Some(false)),
    }
}

async fn merged_context(
    forge: &dyn Forge, git: &dyn GitObjects, repository: &RepositoryContext, reference: &str,
    tested: &ObjectId, through: Option<&ObjectId>,
) -> Result<bool, EvidenceError> {
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    for _ in 0..crate::promotion::PULL_REQUEST_PAGE_BOUND {
        let page = forge.merged_pull_requests(cursor.as_deref()).await?;
        for facts in page.pulls {
            if facts.head_repository_id != repository.repository_id || facts.head_ref != reference {
                continue;
            }
            let Some(merge) = facts.merge_commit else { continue };
            if git.is_ancestor(tested, &facts.head_sha).await? != Some(true) {
                continue;
            }
            let head = match through {
                Some(head) => head.clone(),
                None => forge.branch_head("main").await?
                    .ok_or_else(|| EvidenceError::Unavailable("the canonical main branch is unavailable".to_owned()))?,
            };
            if git.is_ancestor(&merge, &head).await? == Some(true) {
                return Ok(true);
            }
        }
        let Some(next) = page.next else { return Ok(false) };
        if !seen.insert(next.clone()) {
            break;
        }
        cursor = Some(next);
    }
    Err(EvidenceError::Unavailable("the merged PR listing is incomplete".to_owned()))
}

pub(super) fn command(bytes: &[u8]) -> Result<Option<CommandObservation>, EvidenceError> {
    let value = load_strict(bytes, COLLECTION_SIZE_LIMIT).map_err(|error| EvidenceError::Integrity(error.to_string()))?;
    if value.as_object().and_then(|value| value.get("kind")).and_then(Json::as_str) == Some("command_observation") {
        let observation = CommandObservation::read(&value, "").map_err(|problems| {
            EvidenceError::Integrity(problems.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
        })?;
        Ok(Some(observation))
    } else {
        Ok(None)
    }
}

/// The submission's command observations of `cell` under the manifest
/// `inputs` it was matched with, grouped by original run, and the status,
/// completion, proof, and proof members of each pass, by observation ID.
pub(super) fn command_candidates(
    submission: &ValidatedSubmission, cell: &CellKey, inputs: &str,
) -> Result<(Vec<CommandGroup>, BTreeMap<String, CommandArtifacts>), EvidenceError> {
    let manifest = submission.manifest();
    let descriptor = InputDescriptor::from_segments(&inputs.split('/').collect::<Vec<_>>());
    let mut runs: BTreeMap<_, Vec<CommandObservation>> = BTreeMap::new();
    let mut artifacts = BTreeMap::new();
    for member in &manifest.collections {
        let bytes = submission.collection(&member.sha256).expect("validated collection is present");
        let Some(observation) = command(bytes)? else { continue };
        let body = observation.body();
        if (&body.package, &body.environment, &body.gate) != (&cell.package, &cell.environment, &cell.gate)
            || matches!(&descriptor, Some(InputDescriptor::Identity(identity)) if identity != &body.gate_input_identity)
        {
            continue;
        }
        if body.outcome == "pass" {
            let member = |digest: &str| submission.attachment(digest).map(<[u8]>::to_vec);
            let proof = manifest.attempt_proofs.as_ref().and_then(|proofs| proofs.get(observation.id())).cloned();
            let supplemental = proof.iter().flat_map(|proof| &proof.coverage.references)
                .filter_map(|reference| member(&reference.sha256).map(|bytes| (reference.name.clone(), bytes)))
                .collect();
            artifacts.insert(observation.id().to_owned(), CommandArtifacts {
                status: member(&body.status.sha256),
                completion: body.completion.as_ref().and_then(|completion| member(&completion.sha256)),
                proof,
                supplemental,
            });
        }
        runs.entry(body.run.clone()).or_default().push(observation);
    }
    let groups = runs.into_values().map(CommandGroup::new).collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.into_input_error("validated inbox command observations"))?;
    Ok((groups, artifacts))
}

pub(super) fn parsed(bytes: &[u8]) -> Result<ParsedCollection, EvidenceError> {
    parse_collection(bytes, COLLECTION_SIZE_LIMIT).map_err(|problems| {
        let problems = problems.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        EvidenceError::Integrity(format!("validated inbox collection could not be reread: {problems}"))
    })
}

pub(super) fn references(observation: &crate::contracts::Observation) -> Vec<(ReferenceKind, String, String)> {
    let mut refs: Vec<_> = observation.reports().into_iter().map(|report| {
        (ReferenceKind::Report, report.path, report.sha256)
    }).collect();
    if let Some(proof) = observation.value().get("proof").and_then(crate::canonical::Json::as_object) {
        for (kind, file) in [
            (ReferenceKind::ExpectedListing, ProofFile::ExpectedListing),
            (ReferenceKind::CompletionRecord, ProofFile::CompletionRecord),
        ] {
            if let Some(digest) = proof.get(file.field()).and_then(crate::canonical::Json::as_str) {
                refs.push((kind, file.name(observation.package(), observation.gate()), digest.to_owned()));
            }
        }
    }
    refs
}

#[async_trait]
impl crate::storage::append::BlobSource for ValidatedSubmission {
    async fn blob(&self, sha256: &str) -> Result<Option<bytes::Bytes>, EvidenceError> {
        Ok(self.attachment(sha256).map(bytes::Bytes::copy_from_slice))
    }
}

/// `record` as a version-2 cell record holding the submission's proofs of
/// its observations and an `attempt-proof-member` attachment per byte each
/// cites; unchanged when it retains no observation with a proof.
fn with_proofs(
    record: CellRecord, proofs: &BTreeMap<String, AttemptProof>, submission: &ValidatedSubmission,
) -> Result<CellRecord, EvidenceError> {
    let held: Vec<(String, AttemptProof)> = record.observation_ids().into_iter()
        .filter_map(|id| proofs.get(id).map(|proof| (id.to_owned(), proof.clone()))).collect();
    if held.is_empty() {
        return Ok(record);
    }
    let mut attachments = record.attachments().to_vec();
    for (id, proof) in &held {
        for reference in &proof.coverage.references {
            let bytes = submission.attachment(&reference.sha256).expect("validated proof member");
            attachments.push(Attachment {
                observation_id: id.clone(), reference_kind: ReferenceKind::AttemptProofMember,
                original_reference: reference.name.clone(), original_digest: reference.sha256.clone(),
                availability: Availability::Available(BlobRef::of(bytes)),
            });
        }
    }
    CellRecord::with_attempt_proofs(
        record.header().clone(), record.groups().to_vec(), record.command_groups().to_vec(), attachments, held,
    ).map_err(|error| error.into_input_error("inbox record"))
}

/// Write the validated original groups and cited bytes to their ordinary
/// durable indexes, with a version-2 submission's attempt proofs in
/// version-2 records. Returns the cells to bind in the ingestion receipt.
pub async fn persist_inbox(
    repository: &RepositoryContext, store: &dyn ObjectStore, scope: &Scope, verified: &VerifiedInbox,
) -> Result<Vec<(CellKey, InputDescriptor)>, EvidenceError> {
    verified.verify_binding(repository)?;
    let submission = &verified.submission;
    let manifest = submission.manifest();
    let mut descriptors: BTreeMap<CellKey, Vec<InputDescriptor>> = BTreeMap::new();
    for cell in &manifest.cells {
        let segments: Vec<_> = cell.inputs.split('/').collect();
        let inputs = InputDescriptor::from_segments(&segments)
            .ok_or_else(|| EvidenceError::Integrity("validated inbox cell has invalid inputs".to_owned()))?;
        descriptors.entry(cell.cell.clone()).or_default().push(inputs);
    }
    let mut records = Vec::new();
    let mut commands = BTreeMap::<CellKey, Vec<CommandObservation>>::new();
    for member in &manifest.collections {
        let bytes = submission.collection(&member.sha256).expect("validated collection exists");
        if let Some(command) = command(bytes)? {
            let body = command.body();
            let cell = CellKey { package: body.package.clone(), gate: body.gate.clone(), environment: body.environment.clone() };
            commands.entry(cell).or_default().push(command);
            continue;
        }
        let parsed = parsed(bytes)?;
        let mut attachments = BTreeMap::new();
        let mut by_cell: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for observation in parsed.observations() {
            let cell = CellKey { package: observation.package().to_owned(), gate: observation.gate().to_owned(),
                environment: manifest.environment.clone() };
            by_cell.entry(cell).or_default().push(observation);
            let cited = references(observation).into_iter().map(|(reference_kind, original_reference, original_digest)| {
                let availability = submission.attachment(&original_digest).map_or(
                    Availability::Unavailable { reason: "the producer did not retain this member".to_owned() }, |bytes| Availability::Available(BlobRef::of(bytes)),
                );
                Attachment { observation_id: observation.id().to_owned(), reference_kind, original_reference, original_digest, availability }
            }).collect();
            attachments.insert(observation.id(), cited);
        }
        let collection = CollectionRecords { context: repository, scope, collection: bytes, parsed: &parsed, attachments: &attachments };
        let (_, contents) = collection.records(&by_cell, &descriptors)?;
        for content in contents {
            records.push(CellRecord::load(&content).map_err(|error| error.into_input_error("inbox record"))?);
        }
    }
    for (cell, observations) in commands {
        for inputs in &descriptors[&cell] {
            let mut runs: BTreeMap<_, Vec<CommandObservation>> = BTreeMap::new();
            let mut attachments = Vec::new();
            for observation in &observations {
                let body = observation.body();
                if matches!(inputs, InputDescriptor::Identity(identity) if identity != &body.gate_input_identity) {
                    continue;
                }
                runs.entry(body.run.clone()).or_default().push(observation.clone());
                let status = [(ReferenceKind::CommandStatus, &body.status)];
                let completion = body.completion.as_ref().map(|artifact| (ReferenceKind::CommandCompletion, artifact));
                for (kind, artifact) in status.into_iter().chain(completion) {
                    let bytes = submission.attachment(&artifact.sha256).expect("validated command attachment");
                    attachments.push(Attachment {
                        observation_id: observation.id().to_owned(), reference_kind: kind,
                        original_reference: artifact.reference.clone(), original_digest: artifact.sha256.clone(),
                        availability: Availability::Available(BlobRef::of(bytes)),
                    });
                }
            }
            if runs.is_empty() {
                continue;
            }
            let groups = runs.into_values().map(CommandGroup::new).collect::<Result<Vec<_>, _>>()?;
            let header = CellRecordHeader {
                repository_id: repository.repository_id, scope: scope.label(),
                cell: cell.clone(), inputs: inputs.segments()?.join("/"),
            };
            records.push(CellRecord::new(header, Vec::new(), groups, attachments)?);
        }
    }
    if let Some(proofs) = &manifest.attempt_proofs {
        records = records.into_iter().map(|record| with_proofs(record, proofs, submission)).collect::<Result<_, _>>()?;
    }
    let mut durable = Vec::new();
    let keys = crate::keys::Keys::new(repository);
    for record in &records {
        let header = record.header();
        let segments: Vec<_> = header.inputs.split('/').collect();
        let inputs = InputDescriptor::from_segments(&segments).expect("record descriptor");
        crate::storage::append::append_record(store, &keys, scope, &inputs, record, submission).await?;
        if !durable.contains(&(header.cell.clone(), inputs.clone())) {
            durable.push((header.cell.clone(), inputs));
        }
    }
    if durable.len() != manifest.cells.len() {
        return Err(EvidenceError::Integrity("some validated inbox cells have no durable observation".to_owned()));
    }
    // The append receipt proves the write occurred. Acknowledgment needs
    // the groups and proof to remain discoverable through the current indexes.
    for record in &records {
        let header = record.header();
        let inputs = InputDescriptor::from_segments(&header.inputs.split('/').collect::<Vec<_>>())
            .expect("record descriptor");
        let stored = crate::recording::read_record(store, &keys, scope, &header.cell, &inputs).await?
            .ok_or_else(|| EvidenceError::Missing(format!("inbox cell {}", header.cell.package)))?;
        if !record.observation_ids().is_subset(&stored.observation_ids())
            || record.attachments().iter().any(|attachment| {
                attachment.proof().is_some() && !stored.attachments().contains(attachment)
            })
            || record.attempt_proofs().iter().any(|(id, proof)| stored.attempt_proof(id) != Some(proof))
        {
            return Err(EvidenceError::Integrity("inbox observations or proof disappeared after append".to_owned()));
        }
    }
    // Hook listings, selected and (in version 1) case listings, are bound by
    // the manifest rather than the original observation ID. Preserve their
    // exact bytes before closing the source.
    for listing in manifest.cells.iter().flat_map(|cell| cell.expected_listing.iter().chain(&cell.case_listing))
        .map(|member| &member.sha256).collect::<BTreeSet<_>>()
    {
        let key = keys.blob(listing)?;
        let bytes = submission.attachment(listing).expect("validated selected listing");
        crate::retention::scan::put_content_named(
            store, &key, bytes::Bytes::copy_from_slice(bytes), crate::contracts::MEMBER_LIMIT,
        ).await?;
    }
    for member in &manifest.attachments {
        let key = keys.blob(&member.sha256)?;
        let body = store.get(&key, member.bytes).await?
            .ok_or_else(|| EvidenceError::Missing(key.0.clone()))?;
        let bytes = body.bytes().await?;
        if submission.attachment(&member.sha256) != Some(bytes.as_ref()) {
            return Err(EvidenceError::Integrity(key.0));
        }
    }
    Ok(durable)
}
