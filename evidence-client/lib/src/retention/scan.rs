//! Complete listings, strict reads, blob verification, and calendar dates
//! for retention.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bytes::Bytes;

use crate::contracts::{
    BlobRef, CONTROL_DOCUMENT_LIMIT, Document, InventoryEntry, InventoryPage, MEMBER_LIMIT, PageRef, PlanSupersession,
    PlanSupersessionPage,
};
use crate::error::EvidenceError;
use crate::keys::Keys;
use crate::storage::{ETag, ObjectKey, ObjectMeta, ObjectStore, PutOutcome};

/// Pages one listing may take before it is reported unavailable rather
/// than followed forever.
const LISTING_PAGE_BOUND: usize = 1_000_000;

/// Every object under `prefix`, every page consumed.
///
/// # Errors
///
/// The store's own error for a page it could not answer (a truncated page
/// without a usable continuation surfaces there), `Unavailable` for a
/// continuation that repeats or is empty, and `Malformed` for a listed key
/// outside `prefix`. A partial listing is never returned as a complete one.
pub(crate) async fn list_all(
    store: &dyn ObjectStore,
    prefix: &ObjectKey,
) -> Result<Vec<ObjectMeta>, EvidenceError> {
    let mut objects = Vec::new();
    let mut listed = BTreeSet::new();
    let mut tokens = BTreeSet::new();
    let mut continuation: Option<String> = None;
    for _ in 0..LISTING_PAGE_BOUND {
        let page = store.list_page(prefix, continuation.as_deref()).await?;
        if let Some(stray) = page.objects.iter().find(|meta| !meta.key.0.starts_with(&prefix.0)) {
            return Err(EvidenceError::Malformed {
                key: prefix.0.clone(),
                reason: format!("the listing returned {}, which is outside the prefix", stray.key.0),
            });
        }
        for meta in page.objects {
            if !listed.insert(meta.key.clone()) {
                return Err(EvidenceError::Unavailable(format!(
                    "{}: the listing returned {} more than once",
                    prefix.0, meta.key.0
                )));
            }
            objects.push(meta);
        }
        match page.continuation {
            None => return Ok(objects),
            Some(next) if next.is_empty() || !tokens.insert(next.clone()) => {
                return Err(EvidenceError::Unavailable(format!(
                    "{}: the listing's continuation did not advance, so it cannot be completed",
                    prefix.0
                )));
            }
            Some(next) => continuation = Some(next),
        }
    }
    Err(EvidenceError::Unavailable(format!(
        "{}: the listing did not end within {LISTING_PAGE_BOUND} pages",
        prefix.0
    )))
}

/// Why a stored object could not be used. Transport and authorization
/// failures are not this: they fail the whole request.
pub(crate) type Unreadable = String;

/// The object at `key` with its ETag and bytes; `None` when it is absent,
/// and `Some(Err(..))` when it is oversized or does not validate.
pub(crate) async fn read<T: Document>(
    store: &dyn ObjectStore,
    key: &ObjectKey,
    limit: usize,
) -> Result<Option<Result<(ETag, Vec<u8>, T), Unreadable>>, EvidenceError> {
    let Some(body) = store.get(key, limit as u64).await? else {
        return Ok(None);
    };
    let etag = body.meta.etag.clone();
    let bytes = match body.bytes().await {
        Ok(bytes) => bytes,
        Err(EvidenceError::Malformed { reason, .. }) => return Ok(Some(Err(format!("{} {reason}", key.0)))),
        Err(error) => return Err(error),
    };
    Ok(Some(match T::load(&bytes) {
        Ok(document) => Ok((etag, bytes, document)),
        Err(error) => Err(format!("{} does not validate: {error}", key.0)),
    }))
}

/// Verifies blobs by streaming their bytes against digest and length, at
/// most once each per round.
pub(crate) struct Verifier<'a> {
    store: &'a dyn ObjectStore,
    keys: &'a Keys,
    /// A complete blob listing, when the request took one: a blob missing
    /// from it is missing without a read.
    listed: Option<&'a BTreeMap<String, ETag>>,
    known: HashMap<String, bool>,
}

impl<'a> Verifier<'a> {
    pub(crate) fn new(store: &'a dyn ObjectStore, keys: &'a Keys, listed: Option<&'a BTreeMap<String, ETag>>) -> Self {
        Self { store, keys, listed, known: HashMap::new() }
    }

    /// Whether the stored bytes of `blob` are exactly that blob.
    pub(crate) async fn verified(&mut self, blob: &BlobRef) -> Result<bool, EvidenceError> {
        if let Some(known) = self.known.get(&blob.sha256) {
            return Ok(*known);
        }
        let verified = if self.listed.is_some_and(|listed| !listed.contains_key(&blob.sha256)) {
            false
        } else {
            match self.store.get(&self.keys.blob(&blob.sha256)?, MEMBER_LIMIT as u64).await? {
                None => false,
                Some(body) => match body.sha256().await {
                    Ok((digest, length)) => digest == blob.sha256 && length == blob.bytes,
                    Err(EvidenceError::Malformed { .. }) => false,
                    Err(error) => return Err(error),
                },
            }
        };
        self.known.insert(blob.sha256.clone(), verified);
        Ok(verified)
    }
}

/// Writes `bytes` create-only at a content-named `key` and returns the
/// object's ETag. An object already there is accepted only when its bytes
/// are these.
///
/// # Errors
///
/// `Integrity` for different bytes, or the store's error.
pub(crate) async fn put_content_named(
    store: &dyn ObjectStore,
    key: &ObjectKey,
    bytes: Bytes,
    limit: usize,
) -> Result<ETag, EvidenceError> {
    match store.put_create(key, bytes.clone()).await {
        Ok(PutOutcome::Written(etag)) => return Ok(etag),
        Ok(PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {}
        Err(error) => return Err(error),
    }
    let Some(body) = store.get(key, limit as u64).await? else {
        return Err(EvidenceError::Unavailable(format!(
            "{}: the write was refused or lost and nothing is readable there",
            key.0
        )));
    };
    let etag = body.meta.etag.clone();
    match body.bytes().await {
        Ok(stored) if stored == bytes => Ok(etag),
        Ok(_) | Err(EvidenceError::Malformed { .. }) => Err(EvidenceError::Integrity(format!(
            "{}: different bytes already exist under this content-named key",
            key.0
        ))),
        Err(error) => Err(error),
    }
}

/// Stores `entries` as content-addressed pages and returns their references.
pub(crate) async fn write_pages(
    store: &dyn ObjectStore,
    keys: &Keys,
    entries: &[InventoryEntry],
) -> Result<Vec<PageRef>, EvidenceError> {
    let pages = InventoryPage::paginate(entries).map_err(|error| error.into_stored_error("inventory page"))?;
    let mut references = Vec::with_capacity(pages.len());
    for page in pages {
        let text = page.to_canonical().map_err(|error| error.into_stored_error("inventory page"))?;
        let reference = PageRef::of(&page).map_err(|error| error.into_stored_error("inventory page"))?;
        let key = keys.inventory_page(&reference.sha256)?;
        put_content_named(store, &key, Bytes::from(text), CONTROL_DOCUMENT_LIMIT).await?;
        references.push(reference);
    }
    Ok(references)
}

/// The entries of `pages`, in order; `Ok(Err(..))` when a page is absent,
/// differs from its reference, or the entries are not sorted and unique.
pub(crate) async fn read_pages(
    store: &dyn ObjectStore,
    keys: &Keys,
    pages: &[PageRef],
) -> Result<Result<Vec<InventoryEntry>, Unreadable>, EvidenceError> {
    let mut entries: Vec<InventoryEntry> = Vec::new();
    for reference in pages {
        let key = keys.inventory_page(&reference.sha256)?;
        let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Ok(Err(format!("{} is named by a sweep and absent", key.0)));
        };
        let bytes = match body.bytes().await {
            Ok(bytes) => bytes,
            Err(EvidenceError::Malformed { reason, .. }) => return Ok(Err(format!("{} {reason}", key.0))),
            Err(error) => return Err(error),
        };
        let page = match reference.verify(&bytes) {
            Ok(page) => page,
            Err(error) => return Ok(Err(format!("{} does not validate: {error}", key.0))),
        };
        if entries.last().zip(page.entries().first()).is_some_and(|(last, first)| last.key >= first.key) {
            return Ok(Err(format!("{}: the pages of one list are not in key order", key.0)));
        }
        entries.extend_from_slice(page.entries());
    }
    Ok(Ok(entries))
}

/// Stores `entries` as content-addressed supersession pages and returns
/// their references.
pub(crate) async fn write_supersession_pages(
    store: &dyn ObjectStore,
    keys: &Keys,
    entries: &[PlanSupersession],
) -> Result<Vec<PageRef>, EvidenceError> {
    let pages = PlanSupersessionPage::paginate(entries).map_err(|error| error.into_stored_error("plan supersession page"))?;
    let mut references = Vec::with_capacity(pages.len());
    for page in pages {
        let text = page.to_canonical().map_err(|error| error.into_stored_error("plan supersession page"))?;
        let reference = PageRef::of_supersessions(&page).map_err(|error| error.into_stored_error("plan supersession page"))?;
        let key = keys.inventory_page(&reference.sha256)?;
        put_content_named(store, &key, Bytes::from(text), CONTROL_DOCUMENT_LIMIT).await?;
        references.push(reference);
    }
    Ok(references)
}

/// The supersessions of `pages`, in order; `Ok(Err(..))` as [`read_pages`].
pub(crate) async fn read_supersession_pages(
    store: &dyn ObjectStore,
    keys: &Keys,
    pages: &[PageRef],
) -> Result<Result<Vec<PlanSupersession>, Unreadable>, EvidenceError> {
    let mut entries: Vec<PlanSupersession> = Vec::new();
    for reference in pages {
        let key = keys.inventory_page(&reference.sha256)?;
        let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Ok(Err(format!("{} is named by a sweep and absent", key.0)));
        };
        let bytes = match body.bytes().await {
            Ok(bytes) => bytes,
            Err(EvidenceError::Malformed { reason, .. }) => return Ok(Err(format!("{} {reason}", key.0))),
            Err(error) => return Err(error),
        };
        let page = match reference.verify_supersessions(&bytes) {
            Ok(page) => page,
            Err(error) => return Ok(Err(format!("{} does not validate: {error}", key.0))),
        };
        if entries.last().zip(page.entries().first()).is_some_and(|(last, first)| last.context >= first.context) {
            return Ok(Err(format!("{}: the pages of one list are not in context order", key.0)));
        }
        entries.extend_from_slice(page.entries());
    }
    Ok(Ok(entries))
}

const DAY: u64 = 86_400;

/// The UTC calendar date of `seconds` since the Unix epoch, `yyyy-mm-dd`.
pub(crate) fn date(seconds: u64) -> String {
    let days = (seconds / DAY) as i64;
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since the Unix epoch of a `yyyy-mm-dd` date that [`date`] could
/// have written; `None` for anything else.
pub(crate) fn days(date: &str) -> Option<i64> {
    let bytes = date.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    let year: i64 = date[0..4].parse().ok()?;
    let month: i64 = date[5..7].parse().ok()?;
    let day: i64 = date[8..10].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Howard Hinnant's days-from-civil.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    // A day past the month's end (`02-30`) round-trips to another date.
    (days >= 0 && self::date(days as u64 * DAY) == date).then_some(days)
}
