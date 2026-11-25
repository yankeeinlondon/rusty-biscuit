//! Validate and retain the exact comparison and the selected authorization attempt.

use bytes::Bytes;

use crate::canonical::{Json, Object, canonical, load_strict};
use crate::contracts::{CONTROL_DOCUMENT_LIMIT, ContentRef, Document, Fields, ReleaseApproval, ReleaseManifest, sha256};
use crate::git_inputs::ObjectId;
use crate::storage::{ETag, ObjectStore, PutOutcome};
use crate::{EvidenceError, RepositoryContext, keys::Keys};

use super::{ReleaseProposal, ReleaseRequest};

#[derive(Clone, Debug)]
pub(super) struct AcceptedRelease {
    pub base: ObjectId,
    pub base_tree: String,
    pub head_tree: String,
    pub pr: u64,
    guard: Vec<u8>,
}

impl AcceptedRelease {
    pub fn read(request: &ReleaseRequest, comparison: &[u8]) -> Result<Self, EvidenceError> {
        let invalid = |why: &str| EvidenceError::InvalidInput(format!("accepted release: {why}"));
        let compare = load_strict(comparison, super::PLAN_SIZE_LIMIT).map_err(|err| invalid(&err.to_string()))?;
        let scope = load_strict(request.plan_bytes(), super::PLAN_SIZE_LIMIT).map_err(|err| invalid(&err.to_string()))?;
        let get = |value: &Json, key| value.as_object().and_then(|object| object.get(key)).cloned();
        let text = |value: &Json, key| get(value, key).and_then(|value| value.as_str().map(str::to_owned));
        let oid = |value: &Json, key| {
            let id = ObjectId(text(value, key).ok_or_else(|| invalid(key))?);
            id.to_raw().ok_or_else(|| invalid(key))?;
            Ok::<_, EvidenceError>(id)
        };
        let projection = get(&compare, "release_comparison").ok_or_else(|| invalid("comparison plan has no release decision"))?;
        let head = oid(&compare, "head")?;
        let base = oid(&compare, "base")?;
        if head != request.main_head || oid(&projection, "head")? != head || oid(&projection, "base")? != base
            || base == head || text(&compare, "event").as_deref() != Some("push")
            || text(&projection, "outcome").as_deref() != Some("conforming")
            || oid(&scope, "head")? != base
        {
            return Err(invalid("plans must bind a conforming H to A comparison and the named readiness scope at H"));
        }
        let pr = get(&projection, "pr").and_then(|value| value.as_u64()).filter(|id| *id > 0)
            .ok_or_else(|| invalid("comparison requires a positive pull request number"))?;
        let verdict = get(&projection, "verdict").ok_or_else(|| invalid("missing guard verdict"))?;
        if oid(&verdict, "base")? != base || oid(&verdict, "head")? != head
            || get(&verdict, "schema_version").and_then(|value| value.as_u64()) != Some(1)
            || text(&verdict, "outcome").as_deref() != Some("conforming")
            || !get(&verdict, "violations").is_some_and(|value| value.as_array().is_some_and(|list| list.is_empty()))
        {
            return Err(invalid("guard rejected the accepted revision or named another comparison"));
        }
        let packages = get(&verdict, "packages").ok_or_else(|| invalid("missing guard package selection"))?;
        let entries = packages.as_array().ok_or_else(|| invalid("guard packages are not a list"))?;
        let readiness_scope = get(&scope, "release_scope").ok_or_else(|| invalid("readiness plan is missing its named release scope"))?;
        let names = get(&readiness_scope, "packages").ok_or_else(|| invalid("readiness plan is missing candidate names"))?;
        if entries.len() != request.candidates.len()
            || names != Json::Array(request.packages.iter().map(|name| Json::string(name)).collect())
            || entries.iter().zip(&request.candidates).any(|(entry, candidate)| {
                text(entry, "name").as_deref() != Some(&candidate.package)
                    || text(entry, "to").as_deref() != Some(&candidate.version)
            })
        {
            return Err(invalid("comparison and readiness plan must select exactly the accepted packages and versions"));
        }
        Ok(Self {
            base,
            base_tree: oid(&verdict, "base_tree")?.0,
            head_tree: oid(&verdict, "head_tree")?.0,
            pr,
            guard: canonical(&verdict).into_bytes(),
        })
    }

    pub fn approval(&self) -> ReleaseApproval {
        ReleaseApproval { pr: self.pr, base: self.base.0.clone(), base_tree: self.base_tree.clone(), guard: ContentRef::of(&self.guard) }
    }

    pub async fn verify_and_pin(
        &self, context: &RepositoryContext, services: &crate::client::Services, request: &ReleaseRequest,
    ) -> Result<(), EvidenceError> {
        let proposal = ReleaseProposal::get(services.store.as_ref(), context, self.pr).await?
            .ok_or_else(|| EvidenceError::Integrity("accepted release has no recorded proposal".into()))?;
        let pull = services.forge.pull_request(self.pr).await?
            .ok_or_else(|| EvidenceError::Integrity("accepted release pull request is absent".into()))?;
        if proposal.base != self.base.0 || proposal.base_tree != self.base_tree || proposal.packages != request.packages
            || pull.number != self.pr || pull.merge_commit.as_ref() != Some(&request.main_head)
            || pull.head_ref != format!("refs/heads/{}", proposal.branch) || pull.head_repository_id != context.repository_id
            || services.git.commit_tree(&self.base).await?.as_ref() != Some(&ObjectId(self.base_tree.clone()))
            || services.git.commit_tree(&request.main_head).await?.as_ref() != Some(&ObjectId(self.head_tree.clone()))
            || services.git.commit_tree(&pull.head_sha).await?.as_ref() != Some(&ObjectId(self.head_tree.clone()))
        {
            return Err(EvidenceError::Integrity("proposal, forge, and accepted tree comparison disagree".into()));
        }
        let keys = Keys::new(context);
        crate::retention::scan::put_content_named(
            services.store.as_ref(), &keys.release_guard(&self.approval().guard.sha256)?, Bytes::from(self.guard.clone()),
            CONTROL_DOCUMENT_LIMIT,
        ).await?;
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
struct Selector {
    digest: String,
}

impl Document for Selector {
    const KIND: &'static str = "release-selector";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        Some(Self { digest: fields.required("digest", sha256)? })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        body.insert("digest", Json::string(&self.digest));
        body
    }
}

async fn selector(store: &dyn ObjectStore, keys: &Keys, lead: &str) -> Result<Option<(Selector, ETag)>, EvidenceError> {
    let key = keys.release_selector(lead)?;
    let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else { return Ok(None); };
    let etag = body.meta.etag.clone();
    let selector = Selector::load(&body.bytes().await?).map_err(|err| err.into_stored_error(&key.0))?;
    Ok(Some((selector, etag)))
}

pub(super) async fn selected(
    store: &dyn ObjectStore, keys: &Keys, initial: &ReleaseManifest,
) -> Result<Option<(Vec<u8>, ReleaseManifest)>, EvidenceError> {
    if initial.approval.is_none() {
        return Ok(None);
    }
    let Some((selection, _)) = selector(store, keys, &initial.lead_tag).await? else { return Ok(None); };
    let key = keys.release_attempt(&initial.lead_tag, &selection.digest)?;
    let body = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await?
        .ok_or_else(|| EvidenceError::Integrity(format!("{}: selected attempt is absent", key.0)))?;
    let bytes = body.bytes().await?;
    let manifest = ReleaseManifest::load(&bytes).map_err(|err| err.into_stored_error(&key.0))?;
    if biscuit_hash::sha256_hash_bytes(&bytes) != selection.digest || manifest.head != initial.head
        || manifest.tree != initial.tree || manifest.batch != initial.batch || manifest.approval != initial.approval
        || manifest.repository_id != initial.repository_id
    {
        return Err(EvidenceError::Integrity(format!("{}: selected attempt does not match the batch", key.0)));
    }
    let approval = manifest.approval.as_ref().expect("selected review has an approval");
    let guard = keys.release_guard(&approval.guard.sha256)?;
    let verdict = store.get(&guard, CONTROL_DOCUMENT_LIMIT as u64).await?
        .ok_or_else(|| EvidenceError::Integrity(format!("{}: guard verdict is absent", guard.0)))?.bytes().await?;
    if !approval.guard.matches(&verdict) {
        return Err(EvidenceError::Integrity(format!("{}: guard verdict failed integrity validation", guard.0)));
    }
    Ok(Some((bytes, manifest)))
}

pub(super) async fn verify_pins(
    store: &dyn ObjectStore, context: &RepositoryContext, manifest: &ReleaseManifest,
) -> Result<(), EvidenceError> {
    if manifest.approval.is_none() {
        return Ok(());
    }
    let keys = Keys::new(context);
    let mut cells = std::collections::BTreeSet::new();
    let mut blobs = std::collections::BTreeSet::new();
    for page in &manifest.pins {
        let key = super::pin_page_key(context, &manifest.lead_tag, &page.sha256)?;
        let data = verified_object(store, &key, CONTROL_DOCUMENT_LIMIT).await?;
        let pins = crate::contracts::PinPage::verify(page, &data).map_err(|err| err.into_stored_error(&key.0))?;
        for pin in pins.pins() {
            let index = keys.parse_index(&crate::storage::ObjectKey(pin.index.clone()));
            let revision = pin.revision.as_ref().and_then(|key| keys.parse_revision(&crate::storage::ObjectKey(key.clone())));
            if !matches!((index, revision), (Some(index), Some((revision, _))) if index == revision
                && index.scope == crate::Scope::Main && index.cell == pin.cell)
                || !cells.insert(pin.cell.clone())
            {
                return Err(EvidenceError::Integrity(format!("{}: pin revision does not name a distinct main cell", key.0)));
            }
            let snapshot = crate::storage::ObjectKey(pin.snapshot.clone());
            let data = verified_object(store, &snapshot, crate::contracts::RECORD_SIZE_LIMIT).await?;
            if !pin.record.matches(&data) {
                return Err(EvidenceError::Integrity(format!("{}: snapshot digest or size differs", snapshot.0)));
            }
            for blob in &pin.blobs {
                if blobs.insert(blob.clone()) {
                    let key = keys.blob(&blob.sha256)?;
                    let Some(body) = store.get(&key, blob.bytes).await? else {
                        return Err(EvidenceError::Integrity(format!("{}: pinned blob is absent", key.0)));
                    };
                    if body.sha256().await? != (blob.sha256.clone(), blob.bytes) {
                        return Err(EvidenceError::Integrity(format!("{}: pinned blob digest or size differs", key.0)));
                    }
                }
            }
        }
    }
    Ok(())
}

async fn verified_object(
    store: &dyn ObjectStore, key: &crate::storage::ObjectKey, limit: usize,
) -> Result<Vec<u8>, EvidenceError> {
    let body = store.get(key, limit as u64).await?
        .ok_or_else(|| EvidenceError::Integrity(format!("{}: pinned object is absent", key.0)))?;
    body.bytes().await
}

/// Change the selection only from the attempt just rechecked by authorization.
pub(super) async fn select(
    store: &dyn ObjectStore, keys: &Keys, manifest: &ReleaseManifest, bytes: &[u8], previous: Option<&[u8]>,
) -> Result<(), EvidenceError> {
    let digest = biscuit_hash::sha256_hash_bytes(bytes);
    let lead = &manifest.lead_tag;
    let attempt = keys.release_attempt(lead, &digest)?;
    crate::retention::scan::put_content_named(store, &attempt, Bytes::copy_from_slice(bytes), CONTROL_DOCUMENT_LIMIT).await?;
    let key = keys.release_selector(lead)?;
    let choice = Selector { digest };
    let contents = Bytes::from(choice.to_canonical()?);
    let result = match selector(store, keys, lead).await? {
        Some((current, _)) if current == choice => return Ok(()),
        Some((current, etag)) if previous.is_some_and(|data| biscuit_hash::sha256_hash_bytes(data) == current.digest) => {
            store.put_match(&key, &etag, contents).await
        }
        None => store.put_create(&key, contents).await,
        Some(_) => return Err(EvidenceError::Integrity("release attempt selection changed concurrently".into())),
    };
    match result {
        Ok(PutOutcome::Written(_)) => Ok(()),
        Ok(PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {
            if selector(store, keys, lead).await?.is_some_and(|(current, _)| current == choice) {
                Ok(())
            } else {
                Err(EvidenceError::Unavailable("release attempt was not selected".into()))
            }
        }
        Err(error) => Err(error),
    }
}
