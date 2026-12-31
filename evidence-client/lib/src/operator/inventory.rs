//! A read-only capacity inventory of the evidence bucket: objects and
//! bytes per class of the object layout, the records that still hold both
//! outcomes, and an estimate of the reads one evaluation makes.
//!
//! It is a report, not a decision: nothing is classified for deletion, and
//! the storage share it gives is this bucket's bytes against the Free
//! storage allowance, while [`super::usage`] reads the account's billed
//! usage. Records are read with the retention module's strict reader and
//! listings are consumed with its complete-listing walk.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use bytes::Bytes;

use crate::canonical::{Json, Object};
use crate::contracts::{CONTROL_DOCUMENT_LIMIT, CellIndex, CellRecord, RECORD_SIZE_LIMIT};
use crate::error::EvidenceError;
use crate::keys::{Keys, RepositoryContext, encode_segment};
use crate::retention::scan::{list_all, read};
use crate::storage::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, ObjectStore, PutOutcome};

use super::usage::FREE_STORAGE_BYTES;

/// Objects and bytes of one class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub objects: u64,
    pub bytes: u64,
}

impl Tally {
    fn add(&mut self, bytes: u64) {
        self.objects += 1;
        self.bytes = self.bytes.saturating_add(bytes);
    }

    fn to_json(self) -> Json {
        let mut object = Object::new();
        object.insert("objects", Json::uint(self.objects)).insert("bytes", Json::uint(self.bytes));
        Json::Object(object)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryReport {
    /// Keyed by class: `indexes`, `pointers`, `revisions`, `release_pins`,
    /// `grace_copies`, `sweeps`, `maintenance`, `blobs`, the four classes
    /// under `runs/` (`run_records`, `run_index`, `run_audits`,
    /// `anchor_certifications`), and one class per other top-level area
    /// (`promotions`, `anchors`, ...).
    pub classes: BTreeMap<String, Tally>,
    pub total: Tally,
    /// Tenths of a percent of the Free storage allowance `total` uses.
    pub storage_per_mille: u64,
    /// Cell indexes whose record was read.
    pub records: u64,
    /// Records holding both a pass and a failure: retained conflicts, and
    /// latest passes kept beside a later failure.
    pub mixed_outcome_records: u64,
    /// Indexes or records that did not read or validate.
    pub unreadable: Vec<String>,
    /// Reads one evaluation of every indexed cell makes for its records
    /// (the index and the revision).
    pub record_gets: u64,
    /// Distinct report and proof blobs the passes cite: an upper bound on
    /// the blob reads one evaluation makes when it caches blobs by digest.
    pub proof_gets: u64,
    /// Admitted commits with run-record index entries: one listing each
    /// (a page per 1,000 entries) for a reader that enumerates them all.
    pub run_index_heads: u64,
    /// Reads that verifying every indexed attempt makes
    /// (`run_records::storage::read_attempt`): five per finished attempt
    /// (reference, manifest, admission, record, plan) and four per unfinished
    /// one (the absent reference, start marker, admission, record).
    pub run_record_gets: u64,
    /// Requests this inventory made, by kind.
    pub list_requests: u64,
    pub get_requests: u64,
}

impl InventoryReport {
    /// The `operator_inventory` document.
    pub fn to_json(&self) -> Json {
        let classes = self.classes.iter().map(|(name, tally)| (name.clone(), tally.to_json())).collect::<Object>();
        let mut estimate = Object::new();
        estimate
            .insert("record_gets", Json::uint(self.record_gets))
            .insert("proof_gets_upper_bound", Json::uint(self.proof_gets))
            .insert("run_index_heads", Json::uint(self.run_index_heads))
            .insert("run_record_gets_upper_bound", Json::uint(self.run_record_gets));
        let mut requests = Object::new();
        requests.insert("list", Json::uint(self.list_requests)).insert("get", Json::uint(self.get_requests));
        let mut object = Object::new();
        object
            .insert("kind", "operator_inventory")
            .insert("classes", Json::Object(classes))
            .insert("total", self.total.to_json())
            .insert("storage_allowance_bytes", Json::uint(FREE_STORAGE_BYTES))
            .insert("storage_per_mille", Json::uint(self.storage_per_mille))
            .insert("records", Json::uint(self.records))
            .insert("mixed_outcome_records", Json::uint(self.mixed_outcome_records))
            .insert("unreadable", Json::Array(self.unreadable.iter().map(|key| Json::string(key)).collect()))
            .insert("evaluation_estimate", Json::Object(estimate))
            .insert("requests", Json::Object(requests));
        Json::Object(object)
    }
}

/// Counts the list and get requests made through it.
struct Counting<'a> {
    inner: &'a dyn ObjectStore,
    lists: AtomicU64,
    gets: AtomicU64,
}

#[async_trait]
impl ObjectStore for Counting<'_> {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        self.gets.fetch_add(1, Ordering::Relaxed);
        self.inner.get(key, limit).await
    }

    async fn put_create(&self, key: &ObjectKey, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        Err(EvidenceError::InvalidInput(format!("the inventory is read-only; it does not write {}", key.0)))
    }

    async fn put_match(&self, key: &ObjectKey, _: &ETag, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        Err(EvidenceError::InvalidInput(format!("the inventory is read-only; it does not write {}", key.0)))
    }

    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        self.inner.head(key).await
    }

    async fn list_page(&self, prefix: &ObjectKey, continuation: Option<&str>) -> Result<ListPage, EvidenceError> {
        self.lists.fetch_add(1, Ordering::Relaxed);
        self.inner.list_page(prefix, continuation).await
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        Err(EvidenceError::InvalidInput(format!("the inventory is read-only; it does not delete {}", key.0)))
    }
}

/// The class of `relative` (a key without the repository segment).
fn class(keys: &Keys, key: &ObjectKey, relative: &str) -> String {
    let first = relative.split('/').next().unwrap_or_default();
    match first {
        "main" | "prs" | "branches" if keys.parse_index(key).is_some() => "indexes".to_owned(),
        "main" | "prs" | "branches" => "pointers".to_owned(),
        "releases" => "release_pins".to_owned(),
        "superseded" => "grace_copies".to_owned(),
        "blobs" => "blobs".to_owned(),
        "maintenance" if relative.starts_with("maintenance/sweeps/") => "sweeps".to_owned(),
        "runs" if relative.starts_with("runs/by-head/") => "run_index".to_owned(),
        "runs" if relative.starts_with("runs/anchor-certifications/") => "anchor_certifications".to_owned(),
        "runs" if relative.split('/').nth(3) == Some("audit") => "run_audits".to_owned(),
        "runs" => "run_records".to_owned(),
        "revisions" | "maintenance" | "promotions" | "anchors" | "complete" | "control" | "plans" | "legacy" | "release-results" => {
            first.replace('-', "_")
        }
        _ => "other".to_owned(),
    }
}

/// Inventories everything under the repository's segment of `store`.
///
/// # Errors
///
/// The store's error for a listing or read it could not answer; a listing
/// that cannot be completed is never reported as a complete one. An index
/// or record that does not validate is listed in `unreadable` instead.
pub async fn inventory(store: &dyn ObjectStore, context: &RepositoryContext) -> Result<InventoryReport, EvidenceError> {
    let store = Counting { inner: store, lists: AtomicU64::new(0), gets: AtomicU64::new(0) };
    let keys = Keys::new(context);
    let root = format!("{}/", encode_segment(&context.segment)?);
    let objects = list_all(&store, &ObjectKey(root.clone())).await?;

    let mut classes: BTreeMap<String, Tally> = BTreeMap::new();
    let mut total = Tally::default();
    let mut indexes = Vec::new();
    let mut run_heads = BTreeSet::new();
    let mut run_attempts: BTreeMap<(String, u64, u64), bool> = BTreeMap::new();
    for meta in &objects {
        if let Some((head, run, attempt, entry)) = keys.parse_run_index(&meta.key) {
            run_heads.insert(head.0.clone());
            *run_attempts.entry((head.0, run, attempt)).or_default() |= entry == "ref.json";
        }
        let relative = meta.key.0.strip_prefix(&root).unwrap_or(&meta.key.0);
        let class = class(&keys, &meta.key, relative);
        if class == "indexes" {
            indexes.push(meta.key.clone());
        }
        classes.entry(class).or_default().add(meta.size);
        total.add(meta.size);
    }

    let mut records = 0;
    let mut mixed = 0;
    let mut unreadable = Vec::new();
    let mut blobs = BTreeSet::new();
    for key in &indexes {
        let index = match read::<CellIndex>(&store, key, CONTROL_DOCUMENT_LIMIT).await? {
            Some(Ok((_, _, index))) => index,
            Some(Err(why)) => {
                unreadable.push(why);
                continue;
            }
            None => {
                unreadable.push(format!("{} vanished during the inventory", key.0));
                continue;
            }
        };
        let revision = ObjectKey(format!("{root}{}", index.revision));
        let record = match read::<CellRecord>(&store, &revision, RECORD_SIZE_LIMIT).await? {
            Some(Ok((_, bytes, record))) if index.verify(&bytes).is_ok() => record,
            Some(Ok(_)) => {
                unreadable.push(format!("{} names a revision whose bytes differ", key.0));
                continue;
            }
            Some(Err(why)) => {
                unreadable.push(why);
                continue;
            }
            None => {
                unreadable.push(format!("{} names the absent revision {}", key.0, revision.0));
                continue;
            }
        };
        records += 1;
        let outcomes: Vec<(&str, &str)> = record
            .groups()
            .iter()
            .flat_map(|group| group.observations().iter().map(|observation| (observation.id(), observation.outcome())))
            .chain(record.command_groups().iter().flat_map(|group| {
                group.observations().iter().map(|observation| (observation.id(), observation.body().outcome.as_str()))
            }))
            .collect();
        let passes: Vec<&str> = outcomes.iter().filter(|(_, outcome)| *outcome == "pass").map(|(id, _)| *id).collect();
        if !passes.is_empty() && passes.len() < outcomes.len() {
            mixed += 1;
        }
        for id in passes {
            blobs.extend(record.proof_blobs(id).unwrap_or_default().iter().map(|blob| blob.sha256.clone()));
        }
    }

    let per_mille = u64::try_from(u128::from(total.bytes) * 1000 / u128::from(FREE_STORAGE_BYTES)).unwrap_or(u64::MAX);
    Ok(InventoryReport {
        classes,
        total,
        storage_per_mille: per_mille,
        records,
        mixed_outcome_records: mixed,
        unreadable,
        record_gets: 2 * indexes.len() as u64,
        proof_gets: blobs.len() as u64,
        run_index_heads: run_heads.len() as u64,
        run_record_gets: run_attempts.values().map(|finished| if *finished { 5 } else { 4 }).sum(),
        list_requests: store.lists.load(Ordering::Relaxed),
        get_requests: store.gets.load(Ordering::Relaxed),
    })
}
