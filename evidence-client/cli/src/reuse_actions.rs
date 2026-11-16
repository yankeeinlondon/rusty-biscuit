//! The GitHub Actions REST reads whole-run reuse and anchor certification
//! make (`reuse::ActionsApi`), and the checkout's `HEAD` through `git`
//! (`reuse::CheckoutRevisions`), as `reuse_validation.py` read them through
//! `gh api` and `git rev-parse`.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use evidence_client::EvidenceError;
use evidence_client::canonical::{Json, load_strict};
use evidence_client::git_inputs::ObjectId;
use evidence_client::reuse::{ActionsApi, CheckoutRevisions};

/// The largest API answer read; a page of 100 jobs or runs is far smaller.
const RESPONSE_LIMIT: usize = 16 * 1024 * 1024;

pub struct GitHubActions {
    client: reqwest::Client,
    api: String,
    token: Option<String>,
}

impl GitHubActions {
    /// The API at `GITHUB_API_URL` (default `https://api.github.com`), with
    /// `GITHUB_TOKEN` or `GH_TOKEN` when set.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for an API URL that is not `https://`; `Unavailable`
    /// when the HTTP client cannot be built.
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> Result<Self, EvidenceError> {
        let api = env("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".to_owned());
        if !api.starts_with("https://") {
            return Err(EvidenceError::InvalidInput("GITHUB_API_URL must be an https:// URL".to_owned()));
        }
        let tls = evidence_client::storage::r2::tls_config()?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| EvidenceError::Unavailable(format!("the GitHub client: {error}")))?;
        Ok(Self {
            client,
            api: api.trim_end_matches('/').to_owned(),
            token: env("GITHUB_TOKEN").or_else(|| env("GH_TOKEN")).filter(|token| !token.is_empty()),
        })
    }
}

#[async_trait]
impl ActionsApi for GitHubActions {
    /// Any answer but a 2xx JSON body, a 404 included, is `Unavailable`:
    /// every caller treats an unanswerable lookup as "run normal CI".
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError> {
        let unavailable = |detail: String| EvidenceError::Unavailable(format!("GitHub GET {endpoint}: {detail}"));
        let mut request = self
            .client
            .get(format!("{}/{}", self.api, endpoint.trim_start_matches('/')))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "evidence-client");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let response = request.send().await.map_err(|error| unavailable(error.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(unavailable(format!("HTTP {status}")));
        }
        let body = response.bytes().await.map_err(|error| unavailable(error.to_string()))?;
        load_strict(&body, RESPONSE_LIMIT).map_err(|problem| unavailable(format!("not JSON: {problem}")))
    }
}

/// `git rev-parse --verify <spelling>` in one checkout.
pub struct GitCheckout {
    pub repo: PathBuf,
}

#[async_trait]
impl CheckoutRevisions for GitCheckout {
    async fn revision(&self, spelling: &str) -> Result<ObjectId, EvidenceError> {
        let output = std::process::Command::new("git")
            .args(["rev-parse", "--verify", spelling])
            .current_dir(&self.repo)
            .output()
            .map_err(|error| EvidenceError::Unavailable(format!("git rev-parse {spelling}: {error}")))?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let full = text.len() == 40 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        if !output.status.success() || !full {
            return Err(EvidenceError::Unavailable(format!(
                "git rev-parse {spelling} in {}: {}",
                self.repo.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(ObjectId(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_http_api_url_is_invalid_input() {
        let env = |name: &str| (name == "GITHUB_API_URL").then(|| "http://api.github.invalid".to_owned());
        let error = GitHubActions::from_env(env).err().expect("refused");
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    }

    #[test]
    fn an_unreachable_api_is_unavailable_not_a_decision() {
        let env = |name: &str| (name == "GITHUB_API_URL").then(|| "https://github.invalid".to_owned());
        let api = GitHubActions::from_env(env).expect("builds");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
        let error = runtime.block_on(api.get("repos/o/r/commits/x/pulls")).expect_err("no such host");
        assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    }

    #[test]
    fn a_checkout_that_cannot_be_read_has_no_revision() {
        // A missing directory, so an ambient `GIT_DIR` (a hook's) cannot
        // supply a repository.
        let dir = tempfile::tempdir().expect("dir");
        let checkout = GitCheckout { repo: dir.path().join("absent") };
        let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");
        let result = runtime.block_on(checkout.revision("HEAD"));
        assert!(matches!(result, Err(EvidenceError::Unavailable(_))), "{result:?}");
    }
}
