//! L1: the production R2 adapter against a loopback S3 fake.
//!
//! Each test builds an `R2Store` on `http://127.0.0.1:<port>` and asserts what
//! went over the wire: the conditional headers, path-style URLs, the
//! signature's region, retries and their delays (recorded by an injected
//! sleeper, never waited out), listing guards, and request accounting.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::canonical::load_strict;
use evidence_client::git_inputs::ObjectId;
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::Plan;
use evidence_client::storage::r2::{R2Options, R2Settings, R2Store, RetryPolicy, tls_config};
use evidence_client::storage::meter::{ReadCounts, ReadMeter};
use evidence_client::storage::{ETag, ObjectKey, PutOutcome};
use evidence_client::{
    CellState, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, ObjectStore, RepositoryContext,
    Scope, Services, VerificationRequest,
};
use serde_json::json;

use crate::common::Commits;
use crate::common::s3_fake::{Recorded, Reply, S3Fake, list_page};

const BUCKET: &str = "evidence";
const KEY: &str = "rb/blobs/sha256/0123";

struct Rig {
    fake: S3Fake,
    store: R2Store,
    delays: Arc<Mutex<Vec<Duration>>>,
}

fn settings(endpoint: String) -> R2Settings {
    R2Settings {
        endpoint,
        bucket: BUCKET.to_owned(),
        access_key_id: "AKIDTEST".to_owned(),
        secret_access_key: "secret".to_owned(),
    }
}

fn policy() -> RetryPolicy {
    RetryPolicy {
        attempts: 5,
        base: Duration::from_millis(400),
        cap: Duration::from_secs(30),
        retry_after_cap: Duration::from_secs(60),
        timeout: Duration::from_secs(2),
    }
}

fn rig_with(retry: RetryPolicy) -> Rig {
    let fake = S3Fake::start();
    let delays = Arc::new(Mutex::new(Vec::new()));
    let recorded = delays.clone();
    let options = R2Options {
        retry,
        allow_http: true,
        sleep: Arc::new(move |delay| {
            recorded.lock().expect("lock").push(delay);
            Box::pin(std::future::ready(()))
        }),
    };
    let store = R2Store::with_options(&settings(fake.endpoint()), options).expect("a store");
    Rig { fake, store, delays }
}

fn rig() -> Rig {
    rig_with(policy())
}

impl Rig {
    fn delays(&self) -> Vec<Duration> {
        self.delays.lock().expect("lock").clone()
    }

    fn only_request(&self) -> Recorded {
        let requests = self.fake.requests();
        assert_eq!(requests.len(), 1, "{requests:#?}");
        requests.into_iter().next().expect("one")
    }
}

fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime")
        .block_on(future)
}

fn key(text: &str) -> ObjectKey {
    ObjectKey(text.to_owned())
}

async fn read(store: &R2Store, key: &ObjectKey, limit: u64) -> Result<Option<(ETag, Vec<u8>)>, EvidenceError> {
    let Some(body) = store.get(key, limit).await? else {
        return Ok(None);
    };
    let etag = body.meta.etag.clone();
    Ok(Some((etag, body.bytes().await?)))
}

// --- Conditions on the wire -------------------------------------------------

#[test]
fn put_create_sends_if_none_match_star_and_returns_the_exact_etag() {
    let rig = rig();
    rig.fake.reply([Reply::put("\"c0ffee-1\"")]);

    let outcome = run(rig.store.put_create(&key(KEY), Bytes::from_static(b"report bytes")));

    assert_eq!(outcome.expect("written"), PutOutcome::Written(ETag("\"c0ffee-1\"".to_owned())));
    let request = rig.only_request();
    assert_eq!(request.method, "PUT");
    assert_eq!(request.path, format!("/{BUCKET}/{KEY}"));
    assert_eq!(request.header("if-none-match"), Some("*"));
    assert_eq!(request.header("if-match"), None);
    assert_eq!(request.body, b"report bytes");
}

#[test]
fn put_match_sends_the_callers_etag_byte_for_byte() {
    for etag in ["\"m-7\"", "W/\"weak tag\"", "\"9b2cf535f27731c974343645a3985328-2\""] {
        let rig = rig();
        rig.fake.reply([Reply::put("\"next\"")]);

        let outcome = run(rig.store.put_match(&key(KEY), &ETag(etag.to_owned()), Bytes::from_static(b"{}")));

        assert_eq!(outcome.expect("written"), PutOutcome::Written(ETag("\"next\"".to_owned())));
        let request = rig.only_request();
        assert_eq!(request.header("if-match"), Some(etag));
        assert_eq!(request.header("if-none-match"), None);
    }
}

#[test]
fn a_failed_precondition_is_condition_failed_for_both_writes() {
    let rig = rig();
    rig.fake.reply([
        Reply::error(412, "PreconditionFailed"),
        Reply::error(412, "PreconditionFailed"),
        // Real S3 answers an `If-Match` on an absent key with 404.
        Reply::error(404, "NoSuchKey"),
    ]);

    let create = run(rig.store.put_create(&key(KEY), Bytes::from_static(b"x")));
    let update = run(rig.store.put_match(&key(KEY), &ETag("\"a\"".to_owned()), Bytes::from_static(b"x")));
    let absent = run(rig.store.put_match(&key(KEY), &ETag("\"a\"".to_owned()), Bytes::from_static(b"x")));

    assert_eq!(create.expect("answered"), PutOutcome::ConditionFailed);
    assert_eq!(update.expect("answered"), PutOutcome::ConditionFailed);
    assert_eq!(absent.expect("answered"), PutOutcome::ConditionFailed);
    assert_eq!(rig.store.requests().attempts.put, 3, "a failed condition is never retried");
}

#[test]
fn requests_are_path_style_and_signed_for_region_auto() {
    let rig = rig();
    rig.fake.reply([Reply::head("\"e\"", 3)]);

    run(rig.store.head(&key("rb/main/alpha/macos-latest/L1/tree-cc.json"))).expect("found");

    let request = rig.only_request();
    assert_eq!(request.method, "HEAD");
    assert_eq!(request.path, format!("/{BUCKET}/rb/main/alpha/macos-latest/L1/tree-cc.json"));
    let host = request.header("host").expect("host");
    assert!(host.starts_with("127.0.0.1:"), "virtual-hosted style would prefix the bucket: {host}");
    let authorization = request.header("authorization").expect("signed");
    assert!(authorization.starts_with("AWS4-HMAC-SHA256 Credential=AKIDTEST/"), "{authorization}");
    assert!(authorization.contains("/auto/s3/aws4_request"), "{authorization}");
}

#[test]
fn a_percent_encoded_segment_is_sent_as_literal_key_bytes() {
    let rig = rig();
    rig.fake.reply([Reply::head("\"e\"", 3)]);

    run(rig.store.head(&key("rb/main/%2Edot/macos-latest/L1/x.json"))).expect("found");

    assert_eq!(rig.only_request().path, format!("/{BUCKET}/rb/main/%252Edot/macos-latest/L1/x.json"));
}

// --- Reads ----------------------------------------------------------------

#[test]
fn reads_return_the_stores_etag_exactly() {
    let rig = rig();
    rig.fake.reply([Reply::object("W/\"opaque-1\"", "body"), Reply::head("\"opaque-2\"", 4)]);

    let (etag, bytes) = run(read(&rig.store, &key(KEY), 64)).expect("read").expect("present");
    let meta = run(rig.store.head(&key(KEY))).expect("head").expect("present");

    assert_eq!(etag, ETag("W/\"opaque-1\"".to_owned()));
    assert_eq!(bytes, b"body");
    assert_eq!(meta.etag, ETag("\"opaque-2\"".to_owned()));
    assert_eq!(meta.size, 4);
}

#[test]
fn a_missing_object_is_none_for_get_and_head() {
    let rig = rig();
    rig.fake.reply([Reply::error(404, "NoSuchKey"), Reply::status(404)]);

    assert!(run(read(&rig.store, &key(KEY), 64)).expect("answered").is_none());
    assert!(run(rig.store.head(&key(KEY))).expect("answered").is_none());
    assert_eq!(rig.store.requests().attempts.total(), 2, "404 is an answer, not a retry");
}

#[test]
fn a_body_past_the_limit_stops_with_malformed() {
    let rig = rig();
    rig.fake.reply([Reply::object("\"e\"", vec![b'x'; 100])]);

    let error = run(read(&rig.store, &key(KEY), 10)).expect_err("over the limit");

    assert!(matches!(&error, EvidenceError::Malformed { key, reason } if key == KEY && reason.contains("10-byte")), "{error}");
}

#[test]
fn refused_credentials_are_unauthorized_for_every_request_class() {
    let rig = rig();
    rig.fake.fallback(Reply::error(403, "AccessDenied"));

    let errors = run(async {
        vec![
            rig.store.get(&key(KEY), 10).await.map(|_| ()),
            rig.store.head(&key(KEY)).await.map(|_| ()),
            rig.store.put_create(&key(KEY), Bytes::new()).await.map(|_| ()),
            rig.store.list_page(&key("rb/main/"), None).await.map(|_| ()),
            rig.store.delete(&key(KEY)).await,
        ]
    });

    for error in errors {
        assert!(matches!(error, Err(EvidenceError::Unauthorized(_))), "{error:?}");
    }
    let counts = rig.store.requests();
    assert_eq!(counts.attempts, counts.calls, "an authorization failure is never retried");
    assert!(rig.delays().is_empty());
}

#[test]
fn a_401_is_unauthorized_too() {
    let rig = rig();
    rig.fake.reply([Reply::error(401, "Unauthorized")]);

    let error = run(rig.store.head(&key(KEY))).expect_err("refused");

    assert!(matches!(error, EvidenceError::Unauthorized(_)), "{error}");
}

// --- Retries --------------------------------------------------------------

#[test]
fn a_503_then_success_is_retried_once_and_counted() {
    let rig = rig();
    rig.fake.reply([Reply::error(503, "SlowDown"), Reply::object("\"e\"", "ok")]);

    let (_, bytes) = run(read(&rig.store, &key(KEY), 64)).expect("read").expect("present");

    assert_eq!(bytes, b"ok");
    let counts = rig.store.requests();
    assert_eq!((counts.calls.get, counts.attempts.get), (1, 2));
    let delays = rig.delays();
    assert_eq!(delays.len(), 1);
    assert!(delays[0] >= Duration::from_millis(200) && delays[0] <= Duration::from_millis(400), "{delays:?}");
}

#[test]
fn a_429_is_retried() {
    let rig = rig();
    rig.fake.reply([Reply::error(429, "TooManyRequests"), Reply::put("\"e\"")]);

    let outcome = run(rig.store.put_create(&key(KEY), Bytes::from_static(b"x"))).expect("written");

    assert_eq!(outcome, PutOutcome::Written(ETag("\"e\"".to_owned())));
    assert_eq!(rig.store.requests().attempts.put, 2);
    let requests = rig.fake.requests();
    assert!(requests.iter().all(|request| request.header("if-none-match") == Some("*")), "the retry keeps the condition");
}

#[test]
fn five_503s_exhaust_the_retries_as_unavailable() {
    let rig = rig();
    rig.fake.fallback(Reply::error(503, "SlowDown"));

    let error = run(rig.store.put_create(&key(KEY), Bytes::from_static(b"x"))).expect_err("exhausted");

    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    let counts = rig.store.requests();
    assert_eq!((counts.calls.put, counts.attempts.put), (1, 5));
    assert_eq!(rig.delays().len(), 4);
}

#[test]
fn backoff_doubles_from_the_base_and_stops_at_the_cap() {
    let rig = rig_with(RetryPolicy {
        base: Duration::from_secs(4),
        cap: Duration::from_secs(10),
        ..policy()
    });
    rig.fake.fallback(Reply::error(500, "InternalError"));

    run(rig.store.head(&key(KEY))).expect_err("exhausted");

    let bounds = [4, 8, 10, 10].map(Duration::from_secs);
    let delays = rig.delays();
    assert_eq!(delays.len(), bounds.len());
    for (delay, bound) in delays.iter().zip(bounds) {
        assert!(*delay >= bound / 2 && *delay <= bound, "{delays:?}");
    }
}

#[test]
fn retry_after_is_honored_up_to_its_cap() {
    let rig = rig();
    rig.fake.reply([
        Reply::error(503, "SlowDown").header("Retry-After", "7"),
        Reply::error(429, "SlowDown").header("Retry-After", "600"),
        Reply::object("\"e\"", "ok"),
    ]);

    run(read(&rig.store, &key(KEY), 64)).expect("read").expect("present");

    assert_eq!(rig.delays(), [Duration::from_secs(7), Duration::from_secs(60)]);
}

#[test]
fn a_silent_server_times_out_and_is_unavailable() {
    let rig = rig_with(RetryPolicy {
        attempts: 2,
        timeout: Duration::from_millis(100),
        ..policy()
    });
    rig.fake.reply([Reply::silent(), Reply::silent()]);

    let error = run(rig.store.head(&key(KEY))).expect_err("timed out");

    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    assert_eq!(rig.store.requests().attempts.head, 2);
}

// --- Listings -------------------------------------------------------------

#[test]
fn a_listing_pages_with_its_continuation_token() {
    let rig = rig();
    rig.fake.reply([
        list_page(&[("rb/main/a.json", "\"1\"", 10)], true, Some("token/2")),
        list_page(&[("rb/main/b.json", "W/\"2\"", 20)], false, None),
    ]);

    let (first, second) = run(async {
        let first = rig.store.list_page(&key("rb/main/"), None).await.expect("page 1");
        let next = first.continuation.clone().expect("a continuation");
        let second = rig.store.list_page(&key("rb/main/"), Some(&next)).await.expect("page 2");
        (first, second)
    });

    assert_eq!(first.objects[0].key, key("rb/main/a.json"));
    assert_eq!(first.objects[0].etag, ETag("\"1\"".to_owned()));
    assert_eq!(first.continuation.as_deref(), Some("token/2"));
    assert_eq!(second.objects[0].etag, ETag("W/\"2\"".to_owned()));
    assert_eq!(second.objects[0].size, 20);
    assert_eq!(second.continuation, None);
    let requests = rig.fake.requests();
    assert!(requests[0].query.contains("list-type=2") && requests[0].query.contains("prefix=rb%2Fmain%2F"), "{}", requests[0].query);
    assert!(requests[1].query.contains("continuation-token=token%2F2"), "{}", requests[1].query);
    assert_eq!(rig.store.requests().calls.list, 2);
}

#[test]
fn a_truncated_page_without_a_continuation_is_unavailable_not_complete() {
    let rig = rig();
    rig.fake.reply([list_page(&[("rb/main/a.json", "\"1\"", 10)], true, None)]);

    let error = run(rig.store.list_page(&key("rb/main/"), None)).expect_err("incomplete");

    assert!(matches!(&error, EvidenceError::Unavailable(reason) if reason.contains("continuation")), "{error}");
}

#[test]
fn malformed_listings_are_unavailable() {
    let pages = [
        Reply::status(200).body("<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>a</Key>"),
        Reply::status(200).body("<html>gateway</html>"),
        Reply::status(200).body("<ListBucketResult></ListBucketResult>"),
        list_page(&[], false, None).body("<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>rb/a</Key><Size>x</Size></Contents></ListBucketResult>"),
    ];
    for page in pages {
        let rig = rig();
        rig.fake.reply([page.clone()]);

        let error = run(rig.store.list_page(&key("rb/main/"), None)).expect_err("malformed");

        assert!(matches!(error, EvidenceError::Unavailable(_)), "{error} for {:?}", String::from_utf8_lossy(&page.body));
    }
}

// --- Accounting and evaluation ----------------------------------------------

#[test]
fn every_request_class_is_counted() {
    let rig = rig();
    rig.fake.reply([
        Reply::object("\"e\"", "x"),
        Reply::head("\"e\"", 1),
        Reply::put("\"f\""),
        list_page(&[], false, None),
        Reply::status(204),
    ]);

    run(async {
        rig.store.get(&key(KEY), 10).await.expect("get");
        rig.store.head(&key(KEY)).await.expect("head");
        rig.store.put_create(&key(KEY), Bytes::new()).await.expect("put");
        rig.store.list_page(&key("rb/"), None).await.expect("list");
        rig.store.delete(&key(KEY)).await.expect("delete");
    });

    let counts = rig.store.requests();
    for class in [counts.calls, counts.attempts] {
        assert_eq!((class.get, class.head, class.put, class.list, class.delete, class.other), (1, 1, 1, 1, 1, 0));
    }
    let methods: Vec<String> = rig.fake.requests().into_iter().map(|request| request.method).collect();
    assert_eq!(methods, ["GET", "HEAD", "PUT", "GET", "DELETE"]);
}

const HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";

struct Quiet;

/// Every pull request is same-repository, from `feature`.
#[async_trait]
impl Forge for Quiet {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(Some(PullRequestFacts {
            number,
            head_repository_id: RepositoryContext::rusty_biscuit().repository_id,
            head_ref: "refs/heads/feature".to_owned(),
            head_sha: ObjectId(HEAD.to_owned()),
            merge_commit: None,
        }))
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake lists no merged pull requests".to_owned()))
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake has no branches".to_owned()))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake has no tags".to_owned()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake has no releases".to_owned()))
    }
}

impl Clock for Quiet {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

#[async_trait]
impl LocalBytes for Quiet {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("evaluate read the local file {}", path.display())
    }
}

#[test]
fn evaluation_through_the_real_adapter_lists_each_scope_and_fetches_no_absent_index() {
    let context = RepositoryContext::rusty_biscuit();
    let plan = json!({"schema_version": 10, "cells": [
        {"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true},
        {"package": "beta", "environment": "ubuntu-latest", "gate": "L1", "reusable": true, "test_filter": "test(beta::fast)"},
    ]});
    let plan = Plan::from_value(&load_strict(plan.to_string().as_bytes(), usize::MAX).expect("loads"), "plan.json")
        .expect("a valid plan");
    let branch = Scope::Branch { digest: evidence_client::keys::branch_digest(context.repository_id, "feature") };

    for scope in [Scope::Main, Scope::PullRequest(7), branch] {
        let rig = rig();
        rig.fake.fallback(Reply::error(404, "NoSuchKey"));
        let scopes = match scope {
            Scope::Main => 1,
            Scope::Branch { .. } => 2,
            Scope::PullRequest(_) => 3,
        };
        let empty = || std::iter::repeat_n(list_page(&[], false, None), scopes);
        // Each scope, the one legacy receipt, then each scope again.
        rig.fake.reply(empty().chain([Reply::error(404, "NoSuchKey")]).chain(empty()));
        let store = Arc::new(rig.store);
        let services = Services {
            store: store.clone(),
            git: Arc::new(Commits(BTreeMap::from([(HEAD.to_owned(), (TREE.to_owned(), Vec::new()))]))),
            forge: Arc::new(Quiet),
            clock: Arc::new(Quiet),
            local: Arc::new(Quiet),
        };
        let client = EvidenceClient::new(context.clone(), services);
        let request = VerificationRequest::every_cell(context.clone(), scope.clone(), ObjectId(HEAD.to_owned()), plan.clone())
            .expect("a valid request");

        let result = run(client.evaluate(&request)).expect("evaluated");

        assert!(result.decisions.iter().all(|decision| decision.state == CellState::Missing), "{scope:?}: {result:?}");
        let counts = store.requests();
        assert_eq!(counts.calls.list, 2 * scopes as u64, "{scope:?}");
        assert_eq!((counts.calls.get, counts.calls.head), (1, 1), "{scope:?}: only the legacy receipt is asked for by key");
        assert!(
            result.consulted.iter().any(|version| version.key.0.contains("/legacy/")),
            "{scope:?}: the missing full-tier cell probed its legacy receipt"
        );
        let requests = rig.fake.requests();
        assert!(requests.iter().all(|request| matches!(request.method.as_str(), "GET" | "HEAD")), "{requests:#?}");
    }
}

#[test]
fn retention_refuses_a_key_repeated_across_listing_pages() {
    let rig = rig();
    let repeated = [("rb/main/alpha.json", "\"same\"", 10)];
    rig.fake.reply([
        list_page(&repeated, true, Some("more")),
        list_page(&repeated, false, None),
    ]);
    let context = RepositoryContext::rusty_biscuit();
    let client = EvidenceClient::new(context.clone(), Services {
        store: Arc::new(rig.store),
        git: Arc::new(Commits(BTreeMap::new())),
        forge: Arc::new(Quiet),
        clock: Arc::new(Quiet),
        local: Arc::new(Quiet),
    });
    let request = evidence_client::retention::RetentionRequest::sweep(context);
    let error = run(client.certify_retention(&request)).expect_err("incomplete listing");
    assert!(matches!(error, EvidenceError::Unavailable(reason) if reason.contains("returned rb/main/alpha.json more than once")));
    let requests = rig.fake.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests.iter().all(|request| request.method == "GET"));
}

// --- Read meter -------------------------------------------------------------

#[test]
fn a_read_meter_counts_each_read_class_and_the_bytes_of_returned_bodies() {
    let Rig { fake, store, .. } = rig();
    fake.reply([
        Reply::object("\"a\"", vec![b'x'; 100]),
        Reply::error(404, "NoSuchKey"),
        Reply::head("\"b\"", 7),
        list_page(&[("rb/runs/by-head/x/1/1/ref.json", "\"c\"", 9)], false, None),
    ]);
    let meter = ReadMeter::new(Arc::new(store));

    let body = run(async { meter.get(&key(KEY), 1_000).await?.expect("present").bytes().await }).expect("read");
    let absent = run(meter.get(&key("rb/blobs/sha256/absent"), 1_000)).expect("answered");
    let head = run(meter.head(&key(KEY))).expect("answered");
    let page = run(meter.list_page(&key("rb/runs/by-head/x/"), None)).expect("listed");

    assert_eq!(body.len(), 100, "the body is forwarded unchanged");
    assert!(absent.is_none());
    assert_eq!(head.map(|meta| meta.size), Some(7));
    assert_eq!(page.objects.len(), 1);
    assert_eq!(
        meter.counts(),
        ReadCounts { gets: 2, heads: 1, list_pages: 1, bytes: 100 },
        "a head's or listing's sizes are not bytes read, and an absent object adds nothing"
    );
    assert_eq!(fake.requests().len(), 4);
}

#[test]
fn a_read_meter_refuses_writes_and_deletes_before_the_store_sees_them() {
    let Rig { fake, store, .. } = rig();
    let meter = ReadMeter::new(Arc::new(store));
    let target = key(KEY);

    let create = run(meter.put_create(&target, Bytes::from_static(b"x"))).expect_err("refused");
    let replace = run(meter.put_match(&target, &ETag("\"e\"".to_owned()), Bytes::from_static(b"x"))).expect_err("refused");
    let delete = run(meter.delete(&target)).expect_err("refused");

    for error in [create, replace, delete] {
        assert!(matches!(&error, EvidenceError::InvalidInput(reason) if reason.contains(KEY) && reason.contains("read-only")), "{error}");
    }
    assert!(fake.requests().is_empty(), "nothing reached the store");
    assert_eq!(meter.counts(), ReadCounts::default());
}

// --- Construction -----------------------------------------------------------

#[test]
fn the_production_store_builds_its_ring_tls_connector() {
    let config = tls_config().expect("a ring TLS configuration");
    assert_eq!(config.alpn_protocols, [b"h2".to_vec(), b"http/1.1".to_vec()]);

    let store = R2Store::new(&settings("https://account.r2.cloudflarestorage.com".to_owned()));

    assert!(store.is_ok(), "{store:?}");
    assert_eq!(store.expect("built").requests().attempts.total(), 0, "building sends nothing");
}

#[test]
fn the_production_store_refuses_plain_http() {
    let error = R2Store::new(&settings("http://account.r2.cloudflarestorage.com".to_owned())).expect_err("refused");

    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
}
