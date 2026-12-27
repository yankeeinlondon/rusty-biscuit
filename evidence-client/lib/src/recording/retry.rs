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

use crate::canonical::{Json, canonical, load_strict};
use crate::contracts::{
    Attachment, Availability, COLLECTION_SIZE_LIMIT, CellRecord, CommandObservation, MEMBER_LIMIT, Observation, ParsedCollection, ReferenceKind, TestFilter,
    parse_collection,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope};
use crate::qualification::{Plan, input_descriptors, with_retry_of};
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
    commands: Vec<CommandObservation>,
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

    /// The predecessor first, then each observation it retries; empty for a
    /// lint or check.
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    /// The same of a lint or check, whose links resolve anywhere in the
    /// cell's record; empty for a test.
    pub fn commands(&self) -> &[CommandObservation] {
        &self.commands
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

    /// The version-3 collection `bytes` with each observation of this chain's
    /// cell naming the predecessor, and the chain beside them; `None` when it
    /// holds no observation of the cell, or this is a lint's or check's chain.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when `bytes` are not a valid collection, before or after.
    pub fn link_collection(&self, bytes: &[u8]) -> Result<Option<Vec<u8>>, EvidenceError> {
        let unusable = |problems: Vec<crate::canonical::Problem>| {
            refused(format!("the retry's collection: {}", problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")))
        };
        let parsed = parse_collection(bytes, COLLECTION_SIZE_LIMIT).map_err(unusable)?;
        let retries = |observation: &Observation| observation.package() == self.cell.package && observation.gate() == self.cell.gate;
        if self.observations.is_empty() || !parsed.observations().iter().any(retries) {
            return Ok(None);
        }
        let mut observations: BTreeMap<String, Json> = BTreeMap::new();
        for observation in parsed.observations() {
            let value = if retries(observation) { with_retry_of(observation.value(), &self.predecessor) } else { observation.value().clone() };
            let id = value.get("observation_id").and_then(Json::as_str).unwrap_or_default().to_owned();
            observations.insert(id, Json::Object(value));
        }
        observations.extend(self.observations.iter().map(|observation| (observation.id().to_owned(), Json::Object(observation.value().clone()))));
        let mut document = parsed.value().clone();
        document.insert("observations", Json::Array(observations.into_values().collect()));
        let document = Json::Object(document);
        let linked = canonical(&document).into_bytes();
        ParsedCollection::from_value(document).map_err(unusable)?;
        Ok(Some(linked))
    }

    /// The command observation `bytes` naming the predecessor; `None` when it
    /// is not of this chain's cell, or this is a test's chain.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when `bytes` are not a valid command observation.
    pub fn link_command(&self, bytes: &[u8]) -> Result<Option<Vec<u8>>, EvidenceError> {
        let value = load_strict(bytes, MEMBER_LIMIT).map_err(|problem| refused(format!("the retry's command: {problem}")))?;
        let observation = CommandObservation::read(&value, "")
            .map_err(|problems| refused(format!("the retry's command: {}", problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))))?;
        let mut body = observation.body().clone();
        if self.commands.is_empty() || body.package != self.cell.package || body.gate != self.cell.gate {
            return Ok(None);
        }
        body.retry_of = Some(self.predecessor.clone());
        let linked = CommandObservation::new(body).map_err(|error| error.into_input_error("the retry's command"))?;
        Ok(Some(linked.canonical().into_bytes()))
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
    filter: Option<&TestFilter>,
) -> Result<RetryChain, EvidenceError> {
    let keys = Keys::new(context);
    let Some(record) = read_record(store, &keys, scope, cell, &InputDescriptor::Tree(tree.clone())).await? else {
        let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
        return Err(refused(format!("{}/ holds no record of {label} at tree {}", scope.label(), tree.0)));
    };
    chain_in(store, &keys, &record, scope, cell, head, tree, predecessor, filter).await
}

/// [`recorded_retry_chain`] in `record`, whichever of the cell's keys it is at.
#[allow(clippy::too_many_arguments)]
async fn chain_in(
    store: &dyn ObjectStore,
    keys: &Keys,
    record: &CellRecord,
    scope: &Scope,
    cell: &CellKey,
    head: &ObjectId,
    tree: &ObjectId,
    predecessor: &str,
    filter: Option<&TestFilter>,
) -> Result<RetryChain, EvidenceError> {
    let short = &predecessor[..predecessor.len().min(12)];
    let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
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
    for observation in &observations {
        let id12 = &observation.id()[..12];
        let unnamed = observation.cell().contains("test_filter") && observation.test_filter().is_none();
        if observation.package() != cell.package
            || observation.gate() != cell.gate
            || unnamed
            || observation.test_filter().as_ref() != filter
        {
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
    let (attachments, blobs) = cited(store, keys, record, &ids).await?;
    Ok(RetryChain {
        predecessor: predecessor.to_owned(),
        cell: cell.clone(),
        head: head.0.clone(),
        tree: tree.0.clone(),
        observations,
        commands: Vec::new(),
        attachments,
        blobs,
    })
}

/// The recorded failure of `cell` at exactly `head` that a new run of the
/// cell there must name for its result to replace it, with its chain: of a
/// test cell as [`recorded_retry_chain`], of a lint or check its command
/// observations. `survivors` are the results verification found nothing to
/// order ([`crate::qualification::BlockingEvidence::references`]).
///
/// `None` when `scope` holds none of them as a failure of `head`: a result
/// of an earlier commit is replaced by ancestry, and needs no link.
///
/// # Errors
///
/// As [`recorded_retry_chain`]; also `InvalidInput` when `plan` does not hold
/// `cell`, or when several failures of `head` survive, since a run names one.
#[allow(clippy::too_many_arguments)]
pub async fn recorded_failure_chain(
    store: &dyn ObjectStore,
    git: &dyn GitObjects,
    context: &RepositoryContext,
    scope: &Scope,
    plan: &Plan,
    cell: &CellKey,
    head: &ObjectId,
    tree: &ObjectId,
    survivors: &[String],
) -> Result<Option<RetryChain>, EvidenceError> {
    let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    let planned = plan.satisfied_by(cell).ok_or_else(|| refused(format!("{label} is not a cell of the plan")))?;
    let keys = Keys::new(context);
    for inputs in input_descriptors(git, plan, planned, head, tree).await? {
        let Some(record) = read_record(store, &keys, scope, cell, &inputs).await? else { continue };
        let named = |id: &str| survivors.iter().any(|survivor| survivor == id);
        let tests = record.groups().iter().filter(|group| group.head() == head.0 && group.environment() == cell.environment);
        let mut failures: BTreeSet<&str> = tests
            .flat_map(|group| group.observations())
            .filter(|observation| named(observation.id()) && observation.outcome() != "pass")
            .map(Observation::id)
            .collect();
        let commands: BTreeMap<&str, &CommandObservation> = record
            .command_groups()
            .iter()
            .flat_map(|group| group.observations())
            .filter(|command| command.body().head == head.0)
            .map(|command| (command.id(), command))
            .collect();
        failures.extend(commands.values().filter(|command| named(command.id()) && command.body().outcome != "pass").map(|command| command.id()));
        let predecessor = match failures.into_iter().collect::<Vec<_>>().as_slice() {
            [] => continue,
            [only] => (*only).to_owned(),
            several => return Err(refused(format!("{label} has {} unordered failures at head {}, and a run can replace only one", several.len(), head.0))),
        };
        if !commands.contains_key(predecessor.as_str()) {
            return chain_in(store, &keys, &record, scope, cell, head, tree, &predecessor, planned.test_filter.as_ref()).await.map(Some);
        }
        let mut chain: Vec<CommandObservation> = Vec::new();
        let mut cursor = Some(predecessor.as_str());
        while let Some(command) = cursor.and_then(|id| commands.get(id)) {
            chain.push((*command).clone());
            cursor = command.body().retry_of.as_deref();
        }
        let ids: BTreeSet<&str> = chain.iter().map(CommandObservation::id).collect();
        let (attachments, blobs) = cited(store, &keys, &record, &ids).await?;
        return Ok(Some(RetryChain {
            predecessor: predecessor.clone(),
            cell: cell.clone(),
            head: head.0.clone(),
            tree: tree.0.clone(),
            observations: Vec::new(),
            commands: chain,
            attachments,
            blobs,
        }));
    }
    Ok(None)
}

/// What the observations `ids` of `record` cite except attempt-proof
/// members, and those bytes.
async fn cited(
    store: &dyn ObjectStore,
    keys: &Keys,
    record: &CellRecord,
    ids: &BTreeSet<&str>,
) -> Result<(Vec<Attachment>, BTreeMap<String, Vec<u8>>), EvidenceError> {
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
    Ok((attachments, blobs))
}
