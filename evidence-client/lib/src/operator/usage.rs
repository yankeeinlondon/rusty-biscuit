//! Account-wide R2 usage against the Free allowances, from Cloudflare's
//! GraphQL analytics (`r2StorageAdaptiveGroups`,
//! `r2OperationsAdaptiveGroups`) over every bucket in the account, for the
//! current calendar month (UTC).
//!
//! [`usage`] never fails: metrics that cannot be read are the explicit
//! [`UsageState::Unavailable`], never `ok`. Nothing here changes the plan,
//! the bucket, or any object.

use std::collections::BTreeMap;

use crate::canonical::{Json, Object};
use crate::error::EvidenceError;

use super::cloudflare::{At, Cloudflare};

/// 10 GB-month of Standard storage, in decimal bytes.
pub const FREE_STORAGE_BYTES: u64 = 10_000_000_000;
pub const FREE_CLASS_A: u64 = 1_000_000;
pub const FREE_CLASS_B: u64 = 10_000_000;
/// The share of any allowance at or above which usage alerts.
pub const ALERT_PERCENT: u64 = 70;
/// Groups one query may return; a full answer may be truncated, so it is
/// unavailable rather than undercounted.
const GROUP_LIMIT: u64 = 10_000;

const QUERY: &str = "query R2Usage($accountTag: string!, $start: Time!, $end: Time!) { viewer { accounts(filter: {accountTag: $accountTag}) { r2StorageAdaptiveGroups(limit: 10000, filter: {datetime_geq: $start, datetime_leq: $end}) { max { payloadSize metadataSize } dimensions { bucketName } } r2OperationsAdaptiveGroups(limit: 10000, filter: {datetime_geq: $start, datetime_leq: $end}) { sum { requests } dimensions { actionType bucketName } } } } }";

/// How R2 bills an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationClass {
    A,
    B,
    Free,
}

/// The billing class of an analytics `actionType`; `None` for one this
/// client does not know, which [`usage`] counts as Class A.
pub fn classify(action: &str) -> Option<OperationClass> {
    match action {
        "ListBuckets" | "PutBucket" | "ListObjects" | "ListObjectsV2" | "PutObject" | "CopyObject"
        | "CompleteMultipartUpload" | "CreateMultipartUpload" | "UploadPart" | "UploadPartCopy"
        | "ListMultipartUploads" | "ListParts" | "PutBucketEncryption" | "PutBucketCors"
        | "PutBucketLifecycleConfiguration" | "LifecycleStorageTierTransition" => Some(OperationClass::A),
        "HeadBucket" | "HeadObject" | "GetObject" | "UsageSummary" | "GetBucketEncryption"
        | "GetBucketLocation" | "GetBucketCors" | "GetBucketLifecycleConfiguration" => Some(OperationClass::B),
        "DeleteObject" | "DeleteObjects" | "DeleteBucket" | "AbortMultipartUpload" => Some(OperationClass::Free),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageState {
    Ok,
    /// At least one meter is at or above [`ALERT_PERCENT`].
    Alert,
    /// The metrics could not be read; the reason says why.
    Unavailable,
}

impl UsageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Alert => "alert",
            Self::Unavailable => "unavailable",
        }
    }
}

/// One allowance and what the account used of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    pub used: u64,
    pub allowance: u64,
}

impl Meter {
    /// Tenths of a percent, rounded down (`699` is 69.9%).
    pub fn per_mille(&self) -> u64 {
        u64::try_from(u128::from(self.used) * 1000 / u128::from(self.allowance.max(1))).unwrap_or(u64::MAX)
    }

    /// `used / allowance >= 70%`, in exact integer arithmetic.
    pub fn alerts(&self) -> bool {
        u128::from(self.used) * 100 >= u128::from(self.allowance) * u128::from(ALERT_PERCENT)
    }

    fn to_json(self) -> Json {
        let mut object = Object::new();
        object
            .insert("used", Json::uint(self.used))
            .insert("allowance", Json::uint(self.allowance))
            .insert("per_mille", Json::uint(self.per_mille()))
            .insert("alert", Json::Bool(self.alerts()));
        Json::Object(object)
    }
}

/// One bucket's share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BucketUsage {
    /// The most bytes (payload and metadata) it held this month.
    pub peak_bytes: u64,
    pub class_a: u64,
    pub class_b: u64,
    pub free: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageReport {
    pub state: UsageState,
    /// `yyyy-mm-01T00:00:00Z`.
    pub period_start: String,
    pub period_end: String,
    /// Absent when unavailable.
    pub meters: Option<[Meter; 3]>,
    pub buckets: BTreeMap<String, BucketUsage>,
    /// Operations Cloudflare attributes to no bucket (`ListBuckets`
    /// arrives with an empty `bucketName`); billed like any other.
    pub account_operations: BucketUsage,
    /// Action types of unknown class, counted as Class A.
    pub unclassified: BTreeMap<String, u64>,
    /// Why the state is what it is.
    pub reason: String,
}

impl UsageReport {
    /// The `operator_usage` document.
    pub fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("kind", "operator_usage")
            .insert("state", self.state.as_str())
            .insert("period_start", Json::string(&self.period_start))
            .insert("period_end", Json::string(&self.period_end))
            .insert("alert_percent", Json::uint(ALERT_PERCENT))
            .insert("reason", Json::string(&self.reason));
        match &self.meters {
            Some([storage, class_a, class_b]) => {
                let mut meters = Object::new();
                meters
                    .insert("storage_bytes", storage.to_json())
                    .insert("class_a", class_a.to_json())
                    .insert("class_b", class_b.to_json());
                object.insert("meters", Json::Object(meters));
            }
            None => {
                object.insert("meters", Json::Null);
            }
        }
        let buckets = self
            .buckets
            .iter()
            .map(|(name, usage)| {
                let mut bucket = Object::new();
                bucket
                    .insert("peak_bytes", Json::uint(usage.peak_bytes))
                    .insert("class_a", Json::uint(usage.class_a))
                    .insert("class_b", Json::uint(usage.class_b))
                    .insert("free", Json::uint(usage.free));
                (name.clone(), Json::Object(bucket))
            })
            .collect::<Object>();
        let mut account = Object::new();
        account
            .insert("class_a", Json::uint(self.account_operations.class_a))
            .insert("class_b", Json::uint(self.account_operations.class_b))
            .insert("free", Json::uint(self.account_operations.free));
        object.insert("account_operations", Json::Object(account));
        let unclassified = self.unclassified.iter().map(|(action, count)| (action.clone(), Json::uint(*count))).collect::<Object>();
        object.insert("buckets", Json::Object(buckets)).insert("unclassified", Json::Object(unclassified));
        Json::Object(object)
    }
}

/// The month-to-date usage at `now` (seconds since the Unix epoch).
pub async fn usage(api: &Cloudflare, now: u64) -> UsageReport {
    let date = crate::retention::scan::date(now);
    let period_start = format!("{}-01T00:00:00Z", &date[..7]);
    let period_end = super::journal::timestamp(now);
    match read(api, &period_start, &period_end).await {
        Ok((buckets, account_operations, unclassified)) => {
            let storage = Meter { used: buckets.values().map(|bucket| bucket.peak_bytes).sum(), allowance: FREE_STORAGE_BYTES };
            let every = || buckets.values().chain(std::iter::once(&account_operations));
            let class_a = Meter { used: every().map(|bucket| bucket.class_a).sum(), allowance: FREE_CLASS_A };
            let class_b = Meter { used: every().map(|bucket| bucket.class_b).sum(), allowance: FREE_CLASS_B };
            let meters = [storage, class_a, class_b];
            let names = ["storage", "Class A operations", "Class B operations"];
            let alerting: Vec<String> = meters
                .iter()
                .zip(names)
                .filter(|(meter, _)| meter.alerts())
                .map(|(meter, name)| format!("{name} at {}.{}%", meter.per_mille() / 10, meter.per_mille() % 10))
                .collect();
            let (state, reason) = if alerting.is_empty() {
                (UsageState::Ok, format!("every Free allowance is below {ALERT_PERCENT}%"))
            } else {
                (
                    UsageState::Alert,
                    format!(
                        "{} of the Free allowance; nothing is upgraded or evicted, so an operator decides what to do",
                        alerting.join(", ")
                    ),
                )
            };
            UsageReport { state, period_start, period_end, meters: Some(meters), buckets, account_operations, unclassified, reason }
        }
        Err(error) => UsageReport {
            state: UsageState::Unavailable,
            period_start,
            period_end,
            meters: None,
            buckets: BTreeMap::new(),
            account_operations: BucketUsage::default(),
            unclassified: BTreeMap::new(),
            reason: api.redact(&error.to_string()),
        },
    }
}

type Read = (BTreeMap<String, BucketUsage>, BucketUsage, BTreeMap<String, u64>);

async fn read(api: &Cloudflare, start: &str, end: &str) -> Result<Read, EvidenceError> {
    let mut variables = Object::new();
    variables
        .insert("accountTag", Json::string(api.credentials().account_id()))
        .insert("start", Json::string(start))
        .insert("end", Json::string(end));
    let data = api.graphql(QUERY, variables).await?;
    let source = "POST /graphql";
    let at = At::new(api, source);
    let data = at.root(&data).map_err(|_| at.shape("/data", "must be an object"))?;
    let viewer = at.object(data, "/data", "viewer")?;
    let accounts = at.list(viewer, "/data/viewer", "accounts")?;
    let [(pointer, account)] = at.elements(accounts, "/data/viewer/accounts")?.try_into().map_err(|found: Vec<_>| {
        at.shape("/data/viewer/accounts", &format!("lists {} accounts where exactly one was requested", found.len()))
    })?;

    let mut buckets: BTreeMap<String, BucketUsage> = BTreeMap::new();
    let storage = at.list(account, &pointer, "r2StorageAdaptiveGroups")?;
    let operations = at.list(account, &pointer, "r2OperationsAdaptiveGroups")?;
    for (name, groups) in [("r2StorageAdaptiveGroups", storage), ("r2OperationsAdaptiveGroups", operations)] {
        if groups.len() as u64 >= GROUP_LIMIT {
            return Err(EvidenceError::Unavailable(format!(
                "{name} returned {GROUP_LIMIT} groups, so its answer may be truncated"
            )));
        }
    }
    for (pointer, group) in at.elements(storage, &format!("{pointer}/r2StorageAdaptiveGroups"))? {
        let dimensions = at.object(group, &pointer, "dimensions")?;
        let bucket = at.text(dimensions, &format!("{pointer}/dimensions"), "bucketName")?;
        let max = at.object(group, &pointer, "max")?;
        let bytes = at.count(max, &format!("{pointer}/max"), "payloadSize")?
            .saturating_add(at.count(max, &format!("{pointer}/max"), "metadataSize")?);
        let entry = buckets.entry(bucket).or_default();
        entry.peak_bytes = entry.peak_bytes.max(bytes);
    }
    let mut account_operations = BucketUsage::default();
    let mut unclassified: BTreeMap<String, u64> = BTreeMap::new();
    for (pointer, group) in at.elements(operations, &format!("{pointer}/r2OperationsAdaptiveGroups"))? {
        let dimensions = at.object(group, &pointer, "dimensions")?;
        let bucket = at.string(dimensions, &format!("{pointer}/dimensions"), "bucketName")?;
        let action = at.text(dimensions, &format!("{pointer}/dimensions"), "actionType")?;
        let sum = at.object(group, &pointer, "sum")?;
        let requests = at.count(sum, &format!("{pointer}/sum"), "requests")?;
        let entry = if bucket.is_empty() { &mut account_operations } else { buckets.entry(bucket).or_default() };
        match classify(&action) {
            Some(OperationClass::A) => entry.class_a = entry.class_a.saturating_add(requests),
            Some(OperationClass::B) => entry.class_b = entry.class_b.saturating_add(requests),
            Some(OperationClass::Free) => entry.free = entry.free.saturating_add(requests),
            None => {
                entry.class_a = entry.class_a.saturating_add(requests);
                *unclassified.entry(action).or_default() += requests;
            }
        }
    }
    Ok((buckets, account_operations, unclassified))
}
