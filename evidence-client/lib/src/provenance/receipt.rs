use bytes::Bytes;

use crate::canonical::{Json, Object, Problem};
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, Document, ENVIRONMENTS, Fields, GATES, array, git_object,
    nested, one_of, positive, sha256, string,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, InputDescriptor, RepositoryContext, encode_segment};
use crate::storage::{ObjectKey, ObjectStore, PutOutcome};

use super::{InboxRef, REQUIRED_RULES, RuleFact, VerifiedProvenance, activity_seconds};

/// Immutable receipt for all durable cells of one verified ref lifetime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestionReceipt {
    lifetime: Lifetime,
    provenance: Attribution,
    cells: Vec<ReceiptCell>,
    /// A selection-only submission's published (or conflict-marked)
    /// selection; such a receipt binds no cells. Absent on the wire for a
    /// result submission, whose receipt bytes are therefore unchanged.
    selection: Option<ReceiptSelection>,
}

/// The selection an ingestion receipt records as durable: the lookup record
/// at `context_sha256` names it, or that context's conflict marker exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptSelection {
    pub context_sha256: String,
    pub selection_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Lifetime {
    submission: String,
    candidate: InboxRef,
    creation_activity_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Attribution {
    repository_id: u64,
    actor_id: u64,
    created_at: String,
    rules: Vec<RuleFact>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ReceiptCell {
    cell: CellKey,
    inputs: String,
}

impl IngestionReceipt {
    pub fn actor_id(&self) -> u64 { self.provenance.actor_id }
    pub fn commit(&self) -> &ObjectId { &self.lifetime.candidate.commit }
    pub fn creation_activity_id(&self) -> u64 { self.lifetime.creation_activity_id }
    pub fn selection(&self) -> Option<&ReceiptSelection> { self.selection.as_ref() }

    pub fn matches_lifetime(&self, provenance: &VerifiedProvenance) -> bool {
        self.lifetime.candidate == provenance.candidate
            && self.lifetime.creation_activity_id == provenance.creation.id
            && self.provenance.repository_id == provenance.repository_id
            && self.provenance.actor_id == provenance.actor_id
    }

    pub fn matches_creation(&self, repository: &RepositoryContext, candidate: &InboxRef, creation: u64) -> bool {
        self.provenance.repository_id == repository.repository_id
            && self.lifetime.candidate == *candidate && self.lifetime.creation_activity_id == creation
    }

    /// The repository and exact lifetime determine the create-only key.
    pub fn key(&self, repository: &RepositoryContext) -> Result<ObjectKey, EvidenceError> {
        if self.provenance.repository_id != repository.repository_id {
            return Err(EvidenceError::InvalidInput("ingestion receipt names another repository".to_owned()));
        }
        disposition_key(repository, &self.lifetime.candidate, self.lifetime.creation_activity_id, "ingested")
    }
}

/// Write and reread the receipt before acknowledgment. The caller must first
/// ensure that each listed cell and its proof are discoverable in durable
/// evidence. Replaying an identical receipt is idempotent.
pub async fn record_ingestion(
    store: &dyn ObjectStore,
    repository: &RepositoryContext,
    provenance: &VerifiedProvenance,
    cells: &[(CellKey, InputDescriptor)],
) -> Result<ObjectKey, EvidenceError> {
    write_receipt(store, repository, provenance, cells, None).await
}

/// [`record_ingestion`] for a selection-only submission: the receipt binds
/// no cells and records `selection`. The caller must first have published
/// it durably (`plan_publication::publish_submission_selection` returned
/// success, including a durable conflict).
pub async fn record_selection_ingestion(
    store: &dyn ObjectStore,
    repository: &RepositoryContext,
    provenance: &VerifiedProvenance,
    selection: ReceiptSelection,
) -> Result<ObjectKey, EvidenceError> {
    write_receipt(store, repository, provenance, &[], Some(selection)).await
}

async fn write_receipt(
    store: &dyn ObjectStore,
    repository: &RepositoryContext,
    provenance: &VerifiedProvenance,
    cells: &[(CellKey, InputDescriptor)],
    selection: Option<ReceiptSelection>,
) -> Result<ObjectKey, EvidenceError> {
    let candidate = provenance.candidate().clone();
    let receipt = IngestionReceipt {
        lifetime: Lifetime {
            submission: candidate.content_id().expect("verified ref has an ID").to_owned(),
            candidate,
            creation_activity_id: provenance.creation().id,
        },
        provenance: Attribution {
            repository_id: provenance.repository_id(),
            actor_id: provenance.actor_id(),
            created_at: provenance.creation().timestamp.clone(),
            rules: provenance.rules().to_vec(),
        },
        cells: {
            let mut verified = Vec::with_capacity(cells.len());
            for (cell, inputs) in cells {
                verified.push(ReceiptCell { cell: cell.clone(), inputs: inputs.segments()?.join("/") });
            }
            verified.sort_unstable();
            verified
        },
        selection,
    };
    let canonical = receipt.to_canonical().map_err(|error| EvidenceError::InvalidInput(error.to_string()))?;
    let bytes = Bytes::from(canonical);
    let key = receipt.key(repository)?;
    match store.put_create(&key, bytes.clone()).await {
        Ok(PutOutcome::Written(_) | PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {}
        Err(error) => return Err(error),
    }
    let body = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await?
        .ok_or_else(|| EvidenceError::Missing(key.0.clone()))?;
    if body.bytes().await? != bytes {
        return Err(EvidenceError::Integrity(key.0));
    }
    Ok(key)
}

impl Document for IngestionReceipt {
    const KIND: &'static str = "inbox_ingestion";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let lifetime = fields.required("lifetime", read_lifetime);
        let provenance = fields.required("provenance", read_attribution);
        let cells = fields.required("cells", |value, pointer| array(value, pointer, read_cell));
        let selection = fields.optional("selection", read_selection);
        Some(Self { lifetime: lifetime?, provenance: provenance?, cells: cells?, selection: selection? })
    }

    fn body(&self) -> Object {
        let mut lifetime = Object::new();
        lifetime.insert("submission", self.lifetime.submission.as_str())
            .insert("ref", self.lifetime.candidate.reference.as_str())
            .insert("commit", self.lifetime.candidate.commit.0.as_str())
            .insert("creation_activity_id", Json::uint(self.lifetime.creation_activity_id));
        let mut provenance = Object::new();
        provenance.insert("repository_id", Json::uint(self.provenance.repository_id))
            .insert("actor_id", Json::uint(self.provenance.actor_id))
            .insert("created_at", self.provenance.created_at.as_str())
            .insert("rules", Json::Array(self.provenance.rules.iter().map(|rule| {
                let mut value = Object::new();
                value.insert("ruleset_id", Json::uint(rule.ruleset_id)).insert("type", rule.kind.as_str());
                Json::Object(value)
            }).collect()));
        let mut object = Object::new();
        object.insert("lifetime", lifetime).insert("provenance", provenance)
            .insert("cells", Json::Array(self.cells.iter().map(|entry| {
                let mut cell = Object::new();
                cell.insert("package", entry.cell.package.as_str())
                    .insert("environment", entry.cell.environment.as_str())
                    .insert("gate", entry.cell.gate.as_str());
                let mut value = Object::new();
                value.insert("cell", cell).insert("inputs", entry.inputs.as_str());
                Json::Object(value)
            }).collect()));
        if let Some(selection) = &self.selection {
            let mut value = Object::new();
            value.insert("context_sha256", selection.context_sha256.as_str())
                .insert("selection_sha256", selection.selection_sha256.as_str());
            object.insert("selection", value);
        }
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.lifetime.candidate.content_id() != Some(self.lifetime.submission.as_str()) {
            problems.push(invalid("/lifetime/ref", "must bind the submission ID and exact inbox ref"));
        }
        if activity_seconds(&self.provenance.created_at).is_none() {
            problems.push(invalid("/provenance/created_at", "must be an activity timestamp in UTC"));
        }
        if !REQUIRED_RULES.iter().all(|kind| self.provenance.rules.iter().any(|rule| rule.kind == *kind))
            || !self.provenance.rules.windows(2).all(|pair| (&pair[0].kind, pair[0].ruleset_id) < (&pair[1].kind, pair[1].ruleset_id))
        {
            problems.push(invalid("/provenance/rules", "must list every required active rule, sorted by type and ruleset ID"));
        }
        if self.cells.is_empty() != self.selection.is_some() || !self.cells.windows(2).all(|pair| pair[0] < pair[1]) {
            problems.push(invalid("/cells", "must contain sorted, unique cells and inputs, and be empty exactly for a selection"));
        }
        for (index, entry) in self.cells.iter().enumerate() {
            if entry.cell.package.is_empty()
                || !ENVIRONMENTS.contains(&entry.cell.environment.as_str())
                || !GATES.contains(&entry.cell.gate.as_str())
            {
                problems.push(invalid(&format!("/cells/{index}/cell"), "must name a package, environment and gate"));
            }
        }
        problems
    }
}

fn invalid(pointer: &str, reason: &str) -> Problem {
    Problem::new("invalid-field", pointer, reason.to_owned())
}

fn read_lifetime(value: &Json, pointer: &str) -> Result<Lifetime, Vec<Problem>> {
    nested(value, pointer, "inbox lifetime", |fields| {
        let submission = fields.required("submission", sha256);
        let reference = fields.required("ref", string);
        let commit = fields.required("commit", git_object);
        let creation_activity_id = fields.required("creation_activity_id", positive);
        Some(Lifetime {
            submission: submission?,
            candidate: InboxRef { reference: reference?, commit: ObjectId(commit?) },
            creation_activity_id: creation_activity_id?,
        })
    })
}

fn read_attribution(value: &Json, pointer: &str) -> Result<Attribution, Vec<Problem>> {
    nested(value, pointer, "inbox attribution", |fields| {
        let repository_id = fields.required("repository_id", positive);
        let actor_id = fields.required("actor_id", positive);
        let created_at = fields.required("created_at", string);
        let rules = fields.required("rules", |value, pointer| array(value, pointer, |rule, pointer| {
            nested(rule, pointer, "active inbox rule", |fields| {
                let ruleset_id = fields.required("ruleset_id", positive);
                let kind = fields.required("type", one_of(&REQUIRED_RULES));
                Some(RuleFact { ruleset_id: ruleset_id?, kind: kind? })
            })
        }));
        Some(Attribution { repository_id: repository_id?, actor_id: actor_id?, created_at: created_at?, rules: rules? })
    })
}

fn read_selection(value: &Json, pointer: &str) -> Result<ReceiptSelection, Vec<Problem>> {
    nested(value, pointer, "ingested selection", |fields| {
        let context_sha256 = fields.required("context_sha256", sha256);
        let selection_sha256 = fields.required("selection_sha256", sha256);
        Some(ReceiptSelection { context_sha256: context_sha256?, selection_sha256: selection_sha256? })
    })
}

fn read_cell(value: &Json, pointer: &str) -> Result<ReceiptCell, Vec<Problem>> {
    nested(value, pointer, "ingested cell", |fields| {
        let cell = fields.required("cell", |value, pointer| nested(value, pointer, "cell", |fields| {
            let package = fields.required("package", string);
            let environment = fields.required("environment", one_of(ENVIRONMENTS));
            let gate = fields.required("gate", one_of(GATES));
            Some(CellKey { package: package?, environment: environment?, gate: gate? })
        }));
        let inputs = fields.required("inputs", |value, pointer| {
            let inputs = string(value, pointer)?;
            InputDescriptor::from_segments(&inputs.split('/').collect::<Vec<_>>())
                .map(|_| inputs).ok_or_else(|| vec![invalid(pointer, "must name an exact input descriptor")])
        });
        Some(ReceiptCell { cell: cell?, inputs: inputs? })
    })
}

/// Permanent refusal of one creation lifetime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalReceipt {
    lifetime: Lifetime,
    repository_id: u64,
    refused_at: u64,
    reason: String,
}

impl RefusalReceipt {
    pub fn matches_creation(&self, repository: &RepositoryContext, candidate: &InboxRef, creation: u64) -> bool {
        self.repository_id == repository.repository_id
            && self.lifetime.candidate == *candidate && self.lifetime.creation_activity_id == creation
    }
}

impl Document for RefusalReceipt {
    const KIND: &'static str = "inbox_refusal";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let lifetime = fields.required("lifetime", read_lifetime);
        let repository_id = fields.required("repository_id", positive);
        let refused_at = fields.required("refused_at", positive);
        let reason = fields.required("reason", string);
        Some(Self { lifetime: lifetime?, repository_id: repository_id?, refused_at: refused_at?, reason: reason? })
    }

    fn body(&self) -> Object {
        let mut lifetime = Object::new();
        lifetime.insert("submission", self.lifetime.submission.as_str())
            .insert("ref", self.lifetime.candidate.reference.as_str())
            .insert("commit", self.lifetime.candidate.commit.0.as_str())
            .insert("creation_activity_id", Json::uint(self.lifetime.creation_activity_id));
        let mut value = Object::new();
        value.insert("lifetime", lifetime)
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("refused_at", Json::uint(self.refused_at))
            .insert("reason", self.reason.as_str());
        value
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.lifetime.candidate.content_id() != Some(self.lifetime.submission.as_str()) {
            problems.push(invalid("/lifetime/ref", "must bind the submission ID and exact inbox ref"));
        }
        if self.reason.is_empty() {
            problems.push(invalid("/reason", "must describe a permanent refusal"));
        }
        problems
    }
}

pub(super) fn disposition_key(
    repository: &RepositoryContext, candidate: &InboxRef, creation: u64, disposition: &str,
) -> Result<ObjectKey, EvidenceError> {
    let submission = candidate.content_id()
        .ok_or_else(|| EvidenceError::InvalidInput("invalid inbox ref".to_owned()))?;
    Ok(ObjectKey(format!("{}/inbox/{disposition}/{submission}/{creation}.json", encode_segment(&repository.segment)?)))
}

/// Record refusal once. The first writer's timestamp and reason survive replay.
pub async fn record_refusal(
    store: &dyn ObjectStore, repository: &RepositoryContext, provenance: &VerifiedProvenance,
    now: u64, reason: &str,
) -> Result<ObjectKey, EvidenceError> {
    if provenance.repository_id() != repository.repository_id
        || !i64::try_from(now).is_ok_and(|now| super::refusal_due(provenance, now))
    {
        return Err(EvidenceError::InvalidInput("the verified inbox lifetime is not due for refusal".to_owned()));
    }
    let candidate = provenance.candidate();
    let creation_activity_id = provenance.creation().id;
    let receipt = RefusalReceipt {
        lifetime: Lifetime {
            submission: candidate.content_id().expect("validated inbox ref").to_owned(),
            candidate: candidate.clone(),
            creation_activity_id,
        },
        repository_id: repository.repository_id,
        refused_at: now,
        reason: reason.to_owned(),
    };
    let key = disposition_key(repository, candidate, creation_activity_id, "refused")?;
    let bytes = receipt.to_canonical().map_err(|error| error.into_input_error(&key.0))?;
    match store.put_create(&key, Bytes::from(bytes)).await {
        Ok(PutOutcome::Written(_) | PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {}
        Err(error) => return Err(error),
    }
    let body = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await?
        .ok_or_else(|| EvidenceError::Missing(key.0.clone()))?;
    let stored = RefusalReceipt::load(&body.bytes().await?).map_err(|error| error.into_stored_error(&key.0))?;
    if !stored.matches_creation(repository, candidate, creation_activity_id)
        || !i64::try_from(stored.refused_at).is_ok_and(|at| super::refusal_due(provenance, at))
    {
        return Err(EvidenceError::Integrity(key.0));
    }
    Ok(key)
}

/// Reread the exact lifetime receipt after the authority check, then use
/// the forge to confirm the ref and an exact Git lease to remove it.
pub async fn acknowledge(
    store: &dyn ObjectStore, repository: &RepositoryContext, forge: &dyn super::InboxForge,
    provenance: &VerifiedProvenance, key: &ObjectKey,
    delete: impl FnOnce(&InboxRef) -> Result<(), EvidenceError>,
) -> Result<(), EvidenceError> {
    let candidate = provenance.candidate();
    let creation = provenance.creation().id;
    let success = disposition_key(repository, candidate, creation, "ingested")?;
    let refusal = disposition_key(repository, candidate, creation, "refused")?;
    let body = store.get(key, CONTROL_DOCUMENT_LIMIT as u64).await?
        .ok_or_else(|| EvidenceError::Missing(key.0.clone()))?;
    let bytes = body.bytes().await?;
    let matches = if *key == success {
        IngestionReceipt::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?
            .matches_lifetime(provenance)
    } else if *key == refusal {
        RefusalReceipt::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?
            .matches_creation(repository, candidate, creation)
    } else {
        false
    };
    if !matches {
        return Err(EvidenceError::Integrity(key.0.clone()));
    }
    if !super::current_lifetime(forge, provenance).await? {
        return Ok(());
    }
    let result = delete(candidate);
    if forge.inbox_ref(&candidate.reference).await?.is_none() {
        return Ok(());
    }
    result?;
    Err(EvidenceError::Unavailable("the acknowledged inbox ref is still present".to_owned()))
}

/// Durable disposition of the latest exact closed creation.
pub enum ClosedDisposition {
    Ingested(ObjectId),
    Refused,
}

pub async fn closed_disposition(
    store: &dyn ObjectStore, repository: &RepositoryContext, forge: &dyn super::InboxForge, reference: &str,
) -> Result<ClosedDisposition, EvidenceError> {
    let creation = super::closed_creation(forge, repository.repository_id, reference).await?;
    let candidate = &creation.candidate;
    let success = disposition_key(repository, candidate, creation.activity_id, "ingested")?;
    let refusal = disposition_key(repository, candidate, creation.activity_id, "refused")?;
    let ingested = store.get(&success, CONTROL_DOCUMENT_LIMIT as u64).await?;
    let refused = store.get(&refusal, CONTROL_DOCUMENT_LIMIT as u64).await?;
    match (ingested, refused) {
        (Some(body), None) => {
            let receipt = IngestionReceipt::load(&body.bytes().await?).map_err(|error| error.into_stored_error(&success.0))?;
            if receipt.matches_creation(repository, candidate, creation.activity_id) {
                Ok(ClosedDisposition::Ingested(candidate.commit.clone()))
            } else {
                Err(EvidenceError::Integrity(success.0))
            }
        }
        (None, Some(body)) => {
            let receipt = RefusalReceipt::load(&body.bytes().await?).map_err(|error| error.into_stored_error(&refusal.0))?;
            if receipt.matches_creation(repository, candidate, creation.activity_id) {
                Ok(ClosedDisposition::Refused)
            } else {
                Err(EvidenceError::Integrity(refusal.0))
            }
        }
        _ => Err(EvidenceError::Unavailable("no unambiguous durable inbox disposition exists for the last creation".to_owned())),
    }
}
