//! The GitHub REST reads of hosted ingestion and pull-request scope
//! selection: workflow runs, their paged artifacts and attempt jobs, artifact archives,
//! pull requests, branch tips, and commits. HTTPS only, on the library's ring TLS
//! configuration, with the token from `GITHUB_TOKEN` or `GH_TOKEN`, which
//! is sent as a header and never printed.
//!
//! Responses are returned as the library's strict [`Json`]; the library
//! validates their fields (`evidence_client::hosted`).

use std::time::Duration;

use async_trait::async_trait;
use evidence_client::EvidenceError;
use evidence_client::canonical::{Json, load_strict};
use evidence_client::hosted::{PAGE_SIZE, RunArtifacts, WORKFLOW_FILE};

/// Largest JSON response read.
const RESPONSE_LIMIT: usize = 8 * 1024 * 1024;

pub struct GitHubActions {
    client: reqwest::Client,
    api: String,
    repository: String,
    token: Option<String>,
}

impl GitHubActions {
    /// The client for `repository` (`owner/name`), from `GITHUB_API_URL`
    /// (default `https://api.github.com`) and `GITHUB_TOKEN` or `GH_TOKEN`.
    pub fn from_env(repository: &str, env: impl Fn(&str) -> Option<String>) -> Result<Self, EvidenceError> {
        let api = env("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".to_owned());
        if !api.starts_with("https://") {
            return Err(EvidenceError::InvalidInput("GITHUB_API_URL must be an https:// URL".to_owned()));
        }
        let tls = evidence_client::storage::r2::tls_config()?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .connect_timeout(Duration::from_secs(30))
            .read_timeout(Duration::from_secs(60))
            .build()
            .map_err(|error| EvidenceError::Unavailable(format!("the GitHub client: {error}")))?;
        Ok(Self {
            client,
            api: api.trim_end_matches('/').to_owned(),
            repository: repository.to_owned(),
            token: env("GITHUB_TOKEN").or_else(|| env("GH_TOKEN")).filter(|token| !token.is_empty()),
        })
    }

    async fn send(&self, path: &str, accept: &str) -> Result<reqwest::Response, EvidenceError> {
        let url = format!("{}/repos/{}{path}", self.api, self.repository);
        let mut request = self
            .client
            .get(&url)
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "evidence-client");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let response = request
            .send()
            .await
            .map_err(|error| EvidenceError::Unavailable(format!("GitHub GET {path}: {error}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(EvidenceError::Unavailable(format!("GitHub GET {path}: HTTP {status}")));
        }
        Ok(response)
    }

    async fn body(response: reqwest::Response, path: &str, limit: u64) -> Result<Vec<u8>, EvidenceError> {
        let mut response = response;
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| EvidenceError::Unavailable(format!("GitHub GET {path}: {error}")))?
        {
            body.extend_from_slice(&chunk);
            if body.len() as u64 > limit {
                return Err(EvidenceError::Unavailable(format!("GitHub GET {path}: the response is over {limit} bytes")));
            }
        }
        Ok(body)
    }

    /// The strict JSON body of `GET <path>`.
    pub async fn get(&self, path: &str) -> Result<Json, EvidenceError> {
        let response = self.send(path, "application/vnd.github+json").await?;
        let body = Self::body(response, path, RESPONSE_LIMIT as u64).await?;
        load_strict(&body, RESPONSE_LIMIT)
            .map_err(|problem| EvidenceError::Unavailable(format!("GitHub GET {path}: not strict JSON: {problem}")))
    }
}

#[async_trait]
impl evidence_client::actions_api::ActionsApi for GitHubActions {
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError> {
        let prefix = format!("repos/{}", self.repository);
        let path = endpoint.strip_prefix(&prefix).filter(|path| path.starts_with('/'))
            .ok_or_else(|| EvidenceError::InvalidInput("Actions request names another repository".to_owned()))?;
        self.get(path).await
    }
}

#[async_trait]
impl RunArtifacts for GitHubActions {
    async fn run(&self, run: u64, attempt: Option<u64>) -> Result<Json, EvidenceError> {
        match attempt {
            Some(attempt) => self.get(&format!("/actions/runs/{run}/attempts/{attempt}")).await,
            None => self.get(&format!("/actions/runs/{run}")).await,
        }
    }

    async fn artifact_page(&self, run: u64, page: usize) -> Result<Json, EvidenceError> {
        self.get(&format!("/actions/runs/{run}/artifacts?per_page={PAGE_SIZE}&page={page}")).await
    }

    async fn attempt_jobs_page(&self, run: u64, attempt: u64, page: usize) -> Result<Json, EvidenceError> {
        self.get(&format!("/actions/runs/{run}/attempts/{attempt}/jobs?per_page={PAGE_SIZE}&page={page}")).await
    }

    async fn pull_request(&self, number: u64) -> Result<Json, EvidenceError> {
        self.get(&format!("/pulls/{number}")).await
    }

    async fn commit_pulls(&self, sha: &str) -> Result<Json, EvidenceError> {
        self.get(&format!("/commits/{sha}/pulls?per_page={PAGE_SIZE}")).await
    }

    async fn commit(&self, sha: &str) -> Result<Json, EvidenceError> {
        self.get(&format!("/git/commits/{sha}")).await
    }

    async fn branch_head(&self, branch: &str) -> Result<Json, EvidenceError> {
        self.get(&format!("/git/ref/heads/{branch}")).await
    }

    // No `event` filter: GitHub takes one event, and recovery wants pull
    // requests and `main`'s push, schedule, and dispatch runs alike.
    async fn recent_runs(&self, limit: usize) -> Result<Json, EvidenceError> {
        self.get(&format!("/actions/workflows/{WORKFLOW_FILE}/runs?status=completed&per_page={limit}")).await
    }

    /// GitHub answers with a redirect to signed storage; it is followed over
    /// HTTPS only, and the client drops the token on the cross-host hop.
    async fn download(&self, artifact: u64, limit: u64) -> Result<Vec<u8>, EvidenceError> {
        let path = format!("/actions/artifacts/{artifact}/zip");
        let response = self.send(&path, "application/vnd.github+json").await?;
        Self::body(response, &path, limit).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_http_api_is_refused() {
        let env = |name: &str| (name == "GITHUB_API_URL").then(|| "http://127.0.0.1:9".to_owned());
        assert!(matches!(GitHubActions::from_env("o/r", env), Err(EvidenceError::InvalidInput(_))));
    }

    #[test]
    fn an_unreachable_api_is_unavailable_not_an_answer() {
        let env = |name: &str| (name == "GITHUB_API_URL").then(|| "https://github.invalid".to_owned());
        let github = GitHubActions::from_env("o/r", env).expect("builds");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
        let error = runtime.block_on(github.get("/actions/runs/1/jobs")).expect_err("no such host");
        assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    }
}
