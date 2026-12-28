//! `import-notes`: the one-way, resumable import of the per-environment
//! Git-note evidence into main records, journaled in a `migration_journal`.
//!
//! A run plans every note it has not already written, then performs the
//! planned writes one at a time, saving the journal (by entity tag) after
//! each. A note whose records name a write is never read again, so a
//! version-2 receipt is adapted exactly once and a resumed run repeats no
//! effect. A private content-addressed recovery copy lets a fresh runner
//! resume without the original staging directory. See `evidence-client/docs/cutover.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bytes::Bytes;

use crate::canonical::{Json, load_strict};
use crate::contracts::{
    Attachment, CellIndex, COMMAND_COLLECTION_SIZE_LIMIT, CONTROL_DOCUMENT_LIMIT, COLLECTION_SIZE_LIMIT, Document, JournalRecord,
    JournalWrite, MEMBER_LIMIT, MigrationJournal, NoteRef, Observation, ParsedCollection, PendingEntry,
    RECORD_SIZE_LIMIT, ReportReader, WriteAcknowledgment, adapt_receipt_retaining, parse_collection, parse_note_collection, parse_receipt, TestFilter,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope};
use crate::pending::{BundleStatus, PendingManifest, PendingStore, SourceContext, TargetState};
use crate::qualification::Plan;
use crate::recording::{CollectionRecords, bundle_manifest};
use crate::retention::scan::put_content_named;
use crate::storage::{ETag, ObjectKey, ObjectStore, PutOutcome};

use super::notes::{NoteSource, Revisions, environment_refs, notes_of};
use super::originals::{ArtifactReader, Originals, Retrieved};
use super::Authority;

/// What to import against: the pinned plan at main's tip, whose package
/// closures decide each record's gate-input key.
#[derive(Debug, Clone)]
pub struct ImportRequest {
    pub context: RepositoryContext,
    pub plan: Plan,
    /// SHA-256 of the plan's bytes, as journaled.
    pub plan_sha256: String,
    /// Main's tip: only notes on its history are imported.
    pub main_tip: ObjectId,
}

/// Where the notes and their original bytes are read.
pub struct ImportSources<'a> {
    pub git: &'a dyn GitObjects,
    pub revisions: &'a dyn Revisions,
    pub reports: &'a dyn ReportReader,
    pub artifacts: &'a dyn ArtifactReader,
    /// This host's own pending bundles, which are journaled and left for
    /// activation to replay; the import never publishes them.
    pub pending: Option<&'a PendingStore>,
}

/// Whether the run writes.
pub enum ImportMode<'a> {
    /// The pre-cutover inventory: everything is planned and nothing is
    /// written, locally or to `store`, which (when given) supplies the
    /// journal a real run would resume.
    DryRun { store: Option<&'a dyn ObjectStore> },
    /// Plan, stage each bundle in `staging`, and write.
    Import {
        store: &'a dyn ObjectStore,
        staging: &'a PendingStore,
        authority: Authority,
        inventory: Option<&'a MigrationJournal>,
    },
}

#[derive(Debug, Clone)]
pub struct ImportOutcome {
    /// The journal as saved (or, for a dry run, as it would be saved
    /// before any write).
    pub journal: MigrationJournal,
    /// Writes this run completed.
    pub completed: usize,
    pub dry_run: bool,
}

const MAIN_REFERENCE: &str = "refs/heads/main";

/// Imports every environment note on main's history.
///
/// # Errors
///
/// `InvalidInput` when the main tip is not a commit here; `Unavailable`
/// when the authority is already `r2` (an import after activation could
/// hide newer evidence), when the journal changed under this run (another
/// import is running), or for any read or write failure. A write failure
/// leaves the journal saved up to the last completed write, and a rerun
/// resumes from it.
pub async fn import_notes(
    request: &ImportRequest,
    sources: &ImportSources<'_>,
    mode: ImportMode<'_>,
) -> Result<ImportOutcome, EvidenceError> {
    let keys = Keys::new(&request.context);
    let store = match &mode {
        ImportMode::DryRun { store } => *store,
        ImportMode::Import { store, .. } => Some(*store),
    };
    if matches!(&mode, ImportMode::Import { authority: Authority::R2, .. }) {
            return Err(EvidenceError::Unavailable(
                "import-notes refused: the evidence authority is already r2, and notes are imported only before activation"
                    .to_owned(),
            ));
    }
    if sources.git.commit_tree(&request.main_tip).await?.is_none() {
        return Err(EvidenceError::InvalidInput(format!("main's tip {} is not a commit in this repository", request.main_tip.0)));
    }
    let mut checkpoint = Checkpoint::load(store, keys.migration_journal()?).await?;
    let previous = checkpoint.journal.clone();
    let refs = environment_refs(sources.revisions).await?;

    let staging = match &mode {
        ImportMode::Import { staging, .. } => Some(*staging),
        ImportMode::DryRun { .. } => None,
    };
    let planner = Planner { request, sources, keys: &keys, staging, ancestry: HashMap::new(), identities: HashMap::new() };
    let mut journal = planner.plan(previous.as_ref(), &refs).await?;
    journal.pending = pending_entries(sources.pending)?;
    settle(&mut journal);

    let ImportMode::Import { store, staging, inventory, .. } = mode else {
        return Ok(ImportOutcome { journal, completed: 0, dry_run: true });
    };
    if let Some(inventory) = inventory {
        fn write_inputs(write: &JournalWrite) -> (&str, &str, &[String]) {
            (&write.id, &write.kind, &write.targets)
        }
        if inventory.main_tip != journal.main_tip
            || inventory.plan_sha256 != journal.plan_sha256
            || inventory.refs != journal.refs
            || inventory.records != journal.records
            || inventory.writes.iter().map(write_inputs).ne(journal.writes.iter().map(write_inputs))
        {
            return Err(EvidenceError::InvalidInput(
                "migration inventory no longer matches the head, plan, note refs, or proof bytes".to_owned(),
            ));
        }
    }
    for write in journal.writes.iter().filter(|write| {
        write.kind == "bundle" && previous.as_ref().is_none_or(|prior| prior.write(&write.id).is_none())
    }) {
        let bundle = staging.bundle(&write.id)?.ok_or_else(|| {
            EvidenceError::Integrity(format!("new import bundle {} is absent from staging", write.id))
        })?;
        let manifest = bundle.manifest();
        for member in &manifest.members {
            let key = keys.blob(&member.sha256)?;
            put_content_named(store, &key, Bytes::from(bundle.member(member)?), MEMBER_LIMIT).await?;
        }
        let bytes = manifest.to_canonical().map_err(|error| error.into_input_error("migration bundle"))?;
        put_content_named(store, &keys.blob(&write.id)?, Bytes::from(bytes), CONTROL_DOCUMENT_LIMIT).await?;
    }
    checkpoint.save(store, &journal).await?;
    let mut completed = 0;
    let pending: Vec<String> =
        journal.writes.iter().filter(|write| write.state != "complete").map(|write| write.id.clone()).collect();
    for id in pending {
        let result = perform(&request.context, &keys, store, staging, sources.git, &journal, &id).await;
        match result {
            Ok(acknowledged) => {
                let write = journal.writes.iter_mut().find(|write| write.id == id).expect("a planned write");
                write.acknowledged = acknowledged;
                write.state = "complete".to_owned();
                completed += 1;
                settle(&mut journal);
                checkpoint.save(store, &journal).await?;
            }
            Err((acknowledged, error)) => {
                let write = journal.writes.iter_mut().find(|write| write.id == id).expect("a planned write");
                write.acknowledged = acknowledged;
                if write.acknowledged.len() == write.targets.len() {
                    write.state = "complete".to_owned();
                }
                settle(&mut journal);
                // The failure is what the caller must see; a journal that
                // cannot be saved now is resumed from its last save.
                let _ = checkpoint.save(store, &journal).await;
                return Err(error);
            }
        }
    }
    Ok(ImportOutcome { journal, completed, dry_run: false })
}

/// `reconciled` once every write is complete; records sorted.
fn settle(journal: &mut MigrationJournal) {
    journal.records.sort_by(|left, right| {
        (&left.reference, &left.commit, &left.id).cmp(&(&right.reference, &right.commit, &right.id))
    });
    journal.writes.sort_by(|left, right| left.id.cmp(&right.id));
    let done = journal.writes.iter().all(|write| write.state == "complete");
    journal.state = if done { "reconciled" } else { "in-progress" }.to_owned();
}

fn pending_entries(pending: Option<&PendingStore>) -> Result<Vec<PendingEntry>, EvidenceError> {
    let Some(pending) = pending else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::new();
    for (bundle, acknowledgments) in pending.bundles_with_acknowledgments()? {
        let manifest = bundle.manifest();
        entries.push(PendingEntry {
            bundle: bundle.id().to_owned(),
            scope: manifest.scope.clone(),
            head: manifest.source.head.0.clone(),
            targets: manifest.targets.len() as u64,
            acknowledged: acknowledgments.acknowledged.len() as u64,
        });
    }
    Ok(entries)
}

// --- the journal object ------------------------------------------------------

struct Checkpoint {
    key: ObjectKey,
    etag: Option<ETag>,
    saved: Option<String>,
    journal: Option<MigrationJournal>,
}

impl Checkpoint {
    async fn load(store: Option<&dyn ObjectStore>, key: ObjectKey) -> Result<Self, EvidenceError> {
        let mut checkpoint = Self { key, etag: None, saved: None, journal: None };
        let Some(store) = store else {
            return Ok(checkpoint);
        };
        let Some(body) = store.get(&checkpoint.key, MigrationJournal::MAX_BYTES as u64).await? else {
            return Ok(checkpoint);
        };
        let etag = body.meta.etag.clone();
        let bytes = body.bytes().await?;
        let journal = MigrationJournal::load(&bytes).map_err(|error| error.into_stored_error(&checkpoint.key.0))?;
        checkpoint.etag = Some(etag);
        checkpoint.saved = Some(String::from_utf8_lossy(&bytes).into_owned());
        checkpoint.journal = Some(journal);
        Ok(checkpoint)
    }

    /// Writes `journal` when it differs from the last saved text: created
    /// once, then replaced only by the entity tag this run last saw.
    async fn save(&mut self, store: &dyn ObjectStore, journal: &MigrationJournal) -> Result<(), EvidenceError> {
        let text = journal.to_canonical().map_err(|error| error.into_input_error("the migration journal"))?;
        if self.saved.as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        let body = Bytes::from(text.clone());
        let outcome = match &self.etag {
            None => store.put_create(&self.key, body).await?,
            Some(etag) => store.put_match(&self.key, etag, body).await?,
        };
        match outcome {
            PutOutcome::Written(etag) => {
                self.etag = Some(etag);
                self.saved = Some(text);
                Ok(())
            }
            PutOutcome::ConditionFailed => Err(EvidenceError::Unavailable(format!(
                "{} changed while this import ran: another import is running, and nothing more was written",
                self.key.0
            ))),
        }
    }
}

// --- performing one write ----------------------------------------------------

type Partial = (Vec<WriteAcknowledgment>, EvidenceError);

async fn recovery_member(
    keys: &Keys, store: &dyn ObjectStore, digest: &str, limit: u64,
) -> Result<Option<Vec<u8>>, EvidenceError> {
    let key = keys.blob(digest)?;
    let Some(body) = store.get(&key, limit).await? else { return Ok(None) };
    let bytes = body.bytes().await?;
    if biscuit_hash::sha256_hash_bytes(&bytes) != digest {
        return Err(EvidenceError::Integrity(format!("{}: recovery digest differs", key.0)));
    }
    Ok(Some(bytes))
}

async fn restore_bundle(
    keys: &Keys, store: &dyn ObjectStore, staging: &PendingStore, id: &str,
) -> Result<Option<crate::pending::PendingBundle>, EvidenceError> {
    let Some(bytes) = recovery_member(keys, store, id, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(None);
    };
    let manifest = PendingManifest::load(&bytes).map_err(|error| error.into_stored_error(id))?;
    let mut members = Vec::with_capacity(manifest.members.len());
    for member in &manifest.members {
        let bytes = recovery_member(keys, store, &member.sha256, MEMBER_LIMIT as u64).await?.ok_or_else(|| {
            EvidenceError::Unavailable(format!("bundle {id}: recovery member {} is missing", member.sha256))
        })?;
        members.push(bytes);
    }
    staging.stage(manifest, &members).map(Some)
}

async fn perform(
    context: &RepositoryContext,
    keys: &Keys,
    store: &dyn ObjectStore,
    staging: &PendingStore,
    git: &dyn GitObjects,
    journal: &MigrationJournal,
    id: &str,
) -> Result<Vec<WriteAcknowledgment>, Partial> {
    let write = journal.write(id).expect("a planned write");
    let carried: Vec<&JournalRecord> =
        journal.records.iter().filter(|record| record.write.as_deref() == Some(id)).collect();
    if write.kind == "legacy" {
        return legacy(store, git, write, &carried).await.map_err(|error| (Vec::new(), error));
    }
    let loaded = match staging.bundle_with_acknowledgments(id) {
        Ok(None) => match restore_bundle(keys, store, staging, id).await {
            Ok(Some(bundle)) => bundle.acknowledgments().map(|acknowledgments| Some((bundle, acknowledgments))),
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        },
        result => result,
    }.map_err(|error| (write.acknowledged.clone(), error))?;
    let Some((bundle, acknowledgments)) = loaded else {
        // Bundles leave the staging directory only once every target is
        // acknowledged; what is left to prove is that the bucket holds them.
        return published(keys, store, write, &carried).await.map_err(|error| (write.acknowledged.clone(), error));
    };
    let mut acknowledged: BTreeMap<String, WriteAcknowledgment> = acknowledgments
        .acknowledged
        .into_iter()
        .map(|known| (known.index.clone(), WriteAcknowledgment { index: known.index, revision: known.revision, etag: known.etag }))
        .collect();
    let result = crate::pending::publish(context, store, &bundle).await;
    let collected = |acknowledged: &BTreeMap<String, WriteAcknowledgment>| acknowledged.values().cloned().collect::<Vec<_>>();
    let result = match result {
        Ok(result) => result,
        Err(error) => return Err((collected(&acknowledged), error)),
    };
    let mut failure = None;
    for target in result.targets {
        match target.state {
            TargetState::Appended(receipt) => {
                acknowledged.insert(
                    receipt.index.0.clone(),
                    WriteAcknowledgment { index: receipt.index.0, revision: receipt.revision.0, etag: receipt.etag.0 },
                );
            }
            TargetState::AlreadyAcknowledged => {}
            TargetState::Failed(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    match (result.status, failure) {
        (BundleStatus::Published, None) => Ok(collected(&acknowledged)),
        (BundleStatus::Busy, _) => Err((
            collected(&acknowledged),
            EvidenceError::Unavailable(format!("bundle {id} is being published by another process")),
        )),
        (_, Some(error)) => Err((collected(&acknowledged), error)),
        (BundleStatus::Retained, None) => {
            Err((collected(&acknowledged), EvidenceError::Unavailable(format!("bundle {id} was retained"))))
        }
    }
}

/// The acknowledgments of a bundle no longer staged, read back from the
/// bucket: every target index must name a record that holds each
/// observation the write carries.
async fn published(
    keys: &Keys,
    store: &dyn ObjectStore,
    write: &JournalWrite,
    carried: &[&JournalRecord],
) -> Result<Vec<WriteAcknowledgment>, EvidenceError> {
    let gone = || {
        EvidenceError::Unavailable(format!(
            "bundle {} is no longer staged and the bucket does not hold all of it; rerun the import with the evidence directory that staged it",
            write.id
        ))
    };
    let mut held = BTreeSet::new();
    let mut acknowledged = Vec::new();
    for target in &write.targets {
        let index_key = ObjectKey(target.clone());
        let coordinates = keys.parse_index(&index_key).ok_or_else(gone)?;
        let Some(body) = store.get(&index_key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Err(gone());
        };
        let etag = body.meta.etag.clone();
        let index = CellIndex::load(&body.bytes().await?).map_err(|error| error.into_stored_error(target))?;
        let revision = index.revision_key(keys, &coordinates.scope, &coordinates.cell, &coordinates.inputs, &index_key)?;
        let Some(body) = store.get(&revision, RECORD_SIZE_LIMIT as u64).await? else {
            return Err(gone());
        };
        let content = body.bytes().await?;
        let record = index.verify_record(&content, keys.repository_id, &coordinates.scope, &coordinates.cell, &coordinates.inputs)
            .map_err(|error| error.into_stored_error(&revision.0))?;
        for group in record.groups() {
            held.extend(group.observations().iter().map(|observation| observation.id().to_owned()));
        }
        acknowledged.push(WriteAcknowledgment { index: target.clone(), revision: revision.0, etag: etag.0 });
    }
    if carried.iter().any(|record| !held.contains(&record.id)) {
        return Err(gone());
    }
    Ok(acknowledged)
}

/// Writes a version-1 receipt's unchanged bytes create-only; an identical
/// object already there is the same write.
async fn legacy(
    store: &dyn ObjectStore,
    git: &dyn GitObjects,
    write: &JournalWrite,
    carried: &[&JournalRecord],
) -> Result<Vec<WriteAcknowledgment>, EvidenceError> {
    let record = carried.first().expect("a legacy write carries its receipt");
    let Some(bytes) = git.blob(&ObjectId(record.note.clone())).await? else {
        return Err(EvidenceError::Unavailable(format!("note blob {} is no longer in this repository", record.note)));
    };
    let key = ObjectKey(write.id.clone());
    let sha256 = biscuit_hash::sha256_hash_bytes(&bytes);
    let etag = match store.put_create(&key, Bytes::from(bytes.clone())).await? {
        PutOutcome::Written(etag) => etag,
        PutOutcome::ConditionFailed => {
            let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
                return Err(EvidenceError::Unavailable(format!("{} vanished after a create-only write was refused", key.0)));
            };
            let etag = body.meta.etag.clone();
            if body.bytes().await? != bytes {
                return Err(EvidenceError::Integrity(format!("{} holds another version-1 receipt", key.0)));
            }
            etag
        }
    };
    Ok(vec![WriteAcknowledgment { index: write.id.clone(), revision: sha256, etag: etag.0 }])
}

// --- planning ----------------------------------------------------------------

/// `(environment, package, gate, test filter)`: the results that order one
/// another.
type Lane = (String, String, String, Option<TestFilter>);

/// One observation the selection orders.
struct Node {
    id: String,
    commit: ObjectId,
    lane: Lane,
    pass: bool,
    prior_disposition: Option<String>,
    /// The planned document holding it; `None` for one already journaled.
    doc: Option<usize>,
    retry_of: Option<String>,
}

/// One readable note to plan.
struct Doc {
    source: NoteSource,
    generation: &'static str,
    collection: Vec<u8>,
    parsed: ParsedCollection,
}

/// What a note turned out to be.
enum Read {
    Collection(Doc),
    Legacy { source: NoteSource, tree: ObjectId },
    /// A whole-note record.
    Settled(JournalRecord),
}

struct Planner<'a> {
    request: &'a ImportRequest,
    sources: &'a ImportSources<'a>,
    keys: &'a Keys,
    staging: Option<&'a PendingStore>,
    ancestry: HashMap<(ObjectId, ObjectId), bool>,
    identities: HashMap<(ObjectId, String, String), Option<String>>,
}

fn short(text: &str, length: usize) -> &str {
    text.get(..length).unwrap_or(text)
}

fn whole(source: &NoteSource, generation: &str, disposition: &str, justification: String) -> JournalRecord {
    JournalRecord {
        id: source.note.0.clone(),
        reference: source.reference.clone(),
        commit: source.commit.0.clone(),
        note: source.note.0.clone(),
        environment: source.environment.clone(),
        generation: generation.to_owned(),
        disposition: disposition.to_owned(),
        justification,
        package: None,
        gate: None,
        test_filter: None,
        outcome: None,
        write: None,
    }
}

fn observed(doc: &Doc, observation: &Observation, disposition: &str, justification: String) -> JournalRecord {
    JournalRecord {
        id: observation.id().to_owned(),
        package: Some(observation.package().to_owned()),
        gate: Some(observation.gate().to_owned()),
        test_filter: observation.test_filter(),
        outcome: Some(observation.outcome().to_owned()),
        ..whole(&doc.source, doc.generation, disposition, justification)
    }
}

fn joined(problems: &[crate::canonical::Problem]) -> String {
    problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
}

impl Planner<'_> {
    /// The journal after planning every note not already written, with
    /// earlier runs' written notes carried unchanged.
    async fn plan(mut self, previous: Option<&MigrationJournal>, refs: &[NoteRef]) -> Result<MigrationJournal, EvidenceError> {
        let frozen_sources: BTreeSet<(String, String, String)> = previous
            .map(|journal| {
                journal
                    .records
                    .iter()
                    .filter(|record| record.write.is_some())
                    .map(|record| (record.reference.clone(), record.commit.clone(), record.note.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let source_key = |record: &JournalRecord| (record.reference.clone(), record.commit.clone(), record.note.clone());
        let mut records: Vec<JournalRecord> = previous
            .map(|journal| journal.records.iter().filter(|record| frozen_sources.contains(&source_key(record))).cloned().collect())
            .unwrap_or_default();
        let mut writes: Vec<JournalWrite> = previous.map(|journal| journal.writes.clone()).unwrap_or_default();

        let mut nodes: Vec<Node> = Vec::new();
        let mut seen_ids: BTreeMap<String, String> = BTreeMap::new();
        let mut seen_notes: BTreeMap<(String, ObjectId, ObjectId), String> = BTreeMap::new();
        for record in &records {
            seen_notes.entry((record.environment.clone(), ObjectId(record.commit.clone()), ObjectId(record.note.clone())))
                .or_insert_with(|| record.reference.clone());
            // A duplicate names an observation another note holds; that
            // note, written or not, is what orders it.
            if record.disposition == "duplicate" {
                continue;
            }
            seen_ids.entry(record.id.clone()).or_insert_with(|| format!("the {} note on {}", record.reference, short(&record.commit, 9)));
            if let (Some(package), Some(gate), Some(outcome)) = (&record.package, &record.gate, &record.outcome) {
                nodes.push(Node {
                    id: record.id.clone(),
                    commit: ObjectId(record.commit.clone()),
                    lane: (record.environment.clone(), package.clone(), gate.clone(), record.test_filter.clone()),
                    pass: outcome == "pass",
                    prior_disposition: Some(record.disposition.clone()),
                    doc: None,
                    retry_of: None,
                });
            }
        }

        let mut docs: Vec<Doc> = Vec::new();
        let mut legacies: Vec<(NoteSource, ObjectId)> = Vec::new();
        for reference in refs {
            for source in notes_of(self.sources.git, reference).await? {
                if frozen_sources.contains(&(source.reference.clone(), source.commit.0.clone(), source.note.0.clone())) {
                    continue;
                }
                let note_key = (source.environment.clone(), source.commit.clone(), source.note.clone());
                if let Some(first) = seen_notes.get(&note_key) {
                    let generation = self.generation(&source).await?;
                    records.push(whole(
                        &source,
                        generation,
                        "duplicate",
                        format!("the same note is on {first}, which is imported once"),
                    ));
                    continue;
                }
                seen_notes.insert(note_key, source.reference.clone());
                match self.read(source).await? {
                    Read::Settled(record) => records.push(record),
                    Read::Legacy { source, tree } => legacies.push((source, tree)),
                    Read::Collection(doc) => docs.push(doc),
                }
            }
        }

        for (position, doc) in docs.iter().enumerate() {
            if doc.parsed.observations().is_empty() {
                records.push(whole(&doc.source, doc.generation, "rejected", "empty: the note holds no test observation".to_owned()));
                continue;
            }
            for observation in doc.parsed.observations() {
                let place = format!("the {} note on {}", doc.source.reference, short(&doc.source.commit.0, 9));
                if let Some(first) = seen_ids.get(observation.id()) {
                    records.push(observed(doc, observation, "duplicate", format!("the same observation is in {first}, which is imported once")));
                    continue;
                }
                seen_ids.insert(observation.id().to_owned(), place);
                nodes.push(Node {
                    id: observation.id().to_owned(),
                    commit: doc.source.commit.clone(),
                    lane: (
                        doc.source.environment.clone(),
                        observation.package().to_owned(),
                        observation.gate().to_owned(),
                        observation.test_filter(),
                    ),
                    pass: observation.outcome() == "pass",
                    prior_disposition: None,
                    doc: Some(position),
                    retry_of: observation.retry_of().map(str::to_owned),
                });
            }
        }

        let roles = self.select(&nodes, &docs).await?;
        for (position, doc) in docs.iter().enumerate() {
            self.plan_doc(doc, position, &nodes, &roles, &mut records, &mut writes).await?;
        }

        let mut claimed: BTreeSet<String> =
            writes.iter().filter(|write| write.kind == "legacy").map(|write| write.id.clone()).collect();
        let mut holders: BTreeMap<String, String> = records
            .iter()
            .filter(|record| record.generation == "legacy-receipt")
            .filter_map(|record| Some((record.write.clone()?, format!("commit {}", short(&record.commit, 9)))))
            .collect();
        for (source, tree) in legacies {
            let key = self.keys.legacy(&source.environment, &tree)?.0;
            if claimed.contains(&key) {
                let holder = holders.get(&key).cloned().unwrap_or_else(|| "an earlier import".to_owned());
                records.push(whole(
                    &source,
                    "legacy-receipt",
                    "superseded-not-imported",
                    format!("{key} already holds the version-1 receipt of {holder}; one exact-tree receipt per environment and tree"),
                ));
                continue;
            }
            claimed.insert(key.clone());
            holders.insert(key.clone(), format!("commit {}", short(&source.commit.0, 9)));
            writes.push(JournalWrite {
                id: key.clone(),
                kind: "legacy".to_owned(),
                state: "pending".to_owned(),
                targets: vec![key.clone()],
                acknowledged: Vec::new(),
            });
            records.push(JournalRecord {
                write: Some(key),
                ..whole(
                    &source,
                    "legacy-receipt",
                    "imported",
                    "a version-1 receipt, imported unchanged as pass-only, whole-environment, exact-tree evidence".to_owned(),
                )
            });
        }

        Ok(MigrationJournal {
            state: "in-progress".to_owned(),
            main_tip: self.request.main_tip.0.clone(),
            plan_sha256: self.request.plan_sha256.clone(),
            refs: refs.to_vec(),
            records,
            writes,
            pending: Vec::new(),
        })
    }

    async fn generation(&self, source: &NoteSource) -> Result<&'static str, EvidenceError> {
        let bytes = self.sources.git.blob(&source.note).await?.unwrap_or_default();
        let version = load_strict(&bytes, MEMBER_LIMIT)
            .ok()
            .and_then(|value| value.as_object()?.get("schema_version")?.as_u64());
        Ok(match version {
            Some(1) => "legacy-receipt",
            Some(2) => "receipt",
            Some(3 | 4) => "collection",
            _ => "unreadable",
        })
    }

    /// Reads one note, refusing any that is not on main's history or not
    /// what its ref and commit say.
    async fn read(&mut self, source: NoteSource) -> Result<Read, EvidenceError> {
        let git = self.sources.git;
        let commit9 = short(&source.commit.0, 9).to_owned();
        let tip9 = short(&self.request.main_tip.0, 9).to_owned();
        match git.is_ancestor(&source.commit, &self.request.main_tip).await? {
            Some(true) => {}
            Some(false) => {
                let generation = self.generation(&source).await?;
                return Ok(Read::Settled(whole(
                    &source,
                    generation,
                    "rejected",
                    format!(
                        "not-on-main: {commit9} is not in main's history at {tip9}; pull-request work is not imported, and its CI reruns what it needs"
                    ),
                )));
            }
            None => {
                return Ok(Read::Settled(whole(
                    &source,
                    "unreadable",
                    "rejected",
                    format!("commit-unavailable: {commit9} or its history is not in this repository"),
                )));
            }
        }
        let Some(bytes) = git.blob(&source.note).await? else {
            return Ok(Read::Settled(whole(
                &source,
                "unreadable",
                "rejected",
                format!("note-unavailable: blob {} is not in this repository", source.note.0),
            )));
        };
        let value = match load_strict(&bytes, MEMBER_LIMIT) {
            Ok(value) => value,
            Err(problem) => {
                return Ok(Read::Settled(whole(&source, "unreadable", "rejected", format!("malformed-note: {problem}"))));
            }
        };
        let Some(object) = value.as_object() else {
            return Ok(Read::Settled(whole(&source, "unreadable", "rejected", "malformed-note: not a JSON object".to_owned())));
        };
        let text = |name: &str| object.get(name).and_then(Json::as_str).map(str::to_owned);
        let version = object.get("schema_version").and_then(Json::as_u64);
        let generation = match version {
            Some(1) => "legacy-receipt",
            Some(3 | 4) => "collection",
            _ => "receipt",
        };
        let mismatch = |environment: Option<String>, head: Option<String>| {
            if environment.as_deref() != Some(source.environment.as_str()) {
                Some(format!("environment-mismatch: the note on {commit9} under {} records environment {environment:?}", source.reference))
            } else if head.as_deref() != Some(source.commit.0.as_str()) {
                Some(format!("revision-mismatch: the note on {commit9} records head {head:?}"))
            } else {
                None
            }
        };
        if let Some(reason) = mismatch(text("environment"), text("head")) {
            return Ok(Read::Settled(whole(&source, generation, "rejected", reason)));
        }
        match version {
            Some(1) => {
                let tree = text("tree").map(ObjectId).filter(|tree| tree.to_raw().is_some());
                Ok(match tree {
                    Some(tree) => Read::Legacy { source, tree },
                    None => Read::Settled(whole(
                        &source,
                        generation,
                        "rejected",
                        "malformed-receipt: a version-1 receipt names no full tree ID".to_owned(),
                    )),
                })
            }
            Some(3) => Ok(match parse_collection(&bytes, COLLECTION_SIZE_LIMIT) {
                Ok(parsed) => Read::Collection(Doc { source, generation, collection: bytes, parsed }),
                Err(problems) => Read::Settled(whole(&source, generation, "rejected", joined(&problems))),
            }),
            // The note's command records are Git-note scheduling evidence and
            // are left out: the import journals test observations, and a
            // journaled bundle holds the collection a version-3 note would.
            Some(4) => {
                let parsed = parse_note_collection(&bytes, COMMAND_COLLECTION_SIZE_LIMIT).and_then(|(note, _commands)| {
                    let collection = note.canonical().as_bytes().to_vec();
                    parse_collection(&collection, COLLECTION_SIZE_LIMIT).map(|parsed| (collection, parsed))
                });
                Ok(match parsed {
                    Ok((collection, parsed)) => Read::Collection(Doc { source, generation, collection, parsed }),
                    Err(problems) => Read::Settled(whole(&source, generation, "rejected", joined(&problems))),
                })
            }
            _ => {
                let receipt = match parse_receipt(&bytes, MEMBER_LIMIT) {
                    Ok(receipt) => receipt,
                    Err(problems) => return Ok(Read::Settled(whole(&source, generation, "rejected", joined(&problems)))),
                };
                // A cell whose report is gone is adapted too, citing a digest
                // no bytes match: its retrieval below journals it
                // `unavailable`, kept for its history and never a pass.
                let adapted = match adapt_receipt_retaining(&receipt, self.sources.reports) {
                    Ok(adapted) => adapted,
                    Err(problems) => {
                        return Ok(Read::Settled(whole(
                            &source,
                            generation,
                            "rejected",
                            format!("the receipt cannot be adapted to a collection: {}", joined(&problems)),
                        )));
                    }
                };
                let collection = adapted.canonical.into_bytes();
                Ok(match parse_collection(&collection, COLLECTION_SIZE_LIMIT) {
                    Ok(parsed) => Read::Collection(Doc { source, generation, collection, parsed }),
                    Err(problems) => Read::Settled(whole(&source, generation, "rejected", joined(&problems))),
                })
            }
        }
    }

    /// Strict ancestry between two different commits; missing objects order
    /// nothing.
    async fn descends(&mut self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<bool, EvidenceError> {
        if ancestor == descendant {
            return Ok(false);
        }
        let key = (ancestor.clone(), descendant.clone());
        if let Some(known) = self.ancestry.get(&key) {
            return Ok(*known);
        }
        let found = self.sources.git.is_ancestor(ancestor, descendant).await?.unwrap_or(false);
        self.ancestry.insert(key, found);
        Ok(found)
    }

    /// Why each planned observation is imported, by node index; an
    /// observation absent here is superseded, with the node that supersedes
    /// it.
    async fn select(&mut self, nodes: &[Node], docs: &[Doc]) -> Result<BTreeMap<usize, Result<String, usize>>, EvidenceError> {
        let mut lanes: BTreeMap<&Lane, Vec<usize>> = BTreeMap::new();
        for (index, node) in nodes.iter().enumerate() {
            lanes.entry(&node.lane).or_default().push(index);
        }
        let mut roles: BTreeMap<usize, Result<String, usize>> = BTreeMap::new();
        let mut can_order = BTreeMap::new();
        for members in lanes.values() {
            for &index in members {
                let node = &nodes[index];
                if node.doc.is_none() {
                    continue;
                }
                // The superseder named is the one with the lowest ID, so the
                // journal does not depend on the order notes were read in.
                let mut by_any: Option<usize> = None;
                let mut by_pass = false;
                for &other in members {
                    if other == index {
                        continue;
                    }
                    let later = &nodes[other];
                    let retries = later.doc == node.doc && later.retry_of.as_deref() == Some(node.id.as_str());
                    if retries || self.descends(&node.commit, &later.commit).await? {
                        let eligible = match can_order.get(&other) {
                            Some(known) => *known,
                            None => {
                                let eligible = self.can_order(later, docs).await;
                                can_order.insert(other, eligible);
                                eligible
                            }
                        };
                        if !eligible {
                            continue;
                        }
                        if by_any.is_none_or(|known| later.id < nodes[known].id) {
                            by_any = Some(other);
                        }
                        by_pass |= later.pass;
                    }
                }
                let (environment, package, gate, _) = &node.lane;
                let cell = format!("{package}/{environment}/{gate}");
                let role = match (by_any, node.pass, by_pass) {
                    (None, _, _) => Ok(format!("the newest result of {cell} in main's history")),
                    (Some(_), true, false) => Ok(format!("the newest pass of {cell} in main's history")),
                    (Some(other), _, _) => Err(other),
                };
                roles.insert(index, role);
            }
        }
        // A retained retry keeps every predecessor it reaches.
        let by_id: HashMap<(usize, &str), usize> = nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| Some(((node.doc?, node.id.as_str()), index)))
            .collect();
        let selected: Vec<usize> = roles.iter().filter(|(_, role)| role.is_ok()).map(|(index, _)| *index).collect();
        for index in selected {
            let mut cursor = index;
            while let Some(previous) = nodes[cursor].retry_of.as_deref() {
                let doc = nodes[cursor].doc.expect("a planned node");
                let Some(&found) = by_id.get(&(doc, previous)) else { break };
                if roles.get(&found).is_some_and(Result::is_ok) {
                    break;
                }
                roles.insert(found, Ok(format!("a retry predecessor that observation {} keeps", short(&nodes[index].id, 12))));
                cursor = found;
            }
        }
        Ok(roles)
    }

    /// A newer unproved pass stays in the journal but cannot displace the
    /// older observation that qualification would still choose.
    async fn can_order(&self, node: &Node, docs: &[Doc]) -> bool {
        let Some(position) = node.doc else {
            return !node.pass || node.prior_disposition.as_deref() == Some("imported");
        };
        let doc = &docs[position];
        let observation = doc.parsed.observations().iter()
            .find(|observation| observation.id() == node.id).expect("a node of this document");
        if observation.completion() != "complete" || observation.run_completion() != "complete" {
            return false;
        }
        if !node.pass {
            return true;
        }
        let cell = CellKey { environment: node.lane.0.clone(), package: node.lane.1.clone(), gate: node.lane.2.clone() };
        if crate::qualification::observation_refusal(observation, &cell, &self.request.plan, &node.id).is_some() {
            return false;
        }
        let originals = Originals { reports: self.sources.reports, artifacts: self.sources.artifacts };
        originals.retrieve(&doc.source.environment, observation).await.unavailable().is_empty()
    }

    /// The keys an observation of `lane` at the note's commit is recorded
    /// under, as recording would key it.
    async fn descriptors(&mut self, doc: &Doc, lane: &Lane) -> Result<Vec<InputDescriptor>, EvidenceError> {
        let tree = ObjectId(doc.parsed.tree().to_owned());
        let (_, package, gate, filter) = lane;
        if let Some(filter) = filter {
            return Ok(vec![InputDescriptor::narrowed(filter, tree)]);
        }
        let key = (doc.source.commit.clone(), package.clone(), gate.clone());
        if !self.identities.contains_key(&key) {
            let proved = match self.request.plan.cell_inputs(package, gate) {
                Some(inputs) => match gate_input_identity(self.sources.git, &doc.source.commit, &inputs).await? {
                    InputIdentity::Proved(identity) => Some(identity),
                    InputIdentity::Unproved(_) => None,
                },
                None => None,
            };
            self.identities.insert(key.clone(), proved);
        }
        let mut descriptors = Vec::with_capacity(2);
        if let Some(identity) = &self.identities[&key] {
            descriptors.push(InputDescriptor::Identity(identity.clone()));
        }
        descriptors.push(InputDescriptor::Tree(tree));
        Ok(descriptors)
    }

    /// Records every observation of `doc` and, when any is imported, plans
    /// (and, outside a dry run, stages) its bundle.
    async fn plan_doc(
        &mut self,
        doc: &Doc,
        position: usize,
        nodes: &[Node],
        roles: &BTreeMap<usize, Result<String, usize>>,
        records: &mut Vec<JournalRecord>,
        writes: &mut Vec<JournalWrite>,
    ) -> Result<(), EvidenceError> {
        let originals = Originals { reports: self.sources.reports, artifacts: self.sources.artifacts };
        let mut retrieved: BTreeMap<&str, (Retrieved, String)> = BTreeMap::new();
        let mut lanes: BTreeMap<Lane, Vec<&Observation>> = BTreeMap::new();
        for (index, node) in nodes.iter().enumerate() {
            if node.doc != Some(position) {
                continue;
            }
            let observation = doc
                .parsed
                .observations()
                .iter()
                .find(|observation| observation.id() == node.id)
                .expect("a node of this document");
            match &roles[&index] {
                Ok(role) => {
                    let found = originals.retrieve(&doc.source.environment, observation).await;
                    retrieved.insert(observation.id(), (found, role.clone()));
                    lanes.entry(node.lane.clone()).or_default().push(observation);
                }
                Err(other) => {
                    let later = &nodes[*other];
                    let how = if later.doc == node.doc && later.retry_of.as_deref() == Some(node.id.as_str()) {
                        "a retry of it".to_owned()
                    } else {
                        format!("on {}, a later commit of main", short(&later.commit.0, 9))
                    };
                    records.push(observed(
                        doc,
                        observation,
                        "superseded-not-imported",
                        format!("superseded by observation {}, {how}", short(&later.id, 12)),
                    ));
                }
            }
        }
        if retrieved.is_empty() {
            return Ok(());
        }
        // A predecessor imported once from another note still travels with
        // the retry that names it, so its bytes are cited here too.
        let by_id: HashMap<&str, &Observation> =
            doc.parsed.observations().iter().map(|observation| (observation.id(), observation)).collect();
        let mut carried: BTreeMap<&str, Retrieved> = BTreeMap::new();
        for observation in lanes.values().flatten() {
            let mut cursor = observation.retry_of();
            while let Some(previous) = cursor {
                if retrieved.contains_key(previous) || carried.contains_key(previous) {
                    break;
                }
                let Some(found) = by_id.get(previous) else { break };
                carried.insert(found.id(), originals.retrieve(&doc.source.environment, found).await);
                cursor = found.retry_of();
            }
        }
        let attachments: BTreeMap<&str, Vec<Attachment>> = retrieved
            .iter()
            .map(|(id, (found, _))| (*id, found.attachments.clone()))
            .chain(carried.iter().map(|(id, found)| (*id, found.attachments.clone())))
            .collect();
        let staged = CollectionRecords {
            context: &self.request.context,
            scope: &Scope::Main,
            collection: &doc.collection,
            parsed: &doc.parsed,
            attachments: &attachments,
        };
        let mut targets = Vec::new();
        let mut texts = Vec::new();
        for (lane, observations) in &lanes {
            let cell = CellKey { package: lane.1.clone(), environment: lane.0.clone(), gate: lane.2.clone() };
            let descriptors = BTreeMap::from([(cell.clone(), self.descriptors(doc, lane).await?)]);
            let by_cell = BTreeMap::from([(cell, observations.clone())]);
            let (found, text) = staged.records(&by_cell, &descriptors)?;
            targets.extend(found);
            texts.extend(text);
        }
        let blobs: Vec<(String, Vec<u8>)> = retrieved
            .values()
            .map(|(found, _)| found)
            .chain(carried.values())
            .flat_map(|found| found.blobs.iter().map(|(digest, bytes)| (digest.clone(), bytes.clone())))
            .collect();
        let source = SourceContext {
            repository_id: self.request.context.repository_id,
            reference: MAIN_REFERENCE.to_owned(),
            head: doc.source.commit.clone(),
            tree: ObjectId(doc.parsed.tree().to_owned()),
        };
        let (manifest, members) = bundle_manifest(&staged, &source, targets, texts, blobs);
        let text = manifest.to_canonical().map_err(|error| error.into_input_error("the import bundle"))?;
        let id = biscuit_hash::sha256_hash_bytes(text.as_bytes());
        let mut indexes = Vec::with_capacity(manifest.targets.len());
        for target in &manifest.targets {
            let inputs = InputDescriptor::from_segments(&target.inputs.split('/').collect::<Vec<_>>())
                .ok_or_else(|| EvidenceError::Integrity(format!("bundle {id} names an unreadable input key")))?;
            indexes.push(self.keys.cell_index(&Scope::Main, &target.cell, &inputs)?.0);
        }
        indexes.sort();
        indexes.dedup();
        if let Some(staging) = self.staging {
            staging.stage(manifest, &members)?;
        }
        writes.push(JournalWrite {
            id: id.clone(),
            kind: "bundle".to_owned(),
            state: "pending".to_owned(),
            targets: indexes,
            acknowledged: Vec::new(),
        });
        for observation in doc.parsed.observations() {
            let Some((found, role)) = retrieved.get(observation.id()) else { continue };
            let missing = found.unavailable();
            let (disposition, justification) = if missing.is_empty() {
                ("imported", role.clone())
            } else {
                (
                    "unavailable",
                    format!(
                        "{role}; imported for its history, and it can never qualify as a pass: {}",
                        missing.join("; ")
                    ),
                )
            };
            records.push(JournalRecord { write: Some(id.clone()), ..observed(doc, observation, disposition, justification) });
        }
        Ok(())
    }
}
