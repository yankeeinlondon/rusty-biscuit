//! [`GitHubReportForge`]: the production [`ReportForge`], over GitHub's REST
//! and GraphQL APIs. See the Delivery section of
//! `evidence-client/docs/failure-reports.md`.
//!
//! Two credentials, never interchanged:
//!
//! - the reporting App's installation token creates refs, makes the signed
//!   single-file commits (`createCommitOnBranch` with `expectedHeadOid`),
//!   and opens draft pull requests;
//! - the workflow token makes every read and creates or edits the one
//!   marked issue comment.
//!
//! Every branch name and path is validated and percent-encoded segment by
//! segment before it reaches a URL, every response is read as strict JSON
//! and checked field by field, and every listing is read to its last page
//! or refused. A write reports success only when its response shows the
//! written object.

use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use reqwest::header::HeaderMap;
use reqwest::{Method, StatusCode, Url};
use serde_json::json;

use crate::EvidenceError;
use crate::canonical::{Json, Object, load_strict};
use crate::failure_reports::forge::{BranchFacts, CommentFacts, CommitFacts, FileFacts, ForgeError, PullFacts, PullState, ReportForge};
use crate::git_inputs::ObjectId;

use super::{RESPONSE_LIMIT, encode, next_link};

/// GitHub's limit on an issue comment body.
pub const COMMENT_LIMIT: usize = 65_536;
/// The largest file one signed commit writes.
pub const COMMIT_FILE_LIMIT: usize = 2 * 1024 * 1024;
/// `/pulls/{n}/commits` lists at most this many; a listing that reaches it
/// may be incomplete.
const PULL_COMMITS_LIMIT: usize = 250;
const PAGE_SIZE: &str = "100";
/// More pages than this and a listing is refused as incomplete.
const MAX_PAGES: usize = 30;
const MAIN: &str = "main";

const CREATE_COMMIT: &str = "mutation($input: CreateCommitOnBranchInput!) { createCommitOnBranch(input: $input) { commit { oid } } }";

/// Where the forge connects and with which credentials.
#[derive(Clone)]
pub struct ReportForgeSettings {
    /// The REST root, `GITHUB_API_URL` (`https://api.github.com`, or a GHES
    /// `https://host/api/v3`). GraphQL is derived from it.
    pub api: String,
    /// `owner/name`.
    pub repository: String,
    /// The numeric repository ID: GitHub's pagination links may name the
    /// repository by it.
    pub repository_id: u64,
    pub workflow_token: String,
    /// `None` outside the publish step; every App write is then refused.
    pub app_token: Option<String>,
}

impl std::fmt::Debug for ReportForgeSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReportForgeSettings")
            .field("api", &self.api)
            .field("repository", &self.repository)
            .field("repository_id", &self.repository_id)
            .field("app_token", &self.app_token.as_ref().map(|_| "<set>"))
            .finish_non_exhaustive()
    }
}

/// Transport behavior a test may change.
#[derive(Debug, Clone)]
pub struct ReportForgeOptions {
    /// Allow an `http://` API root (loopback test servers only).
    pub allow_http: bool,
    /// Per request, connect to last byte.
    pub timeout: Duration,
    /// The pause before a read's one retry.
    pub retry_delay: Duration,
}

impl Default for ReportForgeOptions {
    fn default() -> Self {
        Self { allow_http: false, timeout: Duration::from_secs(30), retry_delay: Duration::from_secs(2) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    App,
    Workflow,
}

pub struct GitHubReportForge {
    client: reqwest::Client,
    rest: String,
    graphql: Url,
    repository: String,
    owner: String,
    repository_id: u64,
    workflow_token: String,
    app_token: Option<String>,
    retry_delay: Duration,
}

impl std::fmt::Debug for GitHubReportForge {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("GitHubReportForge").field("rest", &self.rest).field("repository", &self.repository).finish_non_exhaustive()
    }
}

/// The GraphQL endpoint of a REST root: `{root}/graphql`, or `…/api/graphql`
/// for a GHES `…/api/v3` root.
fn graphql_endpoint(rest: &str) -> String {
    match rest.strip_suffix("/api/v3") {
        Some(host) => format!("{host}/api/graphql"),
        None => format!("{rest}/graphql"),
    }
}

impl GitHubReportForge {
    /// # Errors
    ///
    /// `InvalidInput` for a non-https API root (unless allowed), an invalid
    /// repository name, or an empty token.
    pub fn new(settings: ReportForgeSettings, options: &ReportForgeOptions) -> Result<Self, EvidenceError> {
        let invalid = |detail: &str| EvidenceError::InvalidInput(detail.to_owned());
        let rest = settings.api.trim_end_matches('/').to_owned();
        let parsed = Url::parse(&rest).map_err(|_| invalid("GITHUB_API_URL is not a URL"))?;
        let secure = parsed.scheme() == "https" || (options.allow_http && parsed.scheme() == "http");
        if !secure || !parsed.username().is_empty() || parsed.password().is_some() || parsed.query().is_some() || parsed.fragment().is_some() {
            return Err(invalid("GITHUB_API_URL must be an https:// URL without credentials, query, or fragment"));
        }
        let (owner, name) = settings.repository.split_once('/').ok_or_else(|| invalid("GITHUB_REPOSITORY must be owner/name"))?;
        let part = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
        if !part(owner) || !part(name) || matches!(name, "." | "..") {
            return Err(invalid("GITHUB_REPOSITORY must be owner/name"));
        }
        if settings.workflow_token.trim().is_empty() || settings.app_token.as_deref().is_some_and(|token| token.trim().is_empty()) {
            return Err(invalid("a GitHub token is empty"));
        }
        let graphql = Url::parse(&graphql_endpoint(&rest)).map_err(|_| invalid("GITHUB_API_URL has no GraphQL endpoint"))?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(crate::storage::r2::tls_config()?)
            .https_only(!options.allow_http)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(options.timeout)
            .build()
            .map_err(|error| EvidenceError::Unavailable(format!("the GitHub client: {error}")))?;
        Ok(Self {
            client,
            rest,
            graphql,
            repository: settings.repository.clone(),
            owner: owner.to_owned(),
            repository_id: settings.repository_id,
            workflow_token: settings.workflow_token,
            app_token: settings.app_token,
            retry_delay: options.retry_delay,
        })
    }

    fn url(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, ForgeError> {
        let mut url = Url::parse(&format!("{}/repos/{}{path}", self.rest, self.repository))
            .map_err(|_| ForgeError::Unavailable(format!("invalid GitHub endpoint {path}")))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    fn token(&self, token: Token) -> Result<&str, ForgeError> {
        match token {
            Token::Workflow => Ok(&self.workflow_token),
            Token::App => self
                .app_token
                .as_deref()
                .ok_or_else(|| ForgeError::Refused("this write needs the report App's token (OS_FAILURE_REPORTS_APP_TOKEN)".to_owned())),
        }
    }

    /// One request. `Err(sent, detail)`: whether the request may have
    /// reached GitHub.
    async fn send(&self, method: Method, url: Url, token: Token, body: Option<&serde_json::Value>) -> Result<Reply, (bool, String)> {
        let token = self.token(token).map_err(|error| (false, error.to_string()))?;
        let mut request = self
            .client
            .request(method, url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "evidence-client")
            .bearer_auth(token);
        if let Some(body) = body {
            request = request.header("Content-Type", "application/json").body(body.to_string());
        }
        let mut response = request.send().await.map_err(|error| (!error.is_connect(), error.without_url().to_string()))?;
        let status = response.status();
        let headers = response.headers().clone();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| (true, error.without_url().to_string()))? {
            if bytes.len() + chunk.len() > RESPONSE_LIMIT {
                return Err((true, "the response exceeds the JSON size limit".to_owned()));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Reply { status, headers, bytes })
    }

    /// A read with one retry of a transport failure, 5xx, or rate limit.
    /// `None` for a 404 (and `absent`, when GitHub reports absence another
    /// way).
    async fn read(&self, url: Url, absent: &[StatusCode]) -> Result<Option<(Json, HeaderMap)>, ForgeError> {
        let label = format!("GitHub GET {}", url.path());
        let mut last = String::new();
        for attempt in 0..2 {
            if attempt > 0 && !self.retry_delay.is_zero() {
                tokio::time::sleep(self.retry_delay).await;
            }
            let reply = match self.send(Method::GET, url.clone(), Token::Workflow, None).await {
                Ok(reply) => reply,
                Err((_, detail)) => {
                    last = detail;
                    continue;
                }
            };
            let status = reply.status;
            if status == StatusCode::NOT_FOUND || absent.contains(&status) {
                return Ok(None);
            }
            if status.is_success() {
                let value = load_strict(&reply.bytes, RESPONSE_LIMIT)
                    .map_err(|problem| ForgeError::Unavailable(format!("{label}: not strict JSON: {problem}")))?;
                return Ok(Some((value, reply.headers)));
            }
            if reply.rate_limited() || status.is_server_error() {
                last = format!("HTTP {status}");
                continue;
            }
            return Err(match status {
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ForgeError::Refused(format!("{label}: HTTP {status}{}", reply.message())),
                _ => ForgeError::Unavailable(format!("{label}: HTTP {status}{}", reply.message())),
            });
        }
        Err(ForgeError::Unavailable(format!("{label}: {last} (after one retry)")))
    }

    /// Every element of a paged array listing, following only `rel="next"`
    /// links back to the same endpoint and query.
    async fn read_all(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<Json>, ForgeError> {
        let alias = format!("/repositories/{}{path}", self.repository_id);
        let mut items = Vec::new();
        let mut page = String::from("1");
        for _ in 0..MAX_PAGES {
            let mut pairs = query.to_vec();
            pairs.push(("per_page", PAGE_SIZE));
            pairs.push(("page", &page));
            let url = self.url(path, &pairs)?;
            let Some((value, headers)) = self.read(url.clone(), &[]).await? else {
                return Err(ForgeError::Unavailable(format!("GitHub GET {path}: the listing is not found")));
            };
            let batch = value.as_array().ok_or_else(|| ForgeError::Unavailable(format!("GitHub GET {path}: page {page} is not a list")))?;
            items.extend(batch.iter().cloned());
            match next_link(&headers, &url, "page", &alias).map_err(|error| ForgeError::Unavailable(error.to_string()))? {
                Some(next) => page = next,
                None => return Ok(items),
            }
        }
        Err(ForgeError::Unavailable(format!("GitHub GET {path}: more than {MAX_PAGES} pages")))
    }

    /// A write. Its outcome is unknown when the request may have been
    /// received but no complete answer came back, including a 5xx.
    async fn write(&self, method: Method, url: Url, token: Token, body: &serde_json::Value) -> Result<Json, ForgeError> {
        self.token(token)?;
        let label = format!("GitHub {method} {}", url.path());
        let reply = match self.send(method, url, token, Some(body)).await {
            Ok(reply) => reply,
            Err((true, detail)) => return Err(ForgeError::Uncertain(format!("{label}: {detail}"))),
            Err((false, detail)) => return Err(ForgeError::Unavailable(format!("{label}: {detail}"))),
        };
        let status = reply.status;
        if status.is_success() {
            return load_strict(&reply.bytes, RESPONSE_LIMIT)
                .map_err(|problem| ForgeError::Uncertain(format!("{label}: HTTP {status} with a body that is not strict JSON: {problem}")));
        }
        let detail = format!("{label}: HTTP {status}{}", reply.message());
        Err(if reply.rate_limited() {
            ForgeError::Unavailable(detail)
        } else if status.is_server_error() {
            ForgeError::Uncertain(detail)
        } else if status == StatusCode::CONFLICT || (status == StatusCode::UNPROCESSABLE_ENTITY && is_conflict(&reply.message())) {
            ForgeError::Conflict(detail)
        } else {
            ForgeError::Refused(detail)
        })
    }

    async fn commit_files(&self, oid: &ObjectId, first: &Json, headers: &HeaderMap, url: &Url) -> Result<Vec<String>, ForgeError> {
        let path = format!("/commits/{}", oid.0);
        let alias = format!("/repositories/{}{path}", self.repository_id);
        let mut paths = Vec::new();
        let mut page = (first.clone(), headers.clone(), url.clone());
        for _ in 0..MAX_PAGES {
            let (value, headers, url) = page;
            let commit = Fields::root(&value, &path)?;
            for (index, file) in commit.array("files")?.iter().enumerate() {
                let file = Fields::at(file, &path, &format!("/files/{index}"))?;
                paths.push(file.text("filename")?);
                if let Some(previous) = file.optional_text("previous_filename")? {
                    paths.push(previous);
                }
            }
            match next_link(&headers, &url, "page", &alias).map_err(|error| ForgeError::Unavailable(error.to_string()))? {
                None => {
                    paths.sort();
                    paths.dedup();
                    return Ok(paths);
                }
                Some(next) => {
                    let url = self.url(&path, &[("per_page", PAGE_SIZE), ("page", &next)])?;
                    let (value, headers) = self
                        .read(url.clone(), &[])
                        .await?
                        .ok_or_else(|| ForgeError::Unavailable(format!("GitHub GET {path}: a later page is not found")))?;
                    page = (value, headers, url);
                }
            }
        }
        Err(ForgeError::Unavailable(format!("GitHub GET {path}: more than {MAX_PAGES} pages of files")))
    }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Vec<u8>,
}

impl Reply {
    fn rate_limited(&self) -> bool {
        self.status == StatusCode::TOO_MANY_REQUESTS
            || (self.status == StatusCode::FORBIDDEN
                && (self.headers.get("x-ratelimit-remaining").is_some_and(|value| value == "0")
                    || self.headers.contains_key("retry-after")
                    || self.message().to_ascii_lowercase().contains("rate limit")))
    }

    /// `: <GitHub's message>`, bounded and single-line, or empty.
    fn message(&self) -> String {
        let message = load_strict(&self.bytes, RESPONSE_LIMIT)
            .ok()
            .and_then(|value| value.as_object().and_then(|object| object.get("message")).and_then(Json::as_str).map(str::to_owned));
        let Some(message) = message else { return String::new() };
        let mut flat: String = message.chars().map(|character| if character.is_control() { ' ' } else { character }).take(300).collect();
        let errors = load_strict(&self.bytes, RESPONSE_LIMIT).ok().and_then(|value| {
            let errors = value.as_object()?.get("errors")?.as_array()?.to_vec();
            Some(errors.iter().filter_map(|error| error.as_object()?.get("message")?.as_str().map(str::to_owned)).collect::<Vec<_>>())
        });
        for detail in errors.unwrap_or_default().into_iter().take(3) {
            flat.push_str("; ");
            flat.extend(detail.chars().map(|character| if character.is_control() { ' ' } else { character }).take(200));
        }
        format!(": {flat}")
    }
}

/// A 422 whose message says the expected state moved or the object exists.
fn is_conflict(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    ["already exists", "expected head", "not a fast forward", "expected branch to point to", "stale"]
        .iter()
        .any(|phrase| message.contains(phrase))
}

/// Validates a branch name (or, with `prefix`, a branch-name prefix that
/// may end in `/`) and returns it encoded segment by segment.
fn branch_path(branch: &str, prefix: bool) -> Result<String, ForgeError> {
    let refuse = || ForgeError::Refused(format!("{branch:?} is not a branch name this client writes or reads"));
    let name = if prefix { branch.strip_suffix('/').unwrap_or(branch) } else { branch };
    if name.is_empty()
        || name.len() > 255
        || name.ends_with(".lock")
        || name.contains("@{")
        || name.bytes().any(|byte| byte.is_ascii_control() || matches!(byte, b' ' | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\' | b'%'))
    {
        return Err(refuse());
    }
    let mut segments = Vec::new();
    for segment in name.split('/') {
        if segment.is_empty() || segment.starts_with('.') || segment.ends_with('.') {
            return Err(refuse());
        }
        segments.push(encode(segment));
    }
    Ok(segments.join("/"))
}

/// Validates a repository-relative file path and returns it encoded segment
/// by segment.
fn file_path(path: &str) -> Result<String, ForgeError> {
    let refuse = || ForgeError::Refused(format!("{path:?} is not a repository-relative file path"));
    if path.is_empty() || path.len() > 4096 || path.bytes().any(|byte| byte.is_ascii_control() || byte == b'\\') {
        return Err(refuse());
    }
    let mut segments = Vec::new();
    for segment in path.split('/') {
        if matches!(segment, "" | "." | "..") || segment.eq_ignore_ascii_case(".git") {
            return Err(refuse());
        }
        segments.push(encode(segment));
    }
    Ok(segments.join("/"))
}

fn commit_id(oid: &ObjectId) -> Result<&str, ForgeError> {
    if oid.to_raw().is_some() {
        Ok(&oid.0)
    } else {
        Err(ForgeError::Refused(format!("{:?} is not a 40-digit lowercase commit ID", oid.0)))
    }
}

/// A located view of one response object; every problem is `Unavailable`
/// (a write converts it to `Uncertain`: the write may have happened).
struct Fields<'a> {
    object: &'a Object,
    source: &'a str,
    pointer: String,
}

impl<'a> Fields<'a> {
    fn root(value: &'a Json, source: &'a str) -> Result<Self, ForgeError> {
        Self::at(value, source, "")
    }

    fn at(value: &'a Json, source: &'a str, pointer: &str) -> Result<Self, ForgeError> {
        let object = value
            .as_object()
            .ok_or_else(|| ForgeError::Unavailable(format!("GitHub {source}: {} must be an object", if pointer.is_empty() { "the response" } else { pointer })))?;
        Ok(Self { object, source, pointer: pointer.to_owned() })
    }

    fn problem(&self, name: &str, detail: &str) -> ForgeError {
        ForgeError::Unavailable(format!("GitHub {}: {}/{name} {detail}", self.source, self.pointer))
    }

    fn member(&self, name: &str) -> Result<&'a Json, ForgeError> {
        match self.object.get(name) {
            None => Err(self.problem(name, "is absent")),
            Some(value) => Ok(value),
        }
    }

    fn text(&self, name: &str) -> Result<String, ForgeError> {
        self.member(name)?.as_str().map(str::to_owned).ok_or_else(|| self.problem(name, "must be a string"))
    }

    fn optional_text(&self, name: &str) -> Result<Option<String>, ForgeError> {
        match self.object.get(name) {
            None | Some(Json::Null) => Ok(None),
            Some(value) => value.as_str().map(|text| Some(text.to_owned())).ok_or_else(|| self.problem(name, "must be a string or null")),
        }
    }

    fn id(&self, name: &str) -> Result<u64, ForgeError> {
        self.member(name)?.as_u64().filter(|id| *id > 0).ok_or_else(|| self.problem(name, "must be a positive integer"))
    }

    fn boolean(&self, name: &str) -> Result<bool, ForgeError> {
        self.member(name)?.as_bool().ok_or_else(|| self.problem(name, "must be a boolean"))
    }

    fn sha(&self, name: &str) -> Result<ObjectId, ForgeError> {
        let oid = ObjectId(self.text(name)?);
        if oid.to_raw().is_none() {
            return Err(self.problem(name, "must be 40 lowercase hex digits"));
        }
        Ok(oid)
    }

    fn object(&self, name: &str) -> Result<Fields<'a>, ForgeError> {
        Fields::at(self.member(name)?, self.source, &format!("{}/{name}", self.pointer))
    }

    fn optional_object(&self, name: &str) -> Result<Option<Fields<'a>>, ForgeError> {
        match self.object.get(name) {
            None | Some(Json::Null) => Ok(None),
            Some(value) => Fields::at(value, self.source, &format!("{}/{name}", self.pointer)).map(Some),
        }
    }

    fn array(&self, name: &str) -> Result<&'a [Json], ForgeError> {
        self.member(name)?.as_array().ok_or_else(|| self.problem(name, "must be a list"))
    }
}

fn uncertain(error: ForgeError) -> ForgeError {
    match error {
        ForgeError::Unavailable(detail) => ForgeError::Uncertain(format!("the write's response did not show the written object: {detail}")),
        other => other,
    }
}

impl GitHubReportForge {
    fn branch_facts(&self, value: &Json, source: &str, pointer: &str) -> Result<BranchFacts, ForgeError> {
        let reference = Fields::at(value, source, pointer)?;
        let name = reference.text("ref")?;
        let object = reference.object("object")?;
        if object.text("type")? != "commit" {
            return Err(object.problem("type", "must be commit"));
        }
        let branch = name.strip_prefix("refs/heads/").ok_or_else(|| reference.problem("ref", "must be a branch ref"))?;
        Ok(BranchFacts { name: branch.to_owned(), head: object.sha("sha")? })
    }

    fn pull_facts(&self, value: &Json, source: &str, pointer: &str) -> Result<PullFacts, ForgeError> {
        let pull = Fields::at(value, source, pointer)?;
        let head = pull.object("head")?;
        let base = pull.object("base")?;
        let state = match pull.text("state")?.as_str() {
            "open" => PullState::Open,
            "closed" => PullState::Closed,
            _ => return Err(pull.problem("state", "must be open or closed")),
        };
        let head_same_repository = match head.optional_object("repo")? {
            Some(repo) => repo.text("full_name")?.eq_ignore_ascii_case(&self.repository),
            None => false,
        };
        Ok(PullFacts {
            number: pull.id("number")?,
            state,
            merged: pull.optional_text("merged_at")?.is_some(),
            draft: pull.boolean("draft")?,
            author_login: pull.object("user")?.text("login")?,
            head_ref: head.text("ref")?,
            head_same_repository,
            base_ref: base.text("ref")?,
            head_sha: head.sha("sha")?,
            title: pull.text("title")?,
            body: pull.optional_text("body")?.unwrap_or_default(),
        })
    }

    fn comment_facts(value: &Json, source: &str, pointer: &str) -> Result<CommentFacts, ForgeError> {
        let comment = Fields::at(value, source, pointer)?;
        let (author_login, author_id) = match comment.optional_object("user")? {
            Some(user) => (user.text("login")?, Some(user.id("id")?)),
            None => (String::new(), None),
        };
        Ok(CommentFacts { id: comment.id("id")?, author_login, author_id, body: comment.optional_text("body")?.unwrap_or_default() })
    }

    fn decode(fields: &Fields<'_>) -> Result<Vec<u8>, ForgeError> {
        if fields.text("encoding")? != "base64" {
            return Err(fields.problem("encoding", "must be base64"));
        }
        let content: String = fields.text("content")?.chars().filter(|character| !character.is_ascii_whitespace()).collect();
        let bytes = base64::engine::general_purpose::STANDARD.decode(content).map_err(|_| fields.problem("content", "is not base64"))?;
        if fields.member("size")?.as_u64() != Some(bytes.len() as u64) {
            return Err(fields.problem("size", "does not match the decoded content"));
        }
        Ok(bytes)
    }
}

#[async_trait]
impl ReportForge for GitHubReportForge {
    async fn main_head(&self) -> Result<ObjectId, ForgeError> {
        self.branch_head(MAIN).await?.ok_or_else(|| ForgeError::Unavailable("main does not exist".to_owned()))
    }

    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, ForgeError> {
        let path = format!("/git/ref/heads/{}", branch_path(branch, false)?);
        let Some((value, _)) = self.read(self.url(&path, &[])?, &[]).await? else {
            return Ok(None);
        };
        let found = self.branch_facts(&value, &path, "")?;
        if found.name != branch {
            return Err(ForgeError::Unavailable(format!("GitHub GET {path}: returned refs/heads/{}", found.name)));
        }
        Ok(Some(found.head))
    }

    async fn branches(&self, prefix: &str) -> Result<Vec<BranchFacts>, ForgeError> {
        let path = format!("/git/matching-refs/heads/{}", branch_path(prefix, true)?);
        let mut found = Vec::new();
        for (index, item) in self.read_all(&path, &[]).await?.iter().enumerate() {
            let branch = self.branch_facts(item, &path, &format!("/{index}"))?;
            if branch.name.starts_with(prefix) {
                found.push(branch);
            } else if !branch.name.starts_with(prefix.trim_end_matches('/')) {
                return Err(ForgeError::Unavailable(format!("GitHub GET {path}: listed refs/heads/{} outside the prefix", branch.name)));
            }
        }
        Ok(found)
    }

    async fn commit(&self, oid: &ObjectId) -> Result<Option<CommitFacts>, ForgeError> {
        let path = format!("/commits/{}", commit_id(oid)?);
        let url = self.url(&path, &[("per_page", PAGE_SIZE), ("page", "1")])?;
        let Some((value, headers)) = self.read(url.clone(), &[StatusCode::UNPROCESSABLE_ENTITY]).await? else {
            return Ok(None);
        };
        let commit = Fields::root(&value, &path)?;
        if commit.sha("sha")? != *oid {
            return Err(commit.problem("sha", "names another commit"));
        }
        let details = commit.object("commit")?;
        let mut parents = Vec::new();
        for (index, parent) in commit.array("parents")?.iter().enumerate() {
            parents.push(Fields::at(parent, &path, &format!("/parents/{index}"))?.sha("sha")?);
        }
        Ok(Some(CommitFacts {
            oid: oid.clone(),
            parents,
            author_login: commit.optional_object("author")?.map(|author| author.text("login")).transpose()?,
            verified: details.object("verification")?.boolean("verified")?,
            changed_paths: self.commit_files(oid, &value, &headers, &url).await?,
            message: details.text("message")?,
        }))
    }

    async fn file_at(&self, commit: &ObjectId, path: &str) -> Result<Option<FileFacts>, ForgeError> {
        let endpoint = format!("/contents/{}", file_path(path)?);
        let Some((value, _)) = self.read(self.url(&endpoint, &[("ref", commit_id(commit)?)])?, &[]).await? else {
            return Ok(None);
        };
        if value.as_array().is_some() {
            return Err(ForgeError::Unavailable(format!("GitHub GET {endpoint}: {path} is a directory")));
        }
        let file = Fields::root(&value, &endpoint)?;
        if file.text("type")? != "file" || file.text("path")? != path {
            return Err(file.problem("type", "must be the requested file"));
        }
        let blob = file.sha("sha")?;
        let bytes = if file.text("encoding")? == "none" {
            // GitHub omits the content of a file over 1 MB; its blob holds it.
            let endpoint = format!("/git/blobs/{}", blob.0);
            let (value, _) = self
                .read(self.url(&endpoint, &[])?, &[])
                .await?
                .ok_or_else(|| ForgeError::Unavailable(format!("GitHub GET {endpoint}: the blob is not found")))?;
            Self::decode(&Fields::root(&value, &endpoint)?)?
        } else {
            Self::decode(&file)?
        };
        Ok(Some(FileFacts { blob, bytes }))
    }

    async fn create_ref(&self, branch: &str, at: &ObjectId) -> Result<(), ForgeError> {
        branch_path(branch, false)?;
        let body = json!({"ref": format!("refs/heads/{branch}"), "sha": commit_id(at)?});
        let value = self.write(Method::POST, self.url("/git/refs", &[])?, Token::App, &body).await?;
        let created = self.branch_facts(&value, "POST /git/refs", "").map_err(uncertain)?;
        if created.name != branch || created.head != *at {
            return Err(ForgeError::Uncertain(format!("GitHub created refs/heads/{} at {}, not the requested ref", created.name, created.head.0)));
        }
        Ok(())
    }

    async fn commit_on_branch(
        &self,
        branch: &str,
        expected_head: &ObjectId,
        path: &str,
        contents: &[u8],
        message: &str,
    ) -> Result<ObjectId, ForgeError> {
        branch_path(branch, false)?;
        file_path(path)?;
        if contents.len() > COMMIT_FILE_LIMIT {
            return Err(ForgeError::Refused(format!("{path} is {} bytes, more than {COMMIT_FILE_LIMIT}", contents.len())));
        }
        let (headline, body) = message.split_once('\n').unwrap_or((message, ""));
        if headline.trim().is_empty() || message.len() > COMMENT_LIMIT {
            return Err(ForgeError::Refused("a commit message needs a headline and at most 65536 bytes".to_owned()));
        }
        let variables = json!({"input": {
            "branch": {"repositoryNameWithOwner": self.repository, "branchName": branch},
            "expectedHeadOid": commit_id(expected_head)?,
            "message": {"headline": headline, "body": body.trim_start_matches('\n')},
            "fileChanges": {"additions": [{"path": path, "contents": base64::engine::general_purpose::STANDARD.encode(contents)}]},
        }});
        let request = json!({"query": CREATE_COMMIT, "variables": variables});
        let value = self.write(Method::POST, self.graphql.clone(), Token::App, &request).await?;
        let response = Fields::root(&value, "GraphQL createCommitOnBranch").map_err(uncertain)?;
        let written = match response.optional_object("data").map_err(uncertain)? {
            Some(data) => match data.optional_object("createCommitOnBranch").map_err(uncertain)? {
                Some(created) => match created.optional_object("commit").map_err(uncertain)? {
                    Some(commit) => Some(commit.sha("oid").map_err(uncertain)?),
                    None => None,
                },
                None => None,
            },
            None => None,
        };
        let errors = match response.object.get("errors") {
            None | Some(Json::Null) => Vec::new(),
            Some(errors) => errors.as_array().map(<[Json]>::to_vec).unwrap_or_default(),
        };
        match (written, errors.is_empty()) {
            (Some(oid), true) => Ok(oid),
            (Some(oid), false) => Err(ForgeError::Uncertain(format!("GraphQL returned commit {} together with errors", oid.0))),
            (None, true) => Err(ForgeError::Uncertain("GraphQL returned neither a commit nor an error".to_owned())),
            (None, false) => Err(graphql_error(&errors)),
        }
    }

    async fn pull_requests_for_head(&self, head_branch: &str) -> Result<Vec<PullFacts>, ForgeError> {
        branch_path(head_branch, false)?;
        let head = format!("{}:{head_branch}", self.owner);
        let mut pulls = Vec::new();
        for (index, item) in self.read_all("/pulls", &[("head", &head), ("state", "all")]).await?.iter().enumerate() {
            let pull = self.pull_facts(item, "/pulls", &format!("/{index}"))?;
            if pull.head_ref != head_branch {
                return Err(ForgeError::Unavailable(format!("GitHub GET /pulls: #{} has head {:?}, not {head_branch:?}", pull.number, pull.head_ref)));
            }
            if pull.head_same_repository {
                pulls.push(pull);
            }
        }
        Ok(pulls)
    }

    async fn pull_requests_into(&self, base: &str) -> Result<Vec<PullFacts>, ForgeError> {
        branch_path(base, false)?;
        let mut pulls = Vec::new();
        for (index, item) in self.read_all("/pulls", &[("base", base), ("state", "all")]).await?.iter().enumerate() {
            let pull = self.pull_facts(item, "/pulls", &format!("/{index}"))?;
            if pull.base_ref != base {
                return Err(ForgeError::Unavailable(format!("GitHub GET /pulls: #{} has base {:?}, not {base:?}", pull.number, pull.base_ref)));
            }
            if pull.head_same_repository {
                pulls.push(pull);
            }
        }
        Ok(pulls)
    }

    async fn pull_request(&self, number: u64) -> Result<Option<PullFacts>, ForgeError> {
        let path = format!("/pulls/{number}");
        let Some((value, _)) = self.read(self.url(&path, &[])?, &[]).await? else {
            return Ok(None);
        };
        let pull = self.pull_facts(&value, &path, "")?;
        if pull.number != number {
            return Err(ForgeError::Unavailable(format!("GitHub GET {path}: returned #{}", pull.number)));
        }
        Ok(Some(pull))
    }

    async fn create_draft(&self, head: &str, base: &str, title: &str, body: &str) -> Result<u64, ForgeError> {
        branch_path(head, false)?;
        branch_path(base, false)?;
        if title.trim().is_empty() || title.len() > 256 || body.len() > COMMENT_LIMIT {
            return Err(ForgeError::Refused("a draft needs a title of at most 256 bytes and a body of at most 65536".to_owned()));
        }
        let request = json!({"title": title, "head": head, "base": base, "body": body, "draft": true});
        let value = self.write(Method::POST, self.url("/pulls", &[])?, Token::App, &request).await?;
        let pull = self.pull_facts(&value, "POST /pulls", "").map_err(uncertain)?;
        if pull.head_ref != head || pull.base_ref != base || !pull.draft || !pull.head_same_repository {
            return Err(ForgeError::Uncertain(format!("GitHub opened #{}, which is not the requested draft", pull.number)));
        }
        Ok(pull.number)
    }

    async fn comments(&self, pull_request: u64) -> Result<Vec<CommentFacts>, ForgeError> {
        let path = format!("/issues/{pull_request}/comments");
        let items = self.read_all(&path, &[]).await?;
        items.iter().enumerate().map(|(index, item)| Self::comment_facts(item, &path, &format!("/{index}"))).collect()
    }

    async fn create_comment(&self, pull_request: u64, body: &str) -> Result<u64, ForgeError> {
        if body.len() > COMMENT_LIMIT {
            return Err(ForgeError::Refused(format!("the comment is {} bytes, more than GitHub's {COMMENT_LIMIT}", body.len())));
        }
        let path = format!("/issues/{pull_request}/comments");
        let value = self.write(Method::POST, self.url(&path, &[])?, Token::Workflow, &json!({"body": body})).await?;
        let comment = Self::comment_facts(&value, &path, "").map_err(uncertain)?;
        if comment.body != body {
            return Err(ForgeError::Uncertain(format!("comment {} does not hold the posted body", comment.id)));
        }
        Ok(comment.id)
    }

    async fn update_comment(&self, id: u64, body: &str) -> Result<(), ForgeError> {
        if body.len() > COMMENT_LIMIT {
            return Err(ForgeError::Refused(format!("the comment is {} bytes, more than GitHub's {COMMENT_LIMIT}", body.len())));
        }
        let path = format!("/issues/comments/{id}");
        let value = self.write(Method::PATCH, self.url(&path, &[])?, Token::Workflow, &json!({"body": body})).await?;
        let comment = Self::comment_facts(&value, &path, "").map_err(uncertain)?;
        if comment.id != id || comment.body != body {
            return Err(ForgeError::Uncertain(format!("comment {id} does not hold the written body")));
        }
        Ok(())
    }

    async fn pull_commits(&self, pull_request: u64) -> Result<Vec<CommitFacts>, ForgeError> {
        let path = format!("/pulls/{pull_request}/commits");
        let items = self.read_all(&path, &[]).await?;
        if items.len() >= PULL_COMMITS_LIMIT {
            return Err(ForgeError::Unavailable(format!("#{pull_request} has {PULL_COMMITS_LIMIT} or more commits, more than GitHub lists")));
        }
        let mut commits = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let oid = Fields::at(item, &path, &format!("/{index}"))?.sha("sha")?;
            let facts = self
                .commit(&oid)
                .await?
                .ok_or_else(|| ForgeError::Unavailable(format!("GitHub GET {path}: commit {} is listed but not readable", oid.0)))?;
            commits.push(facts);
        }
        Ok(commits)
    }
}

/// The error a GraphQL mutation's `errors` describe. GraphQL does not apply
/// a mutation it answers with an error, so none is `Uncertain`.
fn graphql_error(errors: &[Json]) -> ForgeError {
    let described: Vec<(String, String)> = errors
        .iter()
        .take(5)
        .map(|error| {
            let field = |name: &str| error.as_object().and_then(|object| object.get(name)).and_then(Json::as_str).unwrap_or_default().to_owned();
            (field("type"), field("message").chars().map(|character| if character.is_control() { ' ' } else { character }).take(300).collect())
        })
        .collect();
    let detail = described.iter().map(|(kind, message)| format!("{kind} {message}").trim().to_owned()).collect::<Vec<_>>().join("; ");
    let conflict = described.iter().any(|(kind, message)| matches!(kind.as_str(), "STALE_DATA" | "NOT_FOUND") || is_conflict(message));
    if conflict {
        ForgeError::Conflict(format!("GraphQL createCommitOnBranch: {detail}"))
    } else {
        ForgeError::Refused(format!("GraphQL createCommitOnBranch: {detail}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graphql_endpoint_follows_the_rest_root() {
        assert_eq!(graphql_endpoint("https://api.github.com"), "https://api.github.com/graphql");
        assert_eq!(graphql_endpoint("https://ghe.example/api/v3"), "https://ghe.example/api/graphql");
    }

    #[test]
    fn branch_names_are_validated_and_encoded_per_segment() {
        assert_eq!(branch_path("ci/os-failures/wsl2/2026-11-23-2", false).expect("valid"), "ci/os-failures/wsl2/2026-11-23-2");
        assert_eq!(branch_path("ci/os-failures/windows/", true).expect("a prefix"), "ci/os-failures/windows");
        for bad in ["", "a/../b", "a//b", "/a", "a/", ".hidden", "a.lock", "a b", "a\nb", "a@{1}", "a%2Fb", "a\\b"] {
            assert!(matches!(branch_path(bad, false), Err(ForgeError::Refused(_))), "{bad:?}");
        }
    }

    #[test]
    fn file_paths_are_relative_and_inside_the_tree() {
        assert_eq!(file_path("fixes/2026-11-23-windows-failures/spec.md").expect("valid"), "fixes/2026-11-23-windows-failures/spec.md");
        assert_eq!(file_path("a b.json").expect("valid"), "a%20b.json");
        for bad in ["", "/etc/passwd", "../x", "a/./b", "a//b", ".git/config", "a\\b", "a\u{7}"] {
            assert!(matches!(file_path(bad), Err(ForgeError::Refused(_))), "{bad:?}");
        }
    }
}
