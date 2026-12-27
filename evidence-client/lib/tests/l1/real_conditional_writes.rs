//! The one live check against the production bucket: R2 honors the
//! conditional writes every append relies on, through the real `R2Store`.
//!
//! Real tier (`just test-real`), never L1/L2 or a CI matrix cell. It writes
//! only under `rb/acceptance/<run-id>/` and deletes exactly the key it wrote,
//! including after a failed assertion. It checks API semantics, not speed.
//!
//! Credentials come from `EVIDENCE_R2_*` or the owner-restricted host
//! files, as for every command. Without a read-write configuration
//! the test skips, unless `EVIDENCE_CLIENT_REAL_R2_REQUIRED=1` says this host
//! claims to have one, in which case it fails.

use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use evidence_client::ObjectStore;
use evidence_client::config::{self, Access};
use evidence_client::storage::r2::R2Store;
use evidence_client::storage::{ETag, ObjectKey, PutOutcome};

const REQUIRED: &str = "EVIDENCE_CLIENT_REAL_R2_REQUIRED";

pub(crate) fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime")
        .block_on(future)
}

/// The production store, or `None` (after saying why) when this host has no
/// read-write configuration and does not claim one.
pub(crate) fn production_store() -> Option<R2Store> {
    let home = std::env::home_dir();
    let loaded = config::load(|name| std::env::var(name).ok(), home.as_deref())
        .expect("the evidence-client configuration is readable and valid");
    let required = std::env::var(REQUIRED).is_ok_and(|value| value == "1");
    match loaded {
        Some(config) if config.access == Access::ReadWrite => {
            Some(R2Store::new(&config.settings).expect("the production store"))
        }
        other => {
            let why = match other {
                Some(_) => "the configured credential is read-only",
                None => "no EVIDENCE_R2_* variables or host configuration",
            };
            assert!(!required, "{REQUIRED}=1 but {why}");
            eprintln!("skipping the live R2 check: {why}");
            None
        }
    }
}

pub(crate) fn run_id() -> String {
    std::env::var("GITHUB_RUN_ID").unwrap_or_else(|_| {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_nanos();
        format!("{nanos}-{}", std::process::id())
    })
}

async fn body(store: &R2Store, key: &ObjectKey) -> Result<Vec<u8>, String> {
    let object = store.get(key, 1024).await.map_err(|error| error.to_string())?;
    object.ok_or_else(|| format!("{} is absent", key.0))?.bytes().await.map_err(|error| error.to_string())
}

async fn written(outcome: Result<PutOutcome, evidence_client::EvidenceError>, step: &str) -> Result<ETag, String> {
    match outcome.map_err(|error| format!("{step}: {error}"))? {
        PutOutcome::Written(etag) => Ok(etag),
        PutOutcome::ConditionFailed => Err(format!("{step}: the condition failed")),
    }
}

async fn refused(outcome: Result<PutOutcome, evidence_client::EvidenceError>, step: &str) -> Result<(), String> {
    match outcome.map_err(|error| format!("{step}: {error}"))? {
        PutOutcome::ConditionFailed => Ok(()),
        PutOutcome::Written(etag) => Err(format!("{step}: R2 accepted the write ({})", etag.0)),
    }
}

async fn conditional_writes(store: &R2Store, key: &ObjectKey) -> Result<(), String> {
    let first = written(store.put_create(key, Bytes::from_static(b"one")).await, "create").await?;
    if !(first.0.len() > 2 && first.0.starts_with('"') && first.0.ends_with('"')) {
        return Err(format!("R2's ETag {:?} is not the quoted form the client sends back", first.0));
    }
    refused(store.put_create(key, Bytes::from_static(b"two")).await, "a second create-only write").await?;
    if body(store, key).await? != b"one" {
        return Err("a refused create-only write changed the object".to_owned());
    }
    let second = written(store.put_match(key, &first, Bytes::from_static(b"three")).await, "replace at the exact ETag").await?;
    if second == first {
        return Err("a replacement kept the old ETag".to_owned());
    }
    refused(store.put_match(key, &first, Bytes::from_static(b"four")).await, "replace at a stale ETag").await?;
    if body(store, key).await? != b"three" {
        return Err("a stale-ETag write changed the object".to_owned());
    }
    Ok(())
}

#[test]
fn r2_refuses_a_second_create_and_a_stale_etag_and_replaces_at_the_exact_one() {
    let Some(store) = production_store() else { return };
    let key = ObjectKey(format!("rb/acceptance/{}/conditional-write.txt", run_id()));
    run(async {
        let checked = conditional_writes(&store, &key).await;
        // Cleanup runs before any assertion, so a failed check leaves nothing.
        let deleted = store.delete(&key).await;
        let remaining = store.head(&key).await;
        checked.unwrap_or_else(|problem| panic!("{problem} ({})", key.0));
        deleted.expect("the disposable key is deleted");
        assert!(remaining.expect("a head after the delete").is_none(), "{} survived its delete", key.0);
    });
}
