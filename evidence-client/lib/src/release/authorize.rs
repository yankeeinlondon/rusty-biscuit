//! Authorization: reconcile what is already prepared or tagged, otherwise
//! evaluate, pin, run the final check, and create the batch's manifests.
//!
//! Order within a fresh authorization, which nothing reorders:
//!
//! 1. main's tip must be the head, and every previous tag an ancestor of it;
//! 2. readiness, then a recheck of every consulted version (a change
//!    reevaluates, before anything is written);
//! 3. the plan, the record snapshots, and the pin and consulted pages,
//!    each create-only;
//! 4. the final check: main's tip and every consulted version again (a
//!    changed version reevaluates; an advanced main refuses);
//! 5. the manifests, identical bytes at every tag of the batch.
//!
//! No external write happens here; the executor writes only after this
//! returns an authorized outcome.

use std::time::UNIX_EPOCH;

use bytes::Bytes;

use crate::client::Services;
use crate::contracts::{
    BatchMember, CONTROL_DOCUMENT_LIMIT, ContentRef, Document, InventoryEntry, Pin, PinPage,
    RECORD_SIZE_LIMIT, ReleaseAuthorizationCheck, ReleaseCandidate, ReleaseManifest,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{Keys, RepositoryContext};
use crate::promotion::ReleaseFacts;
use crate::qualification::{ConsultedVersion, FRESHNESS_ROUNDS};
use crate::retention::scan::{put_content_named, read_pages, write_pages};
use crate::storage::ObjectStore;
use crate::retention::reverify_plan;
use crate::storage::plans::put_plan;

use super::{readiness, reviewed};
use super::{
    AuthorizationBasis, AuthorizationOutcome, CandidatePublication, CandidateState,
    PreparedPublication, ReleaseRequest, pin_page_key,
};

pub(super) async fn authorize(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
) -> Result<PreparedPublication, EvidenceError> {
    request.check_context(context)?;
    let mut outcome = PreparedPublication {
        outcome: AuthorizationOutcome::NothingToRelease,
        head: request.main_head.clone(),
        main_tip: None,
        manifest: None,
        candidates: request
            .candidates()
            .iter()
            .map(|candidate| CandidatePublication {
                candidate: candidate.clone(),
                previous_target: None,
                state: CandidateState::New,
            })
            .collect(),
        reasons: Vec::new(),
        readiness: None,
    };
    if request.candidates().is_empty() {
        return Ok(outcome);
    }
    let keys = Keys::new(context);
    let store = services.store.as_ref();
    let mut prepared: Option<(Vec<u8>, ReleaseManifest)> = None;
    for candidate in request.candidates() {
        let Some((bytes, manifest)) = read_manifest(store, &keys, context, &candidate.tag).await? else {
            continue;
        };
        match &prepared {
            Some((seen, _)) if seen != &bytes => {
                return Err(EvidenceError::Integrity(format!(
                    "{}: holds a different prepared manifest than another tag of the same request",
                    keys.release(&candidate.tag)?.0
                )));
            }
            Some(_) => {}
            None => prepared = Some((bytes, manifest)),
        }
    }
    match prepared {
        Some((bytes, manifest)) => reconcile(context, services, request, outcome, bytes, manifest).await,
        None => {
            if request.require_approval && request.approval.is_none() {
                return Ok(refuse(outcome, AuthorizationOutcome::Refused,
                    vec!["release-approval-required: no accepted Release PR was verified".to_owned()]));
            }
            fresh(context, services, request, &mut outcome, None).await?;
            Ok(outcome)
        }
    }
}

/// A prepared manifest exists for at least one requested tag: recover the
/// batch it names, never a new one at another head.
async fn reconcile(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
    mut outcome: PreparedPublication,
    bytes: Vec<u8>,
    manifest: ReleaseManifest,
) -> Result<PreparedPublication, EvidenceError> {
    let keys = Keys::new(context);
    let head = ObjectId(manifest.head.clone());
    outcome.head = head.clone();
    outcome.manifest = Some(ContentRef::of(&bytes));
    let mut reasons = Vec::new();
    for candidate in request.candidates() {
        match manifest.member(&candidate.tag) {
            Some(member) if member.candidate.package == candidate.package => {}
            _ => reasons.push(format!(
                "batch-mismatch: {} is not part of the batch prepared at {}; publish that batch first",
                candidate.tag, manifest.head
            )),
        }
    }
    // Every member of the batch, with its forge state.
    let mut members = Vec::with_capacity(manifest.batch.len());
    for member in &manifest.batch {
        let facts = forged(services, &member.candidate.tag).await?;
        let state = match classify(&member.candidate.tag, &facts, &head) {
            Ok(state) => state,
            Err(reason) => {
                reasons.push(reason);
                CandidateState::Conflict
            }
        };
        members.push((member, facts, state));
    }
    outcome.candidates = members
        .iter()
        .map(|(member, _, state)| CandidatePublication {
            candidate: member.candidate.clone(),
            previous_target: member.previous_target.clone().map(ObjectId),
            state: *state,
        })
        .collect();
    outcome.candidates.sort_by(|left, right| left.candidate.package.cmp(&right.candidate.package));
    if !reasons.is_empty() {
        return Ok(refuse(outcome, AuthorizationOutcome::Refused, reasons));
    }

    let tagged = members.iter().any(|(_, facts, _)| facts.target.is_some());
    if tagged || request.approval.is_some() {
        reviewed::verify_pins(services.store.as_ref(), context, &manifest).await?;
    }
    let basis = if tagged {
        if manifest.approval.is_some() && reviewed::selected(services.store.as_ref(), &keys, &manifest).await?.is_none() {
            return Err(EvidenceError::Integrity("matching tag exists without a selected authorization attempt".into()));
        }
        AuthorizationBasis::Recovery
    } else {
        let tip = main_tip(services).await?;
        outcome.main_tip = Some(tip.clone());
        if tip != head {
            for entry in &mut outcome.candidates {
                entry.state = CandidateState::Stale;
            }
            let tags: Vec<&str> = manifest.batch.iter().map(|member| member.candidate.tag.as_str()).collect();
            return Ok(refuse(
                outcome,
                AuthorizationOutcome::StalePreparedRelease,
                vec![format!(
                    "stale-prepared-release: {} was prepared at {}, main is now at {}, and no tag of it \
                     exists; a prepared release is never reassigned to another head, so release a new version",
                    tags.join(", "),
                    head.0,
                    tip.0
                )],
            ));
        }
        if request.main_head != head {
            return Ok(refuse(
                outcome,
                AuthorizationOutcome::Refused,
                vec![format!(
                    "batch-mismatch: the request is for {}, and the batch was prepared at main's tip {}",
                    request.main_head.0, head.0
                )],
            ));
        }
        if request.require_approval && request.approval.is_none() {
            return Ok(refuse(outcome, AuthorizationOutcome::Refused,
                vec!["release-approval-required: an unstarted batch requires a verified accepted Release PR".to_owned()]));
        }
        if let Some(accepted) = &request.approval {
            if manifest.approval.as_ref() != Some(&accepted.approval()) {
                return Err(EvidenceError::Integrity("a different comparison authorized the prepared batch".into()));
            }
            // An unchanged attempt can be used as is only when every package
            // resolves to the selector. A lost prepare response is recoverable.
            accepted.verify_and_pin(context, services, request).await?;
            let initial = initial_manifest(services.store.as_ref(), &keys, context, &manifest.lead_tag).await?
                .ok_or_else(|| EvidenceError::Integrity("reviewed release is missing the lead manifest".into()))?;
            for member in &manifest.batch {
                let key = keys.release(&member.candidate.tag)?;
                put_content_named(services.store.as_ref(), &key, Bytes::from(initial.0.clone()), CONTROL_DOCUMENT_LIMIT).await?;
            }
            if !consulted_unchanged(services.store.as_ref(), &keys, &manifest).await? {
                fresh(context, services, request, &mut outcome, Some((&bytes, &manifest))).await?;
                return Ok(outcome);
            }
            if main_tip(services).await? != head || !consulted_unchanged(services.store.as_ref(), &keys, &manifest).await? {
                return Ok(refuse(outcome, AuthorizationOutcome::Refused,
                    vec!["release-authorization-moved: main or evidence changed during final validation".to_owned()]));
            }
            reviewed::select(services.store.as_ref(), &keys, &manifest, &bytes, None).await?;
        }
        if consulted_unchanged(services.store.as_ref(), &keys, &manifest).await? {
            AuthorizationBasis::Rechecked
        } else {
            let report = readiness::ready(context, services, request).await?;
            let ready = report.is_ready();
            outcome.readiness = Some(report);
            if !ready {
                for entry in &mut outcome.candidates {
                    entry.state = CandidateState::Prepared;
                }
                return Ok(refuse(
                    outcome,
                    AuthorizationOutcome::NotReady,
                    vec!["not-ready: evidence changed since the batch was prepared, and a fresh evaluation is not ready".to_owned()],
                ));
            }
            AuthorizationBasis::Reevaluated
        }
    };
    // A crash between two manifest writes left some tags without theirs.
    let initial_bytes = if manifest.approval.is_some() {
        initial_manifest(services.store.as_ref(), &keys, context, &manifest.lead_tag).await?
            .ok_or_else(|| EvidenceError::Integrity("missing lead manifest for its selected batch".into()))?.0
    } else {
        bytes
    };
    for member in &manifest.batch {
        let key = keys.release(&member.candidate.tag)?;
        put_content_named(services.store.as_ref(), &key, Bytes::from(initial_bytes.clone()), CONTROL_DOCUMENT_LIMIT).await?;
    }
    let unfinished: Vec<&BatchMember> = members
        .iter()
        .filter(|(_, _, state)| *state != CandidateState::Complete)
        .map(|(member, _, _)| *member)
        .collect();
    let mut ancestry = Vec::new();
    for member in unfinished {
        if let Err(reason) = previous_is_ancestor(services, &member.candidate, &head).await? {
            ancestry.push(reason);
        }
    }
    if !ancestry.is_empty() {
        return Ok(refuse(outcome, AuthorizationOutcome::Refused, ancestry));
    }
    outcome.outcome = AuthorizationOutcome::Authorized(basis);
    Ok(outcome)
}

/// No manifest exists: authorize from scratch, leaving the result in
/// `outcome`.
async fn fresh(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
    outcome: &mut PreparedPublication,
    previous: Option<(&[u8], &ReleaseManifest)>,
) -> Result<(), EvidenceError> {
    let keys = Keys::new(context);
    let store = services.store.as_ref();
    let head = request.main_head.clone();
    let mut reasons = Vec::new();
    for entry in &mut outcome.candidates {
        let facts = forged(services, &entry.candidate.tag).await?;
        if facts.target.is_some() || facts.release.is_some() {
            entry.state = CandidateState::Conflict;
            reasons.push(format!(
                "unauthorized-tag: {} already has a tag or Release and no prepared manifest; this client \
                 did not authorize it, so it is not published again",
                entry.candidate.tag
            ));
        }
    }
    if !reasons.is_empty() {
        *outcome = refuse(outcome.clone(), AuthorizationOutcome::Refused, reasons);
        return Ok(());
    }
    let tip = main_tip(services).await?;
    outcome.main_tip = Some(tip.clone());
    if tip != head {
        *outcome = refuse(outcome.clone(), AuthorizationOutcome::MainAdvanced, vec![advanced(&head, &tip)]);
        return Ok(());
    }
    let mut ancestry = Vec::new();
    for entry in &mut outcome.candidates {
        match previous_is_ancestor(services, &entry.candidate, &head).await? {
            Ok(target) => entry.previous_target = target,
            Err(reason) => ancestry.push(reason),
        }
    }
    if !ancestry.is_empty() {
        *outcome = refuse(outcome.clone(), AuthorizationOutcome::Refused, ancestry);
        return Ok(());
    }

    let mut batch: Vec<BatchMember> = outcome
        .candidates
        .iter()
        .map(|entry| BatchMember {
            candidate: entry.candidate.clone(),
            previous_target: entry.previous_target.as_ref().map(|target| target.0.clone()),
        })
        .collect();
    batch.sort_by(|left, right| left.candidate.tag.cmp(&right.candidate.tag));
    let lead = batch[0].candidate.tag.clone();
    if previous.is_some_and(|(_, manifest)| manifest.batch != batch) {
        return Err(EvidenceError::Integrity("candidate tags or previous targets changed since preparation".into()));
    }
    if let Some(approval) = &request.approval {
        approval.verify_and_pin(context, services, request).await?;
    }

    for round in 1..=FRESHNESS_ROUNDS {
        let report = readiness::ready(context, services, request).await?;
        if !report.is_ready() {
            outcome.readiness = Some(report);
            *outcome = refuse(
                outcome.clone(),
                AuthorizationOutcome::NotReady,
                vec!["not-ready: the release scope is not proven on every environment".to_owned()],
            );
            return Ok(());
        }
        if !unchanged(store, &report.consulted).await? {
            continue;
        }
        let plan = put_plan(store, &keys, request.plan_bytes()).await?;
        let mut pins = Vec::with_capacity(report.cells.len());
        for decided in &report.cells {
            let evidence = decided.evidence.as_ref().expect("a ready report's cells all pass");
            let record = report.records.get(&evidence.index).expect("a cited record is verified");
            let sha256 = biscuit_hash::sha256_hash_bytes(&record.bytes);
            let snapshot = keys.release_record(&lead, &record.cell, &record.inputs, &sha256)?;
            put_content_named(store, &snapshot, Bytes::from(record.bytes.clone()), RECORD_SIZE_LIMIT).await?;
            pins.push(Pin {
                cell: decided.cell.clone(),
                observation: evidence.observation.clone(),
                index: evidence.index.0.clone(),
                index_etag: evidence.index_etag.0.clone(),
                revision: Some(evidence.revision.0.clone()),
                snapshot: snapshot.0,
                record: evidence.record.clone(),
                blobs: evidence.blobs.clone(),
            });
        }
        pins.sort_by(|left, right| left.cell.cmp(&right.cell));
        let pages = PinPage::paginate(&pins).map_err(|error| error.into_stored_error("pin page"))?;
        let mut pin_pages = Vec::with_capacity(pages.len());
        for page in &pages {
            let reference = page.reference().map_err(|error| error.into_stored_error("pin page"))?;
            let text = page.to_canonical().map_err(|error| error.into_stored_error("pin page"))?;
            let key = pin_page_key(context, &lead, &reference.sha256)?;
            put_content_named(store, &key, Bytes::from(text), CONTROL_DOCUMENT_LIMIT).await?;
            pin_pages.push(reference);
        }
        let entries: Vec<InventoryEntry> = report
            .consulted
            .iter()
            .map(|version| InventoryEntry {
                key: version.key.0.clone(),
                etag: version.etag.as_ref().map(|etag| etag.0.clone()),
            })
            .collect();
        let consulted = write_pages(store, &keys, &entries).await?;

        let tip = main_tip(services).await?;
        outcome.main_tip = Some(tip.clone());
        if tip != head {
            outcome.readiness = Some(report);
            *outcome = refuse(outcome.clone(), AuthorizationOutcome::MainAdvanced, vec![advanced(&head, &tip)]);
            return Ok(());
        }
        if !unchanged(store, &report.consulted).await? {
            continue;
        }
        let time = services
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| EvidenceError::InvalidInput("the clock reads before the Unix epoch".to_owned()))?
            .as_secs();
        let manifest = ReleaseManifest {
            repository_id: context.repository_id,
            head: head.0.clone(),
            tree: request.approval.as_ref().map_or_else(
                || report.tree.clone().expect("a ready report read the head's tree").0,
                |approval| approval.head_tree.clone(),
            ),
            batch: batch.clone(),
            lead_tag: lead.clone(),
            plan: ContentRef { sha256: plan, bytes: request.plan_bytes().len() as u64 },
            policy_digest: report.policy_digest.clone(),
            required_cells: pins.len() as u64,
            pins: pin_pages,
            consulted,
            authorization: ReleaseAuthorizationCheck { main_head: head.0.clone(), time, rounds: u64::from(round) },
            approval: request.approval.as_ref().map(reviewed::AcceptedRelease::approval),
        };
        let text = manifest.to_canonical().map_err(|error| error.into_stored_error("release manifest"))?;
        if previous.is_none() {
            for member in &batch {
                let key = keys.release(&member.candidate.tag)?;
                put_content_named(store, &key, Bytes::from(text.clone()), CONTROL_DOCUMENT_LIMIT).await?;
            }
        }
        if manifest.approval.is_some() {
            for member in &batch {
                let state = forged(services, &member.candidate.tag).await?;
                if state.target.is_some() || state.release.is_some() {
                    return Err(EvidenceError::Integrity(format!("{} appeared before authorization selection", member.candidate.tag)));
                }
            }
            if main_tip(services).await? != head || !unchanged(store, &report.consulted).await? {
                deny_changed_after_prepare(outcome, report);
                return Ok(());
            }
            reviewed::select(store, &keys, &manifest, text.as_bytes(), previous.map(|(bytes, _)| bytes)).await?;
            for member in &batch {
                let Some((selected, _)) = read_manifest(store, &keys, context, &member.candidate.tag).await? else {
                    return Err(EvidenceError::Integrity("a release tag has no prepared attempt".into()));
                };
                if selected != text.as_bytes() {
                    return Err(EvidenceError::Integrity("release tags do not select the same attempt".into()));
                }
            }
        }
        // The manifest cites the plan; a sweep may have deleted it as
        // unreferenced after `put_plan`, so restore it before authorizing.
        reverify_plan(store, &keys, &manifest.plan.sha256, request.plan_bytes()).await?;
        outcome.manifest = Some(ContentRef::of(text.as_bytes()));
        outcome.readiness = Some(report);
        outcome.outcome = AuthorizationOutcome::Authorized(
            if previous.is_some() { AuthorizationBasis::Reevaluated } else { AuthorizationBasis::Fresh }
        );
        return Ok(());
    }
    Err(EvidenceError::Unavailable(format!(
        "evidence changed between readiness and authorization in each of {FRESHNESS_ROUNDS} rounds"
    )))
}

fn deny_changed_after_prepare(outcome: &mut PreparedPublication, report: super::ReadinessReport) {
    outcome.readiness = Some(report);
    outcome.outcome = AuthorizationOutcome::Refused;
    outcome.reasons = vec!["release-authorization-moved: main or evidence changed after preparing the attempt".to_owned()];
}

fn refuse(mut outcome: PreparedPublication, kind: AuthorizationOutcome, reasons: Vec<String>) -> PreparedPublication {
    outcome.outcome = kind;
    outcome.reasons = reasons;
    outcome
}

fn advanced(head: &ObjectId, tip: &ObjectId) -> String {
    format!(
        "main-advanced: the request is for {}, and main's tip is now {}; nothing was authorized",
        head.0, tip.0
    )
}

/// The prepared manifest at `releases/<tag>.json`, with its exact bytes.
pub(super) async fn read_manifest(
    store: &dyn ObjectStore,
    keys: &Keys,
    context: &RepositoryContext,
    tag: &str,
) -> Result<Option<(Vec<u8>, ReleaseManifest)>, EvidenceError> {
    let Some((bytes, initial)) = initial_manifest(store, keys, context, tag).await? else {
        return Ok(None);
    };
    let selected = reviewed::selected(store, keys, &initial).await?;
    Ok(Some(selected.unwrap_or((bytes, initial))))
}

async fn initial_manifest(
    store: &dyn ObjectStore,
    keys: &Keys,
    context: &RepositoryContext,
    tag: &str,
) -> Result<Option<(Vec<u8>, ReleaseManifest)>, EvidenceError> {
    let key = keys.release(tag)?;
    let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(None);
    };
    let bytes = body.bytes().await?;
    let manifest = ReleaseManifest::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?;
    if manifest.repository_id != context.repository_id || manifest.member(tag).is_none() {
        return Err(EvidenceError::Malformed {
            key: key.0,
            reason: "is the manifest of another repository or does not name this tag".to_owned(),
        });
    }
    Ok(Some((bytes, manifest)))
}

/// What the forge shows of one tag.
pub(super) struct Forged {
    pub(super) target: Option<ObjectId>,
    pub(super) release: Option<ReleaseFacts>,
}

pub(super) async fn forged(services: &Services, tag: &str) -> Result<Forged, EvidenceError> {
    Ok(Forged {
        target: services.forge.tag_target(tag).await?,
        release: services.forge.release(tag).await?,
    })
}

/// `release_path.classify`: a tag at another commit, a Release without its
/// tag, and a draft Release are refused; otherwise complete, recover, or new.
pub(super) fn classify(tag: &str, facts: &Forged, head: &ObjectId) -> Result<CandidateState, String> {
    match (&facts.target, &facts.release) {
        (Some(target), _) if target != head => Err(format!(
            "tag-conflict: {tag} points at {}, not the authorized head {}; a published tag is never moved",
            target.0, head.0
        )),
        (_, Some(release)) if release.draft => Err(format!("draft-release: an unexpected draft Release exists for {tag}")),
        (None, Some(_)) => Err(format!("release-without-tag: a Release exists for {tag} but its tag does not")),
        (Some(_), Some(_)) => Ok(CandidateState::Complete),
        (Some(_), None) => Ok(CandidateState::Recover),
        (None, None) => Ok(CandidateState::New),
    }
}

pub(super) async fn main_tip(services: &Services) -> Result<ObjectId, EvidenceError> {
    services
        .forge
        .branch_head("main")
        .await?
        .ok_or_else(|| EvidenceError::Unavailable("the forge reports no main branch".to_owned()))
}

/// `Ok(Ok(target))` when the previous tag peels to an ancestor of `head`
/// (`None` without a previous tag), `Ok(Err(reason))` when it does not.
pub(super) async fn previous_is_ancestor(
    services: &Services,
    candidate: &ReleaseCandidate,
    head: &ObjectId,
) -> Result<Result<Option<ObjectId>, String>, EvidenceError> {
    let Some(previous) = &candidate.previous_tag else {
        return Ok(Ok(None));
    };
    let Some(target) = services.forge.tag_target(previous).await? else {
        return Ok(Err(format!(
            "previous-tag-missing: {previous}, the release before {}, does not exist",
            candidate.tag
        )));
    };
    if services.git.is_ancestor(&target, head).await? == Some(true) {
        Ok(Ok(Some(target)))
    } else {
        Ok(Err(format!(
            "previous-tag-not-ancestor: {previous} ({}) is not an ancestor of {}, so {} cannot be tagged there",
            target.0, head.0, candidate.tag
        )))
    }
}

/// Whether every consulted key still has the version it was read at.
pub(super) async fn unchanged(store: &dyn ObjectStore, consulted: &[ConsultedVersion]) -> Result<bool, EvidenceError> {
    for version in consulted {
        let now = store.head(&version.key).await?.map(|meta| meta.etag);
        if now != version.etag {
            return Ok(false);
        }
    }
    Ok(true)
}

/// [`unchanged`] for the versions a manifest's consulted pages record; an
/// unreadable page counts as changed, so the batch is reevaluated.
async fn consulted_unchanged(store: &dyn ObjectStore, keys: &Keys, manifest: &ReleaseManifest) -> Result<bool, EvidenceError> {
    let Ok(entries) = read_pages(store, keys, &manifest.consulted).await? else {
        return Ok(false);
    };
    let versions: Vec<ConsultedVersion> = entries
        .into_iter()
        .map(|entry| ConsultedVersion {
            key: crate::storage::ObjectKey(entry.key),
            etag: entry.etag.map(crate::storage::ETag),
        })
        .collect();
    unchanged(store, &versions).await
}
