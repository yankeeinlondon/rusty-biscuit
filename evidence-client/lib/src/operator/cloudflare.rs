//! The Cloudflare API client the operator commands share: management
//! credentials, the v4 response envelope, GraphQL analytics, retries, and
//! the located validation of every response member they read.
//!
//! Nothing here reads the process environment: callers pass a lookup, as
//! `crate::config` does. No error, `Debug` output, or report carries the
//! API token or the account ID; request paths are reported with the
//! account ID written as `{account}`.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::canonical::{Json, Object, canonical, load_strict};
use crate::error::EvidenceError;
use crate::storage::r2::{R2Options, RetryPolicy, Sleeper, tls_config};

/// The production API.
pub const DEFAULT_API_BASE: &str = "https://api.cloudflare.com/client/v4";
/// The management API token's variable.
pub const TOKEN_VARIABLE: &str = "CLOUDFLARE_API_TOKEN";
/// The account ID's variable.
pub const ACCOUNT_VARIABLE: &str = "CLOUDFLARE_ACCOUNT_ID";
/// Overrides [`DEFAULT_API_BASE`]: any `https://` URL, or plain `http://`
/// to a loopback address only (a local fake), so a token never crosses a
/// network in the clear. Wrangler reads the same name.
pub const API_BASE_VARIABLE: &str = "CLOUDFLARE_API_BASE_URL";

/// The largest response body read.
const RESPONSE_LIMIT: usize = 8 * 1024 * 1024;

/// The API token and account ID a management request runs as. `Debug`
/// redacts both.
#[derive(Clone, PartialEq, Eq)]
pub struct Management {
    account_id: String,
    token: String,
}

impl fmt::Debug for Management {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Management")
            .field("account_id", &"<redacted>")
            .field("token", &"<redacted>")
            .finish()
    }
}

impl Management {
    /// The credentials [`TOKEN_VARIABLE`] and [`ACCOUNT_VARIABLE`] name.
    ///
    /// # Errors
    ///
    /// `InvalidInput`, naming the variable and never its value, when either
    /// is unset or empty, the account ID is not 32 lowercase hex digits, or
    /// the token is not printable ASCII without spaces.
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> Result<Self, EvidenceError> {
        let read = |name: &str| {
            env(name).filter(|value| !value.is_empty()).ok_or_else(|| {
                EvidenceError::InvalidInput(format!(
                    "{name} is unset; operator commands read the Cloudflare account ID and API token from \
                     {ACCOUNT_VARIABLE} and {TOKEN_VARIABLE}, never from arguments"
                ))
            })
        };
        let account_id = read(ACCOUNT_VARIABLE)?;
        let token = read(TOKEN_VARIABLE)?;
        if account_id.len() != 32 || !account_id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(EvidenceError::InvalidInput(format!(
                "{ACCOUNT_VARIABLE} must be a Cloudflare account ID (32 lowercase hex digits)"
            )));
        }
        if !token.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) {
            return Err(EvidenceError::InvalidInput(format!(
                "{TOKEN_VARIABLE} must be printable ASCII without spaces"
            )));
        }
        Ok(Self { account_id, token })
    }

    /// `https://<account>.r2.cloudflarestorage.com`, the bucket's S3
    /// endpoint. Secret files only; never print it.
    pub(crate) fn s3_endpoint(&self) -> String {
        format!("https://{}.r2.cloudflarestorage.com", self.account_id)
    }

    pub(crate) fn account_id(&self) -> &str {
        &self.account_id
    }
}

/// The API base [`API_BASE_VARIABLE`] names, else [`DEFAULT_API_BASE`].
///
/// # Errors
///
/// `InvalidInput` for anything but `https://` or loopback `http://`.
pub fn api_base(env: impl Fn(&str) -> Option<String>) -> Result<String, EvidenceError> {
    let base = env(API_BASE_VARIABLE).filter(|value| !value.is_empty()).unwrap_or_else(|| DEFAULT_API_BASE.to_owned());
    check_base(&base)?;
    Ok(base.trim_end_matches('/').to_owned())
}

fn check_base(base: &str) -> Result<(), EvidenceError> {
    if base.starts_with("https://") || loopback(base) {
        Ok(())
    } else {
        Err(EvidenceError::InvalidInput(format!(
            "{API_BASE_VARIABLE} must be an https:// URL, or http:// to a loopback address"
        )))
    }
}

fn loopback(base: &str) -> bool {
    let Some(rest) = base.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    let name = if host.starts_with('[') {
        host.split_once(']').map_or(host, |(name, _)| name).trim_start_matches('[')
    } else {
        host.split(':').next().unwrap_or_default()
    };
    matches!(name, "127.0.0.1" | "localhost" | "::1")
}

/// Construction options beyond the credentials. [`Default`] is production.
#[derive(Clone)]
pub struct ApiOptions {
    /// Without a trailing `/`; see [`api_base`].
    pub base: String,
    /// Applied to reads only: a write is sent once (see [`Cloudflare`]).
    pub retry: RetryPolicy,
    pub sleep: Sleeper,
}

impl Default for ApiOptions {
    fn default() -> Self {
        let storage = R2Options::default();
        Self { base: DEFAULT_API_BASE.to_owned(), retry: storage.retry, sleep: storage.sleep }
    }
}

impl fmt::Debug for ApiOptions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("ApiOptions").field("base", &self.base).field("retry", &self.retry).finish_non_exhaustive()
    }
}

/// The Cloudflare API for one account.
///
/// Reads (`GET`, and the analytics query, which only reads) are retried on
/// transport errors, 429, and 5xx under the injected policy and delay.
/// Writes are sent exactly once: a create whose answer was lost may have
/// happened, and resending it could create a second token whose secret
/// nobody holds, so a failed write is reported and the next inspection
/// shows what exists.
pub struct Cloudflare {
    http: reqwest::Client,
    base: String,
    credentials: Management,
    retry: RetryPolicy,
    sleep: Sleeper,
    writes: AtomicU64,
}

impl fmt::Debug for Cloudflare {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Cloudflare").field("base", &self.base).finish_non_exhaustive()
    }
}

/// Method of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

impl Cloudflare {
    /// # Errors
    ///
    /// `InvalidInput` for a base [`api_base`] refuses; `Unavailable` when
    /// the HTTP client cannot be built.
    pub fn new(credentials: Management, options: ApiOptions) -> Result<Self, EvidenceError> {
        check_base(&options.base)?;
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls_config()?)
            .https_only(!loopback(&options.base))
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(options.retry.timeout)
            .read_timeout(options.retry.timeout)
            .build()
            .map_err(|error| EvidenceError::Unavailable(format!("the Cloudflare client: {}", error.without_url())))?;
        Ok(Self {
            http,
            base: options.base.trim_end_matches('/').to_owned(),
            credentials,
            retry: options.retry,
            sleep: options.sleep,
            writes: AtomicU64::new(0),
        })
    }

    /// Writes sent so far, excluding the analytics query.
    pub fn writes(&self) -> u64 {
        self.writes.load(Ordering::Relaxed)
    }

    pub(crate) fn credentials(&self) -> &Management {
        &self.credentials
    }

    /// `text` with the token and account ID replaced; every message this
    /// client builds from a foreign answer passes through it.
    pub(crate) fn redact(&self, text: &str) -> String {
        text.replace(&self.credentials.token, "<redacted>").replace(&self.credentials.account_id, "{account}")
    }

    /// Sends one request to `template` (a path below the base in which
    /// `{account}` stands for the account ID) and returns the status and
    /// body. Reads are retried; see [`Cloudflare`].
    async fn send(&self, method: Method, template: &str, body: Option<&Json>, read: bool) -> Result<(u16, Vec<u8>), EvidenceError> {
        let source = format!("{} {template}", method.as_str());
        let url = format!("{}{}", self.base, template.replace("{account}", &self.credentials.account_id));
        let payload = body.map(canonical);
        if !read {
            self.writes.fetch_add(1, Ordering::Relaxed);
        }
        let mut failures = 0;
        loop {
            let mut request = match method {
                Method::Get => self.http.get(&url),
                Method::Post => self.http.post(&url),
                Method::Put => self.http.put(&url),
                Method::Delete => self.http.delete(&url),
            }
            .bearer_auth(&self.credentials.token)
            .header("Accept", "application/json")
            .header("User-Agent", "evidence-client");
            if let Some(payload) = &payload {
                request = request.header("Content-Type", "application/json").body(payload.clone());
            }
            let outcome = match request.send().await {
                Ok(response) => {
                    let status = response.status().as_u16();
                    match response.bytes().await {
                        Ok(bytes) if status != 429 && status < 500 => return Ok((status, bytes.to_vec())),
                        Ok(_) => format!("HTTP {status}"),
                        Err(error) => error.without_url().to_string(),
                    }
                }
                Err(error) => error.without_url().to_string(),
            };
            failures += 1;
            if !read || failures >= self.retry.attempts {
                return Err(EvidenceError::Unavailable(self.redact(&format!(
                    "Cloudflare {source}: {outcome} after {failures} attempt{}",
                    if failures == 1 { "" } else { "s" }
                ))));
            }
            let doubling = self.retry.base.saturating_mul(1 << (failures - 1).min(20));
            (self.sleep)(doubling.min(self.retry.cap)).await;
        }
    }

    /// The `result` member of a v4 envelope, or `None` for a 404 when
    /// `absent_ok`.
    ///
    /// # Errors
    ///
    /// `Unauthorized` for 401/403; `Unavailable` for another failure status,
    /// `success: false`, or exhausted retries; `Malformed`, located, for a
    /// body that is not strict JSON or not an envelope.
    pub(crate) async fn v4(
        &self,
        method: Method,
        template: &str,
        body: Option<&Json>,
        absent_ok: bool,
    ) -> Result<Option<Json>, EvidenceError> {
        let source = format!("{} {template}", method.as_str());
        let Some(root) = self.envelope(method, template, body, absent_ok).await? else {
            return Ok(None);
        };
        Ok(Some(At::new(self, &source).field(&root, "", "result")?.clone()))
    }

    /// The whole v4 envelope of a successful answer, for a reader that
    /// needs more than `result` (a page's `result_info`).
    ///
    /// # Errors
    ///
    /// As [`Self::v4`].
    pub(crate) async fn envelope(
        &self,
        method: Method,
        template: &str,
        body: Option<&Json>,
        absent_ok: bool,
    ) -> Result<Option<Object>, EvidenceError> {
        let source = format!("{} {template}", method.as_str());
        let (status, bytes) = self.send(method, template, body, method == Method::Get).await?;
        if status == 401 || status == 403 {
            return Err(EvidenceError::Unauthorized(format!(
                "Cloudflare {source}: HTTP {status}; check the API token's permissions"
            )));
        }
        if status == 404 && absent_ok {
            return Ok(None);
        }
        if !(200..300).contains(&status) {
            return Err(EvidenceError::Unavailable(self.redact(&format!(
                "Cloudflare {source}: HTTP {status}{}",
                error_codes(&bytes)
            ))));
        }
        let value = self.parse(&source, &bytes)?;
        let at = At::new(self, &source);
        let root = at.root(&value)?;
        if !at.flag(root, "", "success")? {
            return Err(EvidenceError::Unavailable(self.redact(&format!(
                "Cloudflare {source}: the API answered success: false{}",
                error_codes(&bytes)
            ))));
        }
        Ok(Some(root.clone()))
    }

    /// The `data` member of a GraphQL analytics answer.
    ///
    /// # Errors
    ///
    /// As [`Self::v4`]; a non-empty `errors` list is `Unavailable`.
    pub(crate) async fn graphql(&self, query: &str, variables: Object) -> Result<Json, EvidenceError> {
        let template = "/graphql";
        let source = format!("POST {template}");
        let mut body = Object::new();
        body.insert("query", query).insert("variables", Json::Object(variables));
        let (status, bytes) = self.send(Method::Post, template, Some(&Json::Object(body)), true).await?;
        if status == 401 || status == 403 {
            return Err(EvidenceError::Unauthorized(format!(
                "Cloudflare {source}: HTTP {status}; check the metrics token's Account Analytics Read permission"
            )));
        }
        if !(200..300).contains(&status) {
            return Err(EvidenceError::Unavailable(format!("Cloudflare {source}: HTTP {status}")));
        }
        let value = self.parse(&source, &bytes)?;
        let at = At::new(self, &source);
        let root = at.root(&value)?;
        // A successful answer spells "no errors" as `null`, `[]`, or by
        // omitting the member, so only a non-empty list is a failure.
        match root.get("errors") {
            None | Some(Json::Null) => {}
            Some(Json::Array(errors)) if errors.is_empty() => {}
            Some(Json::Array(errors)) => {
                let messages: Vec<String> = errors
                    .iter()
                    .filter_map(|error| error.as_object()?.get("message")?.as_str().map(str::to_owned))
                    .take(3)
                    .collect();
                return Err(EvidenceError::Unavailable(self.redact(&format!(
                    "Cloudflare {source}: the analytics query failed: {}",
                    if messages.is_empty() { "(no message)".to_owned() } else { messages.join("; ") }
                ))));
            }
            Some(_) => return Err(at.shape("/errors", "must be a list")),
        }
        Ok(at.field(root, "", "data")?.clone())
    }

    fn parse(&self, source: &str, bytes: &[u8]) -> Result<Json, EvidenceError> {
        load_strict(bytes, RESPONSE_LIMIT).map_err(|problem| EvidenceError::Malformed {
            key: format!("Cloudflare {source}"),
            reason: self.redact(&format!("the body is not strict JSON ({}): {problem}", problem.code)),
        })
    }
}

/// ` (Cloudflare error codes: 10006, 10013)` from an error envelope, or
/// nothing. Codes only: they name the failure without echoing input.
fn error_codes(bytes: &[u8]) -> String {
    let Ok(value) = load_strict(bytes, RESPONSE_LIMIT) else {
        return String::new();
    };
    let codes: Vec<String> = value
        .as_object()
        .and_then(|root| root.get("errors"))
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|error| error.as_object()?.get("code")?.as_u64().map(|code| code.to_string()))
        .collect();
    if codes.is_empty() { String::new() } else { format!(" (Cloudflare error codes: {})", codes.join(", ")) }
}

/// Located reads of one response's members. Members a reader does not
/// name are ignored (the API adds fields); every member it names is
/// required, `null` is never absence, and a wrong type or an empty string
/// is a `Malformed` error naming the request and the RFC 6901 pointer.
pub(crate) struct At<'a> {
    client: &'a Cloudflare,
    source: &'a str,
}

impl<'a> At<'a> {
    pub(crate) fn new(client: &'a Cloudflare, source: &'a str) -> Self {
        Self { client, source }
    }

    pub(crate) fn shape(&self, pointer: &str, detail: &str) -> EvidenceError {
        let pointer = if pointer.is_empty() { "the document" } else { pointer };
        EvidenceError::Malformed {
            key: format!("Cloudflare {}", self.source),
            reason: self.client.redact(&format!("{pointer} {detail}")),
        }
    }

    pub(crate) fn root<'v>(&self, value: &'v Json) -> Result<&'v Object, EvidenceError> {
        value.as_object().ok_or_else(|| self.shape("", "must be an object"))
    }

    pub(crate) fn field<'v>(&self, object: &'v Object, pointer: &str, name: &str) -> Result<&'v Json, EvidenceError> {
        let at = format!("{pointer}/{name}");
        match object.get(name) {
            None => Err(self.shape(&at, "is absent")),
            Some(Json::Null) => Err(self.shape(&at, "is null")),
            Some(value) => Ok(value),
        }
    }

    pub(crate) fn object<'v>(&self, object: &'v Object, pointer: &str, name: &str) -> Result<&'v Object, EvidenceError> {
        self.field(object, pointer, name)?
            .as_object()
            .ok_or_else(|| self.shape(&format!("{pointer}/{name}"), "must be an object"))
    }

    pub(crate) fn list<'v>(&self, object: &'v Object, pointer: &str, name: &str) -> Result<&'v [Json], EvidenceError> {
        self.field(object, pointer, name)?
            .as_array()
            .ok_or_else(|| self.shape(&format!("{pointer}/{name}"), "must be a list"))
    }

    /// A non-empty string.
    pub(crate) fn text(&self, object: &Object, pointer: &str, name: &str) -> Result<String, EvidenceError> {
        match self.field(object, pointer, name)?.as_str() {
            Some(text) if !text.is_empty() => Ok(text.to_owned()),
            Some(_) => Err(self.shape(&format!("{pointer}/{name}"), "is empty")),
            None => Err(self.shape(&format!("{pointer}/{name}"), "must be a string")),
        }
    }

    /// A string that may be empty (a lifecycle prefix, an account-level
    /// operation's bucket name).
    pub(crate) fn string(&self, object: &Object, pointer: &str, name: &str) -> Result<String, EvidenceError> {
        self.field(object, pointer, name)?
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| self.shape(&format!("{pointer}/{name}"), "must be a string"))
    }

    pub(crate) fn flag(&self, object: &Object, pointer: &str, name: &str) -> Result<bool, EvidenceError> {
        self.field(object, pointer, name)?
            .as_bool()
            .ok_or_else(|| self.shape(&format!("{pointer}/{name}"), "must be a boolean"))
    }

    /// A non-negative integer token (never a float, string, or boolean).
    pub(crate) fn count(&self, object: &Object, pointer: &str, name: &str) -> Result<u64, EvidenceError> {
        self.field(object, pointer, name)?
            .as_u64()
            .ok_or_else(|| self.shape(&format!("{pointer}/{name}"), "must be a non-negative integer"))
    }

    /// Each element of a list as an object.
    pub(crate) fn elements<'v>(&self, items: &'v [Json], pointer: &str) -> Result<Vec<(String, &'v Object)>, EvidenceError> {
        items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let at = format!("{pointer}/{index}");
                item.as_object().map(|object| (at.clone(), object)).ok_or_else(|| self.shape(&at, "must be an object"))
            })
            .collect()
    }
}
