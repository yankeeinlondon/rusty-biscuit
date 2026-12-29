//! The GitHub REST facts the library's `Forge` seam reads: a pull request,
//! the pull requests merged into main (every page), main's tip, a tag's
//! peeled commit, and a tag's Release (drafts included).
//!
//! Mirrors `scripts/ci/release_path.py::GitHubForge`: the by-tag Release
//! endpoint omits drafts, so a miss there is confirmed against the paged
//! Release list before a Release is reported absent.

use std::collections::BTreeSet;
use crate::inbox;
use crate::GitObjects;
use crate::provenance::{DiscoveryBudget, ProvenanceOutcome, verify_submission};
use crate::qualification::{InboxReader, InboxRefVersion, InboxRound, InboxSnapshot, SourceOutage, VerifiedInbox};
use std::process::{Command, Stdio};
use std::time::Duration;

use async_trait::async_trait;
use crate::canonical::{Json, load_strict};
use crate::git_inputs::ObjectId;
use crate::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use crate::release::comparison::{AssociatedPull, PullAuthor, ReleaseForge, ReleasePull};
use crate::provenance::{
    Activity, ActivityKind, ActivityPage, Actor, InboxForge, InboxRef, InboxRefPage,
    Permission, RuleFact, inbox_content_id,
};
use crate::{EvidenceError, Forge, RepositoryContext};
use reqwest::Url;
use serde_json::Value;

mod inbox_objects;
pub mod report_forge;

pub use report_forge::{GitHubReportForge, ReportForgeOptions, ReportForgeSettings};

const RESPONSE_LIMIT: usize = 8 * 1024 * 1024;

/// Reads only the requested endpoint. Pagination tokens are extracted from
/// Link headers, then applied to a fresh request at the original endpoint.
pub(crate) async fn repository_json(
    client: &reqwest::Client,
    url: Url,
    token: Option<&str>,
    continuation: Option<(&str, &str)>,
) -> Result<Option<(Json, Option<String>)>, EvidenceError> {
    let path = url.path().to_owned();
    let unavailable = |detail: String| EvidenceError::Unavailable(format!("GitHub GET {path}: {detail}"));
    let mut request = client.get(url.clone())
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "evidence-client");
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.map_err(|error| unavailable(error.without_url().to_string()))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(unavailable(format!("HTTP {}", response.status())));
    }
    let next = match continuation {
        Some((key, repository_alias)) => next_link(response.headers(), &url, key, repository_alias)?,
        None => None,
    };
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| unavailable(error.without_url().to_string()))? {
        if bytes.len() + chunk.len() > RESPONSE_LIMIT {
            return Err(unavailable("response exceeds the JSON size limit".to_owned()));
        }
        bytes.extend_from_slice(&chunk);
    }
    let value = load_strict(&bytes, RESPONSE_LIMIT)
        .map_err(|problem| unavailable(format!("not strict JSON: {problem}")))?;
    Ok(Some((value, next)))
}

fn next_link(
    headers: &reqwest::header::HeaderMap,
    request: &Url,
    key: &str,
    repository_alias: &str,
) -> Result<Option<String>, EvidenceError> {
    let invalid = || EvidenceError::Unavailable(format!(
        "GitHub GET {}: invalid pagination Link", request.path()
    ));
    let mut result = None;
    for links in headers.get_all(reqwest::header::LINK) {
        for link in links.to_str().map_err(|_| invalid())?.split(',') {
            let (target, attributes) = link.trim().strip_prefix('<')
                .and_then(|link| link.split_once('>')).ok_or_else(&invalid)?;
            if !attributes.split(';').any(|attribute| attribute.trim() == "rel=\"next\"") {
                continue;
            }
            let target = Url::parse(target).map_err(|_| invalid())?;
            if target.origin() != request.origin()
                || (target.path() != request.path() && target.path() != repository_alias)
                || !target.username().is_empty() || target.password().is_some() || target.fragment().is_some()
                || result.is_some()
            {
                return Err(invalid());
            }
            let mut cursor = None;
            let mut target_query = Vec::new();
            for (name, value) in target.query_pairs() {
                if name == key {
                    if cursor.is_some() || value.is_empty() || value.len() > 2048 {
                        return Err(invalid());
                    }
                    cursor = Some(value.into_owned());
                } else {
                    target_query.push((name, value));
                }
            }
            let mut expected = request.query_pairs().filter(|(name, _)| name != key).collect::<Vec<_>>();
            expected.sort_unstable();
            target_query.sort_unstable();
            if expected != target_query {
                return Err(invalid());
            }
            result = Some(cursor.ok_or_else(&invalid)?);
        }
    }
    Ok(result)
}

const PAGE_SIZE: usize = 100;
/// More Releases than this and a draft's absence cannot be proven.
const MAX_PAGES: usize = 10;
/// An annotated tag may name another tag; a longer chain is refused.
const MAX_PEELS: usize = 5;

pub struct GitHubForge {
    client: reqwest::Client,
    api: String,
    repository: String,
    token: Option<String>,
}

impl GitHubForge {
    /// The forge for `repository` (`owner/name`), from `GITHUB_API_URL`
    /// (default `https://api.github.com`) and `GITHUB_TOKEN` or `GH_TOKEN`.
    pub fn from_env(repository: &str, env: impl Fn(&str) -> Option<String>) -> Result<Self, EvidenceError> {
        let api = env("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".to_owned());
        if !api.starts_with("https://") {
            return Err(EvidenceError::InvalidInput("GITHUB_API_URL must be an https:// URL".to_owned()));
        }
        let tls = crate::storage::r2::tls_config()?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .connect_timeout(Duration::from_secs(30))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| EvidenceError::Unavailable(format!("the GitHub client: {error}")))?;
        Ok(Self {
            client,
            api: api.trim_end_matches('/').to_owned(),
            repository: repository.to_owned(),
            token: env("GITHUB_TOKEN").or_else(|| env("GH_TOKEN")).filter(|token| !token.is_empty()),
        })
    }

    /// Runtime inbox facts use the workflow token in same-repository Actions
    /// jobs, or a host's own configured GitHub credential.
    pub fn for_inbox(repository: &str, env: impl Fn(&str) -> Option<String>) -> Result<Self, EvidenceError> {
        const API: &str = "https://api.github.com";
        let context = RepositoryContext::rusty_biscuit();
        if !repository.eq_ignore_ascii_case(&context.full_name)
            || env("GITHUB_API_URL").is_some_and(|api| api.trim_end_matches('/') != API)
        {
            return Err(EvidenceError::Unavailable("inbox reads require the canonical github.com repository API".to_owned()));
        }
        let token = inbox_token(&context, &env, gh_token)?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(crate::storage::r2::tls_config()?)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| EvidenceError::Unavailable(format!("the GitHub inbox client: {error}")))?;
        Ok(Self { client, api: API.to_owned(), repository: context.full_name, token: Some(token) })
    }

    async fn inbox_get(
        &self,
        path: &str,
        query: &[(&str, &str)],
        cursor_key: Option<&str>,
    ) -> Result<Option<(Json, Option<String>)>, EvidenceError> {
        let token = self.required_inbox_token()?;
        let mut url = self.repository_url(path)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let alias = format!("/repositories/{}{path}", RepositoryContext::rusty_biscuit().repository_id);
        repository_json(&self.client, url, Some(token), cursor_key.map(|key| (key, alias.as_str()))).await
    }

    fn required_inbox_token(&self) -> Result<&str, EvidenceError> {
        self.token.as_deref().ok_or_else(|| {
            EvidenceError::Unavailable("GitHub runtime inbox reads require a token".to_owned())
        })
    }

    fn repository_url(&self, path: &str) -> Result<Url, EvidenceError> {
        Url::parse(&format!("{}/repos/{}{path}", self.api, self.repository))
            .map_err(|_| EvidenceError::Unavailable("invalid GitHub repository endpoint".to_owned()))
    }

    async fn exact_branch(&self, branch: &str, token: Option<&str>) -> Result<Option<InboxRef>, EvidenceError> {
        if matches!(branch, "" | "." | "..") {
            return Err(EvidenceError::InvalidInput("expected a Git branch name".to_owned()));
        }
        let path = format!("/git/ref/heads/{}", encode(branch));
        let url = self.repository_url(&path)?;
        let Some((value, _)) = repository_json(&self.client, url, token, None).await? else {
            return Ok(None);
        };
        let found = InboxFields { value: &value, source: &path }.reference()?;
        if found.reference != format!("refs/heads/{branch}") {
            return Err(EvidenceError::Unavailable(format!("GitHub {path}: returned a different ref")));
        }
        Ok(Some(found))
    }

    async fn require_inbox_get(
        &self,
        path: &str,
        query: &[(&str, &str)],
        cursor_key: Option<&str>,
    ) -> Result<(Json, Option<String>), EvidenceError> {
        self.inbox_get(path, query, cursor_key).await?.ok_or_else(|| {
            EvidenceError::Unavailable(format!("GitHub GET {path}: required inbox capability returned 404"))
        })
    }

    /// The JSON body of `GET <path>` under the repository, or `None` for a 404.
    async fn get(&self, path: &str) -> Result<Option<Value>, EvidenceError> {
        self.get_api(&format!("/repos/{}{path}", self.repository), path).await
    }

    /// The JSON body of `GET <api><route>`; `path` names it in errors.
    async fn get_api(&self, route: &str, path: &str) -> Result<Option<Value>, EvidenceError> {
        let url = format!("{}{route}", self.api);
        let mut request = self
            .client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "evidence-client");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let unavailable = |detail: String| EvidenceError::Unavailable(format!("GitHub GET {path}: {detail}"));
        let response = request.send().await.map_err(|error| unavailable(error.to_string()))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(unavailable(format!("HTTP {status}")));
        }
        let body = response.bytes().await.map_err(|error| unavailable(error.to_string()))?;
        serde_json::from_slice(&body).map(Some).map_err(|error| unavailable(format!("not JSON: {error}")))
    }

    /// A terminal source absence needs both the exact missing branch and a
    /// complete search for PRs. An open or potentially merged PR keeps it queued.
    pub async fn source_is_gone(
        &self, reference: &str, repository_id: u64, tested: &ObjectId, git: &dyn GitObjects,
    ) -> Result<bool, EvidenceError> {
        let branch = reference.strip_prefix("refs/heads/")
            .ok_or_else(|| EvidenceError::InvalidInput("invalid source branch".to_owned()))?;
        let tip = self.branch_head(branch).await?;
        if let Some(tip) = &tip {
            match git.is_ancestor(tested, tip).await? {
                Some(true) => return Ok(false),
                Some(false) => {}
                None => return Err(EvidenceError::Unavailable("cannot verify ancestry of the exact source ref".to_owned())),
            }
        }
        let owner = self.repository.split_once('/').expect("validated repository").0;
        let target = encode(&format!("{owner}:{branch}"));
        for page in 1..=MAX_PAGES {
            let path = format!("/pulls?state=all&head={target}&per_page={PAGE_SIZE}&page={page}");
            let listing = self.get(&path).await?.ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {path}: pull request listing is absent")))?;
            let pulls = listing.as_array().ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {path}: pull requests must be a list")))?;
            for pull in pulls {
                let facts = pull_request_facts(pull, &path)?;
                if facts.head_ref != reference || facts.head_repository_id != repository_id {
                    return Err(EvidenceError::Unavailable(format!("GitHub {path}: ambiguous source repository or ref")));
                }
                match text(pull, "state", &path)?.as_str() {
                    "open" => return Ok(false),
                    "closed" if facts.merge_commit.is_some() => return Ok(false),
                    "closed" => {}
                    _ => return Err(EvidenceError::Unavailable(format!("GitHub {path}: unknown pull request state"))),
                }
            }
            if pulls.len() < PAGE_SIZE {
                return Ok(self.branch_head(branch).await? == tip);
            }
        }
        Err(EvidenceError::Unavailable("source pull request pagination is incomplete".to_owned()))
    }

    /// The commit a `git/ref` or `git/tags` object names, peeling tags.
    async fn peel(&self, mut object: Value, source: &str) -> Result<ObjectId, EvidenceError> {
        for _ in 0..MAX_PEELS {
            let sha = text(&object, "sha", source)?;
            match text(&object, "type", source)?.as_str() {
                "commit" => return Ok(ObjectId(sha)),
                "tag" => {
                    let path = format!("/git/tags/{sha}");
                    let tag = self.get(&path).await?.ok_or_else(|| {
                        EvidenceError::Unavailable(format!("GitHub GET {path}: the annotated tag is absent"))
                    })?;
                    object = member(&tag, "object", &path)?.clone();
                }
                other => {
                    return Err(EvidenceError::Unavailable(format!(
                        "{source}: names a {other}, not a commit"
                    )));
                }
            }
        }
        Err(EvidenceError::Unavailable(format!("{source}: more than {MAX_PEELS} nested tags")))
    }
}

fn member<'a>(value: &'a Value, name: &str, source: &str) -> Result<&'a Value, EvidenceError> {
    value
        .get(name)
        .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {source}: the response has no {name}")))
}

fn text(value: &Value, name: &str, source: &str) -> Result<String, EvidenceError> {
    member(value, name, source)?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {source}: {name} is not a string")))
}

/// A pull request as `GET /pulls/{n}` or the pull request list reports it.
/// `merge_commit` is set only once `merged_at` is: before a merge GitHub's
/// `merge_commit_sha` names a test merge, never a landed commit. A head
/// repository GitHub no longer has (a deleted fork) reads as ID 0, which
/// matches no repository.
fn pull_request_facts(value: &Value, source: &str) -> Result<PullRequestFacts, EvidenceError> {
    let invalid = |name: &str| EvidenceError::Unavailable(format!("GitHub {source}: {name} has the wrong type"));
    let number = member(value, "number", source)?.as_u64().ok_or_else(|| invalid("number"))?;
    let head = member(value, "head", source)?;
    let head_repository_id = match member(head, "repo", source)? {
        Value::Null => 0,
        repository => member(repository, "id", source)?.as_u64().ok_or_else(|| invalid("head.repo.id"))?,
    };
    let branch = text(head, "ref", source)?;
    let head_sha = commit(&text(head, "sha", source)?, "head.sha", source)?;
    let merge_commit = match member(value, "merged_at", source)? {
        Value::Null => None,
        Value::String(_) => Some(commit(&text(value, "merge_commit_sha", source)?, "merge_commit_sha", source)?),
        _ => return Err(invalid("merged_at")),
    };
    Ok(PullRequestFacts {
        number,
        head_repository_id,
        head_ref: format!("refs/heads/{branch}"),
        head_sha,
        merge_commit,
    })
}

/// [`pull_request_facts`] with the author, state, and base a release
/// comparison checks. A base repository GitHub no longer has reads as ID 0.
fn release_pull_facts(value: &Value, source: &str) -> Result<ReleasePull, EvidenceError> {
    let invalid = |name: &str| EvidenceError::Unavailable(format!("GitHub {source}: {name} has the wrong type"));
    let facts = pull_request_facts(value, source)?;
    let user = member(value, "user", source)?;
    let author = PullAuthor {
        login: text(user, "login", source)?,
        id: member(user, "id", source)?.as_u64().ok_or_else(|| invalid("user.id"))?,
        kind: text(user, "type", source)?,
    };
    let base = member(value, "base", source)?;
    let base_repository_id = match member(base, "repo", source)? {
        Value::Null => 0,
        repository => member(repository, "id", source)?.as_u64().ok_or_else(|| invalid("base.repo.id"))?,
    };
    Ok(ReleasePull {
        facts,
        author,
        state: text(value, "state", source)?,
        base_ref: text(base, "ref", source)?,
        base_sha: commit(&text(base, "sha", source)?, "base.sha", source)?,
        base_repository_id,
    })
}

/// One page of `GET /commits/{sha}/pulls`: each entry's number and author.
fn associated_page(listing: &Value, source: &str) -> Result<Vec<AssociatedPull>, EvidenceError> {
    let pulls = listing.as_array().ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {source}: not a list")))?;
    pulls
        .iter()
        .map(|pull| {
            Ok(AssociatedPull {
                number: member(pull, "number", source)?.as_u64().ok_or_else(|| {
                    EvidenceError::Unavailable(format!("GitHub {source}: number has the wrong type"))
                })?,
                author_login: text(member(pull, "user", source)?, "login", source)?,
            })
        })
        .collect()
}

fn commit(sha: &str, name: &str, source: &str) -> Result<ObjectId, EvidenceError> {
    let id = ObjectId(sha.to_owned());
    if id.to_raw().is_none() {
        return Err(EvidenceError::Unavailable(format!("GitHub {source}: {name} is not a full commit ID")));
    }
    Ok(id)
}

/// The page of `GET /pulls?state=closed&base=main` at `page`: its merged
/// entries, and the next page when this one was full.
fn merged_page(listing: &Value, page: u64, source: &str) -> Result<PullRequestPage, EvidenceError> {
    let pulls = listing.as_array().ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {source}: not a list")))?;
    let mut merged = Vec::new();
    for pull in pulls {
        let facts = pull_request_facts(pull, source)?;
        // A deleted fork's pull request has no source repository left to
        // hold evidence, and promotion refuses an ID of 0.
        if facts.merge_commit.is_some() && facts.head_repository_id != 0 {
            merged.push(facts);
        }
    }
    let next = (pulls.len() >= PAGE_SIZE).then(|| (page + 1).to_string());
    Ok(PullRequestPage { pulls: merged, next })
}

fn page_number(cursor: Option<&str>) -> Result<u64, EvidenceError> {
    match cursor {
        None => Ok(1),
        Some(text) => text
            .parse::<u64>()
            .ok()
            .filter(|page| *page > 1)
            .ok_or_else(|| EvidenceError::InvalidInput(format!("{text:?} is not a pull request page cursor"))),
    }
}

fn release_facts(value: &Value, source: &str) -> Result<ReleaseFacts, EvidenceError> {
    let invalid = |name: &str| EvidenceError::Unavailable(format!("GitHub {source}: {name} has the wrong type"));
    Ok(ReleaseFacts {
        tag: text(value, "tag_name", source)?,
        id: member(value, "id", source)?.as_u64().ok_or_else(|| invalid("id"))?,
        draft: member(value, "draft", source)?.as_bool().ok_or_else(|| invalid("draft"))?,
    })
}

/// `segment` with every byte outside the URL-unreserved set percent-encoded.
fn encode(segment: &str) -> String {
    segment
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn inbox_token(
    context: &RepositoryContext,
    env: impl Fn(&str) -> Option<String>,
    host_login: impl FnOnce() -> Option<String>,
) -> Result<String, EvidenceError> {
    let configured = |name| env(name).filter(|key| !key.trim().is_empty());
    if configured("GITHUB_ACTIONS").as_deref() == Some("true") {
        if !configured("GITHUB_REPOSITORY").is_some_and(|name| name.eq_ignore_ascii_case(&context.full_name))
            || configured("GITHUB_REPOSITORY_ID").as_deref() != Some(&context.repository_id.to_string())
        {
            return Err(EvidenceError::Unavailable("inbox reads require a same-repository Actions job".to_owned()));
        }
        return configured("GITHUB_TOKEN").ok_or_else(|| {
            EvidenceError::Unavailable("inbox reads require the workflow GITHUB_TOKEN".to_owned())
        });
    }
    configured("GH_TOKEN").or_else(|| configured("GITHUB_TOKEN")).or_else(host_login).ok_or_else(|| {
        EvidenceError::Unavailable("inbox reads require GH_TOKEN, GITHUB_TOKEN, or a github.com gh login".to_owned())
    })
}

pub(crate) fn gh_token() -> Option<String> {
    let output = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output().ok()?;
    let token = String::from_utf8(output.stdout).ok()?;
    let token = token.trim();
    (output.status.success() && !token.is_empty()).then(|| token.to_owned())
}

#[derive(Clone, Copy)]
struct InboxFields<'a> {
    value: &'a Json,
    source: &'a str,
}

impl<'a> InboxFields<'a> {
    fn invalid(self, field: &str) -> EvidenceError {
        EvidenceError::Unavailable(format!("GitHub {}: {field} is absent or invalid", self.source))
    }

    fn member(self, field: &str) -> Result<&'a Json, EvidenceError> {
        self.value.as_object().and_then(|value| value.get(field)).ok_or_else(|| self.invalid(field))
    }

    fn text(self, field: &str) -> Result<&'a str, EvidenceError> {
        self.member(field)?.as_str().filter(|value| !value.is_empty()).ok_or_else(|| self.invalid(field))
    }

    fn id(self, field: &str) -> Result<u64, EvidenceError> {
        self.member(field)?.as_u64().filter(|id| *id > 0).ok_or_else(|| self.invalid(field))
    }

    fn object(self, field: &str) -> Result<Self, EvidenceError> {
        let value = self.member(field)?;
        value.as_object().ok_or_else(|| self.invalid(field))?;
        Ok(Self { value, ..self })
    }

    fn array(self) -> Result<&'a [Json], EvidenceError> {
        self.value.as_array().ok_or_else(|| self.invalid("response list"))
    }

    fn reference(self) -> Result<InboxRef, EvidenceError> {
        let object = self.object("object")?;
        if object.text("type")? != "commit" {
            return Err(object.invalid("object.type"));
        }
        let commit = commit(object.text("sha")?, "object.sha", self.source)?;
        if commit.0.bytes().all(|byte| byte == b'0') {
            return Err(object.invalid("object.sha"));
        }
        Ok(InboxRef { reference: self.text("ref")?.to_owned(), commit })
    }

    fn activity(self) -> Result<Activity, EvidenceError> {
        let kind = match self.text("activity_type")? {
            "branch_creation" => ActivityKind::Creation,
            "branch_deletion" => ActivityKind::Deletion,
            "push" | "force_push" | "pr_merge" | "merge_queue_merge" => ActivityKind::Update,
            _ => return Err(self.invalid("activity_type")),
        };
        let actor = match self.member("actor")? {
            Json::Null => None,
            _ => {
                let actor = self.object("actor")?;
                Some(Actor { id: actor.id("id")?, login: actor.text("login")?.to_owned() })
            }
        };
        Ok(Activity {
            id: self.id("id")?,
            reference: self.text("ref")?.to_owned(),
            before: commit(self.text("before")?, "before", self.source)?,
            after: commit(self.text("after")?, "after", self.source)?,
            timestamp: self.text("timestamp")?.to_owned(),
            kind,
            actor,
        })
    }
}

fn branch_of_inbox_ref(reference: &str) -> Result<&str, EvidenceError> {
    inbox_content_id(reference).ok_or_else(|| EvidenceError::InvalidInput("expected an exact inbox ref".to_owned()))?;
    Ok(&reference["refs/heads/".len()..])
}

#[async_trait]
impl InboxForge for GitHubForge {
    async fn repository_id(&self) -> Result<u64, EvidenceError> {
        let (value, _) = self.require_inbox_get("", &[], None).await?;
        InboxFields { value: &value, source: "repository" }.id("id")
    }

    async fn inbox_refs(&self, cursor: Option<&str>) -> Result<InboxRefPage, EvidenceError> {
        let path = "/git/matching-refs/heads/evidence/inbox/";
        let query = [("per_page", "100"), ("page", cursor.unwrap_or("1"))];
        let (value, next) = self.require_inbox_get(path, &query, Some("page")).await?;
        let fields = InboxFields { value: &value, source: path };
        let entries = fields.array()?.iter().map(|value| InboxFields { value, ..fields }.reference())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(InboxRefPage { entries, next })
    }

    async fn inbox_ref(&self, reference: &str) -> Result<Option<InboxRef>, EvidenceError> {
        let branch = branch_of_inbox_ref(reference)?;
        self.exact_branch(branch, Some(self.required_inbox_token()?)).await
    }

    async fn activity(&self, reference: &str, cursor: Option<&str>) -> Result<ActivityPage, EvidenceError> {
        branch_of_inbox_ref(reference)?;
        let path = "/activity";
        let mut query = vec![("direction", "desc"), ("per_page", "100"), ("ref", reference)];
        if let Some(cursor) = cursor {
            query.push(("after", cursor));
        }
        let (value, next) = self.require_inbox_get(path, &query, Some("after")).await?;
        let fields = InboxFields { value: &value, source: path };
        let entries = fields.array()?.iter().map(|value| InboxFields { value, ..fields }.activity())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ActivityPage { entries, next })
    }

    async fn active_rules(&self, reference: &str) -> Result<Vec<RuleFact>, EvidenceError> {
        let branch = branch_of_inbox_ref(reference)?;
        let path = format!("/rules/branches/{}", encode(branch));
        let mut rules = Vec::new();
        let mut page = "1".to_owned();
        let mut cursors = BTreeSet::new();
        for _ in 0..MAX_PAGES {
            let query = [("per_page", "100"), ("page", page.as_str())];
            let (value, next) = self.require_inbox_get(&path, &query, Some("page")).await?;
            let fields = InboxFields { value: &value, source: &path };
            for value in fields.array()? {
                let rule = InboxFields { value, ..fields };
                rules.push(RuleFact { ruleset_id: rule.id("ruleset_id")?, kind: rule.text("type")?.to_owned() });
            }
            match next {
                None => return Ok(rules),
                Some(next) if next != page && cursors.insert(next.clone()) => page = next,
                _ => return Err(fields.invalid("active rules pagination")),
            }
        }
        Err(EvidenceError::Unavailable("GitHub inbox rules listing exceeded ten pages".to_owned()))
    }

    async fn permission(&self, login: &str) -> Result<Option<Permission>, EvidenceError> {
        let name = login.strip_suffix("[bot]").unwrap_or(login);
        if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-') {
            return Err(EvidenceError::Unavailable("invalid GitHub submitter login".to_owned()));
        }
        let path = format!("/collaborators/{}/permission", encode(login));
        let Some((value, _)) = self.inbox_get(&path, &[], None).await? else {
            return Ok(None);
        };
        let fields = InboxFields { value: &value, source: &path };
        let actor = fields.object("user")?;
        Ok(Some(Permission {
            actor_id: actor.id("id")?,
            actor_type: actor.text("type")?.to_owned(),
            role: fields.text("permission")?.to_owned(),
        }))
    }
}

#[async_trait]
impl ReleaseForge for GitHubForge {
    async fn user_id(&self, login: &str) -> Result<Option<u64>, EvidenceError> {
        let path = format!("/users/{}", encode(login));
        let Some(user) = self.get_api(&path, &path).await? else {
            return Ok(None);
        };
        if !text(&user, "login", &path)?.eq_ignore_ascii_case(login) {
            return Err(EvidenceError::Unavailable(format!("GitHub {path}: names another account")));
        }
        member(&user, "id", &path)?.as_u64().filter(|id| *id > 0).map(Some)
            .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {path}: id has the wrong type")))
    }

    async fn release_pull(&self, number: u64) -> Result<Option<ReleasePull>, EvidenceError> {
        let path = format!("/pulls/{number}");
        let Some(pull) = self.get(&path).await? else {
            return Ok(None);
        };
        let pull = release_pull_facts(&pull, &path)?;
        if pull.facts.number != number {
            return Err(EvidenceError::Unavailable(format!("GitHub {path}: names pull request {}", pull.facts.number)));
        }
        Ok(Some(pull))
    }

    async fn commit_pulls(&self, commit: &ObjectId) -> Result<Vec<AssociatedPull>, EvidenceError> {
        let mut associated = Vec::new();
        for page in 1..=MAX_PAGES {
            let path = format!("/commits/{}/pulls?per_page={PAGE_SIZE}&page={page}", commit.0);
            let listing = self.get(&path).await?.ok_or_else(|| {
                EvidenceError::Unavailable(format!("GitHub GET {path}: the commit's pull requests are absent"))
            })?;
            let entries = associated_page(&listing, &path)?;
            let full = entries.len() >= PAGE_SIZE;
            associated.extend(entries);
            if !full {
                return Ok(associated);
            }
        }
        Err(EvidenceError::Unavailable(format!(
            "more than {} pull requests name {}; the association is incomplete",
            PAGE_SIZE * MAX_PAGES,
            commit.0
        )))
    }

    async fn main_tip(&self) -> Result<Option<ObjectId>, EvidenceError> {
        Forge::branch_head(self, "main").await
    }
}

#[async_trait]
impl Forge for GitHubForge {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        let path = format!("/pulls/{number}");
        let Some(pull) = self.get(&path).await? else {
            return Ok(None);
        };
        let facts = pull_request_facts(&pull, &path)?;
        if facts.number != number {
            return Err(EvidenceError::Unavailable(format!("GitHub {path}: names pull request {}", facts.number)));
        }
        Ok(Some(facts))
    }

    /// Newest first by creation. Every page but the last is full, so a
    /// short page ends the listing.
    async fn merged_pull_requests(&self, cursor: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        let page = page_number(cursor)?;
        let path = format!("/pulls?state=closed&base=main&sort=created&direction=desc&per_page={PAGE_SIZE}&page={page}");
        let listing = self
            .get(&path)
            .await?
            .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub GET {path}: the pull request list is absent")))?;
        merged_page(&listing, page, &path)
    }

    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, EvidenceError> {
        self.exact_branch(branch, self.token.as_deref()).await.map(|item| item.map(|item| item.commit))
    }

    async fn tag_target(&self, tag: &str) -> Result<Option<ObjectId>, EvidenceError> {
        let path = format!("/git/ref/tags/{}", encode(tag));
        match self.get(&path).await? {
            None => Ok(None),
            Some(reference) => self.peel(member(&reference, "object", &path)?.clone(), &path).await.map(Some),
        }
    }

    async fn release(&self, tag: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        let path = format!("/releases/tags/{}", encode(tag));
        if let Some(release) = self.get(&path).await? {
            let facts = release_facts(&release, &path)?;
            if facts.tag != tag {
                return Err(EvidenceError::Unavailable(format!("GitHub {path}: names the Release of {}", facts.tag)));
            }
            return Ok(Some(facts));
        }
        for page in 1..=MAX_PAGES {
            let path = format!("/releases?per_page={PAGE_SIZE}&page={page}");
            let listing = self.get(&path).await?.ok_or_else(|| {
                EvidenceError::Unavailable(format!("GitHub GET {path}: the Release list is absent"))
            })?;
            let releases = listing
                .as_array()
                .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub {path}: not a list")))?;
            for release in releases {
                let facts = release_facts(release, &path)?;
                if facts.tag == tag {
                    return Ok(Some(facts));
                }
            }
            if releases.len() < PAGE_SIZE {
                return Ok(None);
            }
        }
        Err(EvidenceError::Unavailable(format!(
            "more than {} Releases; a draft of {tag} cannot be proven absent",
            PAGE_SIZE * MAX_PAGES
        )))
    }
}

pub struct Discovery<'a> {
    pub forge: &'a GitHubForge,
    pub git: &'a dyn GitObjects,
    pub repository_id: u64,
}

impl Discovery<'_> {
    async fn verify(&self, candidate: &InboxRef, budget: &mut DiscoveryBudget) -> ProvenanceOutcome<inbox::ValidatedSubmission> {
        verify_submission(self.forge, self.repository_id, candidate, async {
            if budget.remaining_bytes() == 0 {
                return Err(EvidenceError::Unavailable("inbox discovery exhausted the proof bytes budget".to_owned()));
            }
            let objects = inbox_objects::RemoteObjects::new(self.forge, self.git, candidate.commit.clone());
            inbox::validate_with_budget(&objects, self.repository_id, &candidate.reference, &candidate.commit,
                |bytes| budget.charge_bytes(bytes)).await
        }).await
    }

    pub async fn visit(&self, exact_ref: Option<&str>, budget: &mut DiscoveryBudget) -> InboxRound {
        let mut result = InboxRound::default();
        let mut seen = BTreeSet::new();
        let mut cursor = None;
        loop {
            let page = match exact_ref {
                Some(reference) => self.forge.inbox_ref(reference).await.map(|entry| crate::provenance::InboxRefPage {
                    entries: entry.into_iter().collect(), next: None,
                }),
                None => self.forge.inbox_refs(cursor.as_deref()).await,
            };
            let page = match page {
                Ok(page) => page,
                Err(error) => {
                    result.diagnostics.push(format!("inbox-unavailable: {error}"));
                    result.unavailable = Some(SourceOutage::ReadFailed);
                    break;
                }
            };
            for candidate in page.entries {
                result.snapshot.insert(InboxRefVersion {
                    reference: candidate.reference.clone(),
                    commit: candidate.commit.clone(),
                });
                if let Err(error) = budget.charge_ref() {
                    result.diagnostics.push(format!("inbox-unavailable: {error}"));
                    result.unavailable = Some(SourceOutage::ReadFailed);
                    return result;
                }
                let diagnostic = match self.verify(&candidate, budget).await {
                    ProvenanceOutcome::Verified { provenance, submission } => {
                        result.verified.push(VerifiedInbox { provenance: *provenance, submission });
                        continue;
                    }
                    ProvenanceOutcome::Changed(reason) => {
                        result.changed = true;
                        format!("inbox-unavailable: {reason}")
                    }
                    ProvenanceOutcome::Pending(reason) => format!("inbox-pending: {}: {reason}", candidate.reference),
                    ProvenanceOutcome::Terminal { provenance, reason } => {
                        let diagnostic = format!("inbox-refused: {}: {reason}", candidate.reference);
                        result.refused.push((*provenance, reason));
                        diagnostic
                    }
                    ProvenanceOutcome::Refused(reason) => format!("inbox-refused: {}: {reason}", candidate.reference),
                    ProvenanceOutcome::Unavailable(reason) => format!("inbox-unavailable: {}: {reason}", candidate.reference),
                };
                result.diagnostics.push(diagnostic);
            }
            let Some(next) = page.next else { break };
            if !seen.insert(next.clone()) {
                result.diagnostics.push("inbox-unavailable: pagination did not advance".to_owned());
                result.unavailable = Some(SourceOutage::ReadFailed);
                break;
            }
            cursor = Some(next);
        }
        result
    }

    /// Every listed inbox ref and its commit, bounded like discovery.
    pub async fn relist(&self) -> InboxSnapshot {
        let mut listed = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut cursor = None;
        loop {
            let page = match self.forge.inbox_refs(cursor.as_deref()).await {
                Ok(page) => page,
                Err(error) => return InboxSnapshot::Unavailable(error.to_string()),
            };
            for entry in page.entries {
                listed.insert(InboxRefVersion { reference: entry.reference, commit: entry.commit });
            }
            if listed.len() > crate::provenance::INBOX_REF_LIMIT {
                return InboxSnapshot::Unavailable(format!(
                    "the inbox lists more than {} refs",
                    crate::provenance::INBOX_REF_LIMIT
                ));
            }
            let Some(next) = page.next else { return InboxSnapshot::Listed(listed) };
            if !seen.insert(next.clone()) {
                return InboxSnapshot::Unavailable("pagination did not advance".to_owned());
            }
            cursor = Some(next);
        }
    }
}

#[async_trait::async_trait]
impl InboxReader for Discovery<'_> {
    async fn discover(&self, budget: &mut DiscoveryBudget) -> InboxRound {
        self.visit(None, budget).await
    }

    async fn snapshot(&self, _: &mut DiscoveryBudget) -> Option<InboxSnapshot> {
        Some(self.relist().await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_activity_continuation_cannot_change_the_bound_request() {
        let request = Url::parse("https://api.github.com/repos/o/r/activity?ref=refs%2Fheads%2Fx&direction=desc&per_page=100").unwrap();
        let alias = "/repositories/1131837348/activity";
        let query = "ref=refs%2Fheads%2Fx&direction=desc&per_page=100";
        let decode = |target: &str| {
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(reqwest::header::LINK, format!("<{target}>; rel=\"next\"").parse().unwrap());
            next_link(&headers, &request, "after", alias)
        };
        assert_eq!(decode(&format!("https://api.github.com{alias}?{query}&after=abc")).unwrap().as_deref(), Some("abc"));
        for target in [
            format!("https://example.invalid{alias}?{query}&after=abc"),
            format!("https://api.github.com/repos/o/another/activity?{query}&after=abc"),
            format!("https://api.github.com{alias}?{query}&after=abc&after=def"),
            format!("https://api.github.com{alias}?{query}&before=abc"),
            format!("https://api.github.com{alias}?{query}&after=abc&ref=refs%2Fheads%2Fy"),
        ] {
            assert!(decode(&target).is_err(), "{target}");
        }
    }



    #[test]
    fn inbox_activity_token_uses_the_workflow_identity_or_host_precedence() {
        let repository = RepositoryContext::rusty_biscuit();
        let remote = repository.repository_id.to_string();
        let hosted = |name: &str| match name {
            "GITHUB_ACTIONS" => Some("true".to_owned()),
            "GITHUB_REPOSITORY" => Some(repository.full_name.clone()),
            "GITHUB_REPOSITORY_ID" => Some(remote.clone()),
            "GH_TOKEN" => Some("host-fixture".to_owned()),
            "GITHUB_TOKEN" => Some("workflow-fixture".to_owned()),
            _ => None,
        };
        assert_eq!(inbox_token(&repository, hosted, || panic!("workflow cannot read host login")).unwrap(), "workflow-fixture");
        let denied = |name: &str| (name != "GITHUB_TOKEN").then(|| hosted(name)).flatten();
        assert!(inbox_token(&repository, denied, || panic!("workflow cannot read host login")).is_err());
        let host = |name: &str| match name {
            "GH_TOKEN" => Some(" ".to_owned()),
            "GITHUB_TOKEN" => Some("other-host-fixture".to_owned()),
            _ => None,
        };
        assert_eq!(inbox_token(&repository, host, || panic!("an environment token was present")).unwrap(), "other-host-fixture");
        assert_eq!(inbox_token(&repository, |_| None, || Some("gh-fixture".to_owned())).unwrap(), "gh-fixture");
    }

    fn activity_fixture(reference: &str) -> Value {
        serde_json::json!({
            "id": 9,
            "ref": reference,
            "actor": {"id": 8, "login": "fixture-admin"},
            "activity_type": "branch_creation",
            "timestamp": "2026-11-19T20:00:00Z",
            "before": "0".repeat(40),
            "after": "b".repeat(40)
        })
    }

    #[test]
    fn inbox_activity_typed_fields_reject_wrong_shapes() {
        use crate::canonical::load_strict;

        let fixture = activity_fixture("refs/heads/evidence/inbox/example");
        let parse = |value: &Value| {
            let body = load_strict(value.to_string().as_bytes(), 4096).expect("valid JSON");
            InboxFields { value: &body, source: "/activity" }.activity()
        };
        let control = parse(&fixture).expect("control");
        assert_eq!(control.id, 9);
        assert_eq!(control.actor.unwrap().id, 8);
        assert_eq!(control.kind, ActivityKind::Creation);
        let invalid: &[(&str, &[Value])] = &[
            ("id", &[Value::Null, Value::from("9"), Value::from(0), serde_json::json!(1.0)]),
            ("ref", &[Value::Null, Value::from(12), Value::from("")]),
            ("before", &[Value::Null, Value::from(12), Value::from(""), Value::from("b".repeat(39))]),
            ("after", &[Value::Null, Value::from(12), Value::from(""), Value::from("B".repeat(40))]),
            ("activity_type", &[Value::Null, Value::from(12), Value::from(""), Value::from("some_event")]),
            ("timestamp", &[Value::Null, Value::from(12), Value::from("")]),
            ("actor", &[Value::from(12), serde_json::json!({}), serde_json::json!({"id": 8, "login": null})]),
        ];
        for (field, shapes) in invalid {
            let mut absent = fixture.clone();
            absent.as_object_mut().unwrap().remove(*field);
            assert!(parse(&absent).unwrap_err().to_string().contains("GitHub /activity:"));
            for shape in *shapes {
                let mut edited = fixture.clone();
                edited[*field] = shape.clone();
                assert!(parse(&edited).unwrap_err().to_string().contains("GitHub /activity:"));
            }
        }
        let mut no_actor = fixture;
        no_actor["actor"] = Value::Null;
        assert_eq!(parse(&no_actor).unwrap().actor, None);
    }

    #[test]
    fn inbox_activity_uses_ref_filtered_cursor_reads_and_exact_permission() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let api = format!("http://{}", listener.local_addr().unwrap());
            let reference = format!("refs/heads/evidence/inbox/{}", "a".repeat(64));
            let repository = "fixture/repository";
            let activity_path = format!("/repos/{repository}/activity");
            let query_ref = encode(&reference);
            let next = format!("{api}{activity_path}?ref={query_ref}&direction=desc&per_page=100&after=Opaque%2Bcursor");
            let source_path = format!("/repos/{repository}/git/ref/heads/{}", encode("topic/one"));
            let branch = |reference, kind, sha| serde_json::json!({
                "ref": reference, "object": {"type": kind, "sha": sha}
            }).to_string();
            let sha = "c".repeat(40);
            let script = [
                (format!("{activity_path}?direction=desc&per_page=100&ref={query_ref}"),
                    format!("Link: <{next}>; rel=\"next\"\r\n"),
                    format!("[{}]", activity_fixture(&reference))),
                (format!("{activity_path}?direction=desc&per_page=100&ref={query_ref}&after=Opaque%2Bcursor"),
                    String::new(), "[]".to_owned()),
                (format!("/repos/{repository}/collaborators/fixture-admin/permission"),
                    String::new(), serde_json::json!({"permission":"admin","user":{"id":8,"type":"User"}}).to_string()),
                (format!("{activity_path}?direction=desc&per_page=100&ref={query_ref}"),
                    String::new(), r#"[{"id":9,"id":10}]"#.to_owned()),
                (source_path.clone(), String::new(), branch("refs/heads/topic/one", "commit", sha.as_str())),
                (source_path.clone(), String::new(), branch("refs/heads/topic/two", "commit", sha.as_str())),
                (source_path.clone(), String::new(), branch("refs/heads/topic/one", "tag", sha.as_str())),
                (source_path, String::new(), branch("refs/heads/topic/one", "commit", "cccc")),
            ];
            let server = tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                for (path, headers, body) in script {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(stream.read_u8().await.unwrap());
                        assert!(request.len() < 8192);
                    }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request.starts_with(&format!("GET {path} HTTP/1.1\r\n")), "{request}");
                    assert!(request.contains("authorization: Bearer fixture-token\r\n"), "{request}");
                    stream.write_all(format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n{headers}Content-Length: {}\r\n\r\n{body}",
                        body.len()
                    ).as_bytes()).await.unwrap();
                }
            });
            let forge = GitHubForge {
                client: reqwest::Client::builder()
                    .tls_backend_preconfigured(crate::storage::r2::tls_config().unwrap())
                    .no_proxy().timeout(Duration::from_secs(2)).build().unwrap(),
                api,
                repository: repository.to_owned(),
                token: Some("fixture-token".to_owned()),
            };
            let first = forge.activity(&reference, None).await.unwrap();
            assert_eq!(first.entries[0].reference, reference);
            assert_eq!(first.next.as_deref(), Some("Opaque+cursor"));
            let next = forge.activity(&reference, first.next.as_deref()).await.unwrap();
            assert!(next.entries.is_empty() && next.next.is_none());
            assert_eq!(forge.permission("fixture-admin").await.unwrap().unwrap().actor_id, 8);
            assert!(forge.activity(&reference, None).await.unwrap_err().to_string().contains("not strict JSON"));
            assert_eq!(forge.branch_head("topic/one").await.unwrap(), Some(ObjectId(sha)));
            for problem in ["different ref", "object.type", "full commit ID"] {
                assert!(forge.branch_head("topic/one").await.unwrap_err().to_string().contains(problem));
            }
            server.await.unwrap();
        });
    }

    #[test]
    fn a_tag_with_build_metadata_is_one_path_segment() {
        assert_eq!(encode("alpha-v1.0.0+build/1"), "alpha-v1.0.0%2Bbuild%2F1");
    }

    fn pull(number: u64, repository: Value, merged: bool) -> Value {
        serde_json::json!({
            "number": number,
            "head": {"ref": "feat/x", "sha": "a".repeat(40), "repo": repository},
            "merged_at": if merged { Value::from("2026-11-01T00:00:00Z") } else { Value::Null },
            "merge_commit_sha": "b".repeat(40),
        })
    }

    #[test]
    fn a_merged_pull_request_carries_its_landed_commit_and_full_ref() {
        let facts = pull_request_facts(&pull(7, serde_json::json!({"id": 42}), true), "/pulls/7").expect("facts");
        assert_eq!(
            facts,
            PullRequestFacts {
                number: 7,
                head_repository_id: 42,
                head_ref: "refs/heads/feat/x".to_owned(),
                head_sha: ObjectId("a".repeat(40)),
                merge_commit: Some(ObjectId("b".repeat(40))),
            }
        );
    }

    #[test]
    fn an_open_pull_request_has_no_merge_commit_and_a_deleted_fork_has_id_0() {
        let facts = pull_request_facts(&pull(7, Value::Null, false), "/pulls/7").expect("facts");
        assert_eq!(facts.merge_commit, None);
        assert_eq!(facts.head_repository_id, 0);
    }

    #[test]
    fn a_malformed_pull_request_is_unavailable_not_absent() {
        let mut short_sha = pull(7, serde_json::json!({"id": 42}), true);
        short_sha["head"]["sha"] = Value::from("abc");
        let mut no_head = pull(7, serde_json::json!({"id": 42}), true);
        no_head.as_object_mut().expect("object").remove("head");
        let mut string_number = pull(7, serde_json::json!({"id": 42}), true);
        string_number["number"] = Value::from("7");
        let mut merged_at_number = pull(7, serde_json::json!({"id": 42}), true);
        merged_at_number["merged_at"] = Value::from(1);
        for value in [short_sha, no_head, string_number, merged_at_number] {
            assert!(
                matches!(pull_request_facts(&value, "/pulls/7"), Err(EvidenceError::Unavailable(_))),
                "{value}"
            );
        }
    }

    #[test]
    fn a_page_keeps_only_merged_same_source_pull_requests_and_pages_while_full() {
        let mut full: Vec<Value> = (1..=PAGE_SIZE as u64).map(|number| pull(number, serde_json::json!({"id": 42}), number % 2 == 0)).collect();
        full[1]["head"]["repo"] = Value::Null;
        let page = merged_page(&Value::Array(full), 3, "/pulls").expect("page");
        assert_eq!(page.next.as_deref(), Some("4"));
        assert_eq!(page.pulls.len(), PAGE_SIZE / 2 - 1);
        assert!(page.pulls.iter().all(|facts| facts.merge_commit.is_some() && facts.head_repository_id == 42));

        let last = merged_page(&serde_json::json!([pull(1, serde_json::json!({"id": 42}), true)]), 4, "/pulls").expect("page");
        assert_eq!((last.pulls.len(), last.next), (1, None));
        assert!(matches!(merged_page(&serde_json::json!({}), 1, "/pulls"), Err(EvidenceError::Unavailable(_))));
    }

    #[test]
    fn a_release_comparison_reads_the_author_state_and_base() {
        let mut value = pull(7, serde_json::json!({"id": 42}), false);
        value["user"] = serde_json::json!({"login": "app[bot]", "id": 99, "type": "Bot"});
        value["state"] = Value::from("open");
        value["base"] = serde_json::json!({"ref": "main", "sha": "c".repeat(40), "repo": {"id": 42}});
        let pull = release_pull_facts(&value, "/pulls/7").expect("facts");
        assert_eq!(pull.author, PullAuthor { login: "app[bot]".into(), id: 99, kind: "Bot".into() });
        assert_eq!((pull.state.as_str(), pull.base_ref.as_str(), pull.base_repository_id), ("open", "main", 42));
        assert_eq!(pull.base_sha, ObjectId("c".repeat(40)));
        assert_eq!(pull.facts.head_ref, "refs/heads/feat/x");

        let mut deleted = value.clone();
        deleted["base"]["repo"] = Value::Null;
        assert_eq!(release_pull_facts(&deleted, "/pulls/7").expect("facts").base_repository_id, 0);
        let mut string_id = value.clone();
        string_id["user"]["id"] = Value::from("99");
        let mut no_user = value;
        no_user.as_object_mut().expect("object").remove("user");
        for value in [string_id, no_user] {
            assert!(matches!(release_pull_facts(&value, "/pulls/7"), Err(EvidenceError::Unavailable(_))), "{value}");
        }
    }

    #[test]
    fn a_commit_association_lists_numbers_and_author_logins() {
        let listing = serde_json::json!([{"number": 7, "user": {"login": "app[bot]"}}, {"number": 8, "user": {"login": "ken"}}]);
        let entries = associated_page(&listing, "/commits/x/pulls").expect("entries");
        assert_eq!(entries[0], AssociatedPull { number: 7, author_login: "app[bot]".into() });
        assert_eq!(entries[1].number, 8);
        assert!(associated_page(&serde_json::json!([{"number": "7"}]), "/c").is_err());
        assert!(associated_page(&serde_json::json!({}), "/c").is_err());
    }

    #[test]
    fn a_cursor_is_a_later_page_number() {
        assert_eq!(page_number(None).expect("first"), 1);
        assert_eq!(page_number(Some("2")).expect("second"), 2);
        for cursor in ["", "1", "0", "x", "-2"] {
            assert!(matches!(page_number(Some(cursor)), Err(EvidenceError::InvalidInput(_))), "{cursor}");
        }
    }

    #[test]
    fn a_plain_http_api_is_refused() {
        let env = |name: &str| (name == "GITHUB_API_URL").then(|| "http://127.0.0.1:9".to_owned());
        assert!(matches!(GitHubForge::from_env("o/r", env), Err(EvidenceError::InvalidInput(_))));
    }
}
