use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use reqwest::{Client, StatusCode};

use crate::canonical::{Json, load_strict};
use crate::contracts::{CutoverState, Document};
use crate::git_inputs::ObjectId;
use crate::keys::RepositoryContext;

use super::{MainAuthority, MainFileError};

const GITHUB_API: &str = "https://api.github.com";
const RESPONSE_LIMIT: usize = 2 * CutoverState::MAX_BYTES;

pub struct GitHubMain {
    client: Client,
    endpoint: String,
    token: Option<String>,
}

impl GitHubMain {
    pub fn new(token: Option<String>) -> Result<Self, MainFileError> {
        let tls = crate::storage::r2::tls_config().map_err(|error| MainFileError::Invalid(error.to_string()))?;
        let client = Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| MainFileError::Invalid(format!("creating the GitHub authority reader: {error}")))?;
        Ok(Self { client, endpoint: GITHUB_API.to_owned(), token: token.filter(|token| !token.is_empty()) })
    }

    async fn get(&self, path: &str) -> Result<Json, MainFileError> {
        let mut request = self.client.get(format!("{}{path}", self.endpoint))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "evidence-client");
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let invalid = |reason: &str| MainFileError::Invalid(format!("GitHub GET {path}: {reason}"));
        let transport = |error: reqwest::Error| {
            use std::error::Error as _;
            let mut cause = error.source();
            let mut invalid_transport = false;
            while let Some(current) = cause {
                invalid_transport |= current.is::<rustls::Error>() || current.downcast_ref::<std::io::Error>()
                    .is_some_and(|error| matches!(error.kind(), std::io::ErrorKind::InvalidData | std::io::ErrorKind::PermissionDenied));
                cause = current.source();
            }
            if !invalid_transport && (error.is_connect() || error.is_timeout()) {
                MainFileError::Disconnected(format!("GitHub GET {path}: transport unreachable"))
            } else {
                invalid("request or response body failed")
            }
        };
        let mut response = request.send().await.map_err(transport)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(MainFileError::Missing(format!("GitHub GET {path}: HTTP {}", response.status())));
        }
        if response.status() != StatusCode::OK {
            return Err(invalid(&format!("HTTP {}", response.status())));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(transport)? {
            if bytes.len() + chunk.len() > RESPONSE_LIMIT {
                return Err(invalid("response is too large"));
            }
            bytes.extend_from_slice(&chunk);
        }
        load_strict(&bytes, RESPONSE_LIMIT).map_err(|error| invalid(&error.to_string()))
    }
}

fn value<'a>(document: &'a Json, name: &str) -> Option<&'a Json> {
    document.as_object()?.get(name)
}

fn text<'a>(document: &'a Json, name: &str) -> Option<&'a str> {
    value(document, name)?.as_str()
}

#[async_trait]
impl MainAuthority for GitHubMain {
    async fn main_commit(&self, repository: &RepositoryContext) -> Result<ObjectId, MainFileError> {
        let name = &repository.full_name;
        let metadata = self.get(&format!("/repos/{name}")).await?;
        if value(&metadata, "id").and_then(Json::as_u64) != Some(repository.repository_id)
            || text(&metadata, "full_name") != Some(name)
            || text(&metadata, "default_branch") != Some("main")
        {
            return Err(MainFileError::Invalid("GitHub repository does not match the canonical repository and main branch".to_owned()));
        }
        let reference = self.get(&format!("/repos/{name}/git/ref/heads/main")).await?;
        let invalid = || MainFileError::Invalid("GitHub refs/heads/main did not identify the exact main commit".to_owned());
        if text(&reference, "ref") != Some("refs/heads/main") {
            return Err(invalid());
        }
        let object = value(&reference, "object").ok_or_else(invalid)?;
        if text(object, "type") != Some("commit") {
            return Err(invalid());
        }
        text(object, "sha").map(|sha| ObjectId(sha.to_owned())).ok_or_else(invalid)
    }

    async fn file(
        &self, repository: &RepositoryContext, commit: &ObjectId, path: &str,
    ) -> Result<Vec<u8>, MainFileError> {
        let invalid = || MainFileError::Invalid(format!("GitHub {path} at {}: invalid pinned file metadata or content", commit.0));
        let limit = match path {
            super::AUTHORITY_PATH => CutoverState::MAX_BYTES,
            crate::activation::PIN_PATH => crate::activation::PIN_MAX_BYTES,
            _ => return Err(invalid()),
        };
        if commit.to_raw().is_none() {
            return Err(invalid());
        }
        let file = self.get(&format!("/repos/{}/contents/{path}?ref={}", repository.full_name, commit.0)).await?;
        if text(&file, "path") != Some(path) || text(&file, "type") != Some("file")
            || text(&file, "encoding") != Some("base64")
        {
            return Err(invalid());
        }
        let size = value(&file, "size").and_then(Json::as_u64)
            .filter(|size| *size <= limit as u64).ok_or_else(invalid)?;
        let content: Vec<u8> = text(&file, "content").ok_or_else(invalid)?.bytes()
            .filter(|byte| *byte != b'\n' && *byte != b'\r').collect();
        let bytes = base64::engine::general_purpose::STANDARD.decode(&content).map_err(|_| invalid())?;
        let git_id = gix::objs::compute_hash(gix::hash::Kind::Sha1, gix::objs::Kind::Blob, &bytes)
            .map_err(|_| invalid())?;
        if bytes.len() as u64 != size || text(&file, "sha") != Some(git_id.to_hex().to_string().as_str()) {
            return Err(invalid());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn authority_http_pins_the_shipped_document_to_the_exact_main_commit() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let repository = RepositoryContext::rusty_biscuit();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = format!("http://{}", listener.local_addr().unwrap());
            let commit = "a".repeat(40);
            let bytes = include_bytes!("../../../../../.github/ci/evidence-authority.json");
            let sha = gix::objs::compute_hash(gix::hash::Kind::Sha1, gix::objs::Kind::Blob, bytes).unwrap();
            let prefix = format!("/repos/{}", repository.full_name);
            let path = super::super::AUTHORITY_PATH;
            let replies = [
                (prefix.clone(), serde_json::json!({
                    "id": repository.repository_id, "full_name": repository.full_name, "default_branch": "main",
                })),
                (format!("{prefix}/git/ref/heads/main"), serde_json::json!({
                    "ref": "refs/heads/main", "object": {"type": "commit", "sha": commit},
                })),
                (format!("{prefix}/contents/{path}?ref={commit}"), serde_json::json!({
                    "path": path, "type": "file", "encoding": "base64", "size": bytes.len(),
                    "sha": sha.to_hex().to_string(), "content": base64::engine::general_purpose::STANDARD.encode(bytes),
                })),
            ];
            let mock = tokio::spawn(async move {
                for (path, payload) in replies {
                    let (mut connection, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(connection.read_u8().await.unwrap());
                    }
                    assert!(String::from_utf8(request).unwrap().starts_with(&format!("GET {path} ")));
                    let payload = payload.to_string();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                        payload.len(),
                    );
                    connection.write_all(response.as_bytes()).await.unwrap();
                }
            });
            let client = Client::builder()
                .tls_backend_preconfigured(crate::storage::r2::tls_config().unwrap())
                .no_proxy().timeout(Duration::from_secs(2)).build().unwrap();
            let forge = GitHubMain { client, endpoint, token: None };
            let reading = super::super::read_authority(&forge, &repository, None).await;
            // The shipped document, whatever state main has committed: an
            // authority-only PR changes this file and nothing else.
            let shipped = CutoverState::load(bytes).unwrap();
            assert_eq!(reading.authority.as_str(), shipped.state, "{reading:?}");
            assert!(matches!(reading.source, super::super::AuthoritySource::CanonicalMain(_)), "{reading:?}");
            assert_eq!(reading.commit, Some(ObjectId(commit)));
            mock.await.unwrap();
        });
    }
}
