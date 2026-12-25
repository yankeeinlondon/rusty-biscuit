//! Which revisions, blobs, and snapshots may be removed, certified before any
//! deletion.
//!
//! [`EvidenceClient::certify_retention`](crate::EvidenceClient::certify_retention)
//! runs one [`RetentionRequest`]: a full maintenance sweep, or the cleanup of
//! one closed pull request. Either way it lists what it needs completely,
//! classifies every record with the resolver's order, compacts a record by a
//! conditional index write, and deletes only what two complete sweeps at
//! least a day apart agree nothing needs, after rechecking every version
//! the decision rests on. Indexes are never deleted. A sweep also
//! classifies `plans/`: superseded lookup records go 14 days after
//! supersession and unreferenced plan bytes under the same two-sweep rule
//! (`plans`). The returned [`RetentionCertificate`] is also stored, with its
//! lists in content-addressed pages. See `evidence-client/docs/retention.md`.

mod classify;
mod plans;
pub(crate) mod scan;

use std::collections::{BTreeMap, BTreeSet};

use bytes::Bytes;

use crate::canonical::{Json, load_strict};
use crate::client::Services;
use crate::contracts::{
    Availability, CONTROL_DOCUMENT_LIMIT, CellIndex, CellRecord, CellRecordHeader, Document, ENVIRONMENTS, PinPage,
    PlanSupersession, PromotionBoundary, RECORD_SIZE_LIMIT, ReleaseManifest, StoredCertificate, SweepManifest, SweepPlans,
    SweepPointer,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellCoordinates, Keys, RepositoryContext, Scope, branch_digest, decode_segment, is_revision_attempt};
use crate::promotion::covered_pull_requests;
use crate::release::{manifest_citations, pin_page_key};
use crate::storage::append::{APPEND_ROUNDS, RevisionAttempt};
use crate::storage::{ETag, ObjectKey, ObjectMeta, PutOutcome};

pub use crate::contracts::{CertifiedRequest, InventoryEntry, PlanCoverage};
pub use plans::SUPERSEDED_PLAN_DAYS;
pub(crate) use plans::reverify_plan;

use classify::{Ancestry, Mode};
use scan::{
    Verifier, list_all, put_content_named, read, read_pages, read_supersession_pages, write_pages,
    write_supersession_pages,
};

/// Calculation rounds before evidence that keeps changing is reported
/// unavailable. A round whose consulted versions changed before deletion is
/// recalculated.
pub const RETENTION_ROUNDS: u32 = 3;
/// The least time between the two complete sweeps a deletion needs.
pub const SWEEP_SPACING_SECONDS: u64 = 24 * 60 * 60;
/// Days a sealed grace copy under `superseded/` is read as a reference. The
/// bucket's lifecycle rule may expire it after that.
pub const GRACE_DAYS: u64 = 14;

const DAY: u64 = 24 * 60 * 60;

/// What a retention request cleans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetentionKind {
    /// Every scope: classify and compact every record, seal and delete the
    /// revisions two sweeps released, collect blobs, and record the sweep.
    Sweep,
    /// A pull request that was closed, merged or not: classify and compact
    /// the records under its `prs/<number>/` prefix and its verified source
    /// branch's prefix, and delete the revisions the last complete sweep
    /// already found released. The caller asserts the closure; whether it
    /// merged comes from the forge, and a merged one is cleaned only once a
    /// completed promotion boundary under `promotions/` covers it.
    PullRequestClosed { number: u64 },
}

#[derive(Debug, Clone)]
pub struct RetentionRequest {
    pub context: RepositoryContext,
    pub kind: RetentionKind,
}

impl RetentionRequest {
    pub fn sweep(context: RepositoryContext) -> Self {
        Self { context, kind: RetentionKind::Sweep }
    }

    pub fn pull_request_closed(context: RepositoryContext, number: u64) -> Self {
        Self { context, kind: RetentionKind::PullRequestClosed { number } }
    }
}

/// What one request decided, and every version that decision rests on.
/// Lists are sorted by key; an entry's `etag` is `None` when the object was
/// absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionCertificate {
    /// Where the stored certificate is.
    pub key: ObjectKey,
    pub request: CertifiedRequest,
    /// Seconds since the Unix epoch, from the injected clock.
    pub time: u64,
    pub rounds: u32,
    /// Every listing was exhausted and every root it found was validated.
    pub complete: bool,
    /// Why nothing was deleted; empty when deletion went ahead.
    pub cancelled: Vec<String>,
    pub consulted: Vec<InventoryEntry>,
    /// Indexed and retained revisions, referenced blobs, release snapshots.
    pub preserved: Vec<InventoryEntry>,
    /// Indexes compacted, with the ETag the compaction wrote.
    pub compacted: Vec<InventoryEntry>,
    /// Grace copies written under `superseded/`.
    pub sealed: Vec<InventoryEntry>,
    pub deleted: Vec<InventoryEntry>,
    /// The sweep manifest written, when this request completed a sweep.
    pub sweep: Option<ObjectKey>,
    /// How a sweep classified `plans/`; `None` for a pull-request cleanup,
    /// which does not cover plans.
    pub plans: Option<PlanCoverage>,
}

pub(crate) async fn certify(
    context: &RepositoryContext,
    services: &Services,
    request: &RetentionRequest,
) -> Result<RetentionCertificate, EvidenceError> {
    if request.context != *context {
        return Err(EvidenceError::InvalidInput(format!(
            "the retention request is for {}, and this client serves {}",
            request.context.full_name, context.full_name
        )));
    }
    let now = services
        .clock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| EvidenceError::InvalidInput("the clock reads before the Unix epoch".to_owned()))?
        .as_secs();
    let keys = Keys::new(context);
    let (certified, scopes) = match &request.kind {
        RetentionKind::Sweep => (CertifiedRequest::Sweep, None),
        RetentionKind::PullRequestClosed { number } => {
            let Some(facts) = services.forge.pull_request(*number).await? else {
                return Err(EvidenceError::InvalidInput(format!("the forge has no pull request #{number}")));
            };
            if facts.number != *number {
                return Err(EvidenceError::InvalidInput(format!(
                    "the forge answered pull request #{} for #{number}",
                    facts.number
                )));
            }
            let merged = facts.merge_commit.is_some();
            let certified = CertifiedRequest::PullRequestClosed { number: *number, merged };
            let unacknowledged = if merged {
                match covered_pull_requests(services.store.as_ref(), &keys, context).await {
                    Ok(covered) if covered.contains_key(number) => None,
                    Ok(_) => Some(format!(
                        "pull request #{number} merged and no completed promotion boundary acknowledges it; \
                         nothing of it is cleaned until one does"
                    )),
                    Err(error @ (EvidenceError::Malformed { .. } | EvidenceError::IncompatibleVersion { .. })) => {
                        Some(format!(
                            "pull request #{number} merged and a promotion boundary cannot be read ({error}); \
                             nothing of it is cleaned until it can"
                        ))
                    }
                    Err(error) => return Err(error),
                }
            } else {
                None
            };
            if let Some(reason) = unacknowledged {
                let outcome = Outcome { cancelled: vec![reason], ..Outcome::default() };
                return store_certificate(services, &keys, context.repository_id, certified, now, 1, outcome).await;
            }
            let branch = facts.head_ref.strip_prefix("refs/heads/").unwrap_or(&facts.head_ref);
            let digest = branch_digest(facts.head_repository_id, branch);
            (certified, Some(vec![Scope::PullRequest(*number), Scope::Branch { digest }]))
        }
    };
    let mut run = Run {
        context,
        services,
        keys,
        now,
        certified,
        scopes,
        known: BTreeMap::new(),
        ancestry: Ancestry::default(),
        round: 0,
    };
    for round in 1..=RETENTION_ROUNDS {
        run.round = round;
        if let Some(certificate) = run.round().await? {
            return Ok(certificate);
        }
    }
    Err(EvidenceError::Unavailable(format!(
        "the evidence retention consulted changed before deletion in each of {RETENTION_ROUNDS} rounds"
    )))
}

/// One readable cell index and the verified revision it names.
#[derive(Clone)]
struct Indexed {
    etag: ETag,
    coordinates: CellCoordinates,
    revision: ObjectKey,
    revision_etag: ETag,
    record: CellRecord,
}

/// The last complete sweep, as this round found it.
enum Baseline {
    /// No sweep has completed yet.
    Absent,
    /// It completed less than [`SWEEP_SPACING_SECONDS`] ago.
    TooRecent,
    /// A version-1 sweep is readable history, but cannot authorize deletion.
    Historical(String),
    /// It, or a page of it, could not be read (a blocker says why).
    Unreadable,
    Usable {
        sweep: String,
        unindexed: BTreeSet<InventoryEntry>,
        unreferenced: BTreeSet<InventoryEntry>,
        /// Plan bytes it found unreferenced (none before version 3).
        plan_unreferenced: BTreeSet<InventoryEntry>,
        /// The supersessions it carried, by lookup context.
        plan_superseded: BTreeMap<String, PlanSupersession>,
    },
}

/// An unindexed revision this round decided to delete.
struct RevisionDeletion {
    key: ObjectKey,
    etag: ETag,
    bytes: Vec<u8>,
    coordinates: CellCoordinates,
    /// It holds observations the index no longer does, so a grace copy is
    /// sealed before it goes.
    seal: bool,
}

/// What a round decided and did, for its certificate.
#[derive(Default)]
struct Outcome {
    complete: bool,
    cancelled: Vec<String>,
    consulted: Vec<InventoryEntry>,
    preserved: Vec<InventoryEntry>,
    compacted: Vec<InventoryEntry>,
    sealed: Vec<InventoryEntry>,
    deleted: Vec<InventoryEntry>,
    plans: Option<PlanCoverage>,
}

fn entry(key: &ObjectKey, etag: Option<&ETag>) -> InventoryEntry {
    InventoryEntry { key: key.0.clone(), etag: etag.map(|etag| etag.0.clone()) }
}

/// `key` without the repository segment, as an index names a revision.
fn relative(key: &ObjectKey) -> &str {
    key.0.split_once('/').map_or(key.0.as_str(), |(_, rest)| rest)
}

/// The available blobs `record` cites, by SHA-256.
fn cited(record: &CellRecord) -> impl Iterator<Item = &str> {
    record.attachments().iter().filter_map(|attachment| match &attachment.availability {
        Availability::Available(blob) => Some(blob.sha256.as_str()),
        Availability::Unavailable { .. } => None,
    })
}

struct Run<'a> {
    context: &'a RepositoryContext,
    services: &'a Services,
    keys: Keys,
    now: u64,
    certified: CertifiedRequest,
    /// The scopes a pull-request cleanup covers, classified as closed;
    /// `None` for a sweep, which covers every scope as live.
    scopes: Option<Vec<Scope>>,
    /// Observation IDs of each index when this request first read it. Any
    /// other observation arrived while it ran, and is kept.
    known: BTreeMap<ObjectKey, BTreeSet<String>>,
    ancestry: Ancestry,
    round: u32,
}

/// Everything one round found and decided.
#[derive(Default)]
struct Round {
    /// Point-consulted keys and their ETags (`None`: absent).
    consulted: BTreeMap<ObjectKey, Option<ETag>>,
    /// The complete listing of each pin area, by prefix.
    pins: BTreeMap<ObjectKey, BTreeMap<ObjectKey, ETag>>,
    blockers: BTreeSet<String>,
    indexes: BTreeMap<ObjectKey, Indexed>,
    /// Indexes that exist and could not be read.
    unreadable_indexes: BTreeSet<ObjectKey>,
    /// Revisions some index names.
    named: BTreeSet<ObjectKey>,
    /// Listed revisions.
    revisions: BTreeMap<ObjectKey, ETag>,
    /// Revisions cited by promotion boundaries.
    pinned_revisions: BTreeMap<ObjectKey, ETag>,
    /// Revisions this round wrote, and the ones its compactions unindexed.
    written: BTreeMap<ObjectKey, ETag>,
    unindexed_now: BTreeMap<ObjectKey, ETag>,
    /// Listed blobs, by SHA-256 (sweeps only).
    blobs: Option<BTreeMap<String, ETag>>,
    /// Blobs some revision, release snapshot or pin, or grace copy cites.
    referenced: BTreeSet<String>,
    snapshots: BTreeMap<ObjectKey, ETag>,
    pointer: Option<ETag>,
    baseline: Option<Baseline>,
    compacted: Vec<InventoryEntry>,
    kept_unindexed: BTreeMap<ObjectKey, ETag>,
    revision_deletions: Vec<RevisionDeletion>,
    blob_deletions: Vec<(ObjectKey, ETag)>,
    deletion_raced: bool,
    plans: plans::PlanRound,
}

impl Run<'_> {
    fn store(&self) -> &dyn crate::storage::ObjectStore {
        self.services.store.as_ref()
    }

    fn mode(&self, scope: &Scope) -> Mode {
        match &self.scopes {
            Some(scopes) if scopes.contains(scope) => Mode::Closed,
            _ => Mode::Live,
        }
    }

    fn header(&self, coordinates: &CellCoordinates) -> Result<CellRecordHeader, EvidenceError> {
        Ok(CellRecordHeader {
            repository_id: self.context.repository_id,
            scope: coordinates.scope.label(),
            cell: coordinates.cell.clone(),
            inputs: coordinates.inputs.segments()?.join("/"),
        })
    }

    /// One calculation; `None` when a consulted version changed before
    /// deletion and the round must be recalculated.
    async fn round(&mut self) -> Result<Option<RetentionCertificate>, EvidenceError> {
        let mut round = Round::default();
        self.scan_indexes(&mut round).await?;
        self.scan_revisions(&mut round).await?;
        self.scan_pins(&mut round).await?;
        if self.scopes.is_none() {
            self.scan_grace_copies(&mut round).await?;
            self.scan_blobs(&mut round).await?;
            self.scan_plans(&mut round).await?;
        }
        self.read_baseline(&mut round).await?;
        self.compact(&mut round).await?;
        self.classify_unindexed(&mut round).await?;
        if self.scopes.is_none() {
            self.collect_blobs(&mut round);
            self.classify_plans(&mut round).await?;
        }

        let mut cancelled: BTreeSet<String> = round.blockers.clone();
        match round.baseline.as_ref().expect("read") {
            Baseline::Absent => {
                cancelled.insert("no complete sweep has run yet, so this request only records what it found".to_owned());
            }
            Baseline::TooRecent => {
                cancelled.insert("the last complete sweep ran less than 24 hours ago, so nothing is old enough to delete".to_owned());
            }
            Baseline::Historical(_) => {
                cancelled.insert("the historical sweep cannot authorize deletion; recording a new baseline".to_owned());
            }
            Baseline::Unreadable | Baseline::Usable { .. } => {}
        }
        if !cancelled.is_empty() {
            round.revision_deletions.clear();
            round.blob_deletions.clear();
        }
        if !(round.revision_deletions.is_empty() && round.blob_deletions.is_empty()) && !self.recheck(&round).await? {
            return Ok(None);
        }
        let deletes = cancelled.is_empty();
        let mut outcome = Outcome {
            complete: round.blockers.is_empty(),
            cancelled: cancelled.into_iter().collect(),
            compacted: std::mem::take(&mut round.compacted),
            ..Outcome::default()
        };
        self.delete(&mut round, &mut outcome).await?;
        // Plans are deleted only where everything else could be, and after
        // it, so a raced revision deletion defers them to the next sweep.
        if deletes && !round.deletion_raced {
            self.delete_plans(&mut round, &mut outcome).await;
        }
        outcome.plans = self.plan_coverage(&round);
        outcome.consulted = self.consulted_entries(&round);
        outcome.preserved = self.preserved(&round);
        for list in [&mut outcome.compacted, &mut outcome.sealed, &mut outcome.deleted] {
            list.sort();
        }

        let records_sweep = self.scopes.is_none()
            && outcome.complete
            && !round.deletion_raced
            && !round.plans.failed
            && matches!(round.baseline, Some(Baseline::Absent | Baseline::Historical(_) | Baseline::Usable { .. }));
        let certified = self.certified.clone();
        if !records_sweep {
            return store_certificate(self.services, &self.keys, self.context.repository_id, certified, self.now, self.round, outcome)
                .await
                .map(Some);
        }
        let deleted: BTreeSet<&str> = outcome.deleted.iter().map(|entry| entry.key.as_str()).collect();
        let unindexed = self.unindexed_after(&round, &deleted);
        let unreferenced: Vec<InventoryEntry> = self
            .unreferenced(&round)
            .into_iter()
            .filter(|entry| !deleted.contains(entry.key.as_str()))
            .collect();
        let (plan_unreferenced, plan_superseded) = self.plan_sweep(&round);
        let certificate =
            store_certificate(self.services, &self.keys, self.context.repository_id, certified, self.now, self.round, outcome)
                .await?;
        let previous = match &round.baseline {
            Some(Baseline::Historical(sweep) | Baseline::Usable { sweep, .. }) => Some(sweep.clone()),
            _ => None,
        };
        let certificate_sha = certificate
            .key
            .0
            .rsplit('/')
            .next()
            .and_then(|name| name.strip_suffix(".json"))
            .expect("Keys::retention_certificate names <sha256>.json")
            .to_owned();
        let manifest = SweepManifest {
            version: 3,
            repository_id: self.context.repository_id,
            time: self.services.clock.now().duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| EvidenceError::Unavailable("the sweep completion clock is before the Unix epoch".to_owned()))?
                .as_secs()
                .max(self.now),
            previous,
            certificate: certificate_sha,
            unindexed: write_pages(self.store(), &self.keys, &unindexed).await?,
            unreferenced: write_pages(self.store(), &self.keys, &unreferenced).await?,
            plans: Some(SweepPlans {
                unreferenced: write_pages(self.store(), &self.keys, &plan_unreferenced).await?,
                superseded: write_supersession_pages(self.store(), &self.keys, &plan_superseded).await?,
            }),
        };
        let text = manifest.to_canonical().map_err(|error| error.into_stored_error("sweep manifest"))?;
        let sweep_sha = biscuit_hash::sha256_hash_bytes(text.as_bytes());
        let sweep_key = self.keys.sweep(&sweep_sha)?;
        put_content_named(self.store(), &sweep_key, Bytes::from(text.clone()), CONTROL_DOCUMENT_LIMIT).await?;
        let pointer = SweepPointer { version: 2, sweep: sweep_sha, bytes: text.len() as u64, time: manifest.time };
        let pointer_key = self.keys.sweep_pointer()?;
        let pointer_bytes = Bytes::from(pointer.to_canonical().map_err(|error| error.into_stored_error(&pointer_key.0))?);
        let written = match &round.pointer {
            Some(etag) => self.store().put_match(&pointer_key, etag, pointer_bytes).await?,
            None => self.store().put_create(&pointer_key, pointer_bytes).await?,
        };
        if written == PutOutcome::ConditionFailed {
            return Err(EvidenceError::Unavailable(format!(
                "{}: another sweep completed while this one ran; its manifest {} is stored but not current",
                pointer_key.0, sweep_key.0
            )));
        }
        Ok(Some(RetentionCertificate { sweep: Some(sweep_key), ..certificate }))
    }

    // --- Scanning -------------------------------------------------------

    async fn scan_indexes(&mut self, round: &mut Round) -> Result<(), EvidenceError> {
        let prefixes = match &self.scopes {
            None => vec![self.keys.area("main")?, self.keys.area("prs")?, self.keys.area("branches")?],
            Some(scopes) => scopes.iter().map(|scope| self.keys.scope_prefix(scope)).collect::<Result<_, _>>()?,
        };
        let pointers = self.keys.area("main")?;
        for prefix in prefixes {
            for meta in list_all(self.store(), &prefix).await? {
                let Some(coordinates) = self.keys.parse_index(&meta.key) else {
                    // Main's `latest.json` pointers are a maintenance hint,
                    // never retention authority.
                    if !(meta.key.0.starts_with(&pointers.0) && meta.key.0.ends_with("/latest.json")) {
                        round.blockers.insert(format!("{} is not an object of the layout", meta.key.0));
                    }
                    continue;
                };
                match self.read_index(&meta.key, coordinates).await? {
                    Ok(indexed) => {
                        let ids: BTreeSet<String> = if self.round == 1 {
                            indexed.record.observation_ids().into_iter().map(str::to_owned).collect()
                        } else {
                            BTreeSet::new()
                        };
                        self.known.entry(meta.key.clone()).or_insert(ids);
                        round.consulted.insert(meta.key.clone(), Some(indexed.etag.clone()));
                        round.named.insert(indexed.revision.clone());
                        round.indexes.insert(meta.key, indexed);
                    }
                    Err(why) => {
                        round.blockers.insert(why);
                        round.consulted.insert(meta.key.clone(), Some(meta.etag));
                        round.unreadable_indexes.insert(meta.key);
                    }
                }
            }
        }
        Ok(())
    }

    /// The index at `key` and the verified revision it names.
    async fn read_index(
        &self,
        key: &ObjectKey,
        coordinates: CellCoordinates,
    ) -> Result<Result<Indexed, String>, EvidenceError> {
        let (etag, index) = match read::<CellIndex>(self.store(), key, CONTROL_DOCUMENT_LIMIT).await? {
            None => return Ok(Err(format!("{} was listed and is absent; indexes are never deleted", key.0))),
            Some(Err(why)) => return Ok(Err(why)),
            Some(Ok((etag, _, index))) => (etag, index),
        };
        let revision = match index.revision_key(&self.keys, &coordinates.scope, &coordinates.cell, &coordinates.inputs, key) {
            Ok(revision) => revision,
            Err(error) => return Ok(Err(error.to_string())),
        };
        let Some(body) = self.store().get(&revision, RECORD_SIZE_LIMIT as u64).await? else {
            return Ok(Err(format!("{} names {}, which is absent", key.0, revision.0)));
        };
        let revision_etag = body.meta.etag.clone();
        let content = match body.bytes().await {
            Ok(content) => content,
            Err(EvidenceError::Malformed { reason, .. }) => return Ok(Err(format!("{} {reason}", revision.0))),
            Err(error) => return Err(error),
        };
        let record = index.verify_record(&content, self.context.repository_id, &coordinates.scope, &coordinates.cell, &coordinates.inputs)
            .map_err(|error| format!("{} does not validate: {error}", revision.0));
        Ok(record.map(|record| Indexed {
            etag,
            coordinates,
            revision,
            revision_etag,
            record,
        }))
    }

    /// The record in `content`, whose header must be `coordinates`'.
    fn record(&self, key: &ObjectKey, content: &[u8], coordinates: &CellCoordinates) -> Result<CellRecord, String> {
        let record = CellRecord::load(content).map_err(|error| format!("{} does not validate: {error}", key.0))?;
        let expected = self.header(coordinates).map_err(|error| error.to_string())?;
        if *record.header() != expected {
            return Err(format!("{} holds the record of another scope, cell, or inputs", key.0));
        }
        Ok(record)
    }

    async fn scan_revisions(&self, round: &mut Round) -> Result<(), EvidenceError> {
        let prefixes = match &self.scopes {
            None => vec![self.keys.area("revisions")?],
            Some(scopes) => scopes.iter().map(|scope| self.keys.revisions_prefix(scope)).collect::<Result<_, _>>()?,
        };
        for prefix in prefixes {
            for meta in list_all(self.store(), &prefix).await? {
                round.revisions.insert(meta.key, meta.etag);
            }
        }
        Ok(())
    }

    /// Every object under `releases/`, `promotions/`, and `legacy/` is
    /// validated, or deletion is cancelled while it exists. Release
    /// manifests, pin pages, record snapshots, and promotion boundaries
    /// retain cited proof. Imported version-1 receipts have no blob citations.
    async fn scan_pins(&self, round: &mut Round) -> Result<(), EvidenceError> {
        for area in ["releases", "promotions", "legacy"] {
            let prefix = self.keys.area(area)?;
            let listing = list_all(self.store(), &prefix).await?;
            match area {
                "releases" => self.scan_releases(round, &prefix, &listing).await?,
                "promotions" => self.scan_promotions(round, &prefix, &listing).await?,
                _ => self.scan_legacy(round, &prefix, &listing).await?,
            }
            round.pins.insert(prefix, listing.into_iter().map(|meta| (meta.key, meta.etag)).collect());
        }
        Ok(())
    }

    async fn scan_legacy(
        &self,
        round: &mut Round,
        prefix: &ObjectKey,
        listing: &[ObjectMeta],
    ) -> Result<(), EvidenceError> {
        for meta in listing {
            let Some(body) = self.store().get(&meta.key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
                round.blockers.insert(format!("{} was listed and is absent", meta.key.0));
                continue;
            };
            if body.meta.etag != meta.etag {
                round.blockers.insert(format!("{} changed after it was listed", meta.key.0));
                continue;
            }
            let bytes = match body.bytes().await {
                Ok(bytes) => bytes,
                Err(EvidenceError::Malformed { reason, .. }) => {
                    round.blockers.insert(format!("{}: {reason}", meta.key.0));
                    continue;
                }
                Err(error) => return Err(error),
            };
            let valid = load_strict(&bytes, CONTROL_DOCUMENT_LIMIT).is_ok_and(|value| {
                let Some(object) = value.as_object() else { return false; };
                let Some(environment) = object.get("environment").and_then(Json::as_str) else { return false; };
                let Some(tree) = object.get("tree").and_then(Json::as_str) else { return false; };
                object.get("schema_version").and_then(Json::as_u64) == Some(1)
                    && ENVIRONMENTS.contains(&environment)
                    && object.get("head").and_then(Json::as_str).is_some_and(|head| ObjectId(head.to_owned()).to_raw().is_some())
                    && meta.key.0.starts_with(&prefix.0)
                    && self.keys.legacy(environment, &ObjectId(tree.to_owned())).is_ok_and(|key| key == meta.key)
            });
            if !valid {
                round.blockers.insert(format!("{} is not its own version-1 receipt", meta.key.0));
            }
        }
        Ok(())
    }

    /// Manifests (`releases/<tag>.json`) first, for what they cite; then pin
    /// pages (`releases/<lead>/pins/<sha256>.json`) and record snapshots. A
    /// pin page or snapshot no manifest cites is what an authorization that
    /// was refused after pinning leaves behind, and is kept and read like a
    /// cited one.
    async fn scan_releases(
        &self,
        round: &mut Round,
        prefix: &ObjectKey,
        listing: &[ObjectMeta],
    ) -> Result<(), EvidenceError> {
        let listed: BTreeSet<&ObjectKey> = listing.iter().map(|meta| &meta.key).collect();
        let mut cited_pages: BTreeSet<ObjectKey> = BTreeSet::new();
        let mut rest = Vec::new();
        for meta in listing {
            let relative = meta.key.0.strip_prefix(&prefix.0).unwrap_or_default();
            let Some(tag) = relative.strip_suffix(".json").filter(|tag| !tag.contains('/')) else {
                rest.push(meta);
                continue;
            };
            let why = match read::<ReleaseManifest>(self.store(), &meta.key, CONTROL_DOCUMENT_LIMIT).await? {
                None => format!("{} was listed and is absent", meta.key.0),
                Some(Err(why)) => why,
                Some(Ok((_, _, manifest))) => {
                    let own = decode_segment(tag).is_ok_and(|tag| {
                        manifest.member(&tag).is_some() && self.keys.release(&tag).is_ok_and(|key| key == meta.key)
                    });
                    if !own || manifest.repository_id != self.context.repository_id {
                        format!("{} is the manifest of another repository or does not name its own tag", meta.key.0)
                    } else {
                        match manifest_citations(self.store(), self.context, &manifest).await? {
                            Err(why) => why,
                            Ok(citations) => {
                                if let Some(missing) = citations.snapshots.iter().find(|key| !listed.contains(key)) {
                                    format!("{} cites {}, which is absent", meta.key.0, missing.0)
                                } else {
                                    round.referenced.extend(citations.blobs);
                                    cited_pages.extend(citations.pin_pages);
                                    round.plans.cites(meta, [manifest.plan.sha256.clone()]);
                                    continue;
                                }
                            }
                        }
                    }
                }
            };
            round.blockers.insert(why);
        }
        for meta in rest {
            if cited_pages.contains(&meta.key) {
                continue;
            }
            if let Some(why) = self.read_pin_page(round, prefix, meta).await? {
                round.blockers.insert(why);
                continue;
            }
            let snapshot = self.keys.parse_release_record(&meta.key);
            let Some((_, cell, inputs, sha256)) = snapshot else {
                if !self.is_pin_page(prefix, &meta.key) {
                    round.blockers.insert(format!("{} is not an object of the layout", meta.key.0));
                }
                continue;
            };
            match read::<CellRecord>(self.store(), &meta.key, RECORD_SIZE_LIMIT).await? {
                Some(Ok((_, bytes, record)))
                    if biscuit_hash::sha256_hash_bytes(&bytes) == sha256
                        && record.header().repository_id == self.context.repository_id
                        && record.header().cell == cell
                        && Some(record.header().inputs.clone()) == inputs.segments().ok().map(|segments| segments.join("/")) =>
                {
                    round.referenced.extend(cited(&record).map(str::to_owned));
                    round.snapshots.insert(meta.key.clone(), meta.etag.clone());
                }
                Some(Ok(_)) => {
                    round.blockers.insert(format!(
                        "{} holds bytes other than its key's digest, or the record of another cell or inputs",
                        meta.key.0
                    ));
                }
                Some(Err(why)) => {
                    round.blockers.insert(why);
                }
                None => {
                    round.blockers.insert(format!("{} was listed and is absent", meta.key.0));
                }
            }
        }
        Ok(())
    }

    /// The SHA-256 a pin page key names: `<lead>/pins/<sha256>.json` under
    /// `prefix`, rebuilt exactly.
    fn pin_page_digest<'k>(&self, prefix: &ObjectKey, key: &'k ObjectKey) -> Option<&'k str> {
        let relative = key.0.strip_prefix(&prefix.0)?.strip_suffix(".json")?;
        let (lead, sha256) = relative.split_once("/pins/")?;
        let lead = decode_segment(lead).ok()?;
        pin_page_key(self.context, &lead, sha256).is_ok_and(|rebuilt| rebuilt == *key).then_some(sha256)
    }

    fn is_pin_page(&self, prefix: &ObjectKey, key: &ObjectKey) -> bool {
        self.pin_page_digest(prefix, key).is_some()
    }

    /// Reads an uncited pin page and references its blobs; `Some(why)` when
    /// it does not verify against its own key. Anything that is not a pin
    /// page key is left to the caller.
    async fn read_pin_page(
        &self,
        round: &mut Round,
        prefix: &ObjectKey,
        meta: &ObjectMeta,
    ) -> Result<Option<String>, EvidenceError> {
        let Some(sha256) = self.pin_page_digest(prefix, &meta.key) else {
            return Ok(None);
        };
        Ok(match read::<PinPage>(self.store(), &meta.key, CONTROL_DOCUMENT_LIMIT).await? {
            None => Some(format!("{} was listed and is absent", meta.key.0)),
            Some(Err(why)) => Some(why),
            Some(Ok((_, bytes, _))) if biscuit_hash::sha256_hash_bytes(&bytes) != sha256 => {
                Some(format!("{} holds bytes other than its key's digest", meta.key.0))
            }
            Some(Ok((_, _, page))) => {
                round.referenced.extend(page.blobs().map(str::to_owned));
                None
            }
        })
    }

    /// A boundary pins every revision of the original evidence it cites.
    async fn scan_promotions(
        &self,
        round: &mut Round,
        prefix: &ObjectKey,
        listing: &[ObjectMeta],
    ) -> Result<(), EvidenceError> {
        for meta in listing {
            let head = meta
                .key
                .0
                .strip_prefix(&prefix.0)
                .and_then(|rest| rest.strip_suffix(".json"))
                .map(|head| ObjectId(head.to_owned()))
                .filter(|head| self.keys.promotion(head).is_ok_and(|key| key == meta.key));
            let Some(head) = head else {
                round.blockers.insert(format!("{} is not an object of the layout", meta.key.0));
                continue;
            };
            match read::<PromotionBoundary>(self.store(), &meta.key, CONTROL_DOCUMENT_LIMIT).await? {
                Some(Ok((_, _, boundary)))
                    if boundary.head == head.0 && boundary.repository_id == self.context.repository_id => {
                        round.plans.cites(meta, [boundary.plan_sha256.clone()]);
                        for source in &boundary.sources {
                            let Some((coordinates, revision_id)) = Keys::parse_relative_revision(&source.revision) else {
                                round.blockers.insert(format!("{} has an invalid revision citation", meta.key.0));
                                continue;
                            };
                            if coordinates.scope.label() != source.scope
                                || coordinates.cell != source.cell
                                || coordinates.inputs.segments()?.join("/") != source.inputs
                            {
                                round.blockers.insert(format!("{} has a revision citation for a different cell", meta.key.0));
                                continue;
                            }
                            let key = self.keys.revision(&coordinates.scope, &coordinates.cell, &coordinates.inputs, revision_id)?;
                            match self.read_revision(&key, &coordinates, Some(&source.sha256)).await? {
                                Ok((etag, _, record)) => {
                                    round.referenced.extend(cited(&record).map(str::to_owned));
                                    round.pinned_revisions.insert(key.clone(), etag.clone());
                                    round.consulted.insert(key, Some(etag));
                                }
                                Err(why) => {
                                    round.blockers.insert(why);
                                }
                            }
                        }
                    }
                Some(Ok(_)) => {
                    round.blockers.insert(format!("{} describes another head or repository than its key", meta.key.0));
                }
                Some(Err(why)) => {
                    round.blockers.insert(why);
                }
                None => {
                    round.blockers.insert(format!("{} was listed and is absent", meta.key.0));
                }
            }
        }
        Ok(())
    }

    /// Grace copies still in grace reference what they cite; older ones are
    /// prune-eligible and reference nothing.
    async fn scan_grace_copies(&self, round: &mut Round) -> Result<(), EvidenceError> {
        let prefix = self.keys.area("superseded")?;
        let today = self.now / DAY;
        for meta in list_all(self.store(), &prefix).await? {
            let tail = &meta.key.0[prefix.0.len()..];
            let parsed = tail.split_once('/').and_then(|(date, original)| {
                let day = scan::days(date)?;
                let (path, digest) = original.strip_suffix(".json")?.rsplit_once('/')?;
                let old_key = Keys::parse_relative_revision(original)
                    .is_some_and(|(_, name)| !is_revision_attempt(name));
                let original = if old_key { original.to_owned() } else { format!("{path}.json") };
                let (coordinates, _) = Keys::parse_relative_revision(&original)?;
                let key = self.keys.superseded_revision(
                    date,
                    &ObjectKey(format!("{}{original}", &prefix.0[..prefix.0.len() - "superseded/".len()])),
                    digest,
                ).ok()?;
                (key == meta.key).then_some((day, coordinates, digest))
            });
            let Some((day, coordinates, sha)) = parsed else {
                round.blockers.insert(format!("{} is not a grace copy of a revision", meta.key.0));
                continue;
            };
            if today >= day as u64 + GRACE_DAYS {
                continue;
            }
            match self.read_revision(&meta.key, &coordinates, Some(sha)).await? {
                Ok((etag, _, record)) if etag == meta.etag => {
                    round.referenced.extend(cited(&record).map(str::to_owned));
                    round.consulted.insert(meta.key, Some(etag));
                }
                Ok(_) => {
                    round.blockers.insert(format!("{} changed after it was listed", meta.key.0));
                }
                Err(why) => {
                    round.blockers.insert(why);
                }
            }
        }
        Ok(())
    }

    /// Reads an immutable revision, checking its coordinates and any digest
    /// supplied by its citation or historical name.
    async fn read_revision(
        &self,
        key: &ObjectKey,
        coordinates: &CellCoordinates,
        sha: Option<&str>,
    ) -> Result<Result<(ETag, Vec<u8>, CellRecord), String>, EvidenceError> {
        let Some(body) = self.store().get(key, RECORD_SIZE_LIMIT as u64).await? else {
            return Ok(Err(format!("{} was listed and is absent", key.0)));
        };
        let etag = body.meta.etag.clone();
        let content = match body.bytes().await {
            Ok(content) => content,
            Err(EvidenceError::Malformed { reason, .. }) => return Ok(Err(format!("{} {reason}", key.0))),
            Err(error) => return Err(error),
        };
        if sha.is_some_and(|sha| biscuit_hash::sha256_hash_bytes(&content) != sha) {
            return Ok(Err(format!("{}: its bytes differ from the cited revision digest", key.0)));
        }
        Ok(self.record(key, &content, coordinates).map(|record| (etag, content, record)))
    }

    async fn scan_blobs(&self, round: &mut Round) -> Result<(), EvidenceError> {
        let prefix = self.keys.area("blobs/sha256")?;
        let mut blobs = BTreeMap::new();
        for meta in list_all(self.store(), &prefix).await? {
            let sha = &meta.key.0[prefix.0.len()..];
            if self.keys.blob(sha).ok().as_ref() == Some(&meta.key) {
                blobs.insert(sha.to_owned(), meta.etag);
            } else {
                round.blockers.insert(format!("{} is not a blob key", meta.key.0));
            }
        }
        round.blobs = Some(blobs);
        Ok(())
    }

    async fn read_baseline(&self, round: &mut Round) -> Result<(), EvidenceError> {
        let pointer_key = self.keys.sweep_pointer()?;
        let unreadable = |round: &mut Round, why: String| {
            round.blockers.insert(why);
            round.baseline = Some(Baseline::Unreadable);
        };
        let pointer = match read::<SweepPointer>(self.store(), &pointer_key, CONTROL_DOCUMENT_LIMIT).await? {
            None => {
                round.consulted.insert(pointer_key, None);
                round.baseline = Some(Baseline::Absent);
                return Ok(());
            }
            Some(Err(why)) => {
                round.consulted.insert(pointer_key.clone(), self.store().head(&pointer_key).await?.map(|meta| meta.etag));
                unreadable(round, why);
                return Ok(());
            }
            Some(Ok((etag, _, pointer))) => {
                round.consulted.insert(pointer_key, Some(etag.clone()));
                round.pointer = Some(etag);
                pointer
            }
        };
        let manifest_key = self.keys.sweep(&pointer.sweep)?;
        let Some(body) = self.store().get(&manifest_key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            unreadable(round, format!("{} is named by the sweep pointer and absent", manifest_key.0));
            return Ok(());
        };
        let content = match body.bytes().await {
            Ok(content) => content,
            Err(EvidenceError::Malformed { reason, .. }) => {
                unreadable(round, format!("{} {reason}", manifest_key.0));
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        let manifest = match pointer.verify(&content) {
            Ok(manifest) if manifest.repository_id == self.context.repository_id => manifest,
            Ok(_) => {
                unreadable(round, format!("{} is another repository's sweep", manifest_key.0));
                return Ok(());
            }
            Err(error) => {
                unreadable(round, format!("{} does not validate: {error}", manifest_key.0));
                return Ok(());
            }
        };
        if manifest.time > self.now {
            unreadable(round, format!("{} completed after the clock's current time", manifest_key.0));
            return Ok(());
        }
        if manifest.version == 1 {
            round.baseline = Some(Baseline::Historical(pointer.sweep));
            return Ok(());
        }
        let (plan_pages, superseded_pages) =
            manifest.plans.as_ref().map_or((&[][..], &[][..]), |plans| (&plans.unreferenced[..], &plans.superseded[..]));
        if self.now - manifest.time < SWEEP_SPACING_SECONDS {
            round.baseline = Some(Baseline::TooRecent);
            return Ok(());
        }
        let unindexed = match read_pages(self.store(), &self.keys, &manifest.unindexed).await? {
            Ok(entries) => entries,
            Err(why) => {
                unreadable(round, why);
                return Ok(());
            }
        };
        let unreferenced = match read_pages(self.store(), &self.keys, &manifest.unreferenced).await? {
            Ok(entries) => entries,
            Err(why) => {
                unreadable(round, why);
                return Ok(());
            }
        };
        let plan_unreferenced = match read_pages(self.store(), &self.keys, plan_pages).await? {
            Ok(entries) => entries,
            Err(why) => {
                unreadable(round, why);
                return Ok(());
            }
        };
        let plan_superseded = match read_supersession_pages(self.store(), &self.keys, superseded_pages).await? {
            Ok(entries) => entries,
            Err(why) => {
                unreadable(round, why);
                return Ok(());
            }
        };
        round.baseline = Some(Baseline::Usable {
            sweep: pointer.sweep,
            unindexed: unindexed.into_iter().collect(),
            unreferenced: unreferenced.into_iter().collect(),
            plan_unreferenced: plan_unreferenced.into_iter().collect(),
            plan_superseded: plan_superseded.into_iter().map(|entry| (entry.context.clone(), entry)).collect(),
        });
        Ok(())
    }

    // --- Classification and compaction ----------------------------------

    /// The passes of `record` whose every cited blob is verified.
    async fn qualifying(&self, record: &CellRecord, verifier: &mut Verifier<'_>) -> Result<BTreeSet<String>, EvidenceError> {
        let mut qualifying = BTreeSet::new();
        for (id, blobs) in classify::pass_proofs(record) {
            let mut verified = true;
            for blob in blobs {
                if !verifier.verified(blob).await? {
                    verified = false;
                    break;
                }
            }
            if verified {
                qualifying.insert(id.to_owned());
            }
        }
        Ok(qualifying)
    }

    /// Compacts every readable record to what it retains: the smaller
    /// revision is written create-only, then the index is replaced only if
    /// it still has the ETag read. A lost race rereads and reclassifies,
    /// keeping whatever arrived; it never overwrites.
    async fn compact(&mut self, round: &mut Round) -> Result<(), EvidenceError> {
        let store = self.services.store.clone();
        let listed = round.blobs.clone();
        let mut verifier = Verifier::new(store.as_ref(), &self.keys, listed.as_ref());
        let keys: Vec<ObjectKey> = round.indexes.keys().cloned().collect();
        for key in keys {
            for _ in 0..APPEND_ROUNDS {
                let indexed = round.indexes[&key].clone();
                let qualifying = self.qualifying(&indexed.record, &mut verifier).await?;
                let known = self.known.get(&key).cloned().unwrap_or_default();
                let late: BTreeSet<String> = indexed
                    .record
                    .observation_ids()
                    .into_iter()
                    .filter(|id| !known.contains(*id))
                    .map(str::to_owned)
                    .collect();
                let mode = self.mode(&indexed.coordinates.scope);
                let git = self.services.git.as_ref();
                let keep = classify::retained(&indexed.record, mode, &qualifying, &late, git, &mut self.ancestry).await?;
                if keep.len() == indexed.record.observation_ids().len() {
                    break;
                }
                let keep: BTreeSet<&str> = keep.iter().map(String::as_str).collect();
                let compacted = match indexed.record.retain(&keep).and_then(|record| {
                    let text = record.to_canonical()?;
                    Ok((record, text))
                }) {
                    Ok(compacted) => compacted,
                    Err(error) => {
                        round.blockers.insert(format!("{}: its compaction does not validate: {error}", key.0));
                        break;
                    }
                };
                let (record, text) = compacted;
                let sha = biscuit_hash::sha256_hash_bytes(text.as_bytes());
                let coordinates = &indexed.coordinates;
                let revision = self.keys.fresh_revision(&coordinates.scope, &coordinates.cell, &coordinates.inputs)?;
                let attempt = RevisionAttempt::start(self.services.clock.as_ref());
                let created = attempt.io(put_content_named(store.as_ref(), &revision, Bytes::from(text.clone()), RECORD_SIZE_LIMIT)).await;
                if attempt.expired() {
                    continue;
                }
                let revision_etag = created?;
                round.written.insert(revision.clone(), revision_etag.clone());
                let index = CellIndex { revision: relative(&revision).to_owned(), sha256: sha, bytes: text.len() as u64 };
                let index_bytes = Bytes::from(index.to_canonical().map_err(|error| error.into_stored_error(&key.0))?);
                let written = match attempt.io(store.put_match(&key, &indexed.etag, index_bytes)).await {
                    Ok(PutOutcome::Written(etag)) => Some(etag),
                    Ok(PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => None,
                    Err(error) => return Err(error),
                };
                let etag = match written {
                    Some(etag) => etag,
                    None => match self.read_index(&key, indexed.coordinates.clone()).await? {
                        // The write committed and only its answer was lost.
                        Ok(now) if now.revision == revision => now.etag,
                        Ok(now) => {
                            round.named.remove(&indexed.revision);
                            round.named.insert(now.revision.clone());
                            round.consulted.insert(key.clone(), Some(now.etag.clone()));
                            round.indexes.insert(key.clone(), now);
                            continue;
                        }
                        Err(why) => {
                            round.blockers.insert(why);
                            round.indexes.remove(&key);
                            round.unreadable_indexes.insert(key.clone());
                            break;
                        }
                    },
                };
                round.named.remove(&indexed.revision);
                round.named.insert(revision.clone());
                round.unindexed_now.insert(indexed.revision.clone(), indexed.revision_etag.clone());
                round.consulted.insert(key.clone(), Some(etag.clone()));
                round.compacted.push(entry(&key, Some(&etag)));
                round.indexes.insert(key.clone(), Indexed { etag, revision, revision_etag, record, ..indexed });
                break;
            }
        }
        Ok(())
    }

    /// Decides every revision no index names. It is deleted only when the
    /// last complete sweep, at least a day old, already found it unindexed
    /// with the same ETag, and every observation it holds is either in its
    /// index's record or released by classification of the two together.
    /// Anything else (a new orphan, an unclassified upload) is kept.
    async fn classify_unindexed(&mut self, round: &mut Round) -> Result<(), EvidenceError> {
        let store = self.services.store.clone();
        let listed = round.blobs.clone();
        let mut verifier = Verifier::new(store.as_ref(), &self.keys, listed.as_ref());
        for (revision, etag) in round.revisions.clone() {
            if round.named.contains(&revision) || round.pinned_revisions.contains_key(&revision) {
                continue;
            }
            let Some((coordinates, revision_id)) = self.keys.parse_revision(&revision) else {
                round.blockers.insert(format!("{} is not an object of the layout", revision.0));
                continue;
            };
            let digest = (!is_revision_attempt(&revision_id)).then_some(revision_id.as_str());
            let (bytes, record) = match self.read_revision(&revision, &coordinates, digest).await? {
                Ok((found, bytes, record)) if found == etag => (bytes, record),
                Ok(_) => {
                    round.blockers.insert(format!("{} changed after it was listed", revision.0));
                    continue;
                }
                Err(why) => {
                    round.blockers.insert(why);
                    continue;
                }
            };
            round.referenced.extend(cited(&record).map(str::to_owned));
            let index_key = self.keys.cell_index(&coordinates.scope, &coordinates.cell, &coordinates.inputs)?;
            let seen_before = match &round.baseline {
                Some(Baseline::Usable { unindexed, .. }) => unindexed.contains(&entry(&revision, Some(&etag))),
                _ => false,
            };
            if !seen_before || round.unreadable_indexes.contains(&index_key) {
                round.kept_unindexed.insert(revision, etag);
                continue;
            }
            let indexed = round.indexes.get(&index_key).map(|indexed| &indexed.record);
            let merged = match indexed {
                Some(current) => current.merge(&record),
                None => Ok(record.clone()),
            };
            let Ok(merged) = merged else {
                round.kept_unindexed.insert(revision, etag);
                continue;
            };
            let qualifying = self.qualifying(&merged, &mut verifier).await?;
            let mode = self.mode(&coordinates.scope);
            let keep = classify::retained(&merged, mode, &qualifying, &BTreeSet::new(), self.services.git.as_ref(), &mut self.ancestry).await?;
            let in_index: BTreeSet<&str> = indexed.map(CellRecord::observation_ids).unwrap_or_default();
            let released: Vec<&str> = record.observation_ids().into_iter().filter(|id| !in_index.contains(id)).collect();
            if released.iter().any(|id| keep.contains(*id)) {
                round.kept_unindexed.insert(revision, etag);
                continue;
            }
            round.consulted.entry(index_key).or_insert(None);
            round.revision_deletions.push(RevisionDeletion {
                key: revision,
                etag,
                bytes,
                coordinates,
                seal: !released.is_empty(),
            });
        }
        Ok(())
    }

    /// Blobs no revision, grace copy, or release snapshot cites, and those of
    /// them the last complete sweep already found unreferenced with the same
    /// ETag.
    fn collect_blobs(&self, round: &mut Round) {
        for indexed in round.indexes.values() {
            round.referenced.extend(cited(&indexed.record).map(str::to_owned));
        }
        let candidates: Vec<(ObjectKey, ETag)> = match &round.baseline {
            Some(Baseline::Usable { unreferenced, .. }) => self
                .unreferenced(round)
                .into_iter()
                .filter(|entry| unreferenced.contains(entry))
                .filter_map(|entry| Some((ObjectKey(entry.key), ETag(entry.etag?))))
                .collect(),
            _ => Vec::new(),
        };
        round.blob_deletions = candidates;
    }

    fn unreferenced(&self, round: &Round) -> Vec<InventoryEntry> {
        let Some(blobs) = &round.blobs else {
            return Vec::new();
        };
        blobs
            .iter()
            .filter(|(sha, _)| !round.referenced.contains(*sha))
            .filter_map(|(sha, etag)| Some(entry(&self.keys.blob(sha).ok()?, Some(etag))))
            .collect()
    }

    /// Revisions no index names once this round is done, for the manifest.
    fn unindexed_after(&self, round: &Round, deleted: &BTreeSet<&str>) -> Vec<InventoryEntry> {
        let mut unindexed: BTreeMap<&ObjectKey, &ETag> = round.kept_unindexed.iter().collect();
        for (key, etag) in round.unindexed_now.iter().chain(&round.written) {
            if !round.named.contains(key) && !round.pinned_revisions.contains_key(key) && !deleted.contains(key.0.as_str()) {
                unindexed.insert(key, etag);
            }
        }
        unindexed.into_iter().map(|(key, etag)| entry(key, Some(etag))).collect()
    }

    // --- Deletion --------------------------------------------------------

    /// Whether every consulted version is still what this round read: each
    /// point-read key by `HEAD`, each pin area by a fresh complete listing.
    async fn recheck(&self, round: &Round) -> Result<bool, EvidenceError> {
        let mut expected: BTreeMap<&ObjectKey, Option<&ETag>> =
            round.consulted.iter().map(|(key, etag)| (key, etag.as_ref())).collect();
        for deletion in &round.revision_deletions {
            expected.insert(&deletion.key, Some(&deletion.etag));
        }
        for (key, etag) in &round.blob_deletions {
            expected.insert(key, Some(etag));
        }
        for (key, etag) in expected {
            if self.store().head(key).await?.map(|meta| meta.etag).as_ref() != etag {
                return Ok(false);
            }
        }
        for (prefix, listing) in &round.pins {
            let now: BTreeMap<ObjectKey, ETag> =
                list_all(self.store(), prefix).await?.into_iter().map(|meta| (meta.key, meta.etag)).collect();
            if now != *listing {
                return Ok(false);
            }
        }
        Ok(true)
    }

    async fn delete(&self, round: &mut Round, outcome: &mut Outcome) -> Result<(), EvidenceError> {
        let date = scan::date(self.now);
        for deletion in std::mem::take(&mut round.revision_deletions) {
            let coordinates = &deletion.coordinates;
            let index_key = self.keys.cell_index(&coordinates.scope, &coordinates.cell, &coordinates.inputs)?;
            if self.store().head(&index_key).await?.map(|meta| meta.etag).as_ref()
                != round.consulted[&index_key].as_ref()
            {
                round.deletion_raced = true;
                round.kept_unindexed.insert(deletion.key, deletion.etag);
                continue;
            }
            if deletion.seal {
                let digest = biscuit_hash::sha256_hash_bytes(&deletion.bytes);
                let sealed = self.keys.superseded_revision(&date, &deletion.key, &digest)?;
                let etag = put_content_named(self.store(), &sealed, Bytes::from(deletion.bytes.clone()), RECORD_SIZE_LIMIT).await?;
                outcome.sealed.push(entry(&sealed, Some(&etag)));
            }
            self.store().delete(&deletion.key).await?;
            outcome.deleted.push(entry(&deletion.key, Some(&deletion.etag)));
        }
        if round.deletion_raced {
            return Ok(());
        }
        for (key, etag) in std::mem::take(&mut round.blob_deletions) {
            self.store().delete(&key).await?;
            outcome.deleted.push(entry(&key, Some(&etag)));
        }
        Ok(())
    }

    fn preserved(&self, round: &Round) -> Vec<InventoryEntry> {
        let mut preserved: BTreeMap<ObjectKey, ETag> = BTreeMap::new();
        for indexed in round.indexes.values() {
            preserved.insert(indexed.revision.clone(), indexed.revision_etag.clone());
        }
        preserved.extend(round.kept_unindexed.iter().map(|(key, etag)| (key.clone(), etag.clone())));
        preserved.extend(round.pinned_revisions.iter().map(|(key, etag)| (key.clone(), etag.clone())));
        preserved.extend(round.snapshots.iter().map(|(key, etag)| (key.clone(), etag.clone())));
        if let Some(blobs) = &round.blobs {
            for (sha, etag) in blobs.iter().filter(|(sha, _)| round.referenced.contains(*sha)) {
                if let Ok(key) = self.keys.blob(sha) {
                    preserved.insert(key, etag.clone());
                }
            }
        }
        preserved.extend(self.plan_preserved(round));
        preserved.iter().map(|(key, etag)| entry(key, Some(etag))).collect()
    }

    fn consulted_entries(&self, round: &Round) -> Vec<InventoryEntry> {
        let mut consulted: BTreeMap<ObjectKey, Option<ETag>> = round.consulted.clone();
        for listing in round.pins.values() {
            consulted.extend(listing.iter().map(|(key, etag)| (key.clone(), Some(etag.clone()))));
        }
        for (key, etag) in self.plan_consulted(round) {
            consulted.entry(key).or_insert(Some(etag));
        }
        consulted.iter().map(|(key, etag)| entry(key, etag.as_ref())).collect()
    }
}

/// Stores the certificate (pages first, then the content-named root) and
/// returns it, without a sweep.
async fn store_certificate(
    services: &Services,
    keys: &Keys,
    repository_id: u64,
    request: CertifiedRequest,
    time: u64,
    rounds: u32,
    outcome: Outcome,
) -> Result<RetentionCertificate, EvidenceError> {
    let store = services.store.as_ref();
    let complete = outcome.complete;
    let stored = StoredCertificate {
        version: 2,
        repository_id,
        request: request.clone(),
        time,
        rounds: u64::from(rounds),
        complete,
        cancelled: outcome.cancelled.clone(),
        consulted: write_pages(store, keys, &outcome.consulted).await?,
        preserved: write_pages(store, keys, &outcome.preserved).await?,
        compacted: write_pages(store, keys, &outcome.compacted).await?,
        sealed: write_pages(store, keys, &outcome.sealed).await?,
        deleted: write_pages(store, keys, &outcome.deleted).await?,
        plans: outcome.plans.clone(),
    };
    let text = stored.to_canonical().map_err(|error| error.into_stored_error("retention certificate"))?;
    let key = keys.retention_certificate(&biscuit_hash::sha256_hash_bytes(text.as_bytes()))?;
    put_content_named(store, &key, Bytes::from(text), CONTROL_DOCUMENT_LIMIT).await?;
    Ok(RetentionCertificate {
        key,
        request,
        time,
        rounds,
        complete,
        cancelled: outcome.cancelled,
        consulted: outcome.consulted,
        preserved: outcome.preserved,
        compacted: outcome.compacted,
        sealed: outcome.sealed,
        deleted: outcome.deleted,
        sweep: None,
        plans: outcome.plans,
    })
}
