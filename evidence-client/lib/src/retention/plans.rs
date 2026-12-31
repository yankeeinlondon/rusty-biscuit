//! What a sweep keeps and deletes under `plans/`.
//!
//! A lookup record (`plans/context/sha256/<context>.json`) is superseded
//! once another lookup of its group (same repository, integration ref,
//! event, request mode, and exact integration base) names a strict
//! descendant head, as the retention verifier's ancestry decides. It is
//! deleted [`SUPERSEDED_PLAN_DAYS`] after the earliest such descendant's
//! verified start, and the sweep manifest carries that start forward so
//! deleting the descendant never resets the period. Plan bytes
//! (`plans/sha256/<sha256>`) are deleted only when nothing cites them (an
//! anchor, a historical certification, a run record, a promotion boundary,
//! a release manifest, the list of a pushed commit, or a remaining lookup) in
//! two complete sweeps at least a day apart. Conflict markers and the records
//! of commits' lists (`plans/commits/<commit>.json`) are never deleted. An object that
//! cannot be read or classified withholds every plan deletion. See
//! `evidence-client/docs/retention.md`.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::{
    AnchorEnvelope, CONTROL_DOCUMENT_LIMIT, Document, InventoryEntry, LookupCounts, PlanByteCounts, PlanCoverage,
    PlanSupersession, PromotionBoundary, ReleaseManifest,
};
use crate::error::EvidenceError;
use crate::keys::{Keys, decode_segment};
use crate::plan_contract::transport::{CommitPlan, LOOKUP_SIZE_LIMIT, PlanConflict, PlanEnvelope};
use crate::run_records::contracts::PostMergeRecord;
use crate::storage::append::APPEND_ROUNDS;
use crate::storage::plans::put_plan;
use crate::storage::{ETag, ObjectKey, ObjectMeta, ObjectStore};

use super::scan::{list_all, read};
use super::{Baseline, DAY, Outcome, Round, Run, entry};

/// Days after supersession a lookup record is deleted.
pub const SUPERSEDED_PLAN_DAYS: u64 = 14;

/// The areas whose objects may cite plan bytes, besides `plans/` itself.
const CITING_AREAS: &[&str] = &["anchors", "runs", "promotions", "releases"];

/// What one stored object is, as far as plans are concerned.
#[derive(Clone)]
enum Found {
    Bytes(String),
    Lookup(Box<Lookup>),
    Conflict,
    /// A citing object and the plan digests it cites (none for one that
    /// cites no plan).
    Cites(BTreeSet<String>),
    /// Why it cannot be used. Its presence withholds every plan deletion.
    Unusable(String),
}

/// The members of a valid lookup record retention classifies by.
#[derive(Clone)]
struct Lookup {
    context: String,
    group: Group,
    head: String,
    selection: String,
    started_at: u64,
}

/// Lookups that can supersede one another. The repository is always this
/// client's: a lookup of another is unusable.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Group {
    integration_ref: String,
    event: String,
    request_mode: Option<String>,
    base: Option<String>,
}

/// One complete look at `plans/` and every citing area.
#[derive(Default, Clone)]
struct View {
    plans: BTreeMap<ObjectKey, ETag>,
    citers: BTreeMap<ObjectKey, ETag>,
    /// Digests some citing object names.
    cited: BTreeSet<String>,
    /// Each valid lookup's selection digest, by key.
    selections: BTreeMap<ObjectKey, String>,
    unusable: BTreeSet<String>,
}

impl View {
    /// Every digest a citer or a lookup not in `without` names.
    fn references(&self, without: &BTreeMap<ObjectKey, ETag>) -> BTreeSet<String> {
        let mut references = self.cited.clone();
        references.extend(
            self.selections.iter().filter(|(key, _)| !without.contains_key(*key)).map(|(_, selection)| selection.clone()),
        );
        references
    }
}

/// One round's classification of `plans/`.
#[derive(Default)]
pub(super) struct PlanRound {
    /// This request is a sweep, which covers `plans/`.
    covered: bool,
    /// Every object read this round, by key and the ETag it was listed with;
    /// a recheck reads only what changed.
    cache: BTreeMap<ObjectKey, (ETag, Found)>,
    /// The view classification decided on.
    classified: View,
    /// The latest view, after any deletion.
    view: View,
    /// Each superseded lookup still listed, with the supersession carried.
    superseded: BTreeMap<ObjectKey, PlanSupersession>,
    due_lookups: BTreeMap<ObjectKey, ETag>,
    due_bytes: BTreeMap<ObjectKey, ETag>,
    withheld: BTreeSet<String>,
    deleted: BTreeMap<ObjectKey, ETag>,
    /// A deletion failed part way; the pointer is not moved, so the next
    /// sweep finishes it against the same baseline.
    pub(super) failed: bool,
}

impl PlanRound {
    /// Records what a promotion boundary or release manifest the pin scan
    /// already read cites, so the plan view need not read it again.
    pub(super) fn cites(&mut self, meta: &ObjectMeta, digests: impl IntoIterator<Item = String>) {
        self.cache.insert(meta.key.clone(), (meta.etag.clone(), Found::Cites(digests.into_iter().collect())));
    }

    fn kind(&self, key: &ObjectKey) -> Option<&Found> {
        self.cache.get(key).map(|(_, found)| found)
    }
}

fn unusable(why: String) -> Found {
    Found::Unusable(why)
}

fn lower_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The context digest a lookup or marker key names.
fn context_name(key: &ObjectKey) -> Option<&str> {
    let (_, rest) = key.0.split_once("/plans/")?;
    rest.strip_prefix("context/sha256/").and_then(|name| name.strip_suffix(".json"))
}

fn is_lookup_key(key: &ObjectKey) -> bool {
    context_name(key).is_some()
}

fn is_marker_key(key: &ObjectKey) -> bool {
    key.0.split_once("/plans/").is_some_and(|(_, rest)| rest.starts_with("conflicts/"))
}

fn is_commit_key(key: &ObjectKey) -> bool {
    key.0.split_once("/plans/").is_some_and(|(_, rest)| rest.starts_with("commits/"))
}

/// After a protected writer stores a citation of the plan `sha256`, checks
/// that its bytes are still stored and puts them back with the same
/// create-only write when a sweep deleted them in between, so no citation it
/// acknowledges dangles. Returns whether they were restored.
///
/// # Errors
///
/// `InvalidInput` when `bytes` are not that plan; `Unavailable` when they
/// were deleted again after every restore; the store's own errors.
pub(crate) async fn reverify_plan(
    store: &dyn ObjectStore,
    keys: &Keys,
    sha256: &str,
    bytes: &[u8],
) -> Result<bool, EvidenceError> {
    if biscuit_hash::sha256_hash_bytes(bytes) != sha256 {
        return Err(EvidenceError::InvalidInput(format!("the plan bytes to reverify are not plan {sha256}")));
    }
    let key = keys.plan(sha256)?;
    let mut restored = false;
    for _ in 0..APPEND_ROUNDS {
        if store.head(&key).await?.is_some() {
            return Ok(restored);
        }
        put_plan(store, keys, bytes).await?;
        restored = true;
    }
    Err(EvidenceError::Unavailable(format!("{}: the cited plan was deleted again after each restore", key.0)))
}

impl Run<'_> {
    /// Lists `plans/` and every citing area to the last page, reading each
    /// object not already in `cache` at its listed ETag.
    async fn plan_view(&self, cache: &mut BTreeMap<ObjectKey, (ETag, Found)>) -> Result<View, EvidenceError> {
        let mut view = View::default();
        let prefix = self.keys.plans_prefix()?;
        for meta in list_all(self.store(), &prefix).await? {
            let found = match cache.get(&meta.key) {
                Some((etag, found)) if *etag == meta.etag => found.clone(),
                _ => {
                    let found = self.plan_object(&prefix, &meta).await?;
                    cache.insert(meta.key.clone(), (meta.etag.clone(), found.clone()));
                    found
                }
            };
            match found {
                Found::Lookup(lookup) => {
                    view.selections.insert(meta.key.clone(), lookup.selection);
                }
                Found::Unusable(why) => {
                    view.unusable.insert(why);
                }
                Found::Cites(digests) => view.cited.extend(digests),
                Found::Bytes(_) | Found::Conflict => {}
            }
            view.plans.insert(meta.key, meta.etag);
        }
        for area in CITING_AREAS {
            let prefix = if *area == "anchors" { self.keys.anchors_prefix()? } else { self.keys.area(area)? };
            for meta in list_all(self.store(), &prefix).await? {
                let found = match cache.get(&meta.key) {
                    Some((etag, found)) if *etag == meta.etag => found.clone(),
                    _ => {
                        let found = self.citing_object(area, &prefix, &meta).await?;
                        cache.insert(meta.key.clone(), (meta.etag.clone(), found.clone()));
                        found
                    }
                };
                match found {
                    Found::Cites(digests) => view.cited.extend(digests),
                    Found::Unusable(why) => {
                        view.unusable.insert(why);
                    }
                    Found::Bytes(_) | Found::Lookup(_) | Found::Conflict => {}
                }
                view.citers.insert(meta.key, meta.etag);
            }
        }
        Ok(view)
    }

    /// Reads `meta` only when it holds `T`, checking it is still the
    /// version listed.
    async fn read_listed<T: Document>(&self, meta: &ObjectMeta, limit: usize) -> Result<Result<T, String>, EvidenceError> {
        Ok(match read::<T>(self.store(), &meta.key, limit).await? {
            None => Err(format!("{} was listed and is absent", meta.key.0)),
            Some(Err(why)) => Err(why),
            Some(Ok((etag, _, _))) if etag != meta.etag => Err(format!("{} changed after it was listed", meta.key.0)),
            Some(Ok((_, _, document))) => Ok(document),
        })
    }

    async fn plan_object(&self, prefix: &ObjectKey, meta: &ObjectMeta) -> Result<Found, EvidenceError> {
        let relative = meta.key.0.strip_prefix(&prefix.0).unwrap_or_default();
        let layout = || unusable(format!("{} is not an object of the plan layout", meta.key.0));
        if let Some(sha) = relative.strip_prefix("sha256/") {
            return Ok(if self.keys.plan(sha).is_ok_and(|key| key == meta.key) { Found::Bytes(sha.to_owned()) } else { layout() });
        }
        if let Some(name) = relative.strip_prefix("context/sha256/").and_then(|name| name.strip_suffix(".json")) {
            if !self.keys.plan_context(name).is_ok_and(|key| key == meta.key) {
                return Ok(layout());
            }
            let envelope = match self.read_listed::<PlanEnvelope>(meta, LOOKUP_SIZE_LIMIT).await? {
                Ok(envelope) => envelope,
                Err(why) => return Ok(unusable(why)),
            };
            if !envelope.context_sha256().is_ok_and(|named| named == name) {
                return Ok(unusable(format!("{}: the lookup record's context does not hash to its name", meta.key.0)));
            }
            let context = &envelope.claim.context;
            if context.repository_id != self.context.repository_id {
                return Ok(unusable(format!("{} is another repository's lookup record", meta.key.0)));
            }
            return Ok(Found::Lookup(Box::new(Lookup {
                context: name.to_owned(),
                group: Group {
                    integration_ref: context.integration_ref.clone(),
                    event: context.event.clone(),
                    request_mode: context.request_mode.clone(),
                    base: context.base.as_ref().map(|base| base.0.clone()),
                },
                head: context.head.0.clone(),
                selection: envelope.claim.selection_sha256.clone(),
                started_at: envelope.producer.started_at,
            })));
        }
        if let Some(commit) = relative.strip_prefix("commits/").and_then(|name| name.strip_suffix(".json")) {
            if !self.keys.commit_plan(commit).is_ok_and(|key| key == meta.key) {
                return Ok(layout());
            }
            return Ok(match self.read_listed::<CommitPlan>(meta, CONTROL_DOCUMENT_LIMIT).await? {
                Ok(record) if record.head.0 == commit => Found::Cites(BTreeSet::from([record.plan_sha256])),
                Ok(_) => unusable(format!("{}: the record names another commit", meta.key.0)),
                Err(why) => unusable(why),
            });
        }
        if let Some(name) = relative.strip_prefix("conflicts/sha256/").and_then(|name| name.strip_suffix(".json")) {
            if !self.keys.plan_conflict(name).is_ok_and(|key| key == meta.key) {
                return Ok(layout());
            }
            return Ok(match self.read_listed::<PlanConflict>(meta, CONTROL_DOCUMENT_LIMIT).await? {
                Ok(marker) if marker.context_sha256 == name => Found::Conflict,
                Ok(_) => unusable(format!("{}: the conflict marker names another context", meta.key.0)),
                Err(why) => unusable(why),
            });
        }
        Ok(layout())
    }

    /// The plans `meta`, listed under `area`, cites. Only objects that can
    /// cite a plan are read; any key outside the area's layout is unusable.
    async fn citing_object(&self, area: &str, prefix: &ObjectKey, meta: &ObjectMeta) -> Result<Found, EvidenceError> {
        let relative = meta.key.0.strip_prefix(&prefix.0).unwrap_or_default();
        let one = |sha: &str| Found::Cites(BTreeSet::from([sha.to_owned()]));
        let none = || Found::Cites(BTreeSet::new());
        let layout = || unusable(format!("{} is not an object of the {area} layout", meta.key.0));
        Ok(match area {
            "anchors" => {
                let environment = relative.strip_suffix(".json").filter(|name| !name.contains('/')).and_then(|name| decode_segment(name).ok());
                let Some(environment) = environment.filter(|environment| self.keys.anchor(environment).is_ok_and(|key| key == meta.key)) else {
                    return Ok(layout());
                };
                match self.read_listed::<AnchorEnvelope>(meta, CONTROL_DOCUMENT_LIMIT).await? {
                    Ok(envelope) if envelope.environment == environment => one(&envelope.plan_sha256),
                    Ok(_) => unusable(format!("{} is another environment's anchor", meta.key.0)),
                    Err(why) => unusable(why),
                }
            }
            "runs" => {
                if let Some((_, _, member)) = self.keys.parse_run_member(&meta.key) {
                    if member != "post-merge-record.json" {
                        // The admission cites no plan; the manifest copies
                        // the record's plan digest.
                        return Ok(none());
                    }
                    return Ok(match self.read_listed::<PostMergeRecord>(meta, PostMergeRecord::MAX_BYTES).await? {
                        Ok(record) => Found::Cites(record.plan_sha256.into_iter().collect()),
                        Err(why) => unusable(why),
                    });
                }
                if self.keys.parse_run_index(&meta.key).is_some() {
                    return Ok(none());
                }
                if let Some(rest) = relative.strip_prefix("anchor-certifications/") {
                    let parts: Vec<&str> = rest.strip_suffix(".json").unwrap_or_default().split('/').collect();
                    if let [environment, certification, plan] = parts[..]
                        && decode_segment(environment).is_ok_and(|environment| {
                            self.keys.anchor_certification(&environment, certification, plan).is_ok_and(|key| key == meta.key)
                        })
                    {
                        return Ok(one(plan));
                    }
                    return Ok(layout());
                }
                let audit = relative.split('/').collect::<Vec<_>>();
                match audit[..] {
                    [run, attempt, "audit", name]
                        if [run, attempt].iter().all(|text| text.parse::<u64>().is_ok_and(|number| number > 0 && number.to_string() == *text))
                            && name.strip_suffix(".json").is_some_and(|sha| lower_hex(sha, 64)) =>
                    {
                        none()
                    }
                    _ => layout(),
                }
            }
            "promotions" => match self.read_listed::<PromotionBoundary>(meta, CONTROL_DOCUMENT_LIMIT).await? {
                Ok(boundary) => one(&boundary.plan_sha256),
                Err(why) => unusable(why),
            },
            // Pin pages and record snapshots cite no plan; the pin scan
            // validates them.
            _ if relative.contains('/') || !relative.ends_with(".json") => none(),
            _ => match self.read_listed::<ReleaseManifest>(meta, CONTROL_DOCUMENT_LIMIT).await? {
                Ok(manifest) => one(&manifest.plan.sha256),
                Err(why) => unusable(why),
            },
        })
    }

    /// Lists and reads everything plans depend on (sweeps only).
    pub(super) async fn scan_plans(&self, round: &mut Round) -> Result<(), EvidenceError> {
        let plans = &mut round.plans;
        plans.covered = true;
        let view = self.plan_view(&mut plans.cache).await?;
        plans.classified = view.clone();
        plans.view = view;
        Ok(())
    }

    /// Decides which lookups are superseded and which are due, and which
    /// plan bytes are due, against the last complete sweep.
    pub(super) async fn classify_plans(&mut self, round: &mut Round) -> Result<(), EvidenceError> {
        if !round.plans.covered {
            return Ok(());
        }
        let (persisted, marked) = match &round.baseline {
            Some(Baseline::Usable { plan_superseded, plan_unreferenced, .. }) => (plan_superseded.clone(), plan_unreferenced.clone()),
            _ => (BTreeMap::new(), BTreeSet::new()),
        };
        let plans = &mut round.plans;
        plans.withheld.extend(plans.classified.unusable.iter().cloned());
        let mut groups: BTreeMap<Group, Vec<(ObjectKey, ETag, Lookup)>> = BTreeMap::new();
        for (key, etag) in &plans.classified.plans {
            match plans.kind(key) {
                Some(Found::Lookup(lookup)) => {
                    groups.entry(lookup.group.clone()).or_default().push((key.clone(), etag.clone(), (**lookup).clone()));
                }
                // An unreadable lookup still carries its recorded
                // supersession; it is never due.
                Some(Found::Unusable(_)) => {
                    if let Some(recorded) = context_name(key).and_then(|name| persisted.get(name)) {
                        plans.superseded.insert(key.clone(), recorded.clone());
                    }
                }
                _ => {}
            }
        }
        let git = self.services.git.as_ref();
        for members in groups.values() {
            for (key, etag, lookup) in members {
                let mut earliest: Option<PlanSupersession> = persisted.get(&lookup.context).cloned();
                for (_, _, other) in members {
                    // Equal heads never order, so a same-head plan never
                    // supersedes; an unknown commit orders nothing.
                    if self.ancestry.before(git, &lookup.head, &other.head).await? {
                        let observed = PlanSupersession {
                            context: lookup.context.clone(),
                            successor: other.context.clone(),
                            started_at: other.started_at,
                        };
                        if earliest.as_ref().is_none_or(|known| (observed.started_at, &observed.successor) < (known.started_at, &known.successor)) {
                            earliest = Some(observed);
                        }
                    }
                }
                let Some(supersession) = earliest else { continue };
                if self.now >= supersession.started_at.saturating_add(SUPERSEDED_PLAN_DAYS * DAY) {
                    plans.due_lookups.insert(key.clone(), etag.clone());
                }
                plans.superseded.insert(key.clone(), supersession);
            }
        }
        // Bytes any lookup names stay this round, even a lookup due now:
        // lookups go first, and their bytes in a later sweep.
        let references = plans.classified.references(&BTreeMap::new());
        for (key, etag) in &plans.classified.plans {
            if let Some(Found::Bytes(sha)) = plans.kind(key)
                && !references.contains(sha)
                && marked.contains(&entry(key, Some(etag)))
            {
                plans.due_bytes.insert(key.clone(), etag.clone());
            }
        }
        Ok(())
    }

    /// Deletes what is due: lookups first, then plan bytes, each phase after
    /// listing and reading every reference again, and each object only while
    /// it still has the ETag classified. A failure is recorded, not raised,
    /// so the certificate holds what was deleted.
    pub(super) async fn delete_plans(&self, round: &mut Round, outcome: &mut Outcome) {
        let plans = &mut round.plans;
        if !plans.withheld.is_empty() || (plans.due_lookups.is_empty() && plans.due_bytes.is_empty()) {
            return;
        }
        if let Err(error) = self.delete_due(plans, outcome).await {
            plans.failed = true;
            plans.withheld.insert(format!("a plan deletion was interrupted ({error}); the next sweep finishes it"));
        }
    }

    async fn delete_due(&self, plans: &mut PlanRound, outcome: &mut Outcome) -> Result<(), EvidenceError> {
        let mut lookups = plans.due_lookups.clone();
        let fresh = self.plan_view(&mut plans.cache).await?;
        if !fresh.unusable.is_empty() {
            plans.withheld.extend(fresh.unusable);
            return Ok(());
        }
        lookups.retain(|key, etag| fresh.plans.get(key) == Some(etag));
        plans.view = fresh;
        for (key, etag) in lookups {
            if self.delete_listed(&key, &etag).await? {
                outcome.deleted.push(entry(&key, Some(&etag)));
                plans.deleted.insert(key, etag);
            }
        }
        let mut bytes = plans.due_bytes.clone();
        let fresh = self.plan_view(&mut plans.cache).await?;
        if !fresh.unusable.is_empty() {
            plans.withheld.extend(fresh.unusable);
            return Ok(());
        }
        let references = fresh.references(&BTreeMap::new());
        bytes.retain(|key, etag| {
            fresh.plans.get(key) == Some(etag)
                && !matches!(plans.cache.get(key), Some((_, Found::Bytes(sha))) if references.contains(sha))
        });
        plans.view = fresh;
        for (key, etag) in bytes {
            if self.delete_listed(&key, &etag).await? {
                outcome.deleted.push(entry(&key, Some(&etag)));
                plans.deleted.insert(key, etag);
            }
        }
        Ok(())
    }

    /// Deletes `key` if it still has `etag`; `false` when it changed or is
    /// gone.
    async fn delete_listed(&self, key: &ObjectKey, etag: &ETag) -> Result<bool, EvidenceError> {
        if self.store().head(key).await?.map(|meta| meta.etag).as_ref() != Some(etag) {
            return Ok(false);
        }
        self.store().delete(key).await?;
        Ok(true)
    }

    /// What the next sweep compares against: the plan bytes nothing
    /// references now (none while a reference is unknown), and every
    /// superseded lookup still stored.
    pub(super) fn plan_sweep(&self, round: &Round) -> (Vec<InventoryEntry>, Vec<PlanSupersession>) {
        let plans = &round.plans;
        let view = &plans.view;
        let unreferenced = if plans.withheld.is_empty() {
            let references = view.references(&plans.deleted);
            view.plans
                .iter()
                .filter(|(key, _)| !plans.deleted.contains_key(*key))
                .filter(|(key, _)| matches!(plans.kind(key), Some(Found::Bytes(sha)) if !references.contains(sha)))
                .map(|(key, etag)| entry(key, Some(etag)))
                .collect()
        } else {
            Vec::new()
        };
        let mut superseded: Vec<PlanSupersession> = plans
            .superseded
            .iter()
            .filter(|(key, _)| view.plans.contains_key(*key) && !plans.deleted.contains_key(*key))
            .map(|(_, supersession)| supersession.clone())
            .collect();
        superseded.sort();
        (unreferenced, superseded)
    }

    /// The certificate's plan coverage; `None` for a request that does not
    /// cover plans.
    pub(super) fn plan_coverage(&self, round: &Round) -> Option<PlanCoverage> {
        let plans = &round.plans;
        if !plans.covered {
            return None;
        }
        let mut lookups = LookupCounts::default();
        let mut bytes = PlanByteCounts::default();
        let mut conflicts = 0;
        let references = plans.classified.references(&BTreeMap::new());
        for key in plans.classified.plans.keys() {
            let deleted = plans.deleted.contains_key(key);
            match plans.kind(key) {
                Some(Found::Bytes(sha)) => {
                    let count = if deleted {
                        &mut bytes.deleted
                    } else if references.contains(sha) {
                        &mut bytes.cited
                    } else if !plans.withheld.is_empty() || plans.due_bytes.contains_key(key) {
                        &mut bytes.protected
                    } else {
                        &mut bytes.unreferenced
                    };
                    *count += 1;
                }
                Some(Found::Lookup(_)) => {
                    let count = if deleted {
                        &mut lookups.deleted
                    } else if plans.due_lookups.contains_key(key) {
                        &mut lookups.protected
                    } else if plans.superseded.contains_key(key) {
                        &mut lookups.superseded
                    } else {
                        &mut lookups.retained
                    };
                    *count += 1;
                }
                Some(Found::Unusable(_)) if is_lookup_key(key) => lookups.protected += 1,
                Some(Found::Conflict) => conflicts += 1,
                Some(Found::Unusable(_)) if is_marker_key(key) => conflicts += 1,
                _ => {}
            }
        }
        Some(PlanCoverage { withheld: plans.withheld.iter().cloned().collect(), lookups, bytes, conflicts })
    }

    /// Every object under `plans/` and in the citing areas, with the ETag
    /// classification read.
    pub(super) fn plan_consulted(&self, round: &Round) -> Vec<(ObjectKey, ETag)> {
        let view = &round.plans.classified;
        view.plans.iter().chain(&view.citers).map(|(key, etag)| (key.clone(), etag.clone())).collect()
    }

    /// The plan objects a sweep keeps on purpose: lookups, conflict
    /// markers, commits' lists, and cited plan bytes.
    pub(super) fn plan_preserved(&self, round: &Round) -> Vec<(ObjectKey, ETag)> {
        let plans = &round.plans;
        let references = plans.classified.references(&BTreeMap::new());
        plans
            .classified
            .plans
            .iter()
            .filter(|(key, _)| !plans.deleted.contains_key(*key))
            .filter(|(key, _)| match plans.kind(key) {
                Some(Found::Bytes(sha)) => references.contains(sha),
                Some(Found::Lookup(_) | Found::Conflict | Found::Cites(_)) => true,
                Some(Found::Unusable(_)) => is_lookup_key(key) || is_marker_key(key) || is_commit_key(key),
                _ => false,
            })
            .map(|(key, etag)| (key.clone(), etag.clone()))
            .collect()
    }
}
