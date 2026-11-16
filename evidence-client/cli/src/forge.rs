//! The GitHub REST facts the library's `Forge` seam reads: a pull request,
//! the pull requests merged into main (every page), main's tip, a tag's
//! peeled commit, and a tag's Release (drafts included).
//!
//! Mirrors `scripts/ci/release_path.py::GitHubForge`: the by-tag Release
//! endpoint omits drafts, so a miss there is confirmed against the paged
//! Release list before a Release is reported absent.

use std::time::Duration;

use async_trait::async_trait;
use evidence_client::git_inputs::ObjectId;
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::{EvidenceError, Forge};
use serde_json::Value;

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
        let tls = evidence_client::storage::r2::tls_config()?;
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

    /// The JSON body of `GET <path>`, or `None` for a 404.
    async fn get(&self, path: &str) -> Result<Option<Value>, EvidenceError> {
        let url = format!("{}/repos/{}{path}", self.api, self.repository);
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
        let path = format!("/git/ref/heads/{}", encode(branch));
        match self.get(&path).await? {
            None => Ok(None),
            Some(reference) => self.peel(member(&reference, "object", &path)?.clone(), &path).await.map(Some),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
