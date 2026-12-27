//! Turning a finished run into a pending bundle: the original version-3
//! collection, one cell record per cell and input key, and every report and
//! proof byte those records cite, staged locally before anything is sent.
//!
//! Everything is validated, and every referenced local file read, before the
//! first write to the pending store. A missing or mismatched local file does
//! not refuse the run: its attachment is recorded as unavailable, so a
//! failure stays visible and a pass without bytes is recorded but can never
//! prove. See `evidence-client/docs/recording.md`.

pub mod capture;
pub mod observe;
pub mod staged;
pub mod public_staging;

pub(crate) mod public_proof;
mod retry;

pub use retry::{RetryChain, recorded_failure_chain, recorded_retry_chain};

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use biscuit_file::{FileReference, FileReferenceError, FileReferenceKind, FileResolutionContext};

use crate::canonical::{Json, canonical};
use crate::client::{EvidenceClient, LocalBytes};
use crate::contracts::{
    Attachment, Availability, BlobRef, COLLECTION_SIZE_LIMIT, CONTROL_DOCUMENT_LIMIT, CellIndex,
    CellRecord, CellRecordHeader, CollectionGroup, CommandGroup, CommandObservation, Document,
    MEMBER_LIMIT, Observation, ParsedCollection, RECORD_SIZE_LIMIT, ReferenceKind,
    command_artifact_problems, parse_collection,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope, branch_digest};
use crate::pending::{
    AppendResult, BundleTarget, MemberRef, PendingBundle, PendingManifest, PendingStore,
    SourceContext, scope_text,
};
use crate::qualification::{Plan, PlannedCell, ProofFile, input_descriptors, retry_predecessor};
use crate::storage::ObjectStore;

/// One finished run to record. Nothing is inferred from the current
/// directory: the plan, scope, source context, and run root are explicit.
#[derive(Debug, Clone)]
pub struct RecordingRequest {
    pub context: RepositoryContext,
    /// Where the observations are recorded, and so who may read them.
    pub scope: Scope,
    pub source: SourceContext,
    /// The plan the run executed; it decides each cell's input keys.
    pub plan: Plan,
    /// The original version-3 collection, exactly as the producer wrote it.
    pub collection: Vec<u8>,
    /// The absolute directory the collection's relative report paths, and
    /// the `{package}-{gate}.expected.json` / `.completion.json` proof files,
    /// are resolved against.
    pub run_root: PathBuf,
}

/// What the run's tests did, read from its observations. Independent of
/// whether its evidence is ever published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestOutcome {
    /// At least one observation, and every one complete and passing.
    Passed,
    /// At least one observation failed.
    Failed,
    /// No failure, but an observation (or the run) is incomplete, or there
    /// were no observations.
    Incomplete,
}

/// A run staged as a pending bundle.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub bundle: PendingBundle,
    /// The outcome of the whole run, results outside the plan included.
    pub test: TestOutcome,
    /// The cells the run has results for and the plan does not, sorted.
    /// The bundle holds nothing of them.
    pub outside_plan: Vec<CellKey>,
}

/// A recorded run after one publication attempt. `test` is fixed when the
/// run is recorded; `publication` is advisory and never changes it. A
/// failed publication leaves the bundle pending for replay.
#[derive(Debug)]
pub struct RunOutcome {
    pub test: TestOutcome,
    pub bundle_id: String,
    pub publication: Result<AppendResult, EvidenceError>,
}

/// Validates `request`, reads every local file it cites, and stages the
/// bundle in `pending`. Re-recording the same run returns the same bundle.
///
/// A result of a cell the plan does not hold is left out of the bundle and
/// named in [`Recorded::outside_plan`]. The bundle then holds the collection
/// without those observations; otherwise it holds the original bytes.
///
/// # Errors
///
/// `InvalidInput`, before anything is staged, for an invalid collection, a
/// collection whose head or tree is not the source's, an observation the
/// record of its cell and inputs cannot hold (for example a test filter the
/// plan does not name), a branch scope that is not the source branch's
/// digest, or a relative run root. `local`'s own
/// errors (an unreadable or oversized file) refuse the run the same way.
/// `Integrity` and `Unavailable` come from staging.
pub async fn record(
    request: &RecordingRequest,
    git: &dyn GitObjects,
    local: &dyn LocalBytes,
    pending: &PendingStore,
) -> Result<Recorded, EvidenceError> {
    record_with_commands(request, &[], git, local, pending).await
}

/// A `lint` or `check` command observation and the original artifact
/// bytes it cites (plan rule 27).
#[derive(Debug, Clone)]
pub struct CommandEvidence {
    pub observation: CommandObservation,
    pub status: Vec<u8>,
    /// Absent for a failure that produced no completion record.
    pub completion: Option<Vec<u8>>,
}

/// [`record`], with command observations of the same run staged in the
/// same bundle: each under its cell's exact tree and, when it is the
/// cell's provable gate-input identity, under that identity too. The
/// test outcome describes the collection's observations only.
///
/// # Errors
///
/// As [`record`]; also `InvalidInput` when a command observation is not
/// of the source's head and tree, or its artifact bytes are not the ones it
/// cites or do not bind to its cell and run.
pub async fn record_with_commands(
    request: &RecordingRequest,
    commands: &[CommandEvidence],
    git: &dyn GitObjects,
    local: &dyn LocalBytes,
    pending: &PendingStore,
) -> Result<Recorded, EvidenceError> {
    record_carrying(request, commands, &[], git, local, pending).await
}

/// [`record_with_commands`] for a collection that also carries recorded
/// retry chains ([`RetryChain`]): each carried observation is attached as
/// its stored record attached it, and its bytes become bundle members,
/// instead of being read from the run root, which holds only this run's
/// files. A chain of a lint or check joins its cell's record beside the
/// command that retries it. Capture binds the chains to the session's predecessors.
///
/// # Errors
///
/// As [`record_with_commands`]; also `InvalidInput` when the collection does
/// not hold a carried observation byte for byte as it was recorded.
pub(crate) async fn record_carrying(
    request: &RecordingRequest,
    commands: &[CommandEvidence],
    carried: &[RetryChain],
    git: &dyn GitObjects,
    local: &dyn LocalBytes,
    pending: &PendingStore,
) -> Result<Recorded, EvidenceError> {
    validate_context(request)?;
    let parsed = parse_collection(&request.collection, COLLECTION_SIZE_LIMIT).map_err(|problems| {
        let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
        EvidenceError::InvalidInput(format!("the collection: {}", joined.join("; ")))
    })?;
    let source = &request.source;
    if parsed.head() != source.head.0 || parsed.tree() != source.tree.0 {
        return Err(EvidenceError::InvalidInput(format!(
            "the collection is of head {} and tree {}, and the run's source is head {} and tree {}",
            parsed.head(),
            parsed.tree(),
            source.head.0,
            source.tree.0
        )));
    }
    let test = test_outcome(&parsed);
    let PlannedCollection { bytes: collection, parsed, outside: mut outside_plan } =
        planned_collection(&request.plan, request.collection.clone(), parsed)?;

    let mut carried_attachments: BTreeMap<&str, Vec<Attachment>> = BTreeMap::new();
    for chain in carried {
        for observation in chain.observations() {
            let held = parsed.observations().iter().find(|held| held.id() == observation.id());
            if held.is_none_or(|held| held.canonical_bytes() != observation.canonical_bytes()) {
                return Err(EvidenceError::InvalidInput(format!(
                    "the collection does not hold the carried observation {} as it was recorded",
                    observation.id()
                )));
            }
            carried_attachments.entry(observation.id()).or_default();
        }
        for attachment in chain.attachments() {
            carried_attachments.entry(attachment.observation_id.as_str()).or_default().push(attachment.clone());
        }
    }
    let mut files = LocalFiles::new(&request.run_root, local);
    let mut attachments: BTreeMap<&str, Vec<Attachment>> = BTreeMap::new();
    for observation in parsed.observations() {
        let found = match carried_attachments.get(observation.id()) {
            Some(stored) => stored.clone(),
            None => files.attachments(observation).await?,
        };
        attachments.insert(observation.id(), found);
    }
    let mut blobs = files.into_blobs();
    for chain in carried {
        blobs.extend(chain.blobs().iter().map(|(digest, bytes)| (digest.clone(), bytes.clone())));
    }

    let by_cell = by_cell(&parsed);
    let mut descriptors = BTreeMap::new();
    for (cell, observations) in &by_cell {
        let planned = planned_for(&request.plan, cell, observations).expect("the collection holds planned cells only");
        let found = input_descriptors(git, &request.plan, planned, &source.head, &source.tree).await?;
        descriptors.insert(cell.clone(), found);
    }
    let staged = CollectionRecords {
        context: &request.context,
        scope: &request.scope,
        collection: &collection,
        parsed: &parsed,
        attachments: &attachments,
    };
    let (mut targets, mut records) = staged.records(&by_cell, &descriptors)?;

    let mut command_blobs: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut by_command_cell: BTreeMap<CellKey, Vec<&CommandEvidence>> = BTreeMap::new();
    for evidence in commands {
        let body = evidence.observation.body();
        let cell = CellKey { package: body.package.clone(), environment: body.environment.clone(), gate: body.gate.clone() };
        let label = format!("command observation {} of {}/{}/{}", evidence.observation.id(), cell.package, cell.environment, cell.gate);
        if body.head != source.head.0 || body.tree != source.tree.0 || body.repository_id != request.context.repository_id {
            return Err(EvidenceError::InvalidInput(format!("{label} is not of the run's repository, head, and tree")));
        }
        let problems = command_artifact_problems(&evidence.observation, &evidence.status, evidence.completion.as_deref());
        if !problems.is_empty() {
            let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
            return Err(EvidenceError::InvalidInput(format!("{label}: {}", joined.join("; "))));
        }
        by_command_cell.entry(cell).or_default().push(evidence);
    }
    for (cell, evidence) in &by_command_cell {
        let Some(planned) = request.plan.satisfied_by(cell) else {
            outside_plan.insert(cell.clone());
            continue;
        };
        for inputs in input_descriptors(git, &request.plan, planned, &source.head, &source.tree).await? {
            let keyed: Vec<&CommandEvidence> = evidence
                .iter()
                .copied()
                .filter(|evidence| match &inputs {
                    InputDescriptor::Identity(identity) => &evidence.observation.body().gate_input_identity == identity,
                    InputDescriptor::Tree(_) => true,
                    InputDescriptor::Narrowed { .. } | InputDescriptor::NarrowedIdentity { .. } => false,
                })
                .collect();
            if keyed.is_empty() {
                continue;
            }
            let inputs_text = inputs.segments()?.join("/");
            let place = format!("the command record of {}/{}/{} at {inputs_text}", cell.package, cell.environment, cell.gate);
            let mut attachments = Vec::new();
            for evidence in &keyed {
                let body = evidence.observation.body();
                let mut cite = |kind, artifact: &crate::contracts::ArtifactRef, bytes: &[u8]| {
                    let blob = BlobRef::of(bytes);
                    command_blobs.entry(blob.sha256.clone()).or_insert_with(|| bytes.to_vec());
                    attachments.push(Attachment {
                        observation_id: evidence.observation.id().to_owned(),
                        reference_kind: kind,
                        original_reference: artifact.reference.clone(),
                        original_digest: artifact.sha256.clone(),
                        availability: Availability::Available(blob),
                    });
                };
                cite(ReferenceKind::CommandStatus, &body.status, &evidence.status);
                if let (Some(artifact), Some(bytes)) = (&body.completion, &evidence.completion) {
                    cite(ReferenceKind::CommandCompletion, artifact, bytes);
                }
            }
            let retried: Vec<&RetryChain> = carried
                .iter()
                .filter(|chain| keyed.iter().any(|evidence| evidence.observation.body().retry_of.as_deref() == Some(chain.predecessor())))
                .collect();
            attachments.extend(retried.iter().flat_map(|chain| chain.attachments().iter().cloned()));
            let mut runs: BTreeMap<_, Vec<CommandObservation>> = BTreeMap::new();
            for observation in keyed.iter().map(|evidence| &evidence.observation).chain(retried.iter().flat_map(|chain| chain.commands())) {
                runs.entry(observation.body().run.clone()).or_default().push(observation.clone());
            }
            let groups = runs
                .into_values()
                .map(CommandGroup::new)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.into_input_error(&place))?;
            let header = CellRecordHeader {
                repository_id: request.context.repository_id,
                scope: scope_text(&request.scope),
                cell: cell.clone(),
                inputs: inputs_text.clone(),
            };
            let record = CellRecord::new(header, Vec::new(), groups, attachments)
                .map_err(|error| error.into_input_error(&place))?;
            let text = record.to_canonical().map_err(|error| error.into_input_error(&place))?;
            if targets.iter().any(|target: &BundleTarget| target.cell == *cell && target.inputs == inputs_text) {
                return Err(EvidenceError::InvalidInput(format!("{place} is also a test record's key")));
            }
            targets.push(BundleTarget { cell: cell.clone(), inputs: inputs_text, record: MemberRef::of(text.as_bytes()) });
            records.push(text.into_bytes());
        }
    }

    let (manifest, members) = bundle_manifest(&staged, source, targets, records, command_blobs.into_iter().chain(blobs));
    let bundle = pending.stage(manifest, &members)?;
    Ok(Recorded { bundle, test, outside_plan: outside_plan.into_iter().collect() })
}

/// The part of a collection its plan can place.
pub(crate) struct PlannedCollection {
    pub(crate) bytes: Vec<u8>,
    pub(crate) parsed: ParsedCollection,
    /// The cells whose observations were left out.
    pub(crate) outside: BTreeSet<CellKey>,
}

/// `bytes` (parsed as `parsed`) without the observations of cells `plan`
/// does not hold: the plan is what says which inputs a result proves, so
/// there is no truthful key to store them under. The bytes are unchanged
/// when every cell is planned.
pub(crate) fn planned_collection(
    plan: &Plan,
    bytes: Vec<u8>,
    parsed: ParsedCollection,
) -> Result<PlannedCollection, EvidenceError> {
    let mut outside = BTreeSet::new();
    let mut left_out = BTreeSet::new();
    for (cell, observations) in by_cell(&parsed) {
        if planned_for(plan, &cell, &observations).is_none() {
            left_out.extend(observations.iter().map(|observation| observation.id()));
            outside.insert(cell);
        }
    }
    if outside.is_empty() {
        return Ok(PlannedCollection { bytes, parsed, outside });
    }
    let kept = parsed
        .observations()
        .iter()
        .filter(|observation| !left_out.contains(observation.id()))
        .map(|observation| Json::Object(observation.value().clone()))
        .collect();
    let mut document = parsed.value().clone();
    document.insert("observations", Json::Array(kept));
    let document = Json::Object(document);
    let bytes = canonical(&document).into_bytes();
    let parsed = ParsedCollection::from_value(document).map_err(|problems| {
        let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
        EvidenceError::InvalidInput(format!("the collection's planned observations: {}", joined.join("; ")))
    })?;
    Ok(PlannedCollection { bytes, parsed, outside })
}

fn by_cell(parsed: &ParsedCollection) -> BTreeMap<CellKey, Vec<&Observation>> {
    let mut by_cell: BTreeMap<CellKey, Vec<&Observation>> = BTreeMap::new();
    for observation in parsed.observations() {
        let cell = CellKey {
            package: observation.package().to_owned(),
            environment: parsed.environment().to_owned(),
            gate: observation.gate().to_owned(),
        };
        by_cell.entry(cell).or_default().push(observation);
    }
    by_cell
}

/// The planned cell `observations` of `cell` are evidence of.
fn planned_for<'a>(plan: &'a Plan, cell: &CellKey, observations: &[&Observation]) -> Option<&'a PlannedCell> {
    // A run on an environment the plan has no cell for is evidence only
    // of the narrowed cell it was asked to satisfy.
    plan.satisfied_by(cell).filter(|planned| {
        planned.cell == *cell || observations.iter().all(|observation| observation.test_filter() == planned.test_filter)
    })
}

/// One publication attempt of `recorded` through `client`. Never fails: a
/// publication error is the outcome's `publication`, and the run's test
/// outcome is carried through unchanged.
pub async fn publish(client: &EvidenceClient, recorded: &Recorded) -> RunOutcome {
    RunOutcome {
        test: recorded.test,
        bundle_id: recorded.bundle.id().to_owned(),
        publication: client.append(&recorded.bundle).await,
    }
}

/// The test records of one original collection: its observations grouped
/// by cell, each cell recorded under its input keys with every retry
/// predecessor its retained observations reach and the attachments they
/// cite. The import of note evidence builds its records here too, so an
/// imported record is exactly what recording would have written.
pub(crate) struct CollectionRecords<'a> {
    pub(crate) context: &'a RepositoryContext,
    pub(crate) scope: &'a Scope,
    /// The original collection bytes.
    pub(crate) collection: &'a [u8],
    /// The parse of `collection`; records are built from it.
    pub(crate) parsed: &'a ParsedCollection,
    /// Every attachment of each observation, by observation ID.
    pub(crate) attachments: &'a BTreeMap<&'a str, Vec<Attachment>>,
}

impl CollectionRecords<'_> {
    /// One target and canonical record per cell and input key. `by_cell`
    /// holds the observations to record; `descriptors` each cell's input
    /// keys.
    pub(crate) fn records(
        &self,
        by_cell: &BTreeMap<CellKey, Vec<&Observation>>,
        descriptors: &BTreeMap<CellKey, Vec<InputDescriptor>>,
    ) -> Result<(Vec<BundleTarget>, Vec<Vec<u8>>), EvidenceError> {
        let mut targets = Vec::new();
        let mut records = Vec::new();
        let original_sha256 = biscuit_hash::sha256_hash_bytes(self.collection);
        for (cell, observations) in by_cell {
            for inputs in descriptors.get(cell).map_or(&[][..], Vec::as_slice) {
                let keyed: Vec<&Observation> = match inputs {
                    // Only an unfiltered observation that recorded this very
                    // identity is keyed by it; every observation of the cell is
                    // still recorded under its exact tree.
                    InputDescriptor::Identity(identity) => observations
                        .iter()
                        .copied()
                        .filter(|observation| {
                            !observation.cell().contains("test_filter")
                                && observation.gate_input_identity() == Some(identity.as_str())
                        })
                        .collect(),
                    InputDescriptor::NarrowedIdentity { identity, .. } => observations
                        .iter()
                        .copied()
                        .filter(|observation| observation.gate_input_identity() == Some(identity.as_str()))
                        .collect(),
                    _ => observations.clone(),
                };
                if keyed.is_empty() {
                    continue;
                }
                let retained = with_predecessors(self.parsed, &keyed);
                let inputs_text = inputs.segments()?.join("/");
                let place = format!("the record of {}/{}/{} at {inputs_text}", cell.package, cell.environment, cell.gate);
                let ids: Vec<&str> = retained.iter().map(String::as_str).collect();
                let group = CollectionGroup::from_parsed(self.parsed, original_sha256.clone(), self.collection.len() as u64, &ids)
                    .map_err(|error| error.into_input_error(&place))?;
                let cited = ids.iter().flat_map(|id| self.attachments[id].iter().cloned()).collect();
                let header = CellRecordHeader {
                    repository_id: self.context.repository_id,
                    scope: scope_text(self.scope),
                    cell: cell.clone(),
                    inputs: inputs_text.clone(),
                };
                let record = CellRecord::new(header, vec![group], Vec::new(), cited)
                    .map_err(|error| error.into_input_error(&place))?;
                let text = record.to_canonical().map_err(|error| error.into_input_error(&place))?;
                targets.push(BundleTarget { cell: cell.clone(), inputs: inputs_text, record: MemberRef::of(text.as_bytes()) });
                records.push(text.into_bytes());
            }
        }
        Ok((targets, records))
    }
}

/// The bundle manifest of `records`' collection and its members: the
/// original collection, every record, and every retained blob.
pub(crate) fn bundle_manifest(
    records: &CollectionRecords<'_>,
    source: &SourceContext,
    mut targets: Vec<BundleTarget>,
    texts: Vec<Vec<u8>>,
    blobs: impl IntoIterator<Item = (String, Vec<u8>)>,
) -> (PendingManifest, Vec<Vec<u8>>) {
    let collection = MemberRef::of(records.collection);
    let mut members: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    members.insert(collection.sha256.clone(), records.collection.to_vec());
    for (digest, bytes) in blobs {
        members.insert(digest, bytes);
    }
    for text in texts {
        members.insert(biscuit_hash::sha256_hash_bytes(&text), text);
    }
    targets.sort_by(|left, right| (&left.cell, &left.inputs).cmp(&(&right.cell, &right.inputs)));
    let manifest = PendingManifest {
        segment: records.context.segment.clone(),
        repository_id: records.context.repository_id,
        scope: scope_text(records.scope),
        source: source.clone(),
        collection,
        targets,
        // Each key is already its member's digest (every caller computed it
        // from the bytes), and staging rehashes every member against it.
        members: members.iter().map(|(sha256, bytes)| MemberRef { sha256: sha256.clone(), bytes: bytes.len() as u64 }).collect(),
    };
    (manifest, members.into_values().collect())
}

fn validate_context(request: &RecordingRequest) -> Result<(), EvidenceError> {
    let source = &request.source;
    for (what, id) in [("head", &source.head), ("tree", &source.tree)] {
        if id.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!(
                "the source {what} {:?} is not a 40-digit lowercase object ID",
                id.0
            )));
        }
    }
    if source.repository_id == 0 || !source.reference.starts_with("refs/") {
        return Err(EvidenceError::InvalidInput(
            "the source needs a repository ID and a full ref beginning with refs/".to_owned(),
        ));
    }
    if let Scope::Branch { digest } = &request.scope {
        let derived = source
            .reference
            .strip_prefix("refs/heads/")
            .map(|branch| branch_digest(source.repository_id, branch));
        if derived.as_deref() != Some(digest.as_str()) {
            return Err(EvidenceError::InvalidInput(
                "a branch scope must be the digest of the source repository and branch".to_owned(),
            ));
        }
    }
    if !request.run_root.is_absolute() {
        return Err(EvidenceError::InvalidInput(format!(
            "the run root {} is not absolute",
            request.run_root.display()
        )));
    }
    Ok(())
}

fn test_outcome(parsed: &ParsedCollection) -> TestOutcome {
    let observations = parsed.observations();
    if observations.iter().any(|observation| observation.outcome() == "fail") {
        TestOutcome::Failed
    } else if !observations.is_empty()
        && observations.iter().all(|observation| {
            observation.outcome() == "pass"
                && observation.completion() == "complete"
                && observation.run_completion() == "complete"
        })
    {
        TestOutcome::Passed
    } else {
        TestOutcome::Incomplete
    }
}

/// `keyed`'s IDs and every retry predecessor they reach in `parsed`, which a
/// collection group must retain for its retry graph to be complete.
pub(crate) fn with_predecessors(parsed: &ParsedCollection, keyed: &[&Observation]) -> BTreeSet<String> {
    let by_id: HashMap<&str, &Observation> =
        parsed.observations().iter().map(|observation| (observation.id(), observation)).collect();
    let mut retained = BTreeSet::new();
    for observation in keyed {
        let mut cursor = Some(*observation);
        while let Some(current) = cursor {
            if !retained.insert(current.id().to_owned()) {
                break;
            }
            cursor = current.retry_of().and_then(|previous| by_id.get(previous).copied());
        }
    }
    retained
}

/// Where a reference points on this host.
enum Located {
    Path(PathBuf),
    /// Never read here; the reason becomes the attachment's.
    Unreadable(&'static str),
}

/// Resolves `reference` with [`FileReference`]: a relative path within
/// `run_root`, or an absolute path native to this host. An absolute path
/// spelled for another host (a drive path on Unix, a POSIX root on
/// Windows) is never reinterpreted as a path here.
fn locate(run_root: &Path, reference: &str) -> Located {
    let Ok(parsed) = FileReference::new(reference) else {
        return Located::Unreadable("is not a file reference");
    };
    let class = parsed.class();
    if class.recursive {
        return Located::Unreadable("is a search, not a report path");
    }
    match class.kind {
        FileReferenceKind::Absolute if Path::new(reference).is_absolute() => {
            Located::Path(PathBuf::from(reference))
        }
        FileReferenceKind::Absolute => {
            Located::Unreadable("names a path native to another host; it is not read on this one")
        }
        FileReferenceKind::ExplicitRelative | FileReferenceKind::ImplicitRelative => {
            // An empty snapshot: no variable or home reaches a report path.
            let context = FileResolutionContext::from_snapshot(run_root, None, HashMap::new())
                .with_base_dir(run_root);
            match parsed.candidate_plan(&context) {
                Ok(candidates) => match candidates.first() {
                    Some(candidate) => Located::Path(candidate.path().to_path_buf()),
                    None => Located::Unreadable("resolves to nothing under the run root"),
                },
                Err(FileReferenceError::RelativeTreeEscape { .. }) => {
                    Located::Unreadable("leaves the run root")
                }
                Err(_) => Located::Unreadable("cannot be resolved under the run root"),
            }
        }
        _ => Located::Unreadable("is not a report path"),
    }
}

/// Local reads for one recording: each path read at most once, and the
/// bytes of every reference that matched kept as a blob.
struct LocalFiles<'a> {
    run_root: &'a Path,
    local: &'a dyn LocalBytes,
    read: HashMap<PathBuf, Option<Vec<u8>>>,
    blobs: BTreeMap<String, Vec<u8>>,
}

impl<'a> LocalFiles<'a> {
    fn new(run_root: &'a Path, local: &'a dyn LocalBytes) -> Self {
        Self { run_root, local, read: HashMap::new(), blobs: BTreeMap::new() }
    }

    fn into_blobs(self) -> BTreeMap<String, Vec<u8>> {
        self.blobs
    }

    /// The availability of the file `reference` names, given the digest
    /// and (for a report) the length the observation recorded.
    async fn availability(
        &mut self,
        reference: &str,
        digest: &str,
        length: Option<Option<u64>>,
    ) -> Result<Availability, EvidenceError> {
        let unavailable = |reason: &str| Availability::Unavailable { reason: format!("{reference} {reason}") };
        let path = match locate(self.run_root, reference) {
            Located::Path(path) => path,
            Located::Unreadable(reason) => return Ok(unavailable(reason)),
        };
        if !self.read.contains_key(&path) {
            let bytes = self.local.read(&path, MEMBER_LIMIT as u64).await?;
            self.read.insert(path.clone(), bytes);
        }
        let Some(bytes) = &self.read[&path] else {
            return Ok(unavailable("has no local file under the run root"));
        };
        let blob = BlobRef::of(bytes);
        let length_matches = match length {
            None => true,
            Some(recorded) => recorded == Some(blob.bytes),
        };
        if blob.sha256 != digest || !length_matches {
            return Ok(unavailable("has local bytes other than the ones the observation recorded"));
        }
        self.blobs.entry(blob.sha256.clone()).or_insert_with(|| bytes.clone());
        Ok(Availability::Available(blob))
    }

    /// One attachment per report and proof digest `observation` cites. A
    /// reference no attachment can name (a path or digest that is not
    /// Unicode) is left for the record to refuse.
    async fn attachments(&mut self, observation: &Observation) -> Result<Vec<Attachment>, EvidenceError> {
        let mut attachments = Vec::new();
        let attachment = |kind, reference: &str, digest: &str, availability| Attachment {
            observation_id: observation.id().to_owned(),
            reference_kind: kind,
            original_reference: reference.to_owned(),
            original_digest: digest.to_owned(),
            availability,
        };
        if let Some(reports) = observation.value().get("reports").and_then(Json::as_array) {
            for report in reports.iter().filter_map(Json::as_object) {
                let (Some(path), Some(digest)) = (
                    report.get("path").and_then(Json::as_str),
                    report.get("sha256").and_then(Json::as_str),
                ) else {
                    continue;
                };
                let length = report.get("bytes").map(Json::as_u64);
                let availability = self.availability(path, digest, Some(length.flatten())).await?;
                attachments.push(attachment(ReferenceKind::Report, path, digest, availability));
            }
        }
        if let Some(proof) = observation.proof() {
            for (file, kind) in [
                (ProofFile::ExpectedListing, ReferenceKind::ExpectedListing),
                (ProofFile::CompletionRecord, ReferenceKind::CompletionRecord),
            ] {
                let Some(digest) = proof.get(file.field()).and_then(Json::as_str) else {
                    continue;
                };
                let name = file.name(observation.package(), observation.gate());
                let availability = self.availability(&name, digest, None).await?;
                attachments.push(attachment(kind, &name, digest, availability));
            }
        }
        Ok(attachments)
    }
}

/// The verified cell record at one key, or `None` when no index exists.
///
/// # Errors
///
/// `Malformed`/`IncompatibleVersion` for an index or revision that does not
/// validate or is not the one the index names; the store's own errors.
pub async fn read_record(
    store: &dyn ObjectStore,
    keys: &Keys,
    scope: &Scope,
    cell: &CellKey,
    inputs: &InputDescriptor,
) -> Result<Option<CellRecord>, EvidenceError> {
    let index_key = keys.cell_index(scope, cell, inputs)?;
    let Some(body) = store.get(&index_key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(None);
    };
    let bytes = body.bytes().await?;
    let index = CellIndex::load(&bytes).map_err(|error| error.into_stored_error(&index_key.0))?;
    let revision = index.revision_key(keys, scope, cell, inputs, &index_key)?;
    let malformed = |reason: String| EvidenceError::Malformed { key: index_key.0.clone(), reason };
    let Some(body) = store.get(&revision, RECORD_SIZE_LIMIT as u64).await? else {
        return Err(malformed(format!("names revision {}, which is absent", revision.0)));
    };
    let content = body.bytes().await?;
    index.verify_record(&content, keys.repository_id, scope, cell, inputs)
        .map(Some)
        .map_err(|error| error.into_stored_error(&revision.0))
}

/// `observation_notes.retry_predecessor` over the bucket: the one
/// unsuperseded whole-tier observation of `cell` that `scope`'s exact-tree
/// record holds from a run at `head`, which a run of the cell starting
/// now retries. `None` when there is no record, no such observation, or
/// several (which are themselves unordered).
///
/// `scope` is the one the retry records under ([`tested_scope`]), so the
/// chain it carries resolves inside the record it joins.
///
/// # Errors
///
/// As [`read_record`].
pub async fn recorded_retry_predecessor(
    store: &dyn ObjectStore,
    context: &RepositoryContext,
    scope: &Scope,
    cell: &CellKey,
    head: &ObjectId,
    tree: &ObjectId,
) -> Result<Option<String>, EvidenceError> {
    let keys = Keys::new(context);
    let inputs = InputDescriptor::Tree(tree.clone());
    let Some(record) = read_record(store, &keys, scope, cell, &inputs).await? else {
        return Ok(None);
    };
    let observations: Vec<Observation> = record
        .groups()
        .iter()
        .filter(|group| group.head() == head.0 && group.environment() == cell.environment)
        .flat_map(|group| group.observations().iter().cloned())
        .collect();
    Ok(retry_predecessor(&observations, &cell.package, &cell.gate))
}

/// The scope and source ref a run of `head` records under, from the
/// commit's repository context rather than from who produced it: `main`
/// when `main` (the caller's verified `origin/main` commit) reaches `head`,
/// otherwise the named same-repository `branch`'s scope. A branch
/// submission is still stored on `main` by ingestion once `main` reaches
/// its commit, and under its branch only once that branch does.
///
/// # Errors
///
/// `InvalidInput` when `main` does not reach `head` and no branch other
/// than `main` is named: such a head has no scope it can truthfully claim.
/// `git`'s own errors are returned as they are.
pub async fn tested_scope(
    context: &RepositoryContext,
    git: &dyn GitObjects,
    head: &ObjectId,
    main: Option<&ObjectId>,
    branch: Option<&str>,
) -> Result<(Scope, String), EvidenceError> {
    let short = &head.0[..head.0.len().min(9)];
    if let Some(main) = main
        && git.is_ancestor(head, main).await? == Some(true)
    {
        return Ok((Scope::Main, "refs/heads/main".to_owned()));
    }
    let reach = if main.is_some() { "origin/main does not reach it" } else { "origin/main does not resolve" };
    match branch {
        Some("main") => Err(EvidenceError::InvalidInput(format!(
            "{short} is on a local main that {reach}, so it is not main's history; push it or test a branch"
        ))),
        Some(name) if !name.is_empty() => Ok((
            Scope::Branch { digest: branch_digest(context.repository_id, name) },
            format!("refs/heads/{name}"),
        )),
        _ => Err(EvidenceError::InvalidInput(format!(
            "{short} has no verified scope: {reach} and the run names no branch"
        ))),
    }
}

/// [`LocalBytes`] over this host's filesystem.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeFiles;

#[async_trait]
impl LocalBytes for NativeFiles {
    /// `Ok(None)` for a path that does not exist or is not a file.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a file over `limit`; `Unavailable` when an
    /// existing file cannot be read.
    async fn read(&self, path: &Path, limit: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        let unreadable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        let metadata = match std::fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(unreadable(error)),
        };
        if !metadata.is_file() {
            return Ok(None);
        }
        if metadata.len() > limit {
            return Err(EvidenceError::InvalidInput(format!(
                "{} is {} bytes, over the {limit}-byte member limit",
                path.display(),
                metadata.len()
            )));
        }
        std::fs::read(path).map(Some).map_err(unreadable)
    }
}
