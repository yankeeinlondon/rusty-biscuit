//! The live proof of the direct path: one real macOS push and its list are
//! stored in the production bucket with the writer key, and another reader
//! finds both by commit in under [`LIMIT`].
//!
//! Real tier (`just test-real`), like `real_conditional_writes`, whose
//! credential rules it shares. It writes under a top-level prefix of its own
//! run, outside `rb/`, so no sweep or reader of real evidence meets it, and
//! deletes everything under that prefix, including after a failure.

use std::sync::Arc;
use std::time::{Duration, Instant};

use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::Keys;
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_publication::publish_commit_plan;
use evidence_client::recording::publish;
use evidence_client::storage::ObjectKey;
use evidence_client::storage::plans::get_commit_plan;
use evidence_client::{CellState, ObjectStore, RepositoryContext, Scope, VerificationRequest};
use serde_json::json;

use crate::plan_publication::plan as list_of;
use crate::producers::{planned_row, recorded_push};
use crate::real_conditional_writes::{production_store, run, run_id};
use crate::recording::{HEAD, client_of, plan};

const LIMIT: Duration = Duration::from_secs(5);
/// The size of the worked example's list.
const LIST_BYTES: usize = 536_000;

async fn delete_all(store: &dyn ObjectStore, prefix: &ObjectKey) -> Result<usize, String> {
    let mut deleted = 0;
    loop {
        let page = store.list_page(prefix, None).await.map_err(|error| error.to_string())?;
        if page.objects.is_empty() {
            return Ok(deleted);
        }
        for object in page.objects {
            store.delete(&object.key).await.map_err(|error| error.to_string())?;
            deleted += 1;
        }
    }
}

#[test]
fn a_real_push_and_its_list_are_stored_and_read_back_by_commit_within_five_seconds() {
    let Some(store) = production_store() else { return };
    let store: Arc<dyn ObjectStore> = Arc::new(store);
    let context = RepositoryContext { segment: format!("acceptance-{}", run_id()), ..RepositoryContext::rusty_biscuit() };
    let prefix = ObjectKey(format!("{}/", context.segment));
    let keys = Keys::new(&context);
    let client = client_of(context.clone(), store.clone());
    let push = recorded_push(&context);
    let list = list_of(HEAD, &"x".repeat(LIST_BYTES));
    let head = ObjectId(HEAD.to_owned());

    // The list a reader checks is as wide as #170's: 22 packages on four systems.
    let mut rows = push.rows.clone();
    for package in 0..22 {
        for environment in ["macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu"] {
            rows.push(planned_row(&format!("absent-{package}"), environment, "L1"));
        }
    }
    let request =
        VerificationRequest::every_cell(context, Scope::Main, head.clone(), plan(json!({"cells": rows}))).expect("a valid request");

    let checked = run(async {
        let writing = Instant::now();
        let stored = publish_commit_plan(store.as_ref(), &keys, &list, PolicyDate::parse("2026-11-25").expect("a date"), 1_795_000_000).await;
        let published = publish(&client, &push.recorded).await.publication;
        let wrote = writing.elapsed();
        let reading = Instant::now();
        let found = get_commit_plan(store.as_ref(), &keys, &head).await;
        let evaluated = client.evaluate(&request).await;
        let read = reading.elapsed();
        // Cleanup runs before any assertion, so a failed check leaves nothing.
        let deleted = delete_all(store.as_ref(), &prefix).await;
        (stored, published, wrote, found, evaluated, read, deleted)
    });
    let (stored, published, wrote, found, evaluated, read, deleted) = checked;
    let deleted = deleted.expect("everything this run wrote is deleted");
    eprintln!("stored in {wrote:?}, read back in {read:?}, {deleted} objects deleted");

    let record = stored.expect("the list is stored");
    published.expect("the push is stored");
    let (found, bytes) = found.expect("the list is readable").expect("the commit has a list");
    assert_eq!((found, bytes), (record, list));
    let accepted: Vec<String> = evaluated
        .expect("the results are readable")
        .decisions
        .iter()
        .filter(|decision| decision.state == CellState::Accepted)
        .map(|decision| decision.cell.package.clone())
        .collect();
    assert_eq!(accepted, ["change-detection", "darkmatter-cli", "repo-deps"]);
    assert!(read < LIMIT, "reading back took {read:?}");
}
