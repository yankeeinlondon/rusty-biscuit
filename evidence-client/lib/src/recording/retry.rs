//! The recorded predecessor a deliberate retry carries into its own
//! collection.
//!
//! A test observation's `retry_of` resolves only inside its own original
//! collection, and a record keeps each original collection as its own group,
//! so a retry recorded as a collection of just its new run names an absent
//! predecessor and is refused. A retry therefore records a new collection
//! that carries the predecessor's chain byte for byte beside its own
//! observations. The predecessor's original group, and the attempt proof
//! bound to it, stay where they are; the carried copy cites the same
//! references by the same digests. See `evidence-client/docs/recording.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::canonical::{Json, canonical};
use crate::contracts::{Attachment, Availability, Observation, ReferenceKind};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope};
use crate::storage::ObjectStore;

use super::read_record;

/// A recorded predecessor and every observation its `retry_of` chain
/// reaches, exactly as one original collection of its scope's record holds
/// them, with the report and proof references they cite and those bytes.
///
/// Only what a public inbox submission can carry is returned: producer
/// metadata the inbox admits, and every cited reference available.
#[derive(Debug, Clone)]
pub struct RetryChain {
    predecessor: String,
    cell: CellKey,
    head: String,
    tree: String,
    observations: Vec<Observation>,
    attachments: Vec<Attachment>,
    blobs: BTreeMap<String, Vec<u8>>,
}

#[allow(missing_docs)]
impl RetryChain {
    pub fn predecessor(&self) -> &str {
        &self.predecessor
    }

    pub fn cell(&self) -> &CellKey {
        &self.cell
    }

    pub fn head(&self) -> &str {
        &self.head
    }

    pub fn tree(&self) -> &str {
        &self.tree
    }

    /// The predecessor first, then each observation it retries.
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    /// Each report, expected listing, and completion record reference of
    /// the chain, as the stored record attaches it. Attempt-proof members
    /// are not carried: the proof stays bound to the original group.
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The bytes of every attachment, by SHA-256, each verified against it.
    pub fn blobs(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.blobs
    }
}

fn refused(message: String) -> EvidenceError {
    EvidenceError::InvalidInput(message)
}

/// The chain of `predecessor` as `scope`'s exact-tree record of `cell` holds
/// it in an original collection of `head`, for a retry of the same cell and
/// coverage: `filter` is the retry's test filter, which every observation
/// of the chain must share.
///
/// # Errors
///
/// `InvalidInput` when there is no such record, no collection of `head` and
/// the cell's environment holds `predecessor`, an observation of the chain
/// is of another cell or coverage or carries producer metadata a public
/// submission refuses (a hosted run's, for example), or a reference it cites
/// is unavailable or its stored bytes are absent; `Integrity` for stored
/// bytes that are not the ones attached. The store's and [`read_record`]'s
/// own errors are returned as they are.
#[allow(clippy::too_many_arguments)]
pub async fn recorded_retry_chain(
    store: &dyn ObjectStore,
    context: &RepositoryContext,
    scope: &Scope,
    cell: &CellKey,
    head: &ObjectId,
    tree: &ObjectId,
    predecessor: &str,
    filter: Option<&str>,
) -> Result<RetryChain, EvidenceError> {
    let keys = Keys::new(context);
    let short = &predecessor[..predecessor.len().min(12)];
    let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    let Some(record) = read_record(store, &keys, scope, cell, &InputDescriptor::Tree(tree.clone())).await? else {
        return Err(refused(format!("{}/ holds no record of {label} at tree {}", scope.label(), tree.0)));
    };
    let Some(group) = record.groups().iter().find(|group| {
        group.head() == head.0
            && group.environment() == cell.environment
            && group.observations().iter().any(|observation| observation.id() == predecessor)
    }) else {
        return Err(refused(format!(
            "observation {short} is not recorded for {label} at head {} in {}/",
            head.0,
            scope.label()
        )));
    };
    let by_id: HashMap<&str, &Observation> =
        group.observations().iter().map(|observation| (observation.id(), observation)).collect();
    let mut observations: Vec<Observation> = Vec::new();
    let mut cursor = Some(predecessor);
    while let Some(id) = cursor {
        if observations.iter().any(|known| known.id() == id) {
            break;
        }
        // A stored group keeps every predecessor its observations reach.
        let observation = by_id.get(id).ok_or_else(|| {
            EvidenceError::Integrity(format!("the group of {short} lacks its retry predecessor {id}"))
        })?;
        observations.push((*observation).clone());
        cursor = observation.retry_of();
    }
    let coverage = canonical(&Json::string(filter.unwrap_or("")));
    for observation in &observations {
        let id12 = &observation.id()[..12];
        let filtered = observation.cell().get("test_filter").map_or_else(|| "\"\"".to_owned(), canonical);
        if observation.package() != cell.package || observation.gate() != cell.gate || filtered != coverage {
            return Err(refused(format!(
                "observation {id12} is not of {label} with the retry's test filter, so the retry cannot supersede it"
            )));
        }
        if !crate::inbox::public_metadata(observation, &cell.environment) {
            return Err(refused(format!(
                "observation {id12} is a {} observation whose producer metadata a public submission cannot carry",
                observation.producer_kind()
            )));
        }
    }
    let ids: BTreeSet<&str> = observations.iter().map(Observation::id).collect();
    let attachments: Vec<Attachment> = record
        .attachments()
        .iter()
        .filter(|attachment| {
            ids.contains(attachment.observation_id.as_str())
                && attachment.reference_kind != ReferenceKind::AttemptProofMember
        })
        .cloned()
        .collect();
    let mut blobs = BTreeMap::new();
    for attachment in &attachments {
        let what = format!(
            "the {} {} of observation {}",
            attachment.reference_kind.as_str(),
            attachment.original_reference,
            &attachment.observation_id[..12]
        );
        let Availability::Available(blob) = &attachment.availability else {
            return Err(refused(format!("{what} is unavailable, so a public submission cannot carry it")));
        };
        if blobs.contains_key(&blob.sha256) {
            continue;
        }
        let Some(body) = store.get(&keys.blob(&blob.sha256)?, blob.bytes).await? else {
            return Err(refused(format!("{what} names blob {}, which the store does not hold", blob.sha256)));
        };
        let bytes = body.bytes().await?;
        if !blob.matches(&bytes) {
            return Err(EvidenceError::Integrity(format!("{what}: the stored blob {} is not its bytes", blob.sha256)));
        }
        blobs.insert(blob.sha256.clone(), bytes);
    }
    Ok(RetryChain {
        predecessor: predecessor.to_owned(),
        cell: cell.clone(),
        head: head.0.clone(),
        tree: tree.0.clone(),
        observations,
        attachments,
        blobs,
    })
}
