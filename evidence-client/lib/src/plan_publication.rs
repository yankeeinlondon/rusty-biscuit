//! Shared selections: publishing one under the protected writer, and
//! collecting every candidate a reader may reuse for a planning context.
//!
//! - [`check_selection`] is the one check of a claim against the selection
//!   bytes it names. Inbox payload validation, hosted ingestion, and
//!   [`publish_selection`] all call it, so a reader of an open submission
//!   and the writer that later publishes it accept exactly the same bytes.
//! - [`publish_selection`] stores the bytes first, then creates the lookup
//!   record only if absent. A disagreeing selection for the same context
//!   leaves the lookup intact and records the immutable conflict marker.
//! - [`publish_commit_plan`] stores the one list of tests of a pushed commit;
//!   a second, different list for the commit is an error.
//! - [`collect_candidates`] gathers the published lookup, the conflict
//!   marker, and eligible open submissions into a
//!   [`LookupSnapshot`] for admission, which the planner performs.
//! - [`publish_submission_selection`] and [`collect_run_selection`] derive
//!   the producer of an inbox submission or a trusted `main` run.
//!
//! The behavior is described in `evidence-client/docs/storage.md`
//! (selections), `docs/inbox.md`, and `docs/hosted.md`.

use bytes::Bytes;

use crate::canonical::Json;
use crate::contracts::Document;
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::hosted::{
    self, IngestFailure, MAIN_BRANCH, PRISTINE_SELECTION_ARTIFACT, PRISTINE_SELECTION_CLAIM, PRISTINE_SELECTION_MEMBER,
    RunArtifacts, WRITES_REFUSED_ARTIFACT,
};
use crate::keys::{Keys, RepositoryContext};
use crate::pending::MemberRef;
use crate::plan_contract::transport::{
    Candidate, CandidateSource, CommitPlan, ConflictingSelection, LookupSnapshot, PlanConflict, PlanEnvelope, Producer, ProducerKind,
    SelectionClaim,
};
use crate::plan_contract::{PolicyDate, READABLE_PLAN_SCHEMA_VERSIONS, canonical_plan, load_plan, validate_resolved_plan};
use crate::provenance::InboxForge;
use crate::qualification::{PLAN_SIZE_LIMIT, VerifiedInbox};
use crate::retention::reverify_plan;
use crate::storage::plans::{get_commit_record, get_conflict, get_lookup, get_plan, put_plan};
use crate::storage::{ObjectStore, PutOutcome};

/// The events of a `main` run whose pristine selection may be shared: the
/// post-merge push and an admitted manual dispatch. A scheduled run is not
/// a selection source.
pub const SELECTION_EVENTS: [&str; 2] = ["push", "workflow_dispatch"];

fn invalid(detail: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(detail.into())
}

/// Whether `selection` is exactly what `claim` names and a selection a
/// reader may plan with: the claim's own invariants hold, the bytes have the
/// claim's SHA-256 and length, and they are the canonical text of a readable
/// resolved plan of the claimed generation that validates on the claim's
/// policy date and plans the claim's head.
///
/// # Errors
///
/// `InvalidInput` naming the first rule the pair breaks.
pub fn check_selection(claim: &SelectionClaim, selection: &[u8]) -> Result<(), EvidenceError> {
    claim.to_canonical().map_err(|error| error.into_input_error("selection claim"))?;
    if MemberRef::of(selection) != (MemberRef { sha256: claim.selection_sha256.clone(), bytes: claim.selection_bytes }) {
        return Err(invalid("the selection bytes do not have the claim's selection_sha256 and selection_bytes"));
    }
    let plan = checked_plan(selection, claim.policy_evaluated_on)?;
    let root = plan.as_object().expect("a loaded plan is an object");
    if root.get("schema_version").and_then(Json::as_u64) != Some(u64::from(claim.context.resolved_plan_version)) {
        return Err(invalid("selection: the plan is not the claim's resolved_plan_version"));
    }
    if root.get("head").and_then(Json::as_str) != Some(claim.context.head.0.as_str()) {
        return Err(invalid("selection: the plan's head is not the claim's head"));
    }
    Ok(())
}

/// `selection` as a resolved plan of a readable generation that is in its
/// canonical text and valid on `today`.
fn checked_plan(selection: &[u8], today: PolicyDate) -> Result<Json, EvidenceError> {
    let plan = load_plan(selection, READABLE_PLAN_SCHEMA_VERSIONS).map_err(|problem| invalid(format!("selection: {problem}")))?;
    if canonical_plan(&plan).as_bytes() != selection {
        return Err(invalid("selection: the bytes are not the resolved plan's canonical text"));
    }
    let problems = validate_resolved_plan(&plan, today, false);
    if !problems.is_empty() {
        return Err(invalid(format!("selection: {}", problems.join("; "))));
    }
    Ok(plan)
}

/// Store `plan`, the one list of tests of the commit it plans, and return its
/// record. The list is stored before the record that names it. Storing the
/// same list again returns the record already there.
///
/// The list must be the planner's own, before any cell was marked as already
/// proven: what is proven changes while the commit's list does not.
///
/// # Errors
///
/// `InvalidInput` for bytes that are not such a list, valid on `today`;
/// `Integrity`, naming both lists, when the commit already has a different
/// one, which stays; `Unavailable` when the write cannot be read back; the
/// store's own errors.
pub async fn publish_commit_plan(
    store: &dyn ObjectStore, keys: &Keys, plan: &[u8], today: PolicyDate, now_secs: u64,
) -> Result<CommitPlan, EvidenceError> {
    let document = checked_plan(plan, today)?;
    let root = document.as_object().expect("a loaded plan is an object");
    if root.get("accepted_evidence").is_none_or(|accepted| !matches!(accepted, Json::Array(found) if found.is_empty())) {
        return Err(invalid("the list already credits earlier results; store the list the planner computed before any result was reused"));
    }
    let head = root.get("head").and_then(Json::as_str).expect("a valid plan names its head");
    let head = ObjectId(head.to_owned());
    let key = keys.commit_plan(&head.0)?;
    let plan_sha256 = put_plan(store, keys, plan).await?;
    let record = CommitPlan { head: head.clone(), plan_sha256: plan_sha256.clone(), recorded_at: now_secs };
    let text = record.to_canonical().map_err(|error| error.into_input_error(&key.0))?;
    match store.put_create(&key, Bytes::from(text)).await {
        // A lost response may have committed: decide from what is stored.
        Ok(PutOutcome::Written(_) | PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {}
        Err(error) => return Err(error),
    }
    let stored = get_commit_record(store, keys, &head).await?.ok_or_else(|| {
        EvidenceError::Unavailable(format!("{}: the write was refused or lost and no record is readable there", key.0))
    })?;
    if stored.plan_sha256 != plan_sha256 {
        return Err(EvidenceError::Integrity(format!(
            "{}: commit {} already has list {}, and this one is {plan_sha256}; a commit has one list, so the stored one stays",
            key.0, head.0, stored.plan_sha256
        )));
    }
    // A sweep may have deleted the bytes as unreferenced before the record
    // that now cites them was written.
    reverify_plan(store, keys, &plan_sha256, plan).await?;
    Ok(stored)
}

/// What a durable publication established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishOutcome {
    /// This publication's lookup record is stored.
    Published,
    /// A lookup record for the context already names the same selection
    /// (possibly from another producer); it is left as it was.
    AlreadyPublished,
    /// The stored lookup names another selection. It is left intact, and
    /// this conflict marker (the one stored, which may be an earlier
    /// writer's) disables shared reuse of the context.
    Conflicted(PlanConflict),
}

impl PublishOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::AlreadyPublished => "already_published",
            Self::Conflicted(_) => "conflicted",
        }
    }
}

/// Publish `selection` for `claim` as `producer`: store the bytes, then
/// create the lookup record if absent, then read back what is stored.
///
/// The caller holds the protected writer credential and has checked the
/// current authority (`require_live_r2` in the CLI). An interrupted call
/// leaves at most unreferenced selection bytes or a complete lookup; a
/// retry, by this or any producer of the same selection, succeeds. A
/// lookup naming another selection is never replaced: the conflict marker
/// is created instead, also create-only, with `now_secs` as its time.
///
/// Success means the selection bytes are stored under their digest, and the
/// lookup names them or the context's marker is stored; both are reread
/// before returning.
///
/// # Errors
///
/// `InvalidInput` for a claim and bytes [`check_selection`] refuses, or a
/// claim of another repository; `Unavailable` when a write's outcome cannot
/// be read back; `Integrity`, `Malformed`, or `Missing` when what is stored
/// does not establish durability; the store's own errors. An error never
/// means the publication may be acknowledged.
pub async fn publish_selection(
    store: &dyn ObjectStore, keys: &Keys, claim: &SelectionClaim, selection: &[u8], producer: Producer, now_secs: u64,
) -> Result<PublishOutcome, EvidenceError> {
    check_selection(claim, selection)?;
    if claim.context.repository_id != keys.repository_id {
        return Err(invalid("the selection claim names another repository"));
    }
    let context_sha256 = claim.context_sha256().map_err(|error| error.into_input_error("selection claim"))?;
    let envelope = claim.clone().publish(producer);
    let text = envelope.to_canonical().map_err(|error| error.into_input_error("lookup record"))?;
    put_plan(store, keys, selection).await?;

    let key = keys.plan_context(&context_sha256)?;
    let wrote = match store.put_create(&key, Bytes::from(text)).await {
        Ok(PutOutcome::Written(_)) => true,
        // A lost response may have committed: decide from what is stored.
        Ok(PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => false,
        Err(error) => return Err(error),
    };
    let (stored, _) = get_lookup(store, keys, &context_sha256).await?.ok_or_else(|| {
        EvidenceError::Unavailable(format!("{}: the lookup write was refused or lost and no record is readable there", key.0))
    })?;
    let outcome = if stored.claim.selection_sha256 == claim.selection_sha256 {
        if wrote || stored == envelope { PublishOutcome::Published } else { PublishOutcome::AlreadyPublished }
    } else {
        PublishOutcome::Conflicted(record_conflict(store, keys, &context_sha256, &stored, &envelope, now_secs).await?)
    };
    match get_plan(store, keys, &claim.selection_sha256).await? {
        Some(bytes) if bytes == selection => Ok(outcome),
        Some(_) => Err(EvidenceError::Integrity(format!("{}: the stored selection changed", keys.plan(&claim.selection_sha256)?.0))),
        None => Err(EvidenceError::Missing(keys.plan(&claim.selection_sha256)?.0)),
    }
}

async fn record_conflict(
    store: &dyn ObjectStore, keys: &Keys, context_sha256: &str, published: &PlanEnvelope, conflicting: &PlanEnvelope,
    now_secs: u64,
) -> Result<PlanConflict, EvidenceError> {
    let marker = PlanConflict {
        context_sha256: context_sha256.to_owned(),
        published: ConflictingSelection {
            selection_sha256: published.claim.selection_sha256.clone(), producer: published.producer.clone(),
        },
        conflicting: ConflictingSelection {
            selection_sha256: conflicting.claim.selection_sha256.clone(), producer: conflicting.producer.clone(),
        },
        recorded_at: now_secs,
    };
    let key = keys.plan_conflict(context_sha256)?;
    let text = marker.to_canonical().map_err(|error| error.into_input_error(&key.0))?;
    match store.put_create(&key, Bytes::from(text)).await {
        Ok(PutOutcome::Written(_) | PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {}
        Err(error) => return Err(error),
    }
    get_conflict(store, keys, context_sha256).await?.ok_or_else(|| {
        EvidenceError::Unavailable(format!("{}: the conflict marker write was refused or lost and no marker is readable there", key.0))
    })
}

/// Every candidate for `context_sha256` a reader can see, for admission.
///
/// With a `store` (a read credential), the lookup record, its selection
/// bytes, and the conflict marker are read. The selection bytes are read raw
/// up to [`PLAN_SIZE_LIMIT`] and not verified here: admission checks them,
/// so a corrupt object reaches it as an invalid candidate. An absent object
/// is `selection: None`; an object past the bound is reported as empty
/// bytes, which match no claim. Every store error (transient, authorization,
/// an invalid stored record or marker) is an `unavailable` line, never an
/// empty result. Without a store only `open` submissions are consulted.
///
/// `open` is the verified batch of inbox discovery; only an attributed,
/// validated submission can be passed, so an untrusted or malformed one can
/// neither be a candidate nor create a conflict. A submission contributes
/// when its provenance names its exact ref and commit in `keys`'
/// repository and its claim's context digest is `context_sha256`.
pub async fn collect_candidates(
    store: Option<&dyn ObjectStore>, keys: &Keys, context_sha256: &str, open: &[VerifiedInbox],
) -> LookupSnapshot {
    let mut snapshot = LookupSnapshot::default();
    if let Some(store) = store {
        match get_lookup(store, keys, context_sha256).await {
            Ok(Some((envelope, _))) => match read_selection(store, keys, &envelope.claim.selection_sha256).await {
                Ok(selection) => snapshot.candidates.push(Candidate {
                    source: CandidateSource::Published { producer: envelope.producer },
                    claim: envelope.claim,
                    selection,
                }),
                Err(error) => snapshot.unavailable.push(format!("selection {}: {error}", envelope.claim.selection_sha256)),
            },
            Ok(None) => {}
            Err(error) => snapshot.unavailable.push(format!("lookup {context_sha256}: {error}")),
        }
        match get_conflict(store, keys, context_sha256).await {
            Ok(conflict) => snapshot.conflict = conflict,
            Err(error) => snapshot.unavailable.push(format!("conflict marker {context_sha256}: {error}")),
        }
    }
    for verified in open {
        let submission = &verified.submission;
        let candidate = verified.provenance.candidate();
        let bound = verified.provenance.repository_id() == keys.repository_id
            && submission.manifest().source.repository_id == keys.repository_id
            && candidate.reference == submission.reference()
            && &candidate.commit == submission.commit();
        let Some((claim, selection)) = submission.selection_claim().filter(|_| bound) else { continue };
        let Some(submission_id) = candidate.content_id() else { continue };
        if claim.context_sha256().ok().as_deref() != Some(context_sha256) {
            continue;
        }
        snapshot.candidates.push(Candidate {
            source: CandidateSource::OpenSubmission { submission_id: submission_id.to_owned() },
            claim: claim.clone(),
            selection: Some(selection.to_vec()),
        });
    }
    snapshot
}

async fn read_selection(store: &dyn ObjectStore, keys: &Keys, sha256: &str) -> Result<Option<Vec<u8>>, EvidenceError> {
    let Some(body) = store.get(&keys.plan(sha256)?, PLAN_SIZE_LIMIT as u64).await? else {
        return Ok(None);
    };
    match body.bytes().await {
        Ok(bytes) => Ok(Some(bytes.to_vec())),
        Err(EvidenceError::Malformed { .. }) => Ok(Some(Vec::new())),
        Err(error) => Err(error),
    }
}

/// The producer of a verified selection-carrying submission: its ID is the
/// submission ID (the manifest's SHA-256) and its start the creation of the
/// inbox ref's current lifetime.
///
/// # Errors
///
/// `InvalidInput` when the submission carries no selection; `Integrity`
/// when the provenance does not name the submission's ref lifetime.
pub fn submission_producer(repository: &RepositoryContext, verified: &VerifiedInbox) -> Result<Producer, EvidenceError> {
    verified.verify_binding(repository)?;
    if verified.submission.selection_claim().is_none() {
        return Err(invalid("the inbox submission carries no selection"));
    }
    let provenance = &verified.provenance;
    let id = provenance.candidate().content_id().expect("a verified ref names its submission").to_owned();
    let started_at = crate::provenance::activity_seconds(&provenance.creation().timestamp)
        .and_then(|seconds| u64::try_from(seconds).ok())
        .filter(|seconds| *seconds > 0)
        .ok_or_else(|| EvidenceError::Integrity("the inbox ref's creation time is not a positive UTC time".to_owned()))?;
    Ok(Producer { kind: ProducerKind::InboxSubmission, id, started_at })
}

/// Publish the selection of a verified inbox submission, after confirming
/// with `forge` that its ref is still the verified lifetime. Ingestion calls
/// this before acknowledging; the selection is published whether or not the
/// tested source has landed.
///
/// # Errors
///
/// As [`submission_producer`] and [`publish_selection`]; `Unavailable` when
/// the ref moved, closed, or changed lifetime since it was verified.
pub async fn publish_submission_selection(
    store: &dyn ObjectStore, repository: &RepositoryContext, forge: &dyn InboxForge, verified: &VerifiedInbox, now_secs: u64,
) -> Result<PublishOutcome, EvidenceError> {
    let producer = submission_producer(repository, verified)?;
    if !crate::provenance::current_lifetime(forge, &verified.provenance).await? {
        return Err(EvidenceError::Unavailable("the inbox ref closed before its selection was published".to_owned()));
    }
    let (claim, selection) = verified.submission.selection_claim().expect("checked by submission_producer");
    publish_selection(store, &Keys::new(repository), claim, selection, producer, now_secs).await
}

/// A trusted `main` run's pristine selection, verified against the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSelection {
    pub claim: SelectionClaim,
    pub selection: Vec<u8>,
    /// [`ProducerKind::WorkflowRun`], `<run_id>/<attempt>`, the attempt's
    /// `run_started_at`.
    pub producer: Producer,
}

/// The pristine selection `attempt` of `run_id` uploaded, verified with the
/// run admission hosted ingestion uses, or `Ok(None)` when the attempt
/// uploaded none.
///
/// The run must be a completed same-repository `ci.yml` run, a push to
/// `main` or a `main` `workflow_dispatch` ([`SELECTION_EVENTS`]), whose head
/// is `main`'s history and whose activation did not withhold writes. The
/// claim's context must name this repository, `refs/heads/main`, the run's
/// event (with a request mode exactly for a dispatch), and as head and tree
/// GitHub's run head, or a later `main` tip the run admitted that descends
/// from it. A pull-request run's upload is refused: it plans only its own
/// run.
///
/// # Errors
///
/// [`IngestFailure`]: `Unlisted` when GitHub's facts or the artifact cannot
/// be read, `Refused` for a run or artifact that may not supply a shared
/// selection, `Git` when the local objects cannot be read.
pub async fn collect_run_selection(
    source: &dyn RunArtifacts, context: &RepositoryContext, git: &dyn GitObjects, run_id: u64, attempt: u64,
) -> Result<Option<RunSelection>, IngestFailure> {
    let (run, document) = hosted::admitted_run(source, context, run_id, Some(attempt)).await?;
    let refuse = |reason: String| Err(IngestFailure::Refused(format!("run {run_id}: {reason}")));
    let listing = hosted::list_artifacts(source, run.id).await.map_err(IngestFailure::Unlisted)?;
    let listing: Vec<_> = listing.into_iter().filter(|artifact| artifact.run_id == run.id && artifact.head_sha == run.head_sha).collect();
    let name = crate::run_records::attempt_artifact(PRISTINE_SELECTION_ARTIFACT, run.attempt);
    let any_attempt = format!("{PRISTINE_SELECTION_ARTIFACT}-");
    if !listing.iter().any(|artifact| artifact.name.starts_with(&any_attempt)) {
        return Ok(None);
    }
    if run.event == "pull_request" {
        return refuse(format!("is a pull-request run; its {PRISTINE_SELECTION_ARTIFACT} is never a shared selection source"));
    }
    if !SELECTION_EVENTS.contains(&run.event.as_str()) || run.head_branch != MAIN_BRANCH {
        return refuse(format!(
            "is a {} run of {}; only {} runs of {MAIN_BRANCH} supply a shared selection",
            run.event, run.head_branch, SELECTION_EVENTS.join(" and ")
        ));
    }
    if listing.iter().any(|artifact| artifact.name == WRITES_REFUSED_ARTIFACT) {
        return refuse(format!("its activation decision withheld evidence writes ({WRITES_REFUSED_ARTIFACT})"));
    }
    let head = ObjectId(run.head_sha.clone());
    let tip = hosted::main_tip(source).await?;
    if let Err(reason) = hosted::main_history(git, &head, &tip).await? {
        return refuse(reason);
    }
    let uploads: Vec<_> = listing.iter().filter(|artifact| artifact.name == name).collect();
    let upload = match uploads.as_slice() {
        [] => return Ok(None),
        [upload] => *upload,
        _ => return refuse(format!("lists {} uploads of {name}", uploads.len())),
    };
    if upload.expired {
        return Err(IngestFailure::Unlisted(format!("{name}: has expired")));
    }
    let members = hosted::artifact_members(source, upload, PLAN_SIZE_LIMIT).await.map_err(IngestFailure::Unlisted)?;
    let (Some(claim), Some(selection), 2) =
        (members.get(PRISTINE_SELECTION_CLAIM), members.get(PRISTINE_SELECTION_MEMBER), members.len())
    else {
        return refuse(format!("{name}: must hold exactly {PRISTINE_SELECTION_CLAIM} and {PRISTINE_SELECTION_MEMBER}"));
    };
    let claim = match SelectionClaim::load(claim) {
        Ok(claim) => claim,
        Err(error) => return refuse(format!("{name}/{PRISTINE_SELECTION_CLAIM}: {error}")),
    };
    if let Err(error) = check_selection(&claim, selection) {
        return refuse(format!("{name}: {error}"));
    }
    let planned = &claim.context;
    let mode_admitted = (run.event == "workflow_dispatch") == planned.request_mode.is_some();
    if planned.repository_id != context.repository_id
        || planned.integration_ref != format!("refs/heads/{MAIN_BRANCH}")
        || planned.event != run.event
        || !mode_admitted
    {
        return refuse(format!("{name}: the claim's repository, integration ref, event, or request mode is not the run's"));
    }
    let tree = if planned.head == head {
        hosted::github_tree(source, git, &head).await?
    } else {
        match hosted::tested_head(source, git, &head, Some(&tip), &planned.head.0).await? {
            Ok(tree) => tree,
            Err(reason) => return refuse(format!("{name}: {reason}")),
        }
    };
    if tree != planned.tree {
        return refuse(format!("{name}: the claim's tree is not GitHub's tree of {}", planned.head.0));
    }
    let started_at = document
        .as_object()
        .and_then(|run| run.get("run_started_at"))
        .and_then(Json::as_str)
        .and_then(crate::provenance::activity_seconds)
        .and_then(|seconds| u64::try_from(seconds).ok())
        .filter(|seconds| *seconds > 0)
        .ok_or_else(|| IngestFailure::Unlisted(format!("GitHub run {run_id}: /run_started_at must be a UTC time")))?;
    let producer = Producer { kind: ProducerKind::WorkflowRun, id: format!("{}/{}", run.id, run.attempt), started_at };
    Ok(Some(RunSelection { claim, selection: selection.clone(), producer }))
}
