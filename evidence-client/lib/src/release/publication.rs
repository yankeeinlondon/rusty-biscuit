//! Publication results, the reference publication order, and what a
//! manifest cites for retention.

use std::collections::BTreeSet;
use std::time::UNIX_EPOCH;

use bytes::Bytes;

use crate::client::{EvidenceClient, Services};
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, ContentRef, Document, PinPage, PublicationEntry, PublicationResult,
    PublishedState, ReleaseManifest,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{Keys, RepositoryContext};
use crate::storage::append::APPEND_ROUNDS;
use crate::storage::{ObjectKey, ObjectStore, PutOutcome};

use super::authorize::{classify, forged, previous_is_ancestor, read_manifest};
use super::{CandidateState, PreparedPublication, ReleaseExecutor, ReleaseRequest, pin_page_key};

/// What recording one tag's publication found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedState {
    /// The tag does not exist yet; nothing was recorded.
    NotPublished,
    /// The tag points at the head and its Release is missing (recoverable).
    Tagged,
    Published,
    /// The forge shows a tag elsewhere, a draft, or a Release without its
    /// tag; nothing was recorded.
    Conflict,
}

impl RecordedState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotPublished => "not-published",
            Self::Tagged => "tagged",
            Self::Published => "published",
            Self::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationRecord {
    pub tag: String,
    pub state: RecordedState,
    pub reasons: Vec<String>,
    /// The stored result after this call; absent when nothing is recorded.
    pub result: Option<PublicationResult>,
    /// Whether this call appended an entry.
    pub appended: bool,
}

pub(super) async fn record(
    context: &RepositoryContext,
    services: &Services,
    tag: &str,
) -> Result<PublicationRecord, EvidenceError> {
    let keys = Keys::new(context);
    let store = services.store.as_ref();
    let Some((bytes, manifest)) = read_manifest(store, &keys, context, tag).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "{tag} has no prepared manifest; only an authorized tag's publication is recorded"
        )));
    };
    let head = ObjectId(manifest.head.clone());
    let facts = forged(services, tag).await?;
    let mut outcome = PublicationRecord {
        tag: tag.to_owned(),
        state: RecordedState::NotPublished,
        reasons: Vec::new(),
        result: None,
        appended: false,
    };
    let (state, release_id) = match classify(tag, &facts, &head) {
        Err(reason) => {
            outcome.state = RecordedState::Conflict;
            outcome.reasons.push(reason);
            return Ok(outcome);
        }
        Ok(CandidateState::New) => return Ok(outcome),
        Ok(CandidateState::Complete) => {
            (PublishedState::Published, facts.release.as_ref().map(|release| release.id))
        }
        Ok(_) => (PublishedState::Tagged, None),
    };
    outcome.state = match state {
        PublishedState::Published => RecordedState::Published,
        PublishedState::Tagged => RecordedState::Tagged,
    };
    let now = services
        .clock
        .now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| EvidenceError::InvalidInput("the clock reads before the Unix epoch".to_owned()))?
        .as_secs();
    let key = keys.release_result(tag)?;
    let manifest_ref = ContentRef::of(&bytes);
    for _ in 0..APPEND_ROUNDS {
        let existing = match store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? {
            None => None,
            Some(body) => {
                let etag = body.meta.etag.clone();
                let stored = body.bytes().await?;
                let result = PublicationResult::load(&stored).map_err(|error| error.into_stored_error(&key.0))?;
                if result.repository_id != context.repository_id
                    || result.tag != tag
                    || result.head != manifest.head
                    || result.manifest != manifest_ref
                {
                    return Err(EvidenceError::Integrity(format!(
                        "{}: records the publication of another tag, head, or manifest",
                        key.0
                    )));
                }
                Some((etag, result))
            }
        };
        let last_time = existing.as_ref().and_then(|(_, result)| result.entries.last()).map(|entry| entry.time);
        let entry = PublicationEntry {
            state,
            tag_target: head.0.clone(),
            release_id,
            time: last_time.map_or(now, |last| last.max(now)),
        };
        let written = match existing {
            Some((_, result)) if result.entries.last().is_some_and(|last| last.same_state(&entry)) => {
                outcome.result = Some(result);
                return Ok(outcome);
            }
            Some((etag, mut result)) => {
                result.entries.push(entry);
                let text = result.to_canonical().map_err(|error| error.into_stored_error(&key.0))?;
                (store.put_match(&key, &etag, Bytes::from(text)).await?, result)
            }
            None => {
                let result = PublicationResult {
                    repository_id: context.repository_id,
                    tag: tag.to_owned(),
                    head: manifest.head.clone(),
                    manifest: manifest_ref.clone(),
                    entries: vec![entry],
                };
                let text = result.to_canonical().map_err(|error| error.into_stored_error(&key.0))?;
                (store.put_create(&key, Bytes::from(text)).await?, result)
            }
        };
        if let (PutOutcome::Written(_), result) = written {
            outcome.result = Some(result);
            outcome.appended = true;
            return Ok(outcome);
        }
    }
    Err(EvidenceError::Unavailable(format!(
        "{}: the publication result kept changing for {APPEND_ROUNDS} rounds",
        key.0
    )))
}

/// One run of [`EvidenceClient::publish_release`].
#[derive(Debug, Clone, PartialEq)]
pub struct PublicationRun {
    pub authorization: PreparedPublication,
    /// One per candidate, in package order, for every candidate reached.
    pub records: Vec<PublicationRecord>,
    /// Why the run stopped before its last candidate, if it did.
    pub stopped: Option<String>,
}

pub(super) async fn publish(
    client: &EvidenceClient,
    request: &ReleaseRequest,
    executor: &dyn ReleaseExecutor,
) -> Result<PublicationRun, EvidenceError> {
    let authorization = client.authorize_release(request).await?;
    let mut run = PublicationRun { authorization, records: Vec::new(), stopped: None };
    if !run.authorization.is_authorized() {
        return Ok(run);
    }
    let head = run.authorization.head.clone();
    for entry in run.authorization.candidates.clone() {
        let recover = match entry.state {
            CandidateState::New => false,
            CandidateState::Recover => true,
            _ => {
                run.records.push(client.record_publication(&entry.candidate.tag).await?);
                continue;
            }
        };
        if let Err(reason) = previous_is_ancestor(&client.services, &entry.candidate, &head).await? {
            run.stopped = Some(reason);
            return Ok(run);
        }
        executor.publish(&entry.candidate, &head, recover).await?;
        run.records.push(client.record_publication(&entry.candidate.tag).await?);
    }
    Ok(run)
}

/// Everything a prepared manifest keeps alive: its plan, pin pages,
/// consulted pages, record snapshots, and the blobs its pins rest on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManifestCitations {
    /// `plans/sha256/<sha256>`.
    pub plan: Option<ObjectKey>,
    pub pin_pages: Vec<ObjectKey>,
    pub consulted_pages: Vec<ObjectKey>,
    pub snapshots: BTreeSet<ObjectKey>,
    pub blobs: BTreeSet<String>,
}

/// What `manifest` cites, reading its pin pages; `Ok(Err(why))` when a pin
/// page is absent or does not verify, so a caller keeps everything.
///
/// # Errors
///
/// The store's own errors.
pub async fn manifest_citations(
    store: &dyn ObjectStore,
    context: &RepositoryContext,
    manifest: &ReleaseManifest,
) -> Result<Result<ManifestCitations, String>, EvidenceError> {
    let keys = Keys::new(context);
    let mut citations = ManifestCitations { plan: Some(keys.plan(&manifest.plan.sha256)?), ..ManifestCitations::default() };
    for page in &manifest.consulted {
        citations.consulted_pages.push(keys.inventory_page(&page.sha256)?);
    }
    for reference in &manifest.pins {
        let key = pin_page_key(context, &manifest.lead_tag, &reference.sha256)?;
        let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Ok(Err(format!("{} is named by a manifest and absent", key.0)));
        };
        let bytes = match body.bytes().await {
            Ok(bytes) => bytes,
            Err(EvidenceError::Malformed { reason, .. }) => return Ok(Err(format!("{} {reason}", key.0))),
            Err(error) => return Err(error),
        };
        let page = match PinPage::verify(reference, &bytes) {
            Ok(page) => page,
            Err(error) => return Ok(Err(format!("{} does not validate: {error}", key.0))),
        };
        citations.snapshots.extend(page.snapshots().map(|snapshot| ObjectKey(snapshot.to_owned())));
        citations.blobs.extend(page.blobs().map(str::to_owned));
        citations.pin_pages.push(key);
    }
    Ok(Ok(citations))
}
