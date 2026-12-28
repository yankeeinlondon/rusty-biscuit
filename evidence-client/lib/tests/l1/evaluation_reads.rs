//! L1: what an evaluation asks the bucket for: how many requests a large
//! plan costs, how many run at once, and that neither the order they
//! complete in nor a write between the two listings goes unnoticed.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{Keys, branch_digest};
use evidence_client::recording::publish;
use evidence_client::storage::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, PutOutcome};
use evidence_client::{CellState, EvidenceError, ObjectStore, RepositoryContext, Scope, VerificationRequest, VerificationResult};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;
use crate::recording::{
    ENVIRONMENT, HEAD, Observed, client, client_over, collection, dirs, observation, plain_plan, plan, record, report_bytes, request,
};

const PACKAGES: usize = 44;
const RECORDED: usize = 12;
/// The evaluation's bound on requests in flight.
const PARALLEL_READS: usize = 16;

fn package(index: usize) -> String {
    format!("package-{index:02}")
}

/// Publishes a passing `L1` of the first `count` packages on
/// [`ENVIRONMENT`], one collection each, as a run on main would.
fn publish_passes(store: &Arc<MemoryStore>, count: usize) {
    let dirs = dirs();
    let names: Vec<String> = (0..count).map(package).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut observations = Vec::new();
    for name in &names {
        let report = report_bytes(name);
        let path = format!("{name}-L1.xml");
        dirs.write(&path, &report);
        observations.push(observation(&Observed { path: &path, ..Observed::new(name, "pass", &report) }));
    }
    let recorded = record(&dirs, &request(Scope::Main, plain_plan(&names), collection(&observations), &dirs.run)).expect("recorded");
    ready(publish(&client(store.clone()), &recorded)).publication.expect("published");
}

/// Every package's `L1` in every environment, asked by a branch's reader.
fn large_request() -> VerificationRequest {
    let cells: Vec<Value> = (0..PACKAGES)
        .flat_map(|index| {
            ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]
                .map(|environment| json!({"package": package(index), "environment": environment, "gate": "L1", "reusable": true}))
        })
        .collect();
    let context = RepositoryContext::rusty_biscuit();
    let scope = Scope::Branch { digest: branch_digest(context.repository_id, "feature") };
    VerificationRequest::every_cell(context, scope, ObjectId(HEAD.to_owned()), plan(json!({"cells": cells}))).expect("a valid request")
}

fn accepted(result: &VerificationResult) -> BTreeSet<String> {
    result
        .decisions
        .iter()
        .filter(|decision| decision.state == CellState::Accepted)
        .map(|decision| {
            assert_eq!(decision.cell.environment, ENVIRONMENT);
            decision.cell.package.clone()
        })
        .collect()
}

#[test]
fn a_large_plan_costs_two_listings_per_scope_and_the_records_that_exist() {
    let store = Arc::new(MemoryStore::new());
    publish_passes(&store, RECORDED);
    let store = Arc::new(store.fork());

    let result = ready(client(store.clone()).evaluate(&large_request())).expect("evaluates");

    assert_eq!(accepted(&result), (0..RECORDED).map(package).collect());
    let modern = result.consulted.iter().filter(|version| !version.key.0.contains("/legacy/")).count();
    assert_eq!(modern, PACKAGES * 4 * 2, "every key of both scopes is consulted, absent ones included");
    let (lists, gets, heads) = (store.count(Op::List), store.count(Op::Get), store.count(Op::Head));
    assert!(lists + gets + heads <= 50, "{lists} listings, {gets} gets, {heads} heads");
    assert_eq!(lists, 4, "main and the branch, before and after");
    assert_eq!(gets, RECORDED * 3 + 4, "each record's index, revision, and report, and one legacy receipt per environment");
    assert_eq!(heads, 4, "only the legacy receipts are rechecked by key");
}

#[test]
fn a_record_that_appears_between_the_two_listings_is_read_in_a_second_round() {
    let store = Arc::new(MemoryStore::new());
    publish_passes(&store, 1);
    let main = |scope: &Scope| Keys::new(&RepositoryContext::rusty_biscuit()).scope_prefix(scope).expect("prefix").0;
    let published: Vec<(String, Bytes)> = store.keys().into_iter().map(|key| (key.clone(), store.bytes(&key).expect("bytes"))).collect();
    let verification =
        VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), plain_plan(&["package-00"]))
            .expect("a valid request");

    let evaluate = |appearing: Vec<(String, Bytes)>| {
        let store = Arc::new(MemoryStore::new());
        let mut listings = 0;
        store.hook(Op::List, &main(&Scope::Main), u32::MAX, move |objects| {
            listings += 1;
            if listings == 2 {
                for (key, bytes) in &appearing {
                    objects.insert(key, bytes.clone());
                }
            }
            None
        });
        ready(client(store).evaluate(&verification)).expect("evaluates")
    };

    let seen = evaluate(published);
    assert_eq!((seen.rounds, seen.decisions[0].state), (2, CellState::Accepted), "{:?}", seen.decisions);
    let unrelated = evaluate(vec![(format!("{}unrelated.json", main(&Scope::Main)), Bytes::from_static(b"{}"))]);
    assert_eq!((unrelated.rounds, unrelated.decisions[0].state), (1, CellState::Missing), "a key the plan does not probe changes nothing");
}

/// [`MemoryStore`], each read suspending for a number of polls that depends
/// on its key and `seed`, so reads complete out of order.
struct Shuffled {
    inner: MemoryStore,
    seed: usize,
    running: AtomicUsize,
    most: AtomicUsize,
}

impl Shuffled {
    fn new(inner: MemoryStore, seed: usize) -> Self {
        Self { inner, seed, running: AtomicUsize::new(0), most: AtomicUsize::new(0) }
    }

    async fn delay(&self, key: &ObjectKey) {
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(running, Ordering::SeqCst);
        let polls = key.0.bytes().fold(self.seed, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into())) % 7;
        for _ in 0..=polls {
            tokio::task::yield_now().await;
        }
        self.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl ObjectStore for Shuffled {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        self.delay(key).await;
        self.inner.get(key, limit).await
    }
    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        self.delay(key).await;
        self.inner.head(key).await
    }
    async fn list_page(&self, prefix: &ObjectKey, continuation: Option<&str>) -> Result<ListPage, EvidenceError> {
        self.delay(prefix).await;
        self.inner.list_page(prefix, continuation).await
    }
    async fn put_create(&self, key: &ObjectKey, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        panic!("evaluate wrote {}", key.0)
    }
    async fn put_match(&self, key: &ObjectKey, _: &ETag, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        panic!("evaluate wrote {}", key.0)
    }
    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        panic!("evaluate deleted {}", key.0)
    }
}

#[test]
fn the_result_and_the_error_do_not_depend_on_which_read_finishes_first() {
    let published = Arc::new(MemoryStore::new());
    publish_passes(&published, RECORDED * 2);
    let request = large_request();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().expect("runtime");
    let run = |store: Arc<Shuffled>| runtime.block_on(client_over(store).evaluate(&request));

    let in_order = format!("{:?}", ready(client(Arc::new(published.fork())).evaluate(&request)).expect("evaluates"));
    let mut failures = BTreeSet::new();
    for seed in 0..5 {
        let store = Arc::new(Shuffled::new(published.fork(), seed));
        assert_eq!(format!("{:?}", run(store.clone()).expect("evaluates")), in_order, "seed {seed}");
        let most = store.most.load(Ordering::SeqCst);
        assert!((2..=PARALLEL_READS).contains(&most), "seed {seed}: {most} reads at once");

        let broken = published.fork();
        broken.hook_key(Op::Get, "rb/main/", u32::MAX, |key, _| Some(Fault::Fail(EvidenceError::Unavailable(key.to_owned()))));
        failures.insert(run(Arc::new(Shuffled::new(broken, seed))).expect_err("unavailable").to_string());
    }
    assert_eq!(failures.len(), 1, "one error, whichever read failed first: {failures:?}");
}
