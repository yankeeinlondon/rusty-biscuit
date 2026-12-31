//! The production `ObjectStore`: R2 through its S3-compatible API.
//!
//! [`R2Store`] wraps `object_store`'s `AmazonS3` with explicit credentials,
//! region `auto`, path-style URLs, and `If-None-Match`/`If-Match` conditional
//! puts. Its HTTP connector is this module's [`Transport`], which owns three
//! things the SDK either does differently or not at all:
//!
//! - **Retries.** `object_store`'s own retry loop is disabled (it ignores
//!   `Retry-After` and sleeps on the Tokio timer, which a test cannot skip);
//!   the transport retries transport errors, 429, and 5xx itself, under a
//!   [`RetryPolicy`] whose delay function is injected.
//! - **Request accounting** by class ([`RequestCounts`]).
//! - **Listing guards.** The SDK ignores `IsTruncated`, so a page that claims
//!   more results without a continuation token would read as a complete
//!   listing; the transport refuses it, and a listing 401/403 (which the SDK
//!   folds into a generic error) stays an authorization failure.
//!
//! TLS is rustls with its ring provider and the WebPKI roots, preconfigured
//! into reqwest, so nothing in this package's graph links aws-lc. See
//! `evidence-client/docs/storage.md`.

use std::collections::hash_map::RandomState;
use std::fmt;
use std::future::Future;
use std::hash::BuildHasher;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use futures_core::Stream;
use http::StatusCode;
use object_store::aws::{AmazonS3, AmazonS3Builder, S3ConditionalPut};
use object_store::client::{
    ClientOptions, HttpClient, HttpConnector, HttpError, HttpErrorKind, HttpRequest, HttpResponse,
    HttpService,
};
use object_store::list::{PaginatedListOptions, PaginatedListStore};
use object_store::path::Path;
use object_store::{
    GetOptions, ObjectStore as _, ObjectStoreExt as _, PutMode, PutOptions, PutPayload,
    RetryConfig, UpdateVersion,
};

use crate::error::EvidenceError;
use crate::storage::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, ObjectStore, PutOutcome};

/// Where and as whom the client reaches the bucket. Built by
/// `crate::config` from the protected configuration file or the
/// `EVIDENCE_R2_*` variables; never logged with its secret.
#[derive(Clone, PartialEq, Eq)]
pub struct R2Settings {
    /// `https://<account>.r2.cloudflarestorage.com`.
    pub endpoint: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl fmt::Debug for R2Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("R2Settings")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"<redacted>")
            .finish()
    }
}

/// How one HTTP request is retried.
///
/// Retried: connection and request-send errors, timeouts, 429, and 5xx.
/// Every request is retried, writes included, because every write this
/// client makes is conditional: a resent create that already committed
/// answers 412, which the append protocol reconciles by rereading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Sends per request, the first included.
    pub attempts: u32,
    /// The first backoff's upper bound; it doubles per retry up to `cap`.
    pub base: Duration,
    pub cap: Duration,
    /// The longest `Retry-After` (in seconds) honored; a longer one waits
    /// this long.
    pub retry_after_cap: Duration,
    /// Connect timeout, and the longest wait between two reads of a
    /// response (not a bound on a whole 64 MiB body).
    pub timeout: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            attempts: 5,
            base: Duration::from_millis(500),
            cap: Duration::from_secs(30),
            retry_after_cap: Duration::from_secs(60),
            timeout: Duration::from_secs(60),
        }
    }
}

impl RetryPolicy {
    /// The wait after the `failures`-th failed send: half the capped
    /// exponential bound plus a random part of the other half.
    fn backoff(&self, failures: u32) -> Duration {
        let doubling = self.base.saturating_mul(1 << failures.saturating_sub(1).min(20));
        let upper = doubling.min(self.cap);
        let half = upper / 2;
        let spread = u64::try_from(half.as_nanos()).unwrap_or(u64::MAX).saturating_add(1);
        half + Duration::from_nanos(RandomState::new().hash_one(failures) % spread)
    }
}

/// Waits between retries. Production sleeps on the Tokio timer; a test
/// records the requested delay and returns at once.
pub type Sleeper = Arc<dyn Fn(Duration) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// Construction options beyond the settings. [`Default`] is production.
#[derive(Clone)]
pub struct R2Options {
    pub retry: RetryPolicy,
    /// Plain `http://` endpoints; only a loopback test fake needs this.
    pub allow_http: bool,
    pub sleep: Sleeper,
}

impl Default for R2Options {
    fn default() -> Self {
        Self {
            retry: RetryPolicy::default(),
            allow_http: false,
            sleep: Arc::new(|delay| Box::pin(tokio::time::sleep(delay))),
        }
    }
}

impl fmt::Debug for R2Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("R2Options")
            .field("retry", &self.retry)
            .field("allow_http", &self.allow_http)
            .finish_non_exhaustive()
    }
}

/// The kind of S3 request, as counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Get,
    Head,
    Put,
    List,
    Delete,
    Other,
}

impl Class {
    fn of(request: &HttpRequest) -> Self {
        let listing = request
            .uri()
            .query()
            .is_some_and(|query| query.split('&').any(|pair| pair == "list-type=2"));
        match *request.method() {
            http::Method::GET if listing => Self::List,
            http::Method::GET => Self::Get,
            http::Method::HEAD => Self::Head,
            http::Method::PUT => Self::Put,
            http::Method::DELETE => Self::Delete,
            _ => Self::Other,
        }
    }
}

/// Requests of each class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClassCounts {
    pub get: u64,
    pub head: u64,
    pub put: u64,
    pub list: u64,
    pub delete: u64,
    /// Anything else (none today; multipart and bulk delete are not used).
    pub other: u64,
}

impl ClassCounts {
    pub fn total(&self) -> u64 {
        self.get + self.head + self.put + self.list + self.delete + self.other
    }
}

/// What a store has sent since it was built: `calls` are logical requests,
/// `attempts` every send including retries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RequestCounts {
    pub calls: ClassCounts,
    pub attempts: ClassCounts,
}

#[derive(Debug, Default)]
struct Counters {
    calls: [AtomicU64; 6],
    attempts: [AtomicU64; 6],
}

impl Counters {
    fn slot(class: Class) -> usize {
        class as usize
    }

    fn snapshot(counters: &[AtomicU64; 6]) -> ClassCounts {
        let read = |class: Class| counters[Self::slot(class)].load(Ordering::Relaxed);
        ClassCounts {
            get: read(Class::Get),
            head: read(Class::Head),
            put: read(Class::Put),
            list: read(Class::List),
            delete: read(Class::Delete),
            other: read(Class::Other),
        }
    }
}

/// A listing 401/403, kept recognizable through the SDK's generic error.
#[derive(Debug)]
struct Refused(StatusCode);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the store refused the credentials (HTTP {})", self.0.as_u16())
    }
}

impl std::error::Error for Refused {}

/// A listing page that cannot be trusted to be complete.
#[derive(Debug)]
struct Incomplete(&'static str);

impl fmt::Display for Incomplete {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "incomplete listing: {}", self.0)
    }
}

impl std::error::Error for Incomplete {}

/// The SDK's HTTP client: reqwest plus retries, accounting, and listing
/// guards.
struct Transport {
    client: reqwest::Client,
    policy: RetryPolicy,
    sleep: Sleeper,
    counters: Arc<Counters>,
}

impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transport").field("policy", &self.policy).finish_non_exhaustive()
    }
}

fn retryable_status(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

/// `Retry-After` in delta-seconds. An HTTP-date is ignored (the computed
/// backoff applies), as is anything unparsable.
fn retry_after(response: &HttpResponse) -> Option<Duration> {
    let value = response.headers().get(http::header::RETRY_AFTER)?.to_str().ok()?;
    value.trim().parse::<u64>().ok().map(Duration::from_secs)
}

#[async_trait]
impl HttpService for Transport {
    async fn call(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        let class = Class::of(&request);
        self.counters.calls[Counters::slot(class)].fetch_add(1, Ordering::Relaxed);
        let mut failures = 0;
        loop {
            self.counters.attempts[Counters::slot(class)].fetch_add(1, Ordering::Relaxed);
            let result = HttpService::call(&self.client, request.clone()).await;
            let retry = match &result {
                Ok(response) if retryable_status(response.status()) => Some(retry_after(response)),
                Ok(_) => None,
                Err(error) => matches!(
                    error.kind(),
                    HttpErrorKind::Connect
                        | HttpErrorKind::Request
                        | HttpErrorKind::Timeout
                        | HttpErrorKind::Interrupted
                )
                .then_some(None),
            };
            failures += 1;
            match retry {
                Some(after) if failures < self.policy.attempts => {
                    let delay = match after {
                        Some(after) => after.min(self.policy.retry_after_cap),
                        None => self.policy.backoff(failures),
                    };
                    (self.sleep)(delay).await;
                }
                _ if class == Class::List => return guard_listing(result?).await,
                _ => return result,
            }
        }
    }
}

/// The text between `<{tag}>` and `</{tag}>`, if present.
fn element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = xml[start..].find(&format!("</{tag}>"))? + start;
    Some(&xml[start..end])
}

/// Refuses a listing that is not a `ListBucketResult`, has no
/// `IsTruncated`, or is truncated without a continuation token; turns a
/// 401/403 into [`Refused`].
async fn guard_listing(response: HttpResponse) -> Result<HttpResponse, HttpError> {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(HttpError::new(HttpErrorKind::Unknown, Refused(status)));
    }
    if !status.is_success() {
        return Ok(response);
    }
    let (parts, body) = response.into_parts();
    let bytes = body.bytes().await?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| HttpError::new(HttpErrorKind::Decode, Incomplete("the page is not UTF-8")))?;
    let refuse = |reason| Err(HttpError::new(HttpErrorKind::Decode, Incomplete(reason)));
    if !text.contains("<ListBucketResult") {
        return refuse("the page is not a ListBucketResult");
    }
    match element(text, "IsTruncated").map(str::trim) {
        Some("false") => {}
        Some("true") => {
            if element(text, "NextContinuationToken").is_none_or(|token| token.trim().is_empty()) {
                return refuse("the page is truncated and carries no continuation token");
            }
        }
        _ => return refuse("the page does not say whether it is truncated"),
    }
    Ok(HttpResponse::from_parts(parts, bytes.into()))
}

/// Builds the [`Transport`] for the SDK.
struct Connector {
    policy: RetryPolicy,
    allow_http: bool,
    sleep: Sleeper,
    counters: Arc<Counters>,
}

impl fmt::Debug for Connector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connector").field("allow_http", &self.allow_http).finish_non_exhaustive()
    }
}

/// The TLS configuration every R2 connection uses: rustls's ring provider
/// and the WebPKI roots, no platform verifier and no process-wide default
/// provider.
///
/// # Errors
///
/// The provider refuses its default protocol versions (it does not).
pub fn tls_config() -> Result<rustls::ClientConfig, EvidenceError> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let mut config =
        rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|error| EvidenceError::InvalidInput(format!("TLS configuration: {error}")))?
            .with_root_certificates(roots)
            .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

impl HttpConnector for Connector {
    fn connect(&self, _: &ClientOptions) -> object_store::Result<HttpClient> {
        let generic = |error: Box<dyn std::error::Error + Send + Sync>| object_store::Error::Generic {
            store: "R2",
            source: error,
        };
        let tls = tls_config().map_err(|error| generic(error.to_string().into()))?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(!self.allow_http)
            .no_proxy()
            .connect_timeout(self.policy.timeout)
            .read_timeout(self.policy.timeout)
            .build()
            .map_err(|error| generic(Box::new(error)))?;
        Ok(HttpClient::new(Transport {
            client,
            policy: self.policy.clone(),
            sleep: self.sleep.clone(),
            counters: self.counters.clone(),
        }))
    }
}

/// The R2 bucket as an [`ObjectStore`].
#[derive(Debug)]
pub struct R2Store {
    store: AmazonS3,
    counters: Arc<Counters>,
}

impl R2Store {
    /// The production store.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] for settings the SDK refuses (an
    /// unparsable endpoint, an `http://` endpoint).
    pub fn new(settings: &R2Settings) -> Result<Self, EvidenceError> {
        Self::with_options(settings, R2Options::default())
    }

    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_options(settings: &R2Settings, options: R2Options) -> Result<Self, EvidenceError> {
        if !options.allow_http && !settings.endpoint.starts_with("https://") {
            return Err(EvidenceError::InvalidInput(format!(
                "the R2 endpoint must be https://, not {}",
                settings.endpoint
            )));
        }
        let counters = Arc::new(Counters::default());
        // `AmazonS3Builder::new` reads no environment, and explicit keys keep
        // the SDK from ever reaching for instance metadata.
        let store = AmazonS3Builder::new()
            .with_endpoint(&settings.endpoint)
            .with_bucket_name(&settings.bucket)
            .with_access_key_id(&settings.access_key_id)
            .with_secret_access_key(&settings.secret_access_key)
            .with_region("auto")
            .with_virtual_hosted_style_request(false)
            .with_conditional_put(S3ConditionalPut::ETagMatch)
            .with_allow_http(options.allow_http)
            .with_disable_tagging(true)
            .with_disable_bulk_delete(true)
            .with_retry(RetryConfig {
                max_retries: 0,
                ..RetryConfig::default()
            })
            .with_http_connector(Connector {
                policy: options.retry,
                allow_http: options.allow_http,
                sleep: options.sleep,
                counters: counters.clone(),
            })
            .build()
            .map_err(|error| EvidenceError::InvalidInput(format!("R2 store settings: {}", chain(&error))))?;
        Ok(Self { store, counters })
    }

    /// Requests sent so far, by class.
    pub fn requests(&self) -> RequestCounts {
        RequestCounts {
            calls: Counters::snapshot(&self.counters.calls),
            attempts: Counters::snapshot(&self.counters.attempts),
        }
    }
}

/// An error and its sources, joined.
fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(next) = source {
        let line = next.to_string();
        if !text.contains(&line) {
            text.push_str(": ");
            text.push_str(&line);
        }
        source = next.source();
    }
    text
}

fn find<'a, T: std::error::Error + 'static>(error: &'a (dyn std::error::Error + 'static)) -> Option<&'a T> {
    let mut current = Some(error);
    while let Some(error) = current {
        if let Some(found) = error.downcast_ref::<T>() {
            return Some(found);
        }
        current = error.source();
    }
    None
}

/// The error for a failure other than not-found or a failed condition.
fn failure(key: &str, error: &object_store::Error) -> EvidenceError {
    if let Some(refused) = find::<Refused>(error) {
        return EvidenceError::Unauthorized(format!("{key}: {refused}"));
    }
    match error {
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => {
            EvidenceError::Unauthorized(format!("{key}: {}", chain(error)))
        }
        _ => EvidenceError::Unavailable(format!("{key}: {}", chain(error))),
    }
}

fn path(key: &ObjectKey) -> Result<Path, EvidenceError> {
    Path::parse(&key.0).map_err(|error| EvidenceError::InvalidInput(format!("object key {}: {error}", key.0)))
}

fn etag(key: &str, etag: Option<String>) -> Result<ETag, EvidenceError> {
    etag.map(ETag)
        .ok_or_else(|| EvidenceError::Unavailable(format!("{key}: the store returned no ETag")))
}

/// The SDK's body stream, refused past the caller's limit by
/// [`ObjectBody`]'s readers; this only maps its errors.
struct Chunks {
    key: String,
    inner: futures_core::stream::BoxStream<'static, object_store::Result<Bytes>>,
}

impl Stream for Chunks {
    type Item = Result<Bytes, EvidenceError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        this.inner
            .as_mut()
            .poll_next(context)
            .map(|item| item.map(|chunk| chunk.map_err(|error| failure(&this.key, &error))))
    }
}

#[async_trait]
impl ObjectStore for R2Store {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        let result = match self.store.get_opts(&path(key)?, GetOptions::default()).await {
            Ok(result) => result,
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            Err(error) => return Err(failure(&key.0, &error)),
        };
        let meta = ObjectMeta {
            key: key.clone(),
            etag: etag(&key.0, result.meta.e_tag.clone())?,
            size: result.meta.size,
        };
        Ok(Some(ObjectBody {
            meta,
            limit,
            chunks: Box::pin(Chunks {
                key: key.0.clone(),
                inner: result.into_stream(),
            }),
        }))
    }

    async fn put_create(&self, key: &ObjectKey, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        self.put(key, PutMode::Create, body).await
    }

    async fn put_match(
        &self,
        key: &ObjectKey,
        expected: &ETag,
        body: Bytes,
    ) -> Result<PutOutcome, EvidenceError> {
        let version = UpdateVersion {
            e_tag: Some(expected.0.clone()),
            version: None,
        };
        self.put(key, PutMode::Update(version), body).await
    }

    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        match self.store.head(&path(key)?).await {
            Ok(meta) => Ok(Some(ObjectMeta {
                key: key.clone(),
                etag: etag(&key.0, meta.e_tag)?,
                size: meta.size,
            })),
            Err(object_store::Error::NotFound { .. }) => Ok(None),
            Err(error) => Err(failure(&key.0, &error)),
        }
    }

    async fn list_page(
        &self,
        prefix: &ObjectKey,
        continuation: Option<&str>,
    ) -> Result<ListPage, EvidenceError> {
        let options = PaginatedListOptions {
            page_token: continuation.map(str::to_owned),
            ..PaginatedListOptions::default()
        };
        let page = self
            .store
            .list_paginated(Some(&prefix.0), options)
            .await
            .map_err(|error| failure(&prefix.0, &error))?;
        let objects = page
            .result
            .objects
            .into_iter()
            .map(|meta| {
                let key = meta.location.to_string();
                Ok(ObjectMeta {
                    etag: etag(&key, meta.e_tag)?,
                    key: ObjectKey(key),
                    size: meta.size,
                })
            })
            .collect::<Result<_, EvidenceError>>()?;
        Ok(ListPage {
            objects,
            continuation: page.page_token,
        })
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        match self.store.delete(&path(key)?).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(failure(&key.0, &error)),
        }
    }
}

impl R2Store {
    async fn put(&self, key: &ObjectKey, mode: PutMode, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        let options = PutOptions {
            mode,
            ..PutOptions::default()
        };
        match self.store.put_opts(&path(key)?, PutPayload::from(body), options).await {
            Ok(result) => Ok(PutOutcome::Written(etag(&key.0, result.e_tag)?)),
            Err(
                object_store::Error::AlreadyExists { .. }
                | object_store::Error::Precondition { .. }
                | object_store::Error::NotModified { .. },
            ) => Ok(PutOutcome::ConditionFailed),
            Err(error) => Err(failure(&key.0, &error)),
        }
    }
}
