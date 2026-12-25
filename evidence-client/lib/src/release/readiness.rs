//! Readiness: one evaluation of every non-gap plan cell on `main/`, then the
//! exact record each passing cell rests on, read again by point lookup and
//! verified, so authorization can pin those bytes.
//!
//! Test cells (and a check its L1 covers) are decided by
//! `qualification::evaluate`; lint and the remaining check cells by
//! `qualification::resolve_command_proofs` over the same records' command
//! groups. A version-1 legacy receipt never counts: it cannot be pinned as
//! a cell record.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::client::Services;
use crate::contracts::{
    BlobRef, CONTROL_DOCUMENT_LIMIT, CellIndex, CellRecord, CommandGroup, ContentRef, Document,
    ENVIRONMENTS, MEMBER_LIMIT, RECORD_SIZE_LIMIT, ReferenceKind,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, Keys, RepositoryContext, Scope};
use crate::qualification::{
    CellDecision, CellState, CommandArtifacts, CommandPolicy, FRESHNESS_ROUNDS, VerificationRequest,
    VerificationResult, input_descriptors, resolve_command_proofs,
};
use crate::storage::{ETag, ObjectKey, ObjectStore};

use super::{
    CellEvidence, EnvironmentReadiness, ReadinessReport, ReleaseCell, ReleaseCellState,
    ReleaseRequest, VerifiedRecord, Verdict,
};

pub(super) async fn ready(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
) -> Result<ReadinessReport, EvidenceError> {
    request.check_context(context)?;
    let mut report = empty(request);
    if request.candidates().is_empty() {
        report.verdict = Verdict::NothingToRelease;
        return Ok(report);
    }
    let head = request.evidence_head();
    let Some(tree) = services.git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} is not a commit in this repository",
            head.0
        )));
    };
    report.tree = Some(tree.clone());
    for round in 1..=FRESHNESS_ROUNDS {
        if let Some(mut decided) = attempt(context, services, request, &tree, report.clone()).await? {
            decided.rounds = round;
            return Ok(decided);
        }
    }
    Ok(outage(
        request,
        report,
        format!("evidence changed while it was read in each of {FRESHNESS_ROUNDS} readiness rounds"),
        FRESHNESS_ROUNDS,
    ))
}

fn empty(request: &ReleaseRequest) -> ReadinessReport {
    ReadinessReport {
        verdict: Verdict::NotReady,
        head: request.evidence_head().clone(),
        tree: None,
        plan: ContentRef::of(request.plan_bytes()),
        policy_digest: crate::git_inputs::policy_digest().to_owned(),
        candidates: request.candidates().to_vec(),
        cells: Vec::new(),
        environments: Vec::new(),
        consulted: Vec::new(),
        rounds: 0,
        unavailable: None,
        records: BTreeMap::new(),
    }
}

/// Every evaluated cell unavailable, gaps still gaps: storage did not answer.
fn outage(request: &ReleaseRequest, mut report: ReadinessReport, why: String, rounds: u32) -> ReadinessReport {
    report.cells = request
        .plan()
        .cells()
        .iter()
        .map(|planned| match request.gaps().get(&planned.cell) {
            Some(gap) => cell(&planned.cell, ReleaseCellState::Gap, vec![gap.clone()]),
            None => cell(
                &planned.cell,
                ReleaseCellState::Unavailable,
                vec![format!("evidence-unavailable: {why}")],
            ),
        })
        .collect();
    report.environments = environments(request, &report.cells);
    report.verdict = Verdict::NotReady;
    report.unavailable = Some(why);
    report.rounds = rounds;
    report
}

fn cell(key: &CellKey, state: ReleaseCellState, reasons: Vec<String>) -> ReleaseCell {
    ReleaseCell { cell: key.clone(), state, reasons, evidence: None }
}

/// Errors that mean storage or the forge could not answer, which make a
/// readiness report unavailable rather than failing it.
fn is_outage(error: &EvidenceError) -> bool {
    !matches!(
        error,
        EvidenceError::InvalidInput(_) | EvidenceError::IncompatibleVersion { .. }
    )
}

/// A record read again through its index at the version evaluation saw.
struct Snapshot {
    etag: ETag,
    revision: ObjectKey,
    record: CellRecord,
    verified: VerifiedRecord,
}

/// What reading the snapshots found.
enum Snapshots {
    Read(BTreeMap<ObjectKey, Snapshot>),
    /// An index changed after evaluation read it: run another round.
    Changed,
}

/// One readiness round; `Ok(None)` when evidence changed while it was read.
async fn attempt(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
    tree: &ObjectId,
    mut report: ReadinessReport,
) -> Result<Option<ReadinessReport>, EvidenceError> {
    let plan = request.plan();
    let head = request.evidence_head();
    let evaluated: Vec<CellKey> = plan
        .cells()
        .iter()
        .map(|planned| planned.cell.clone())
        .filter(|key| !request.gaps().contains_key(key))
        .collect();
    let result = if evaluated.is_empty() {
        VerificationResult::default()
    } else {
        let verification = VerificationRequest::new(context.clone(), Scope::Main, head.clone(), plan.clone(), evaluated)?;
        match crate::qualification::evaluate(context, services, &verification).await {
            Ok(result) => result,
            Err(error) if is_outage(&error) => return Ok(Some(outage(request, report, error.to_string(), 1))),
            Err(error) => return Err(error),
        }
    };
    let keys = Keys::new(context);
    let mut reader = Reader { store: services.store.as_ref(), keys: &keys, blobs: HashMap::new() };
    let snapshots = match reader.snapshots(&result).await {
        Ok(Snapshots::Read(snapshots)) => snapshots,
        Ok(Snapshots::Changed) => return Ok(None),
        Err(error) if is_outage(&error) => return Ok(Some(outage(request, report, error.to_string(), 1))),
        Err(error) => return Err(error),
    };

    let decisions: BTreeMap<&CellKey, &CellDecision> =
        result.decisions.iter().map(|decision| (&decision.cell, decision)).collect();
    let mut cells = Vec::with_capacity(plan.cells().len());
    for planned in plan.cells() {
        let key = &planned.cell;
        if let Some(gap) = request.gaps().get(key) {
            cells.push(cell(key, ReleaseCellState::Gap, vec![gap.clone()]));
            continue;
        }
        let decision = decisions.get(key).expect("every evaluated cell has a decision");
        if decision.reasons.iter().any(|reason| reason.starts_with("malformed-record")) {
            cells.push(cell(key, ReleaseCellState::Unavailable, decision.reasons.clone()));
            continue;
        }
        let command = key.gate == "lint" || (key.gate == "check" && decision.state != CellState::Accepted);
        let decided = if command {
            match reader.command_cell(services, request, tree, key, decision, &snapshots).await {
                Ok(decided) => decided,
                Err(error) if is_outage(&error) => return Ok(Some(outage(request, report, error.to_string(), 1))),
                Err(error) => return Err(error),
            }
        } else {
            test_cell(key, decision, &snapshots)
        };
        cells.push(decided);
    }

    // Only the records a pass cites are pinned.
    let cited: BTreeSet<&ObjectKey> =
        cells.iter().filter_map(|decided| decided.evidence.as_ref().map(|evidence| &evidence.index)).collect();
    report.records = snapshots
        .iter()
        .filter(|(index, _)| cited.contains(index))
        .map(|(index, snapshot)| (index.clone(), snapshot.verified.clone()))
        .collect();
    report.environments = environments(request, &cells);
    let every_pass = cells.iter().all(|decided| decided.state == ReleaseCellState::Pass);
    let coverage = report.environments.iter().all(|row| !row.no_required_cells);
    report.verdict = if every_pass && coverage { Verdict::Ready } else { Verdict::NotReady };
    report.cells = cells;
    report.consulted = result.consulted;
    Ok(Some(report))
}

/// A test cell, or a check its L1 covers, from evaluation's decision.
fn test_cell(key: &CellKey, decision: &CellDecision, snapshots: &BTreeMap<ObjectKey, Snapshot>) -> ReleaseCell {
    match decision.state {
        CellState::Accepted => {}
        CellState::Missing => return cell(key, ReleaseCellState::Missing, decision.reasons.clone()),
        CellState::Unavailable => return cell(key, ReleaseCellState::Unavailable, decision.reasons.clone()),
        CellState::Rejected => {
            return cell(key, rejected_state(&decision.reasons, decision.blocker.is_some()), decision.reasons.clone());
        }
    }
    let linked = decision
        .evidence
        .as_ref()
        .and_then(|evidence| evidence.get("evidence"))
        .and_then(|evidence| evidence.as_object());
    let field = |name: &str| linked.and_then(|linked| linked.get(name)).and_then(|value| value.as_str());
    let (Some(revision), Some(observation)) = (field("revision"), field("observation")) else {
        let label = format!("{}/{}/{}", key.package, key.environment, key.gate);
        return cell(
            key,
            ReleaseCellState::Missing,
            vec![format!(
                "legacy-receipt: {label} is accepted only through a version-1 receipt, which cannot be \
                 pinned as a cell record and does not count for release"
            )],
        );
    };
    let Some((index, snapshot)) = snapshots.iter().find(|(_, snapshot)| snapshot.revision.0 == revision) else {
        return cell(
            key,
            ReleaseCellState::Unavailable,
            vec![format!("record-unavailable: the revision {revision} the pass rests on could not be read again")],
        );
    };
    let Some(blobs) = snapshot.record.proof_blobs(observation) else {
        return cell(
            key,
            ReleaseCellState::Unavailable,
            vec![format!("record-unavailable: {revision} no longer holds the proof of {observation}")],
        );
    };
    passed(key, decision.reasons.clone(), observation, index, snapshot, blobs.into_iter().cloned().collect())
}

fn passed(
    key: &CellKey,
    reasons: Vec<String>,
    observation: &str,
    index: &ObjectKey,
    snapshot: &Snapshot,
    blobs: Vec<BlobRef>,
) -> ReleaseCell {
    let mut blobs: Vec<ContentRef> =
        blobs.into_iter().map(|blob| ContentRef { sha256: blob.sha256, bytes: blob.bytes }).collect();
    blobs.sort();
    blobs.dedup();
    ReleaseCell {
        cell: key.clone(),
        state: ReleaseCellState::Pass,
        reasons,
        evidence: Some(CellEvidence {
            observation: observation.to_owned(),
            index: index.clone(),
            index_etag: snapshot.etag.clone(),
            revision: snapshot.revision.clone(),
            record: ContentRef::of(&snapshot.verified.bytes),
            blobs,
        }),
    }
}

/// A refused cell: conflicting results, a failure that blocks it, or no
/// qualifying evidence.
fn rejected_state(reasons: &[String], blocked: bool) -> ReleaseCellState {
    if reasons.iter().any(|reason| reason.starts_with("conflicting-evidence")) {
        ReleaseCellState::Conflict
    } else if blocked || reasons.iter().any(|reason| reason.starts_with("failed-cell")) {
        ReleaseCellState::Fail
    } else {
        ReleaseCellState::Missing
    }
}

/// Each package of the plan or the publication scope, on every environment.
/// A publication package with no cell on an environment is reported, never
/// skipped; a consumer without cells there is simply absent.
fn environments(request: &ReleaseRequest, cells: &[ReleaseCell]) -> Vec<EnvironmentReadiness> {
    let mut packages: BTreeSet<&str> = cells.iter().map(|decided| decided.cell.package.as_str()).collect();
    packages.extend(request.packages.iter().map(String::as_str));
    let mut rows = Vec::new();
    for package in packages {
        let candidate = request.packages.iter().any(|name| name == package);
        for environment in ENVIRONMENTS {
            let here: Vec<&ReleaseCell> = cells
                .iter()
                .filter(|decided| decided.cell.package == package && decided.cell.environment == *environment)
                .collect();
            if here.is_empty() && !candidate {
                continue;
            }
            let state = here.iter().map(|decided| decided.state).max().unwrap_or(ReleaseCellState::Missing);
            rows.push(EnvironmentReadiness {
                package: package.to_owned(),
                environment: (*environment).to_owned(),
                state,
                cells: here.len(),
                no_required_cells: here.is_empty(),
            });
        }
    }
    rows
}

struct Reader<'a> {
    store: &'a dyn ObjectStore,
    keys: &'a Keys,
    /// Blobs read in this round by SHA-256: their bytes when they match.
    blobs: HashMap<String, Option<Vec<u8>>>,
}

impl Reader<'_> {
    /// Rereads every present index evaluation consulted, and the revision it
    /// names. An index whose ETag moved means another round; a record that
    /// does not verify is left out, and any pass resting on it is then
    /// unavailable.
    async fn snapshots(&self, result: &VerificationResult) -> Result<Snapshots, EvidenceError> {
        let mut snapshots = BTreeMap::new();
        for consulted in &result.consulted {
            let (Some(etag), Some(coordinates)) = (&consulted.etag, self.keys.parse_index(&consulted.key)) else {
                continue;
            };
            let Some(body) = self.store.get(&consulted.key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
                return Ok(Snapshots::Changed);
            };
            if &body.meta.etag != etag {
                return Ok(Snapshots::Changed);
            }
            let Some(bytes) = tolerant(body.bytes().await)? else {
                continue;
            };
            let Ok(index) = CellIndex::load(&bytes) else {
                continue;
            };
            let Ok(revision) = index.revision_key(self.keys, &Scope::Main, &coordinates.cell, &coordinates.inputs, &consulted.key) else {
                continue;
            };
            let Some(body) = self.store.get(&revision, RECORD_SIZE_LIMIT as u64).await? else {
                continue;
            };
            let Some(bytes) = tolerant(body.bytes().await)? else {
                continue;
            };
            let Ok(record) = index.verify_record(&bytes, self.keys.repository_id, &Scope::Main, &coordinates.cell, &coordinates.inputs) else {
                continue;
            };
            snapshots.insert(
                consulted.key.clone(),
                Snapshot {
                    etag: etag.clone(),
                    revision,
                    record,
                    verified: VerifiedRecord { cell: coordinates.cell, inputs: coordinates.inputs, bytes },
                },
            );
        }
        Ok(Snapshots::Read(snapshots))
    }

    /// A lint cell, or a check its L1 does not cover, from the command
    /// observations of its `main/` records.
    async fn command_cell(
        &mut self,
        services: &Services,
        request: &ReleaseRequest,
        tree: &ObjectId,
        key: &CellKey,
        decision: &CellDecision,
        snapshots: &BTreeMap<ObjectKey, Snapshot>,
    ) -> Result<ReleaseCell, EvidenceError> {
        let plan = request.plan();
        let head = request.evidence_head();
        let planned = plan.cell(key).expect("a plan cell");
        let mut indexes = Vec::new();
        for descriptor in input_descriptors(services.git.as_ref(), plan, planned, head, tree).await? {
            indexes.push(self.keys.cell_index(&Scope::Main, key, &descriptor)?);
        }
        let mut groups: Vec<CommandGroup> = Vec::new();
        let mut artifacts: BTreeMap<String, CommandArtifacts> = BTreeMap::new();
        let mut artifact_blobs: BTreeMap<String, Vec<BlobRef>> = BTreeMap::new();
        for index in &indexes {
            let Some(snapshot) = snapshots.get(index) else {
                continue;
            };
            for group in snapshot.record.command_groups() {
                groups.push(group.clone());
                for observation in group.observations() {
                    let entry = artifacts.entry(observation.id().to_owned()).or_default();
                    for attachment in snapshot.record.attachments_of(observation.id()) {
                        let Some(blob) = attachment.proof() else {
                            continue;
                        };
                        let slot = match attachment.reference_kind {
                            ReferenceKind::CommandStatus => &mut entry.status,
                            ReferenceKind::CommandCompletion => &mut entry.completion,
                            _ => continue,
                        };
                        if let Some(bytes) = self.blob(blob).await? {
                            *slot = Some(bytes);
                            artifact_blobs.entry(observation.id().to_owned()).or_default().push(blob.clone());
                        }
                    }
                }
            }
        }
        let proof =
            resolve_command_proofs(plan, head, key, &groups, &artifacts, services.git.as_ref(), CommandPolicy::Release)
                .await?;
        let mut reasons: Vec<String> = if key.gate == "check" { decision.reasons.clone() } else { Vec::new() };
        reasons.extend(proof.reasons.iter().cloned());
        let Some(observation) = proof.observation.as_deref().filter(|_| proof.state == CellState::Accepted) else {
            let state = match proof.state {
                CellState::Rejected => rejected_state(&reasons, false),
                CellState::Unavailable => ReleaseCellState::Unavailable,
                CellState::Missing | CellState::Accepted => ReleaseCellState::Missing,
            };
            return Ok(cell(key, state, reasons));
        };
        let holder = indexes.iter().find_map(|index| {
            let snapshot = snapshots.get(index)?;
            snapshot
                .record
                .command_groups()
                .iter()
                .any(|group| group.observations().iter().any(|held| held.id() == observation))
                .then_some((index, snapshot))
        });
        let Some((index, snapshot)) = holder else {
            return Ok(cell(
                key,
                ReleaseCellState::Unavailable,
                vec![format!("record-unavailable: the record holding {observation} could not be read again")],
            ));
        };
        // An accepted proof read both artifacts; without them nothing could be pinned.
        let Some(mut blobs) = artifact_blobs.remove(observation) else {
            return Ok(cell(
                key,
                ReleaseCellState::Unavailable,
                vec![format!("record-unavailable: the artifacts proving {observation} could not be read again")],
            ));
        };
        let Some(supplemental) = snapshot.record.supplemental_blobs(observation) else {
            return Ok(cell(
                key,
                ReleaseCellState::Unavailable,
                vec![format!("record-unavailable: the attempt proof of {observation} cites bytes that are unavailable")],
            ));
        };
        blobs.extend(supplemental.into_iter().cloned());
        Ok(passed(key, reasons, observation, index, snapshot, blobs))
    }

    /// The bytes of `blob` when the stored object is exactly it.
    async fn blob(&mut self, blob: &BlobRef) -> Result<Option<Vec<u8>>, EvidenceError> {
        if let Some(known) = self.blobs.get(&blob.sha256) {
            return Ok(known.clone());
        }
        let found = match self.store.get(&self.keys.blob(&blob.sha256)?, MEMBER_LIMIT as u64).await? {
            None => None,
            Some(body) => tolerant(body.bytes().await)?.filter(|bytes| blob.matches(bytes)),
        };
        self.blobs.insert(blob.sha256.clone(), found.clone());
        Ok(found)
    }
}

/// A body that is over its limit reads as unusable (`None`), not an error.
fn tolerant(read: Result<Vec<u8>, EvidenceError>) -> Result<Option<Vec<u8>>, EvidenceError> {
    match read {
        Ok(bytes) => Ok(Some(bytes)),
        Err(EvidenceError::Malformed { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}
