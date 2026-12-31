//! A scripted GitHub for protected-reader tests: canned attempt facts,
//! exact-attempt job pages, an artifact listing with real zip archives, the
//! `main` tip, and commit trees. Pair it with [`super::Commits`] for
//! ancestry and [`super::memory::MemoryStore`] for storage.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::sync::Mutex;

use async_trait::async_trait;
use evidence_client::EvidenceError;
use evidence_client::canonical::{Json, load_strict};
use evidence_client::hosted::{PAGE_SIZE, RunArtifacts};
use serde_json::{Value, json};

pub fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

/// A stored (uncompressed) zip of `members`.
pub fn zip(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in members {
        writer.start_file(*name, options).expect("member");
        writer.write_all(bytes).expect("bytes");
    }
    writer.finish().expect("archive").into_inner()
}

/// A finished, successful job of `run_attempt`.
pub fn job(id: u64, name: &str, run_attempt: u64) -> Value {
    json!({
        "id": id, "name": name, "run_attempt": run_attempt, "status": "completed", "conclusion": "success",
        "started_at": "2026-11-20T10:00:05Z", "completed_at": "2026-11-20T10:01:00Z",
        "html_url": format!("https://github.com/o/r/actions/runs/1/job/{id}"),
    })
}

pub struct StubForge {
    /// Attempt to its `/actions/runs/{run}/attempts/{attempt}` document.
    attempts: BTreeMap<u64, Value>,
    jobs: BTreeMap<u64, Vec<Value>>,
    listing: Vec<Value>,
    archives: BTreeMap<u64, Vec<u8>>,
    tip: String,
    trees: BTreeMap<String, String>,
    downloads: Mutex<Vec<u64>>,
}

impl StubForge {
    /// A forge serving `run` (whose `run_attempt` names its attempt).
    pub fn new(run: Value) -> Self {
        Self {
            attempts: BTreeMap::new(),
            jobs: BTreeMap::new(),
            listing: Vec::new(),
            archives: BTreeMap::new(),
            tip: String::new(),
            trees: BTreeMap::new(),
            downloads: Mutex::new(Vec::new()),
        }
        .attempt(run)
    }

    /// Another attempt's facts.
    pub fn attempt(mut self, run: Value) -> Self {
        let attempt = run["run_attempt"].as_u64().expect("run_attempt");
        self.attempts.insert(attempt, run);
        self
    }

    pub fn jobs(mut self, attempt: u64, jobs: Vec<Value>) -> Self {
        self.jobs.insert(attempt, jobs);
        self
    }

    /// Lists `name` under the first attempt's run and head, with GitHub's
    /// digest of its archive.
    pub fn artifact(self, name: &str, members: &[(&str, &[u8])]) -> Self {
        self.artifact_with(name, members, |_| {})
    }

    /// [`Self::artifact`], with `edit` applied to its listing entry.
    pub fn artifact_with(mut self, name: &str, members: &[(&str, &[u8])], edit: impl FnOnce(&mut Value)) -> Self {
        let run = self.attempts.values().next().expect("a run").clone();
        let id = self.listing.len() as u64 + 1;
        let archive = zip(members);
        let mut entry = json!({
            "id": id, "name": name, "size_in_bytes": archive.len(), "expired": false,
            "digest": format!("sha256:{}", biscuit_hash::sha256_hash_bytes(&archive)),
            "workflow_run": {"id": run["id"], "head_sha": run["head_sha"]},
        });
        edit(&mut entry);
        self.listing.push(entry);
        self.archives.insert(id, archive);
        self
    }

    pub fn tip(mut self, sha: &str) -> Self {
        self.tip = sha.to_owned();
        self
    }

    pub fn tree(mut self, commit: &str, tree: &str) -> Self {
        self.trees.insert(commit.to_owned(), tree.to_owned());
        self
    }

    /// Artifact IDs downloaded so far, in order.
    pub fn downloads(&self) -> Vec<u64> {
        self.downloads.lock().expect("lock").clone()
    }
}

fn unavailable(what: String) -> EvidenceError {
    EvidenceError::Unavailable(format!("stub forge: {what}"))
}

/// Page `page` (from 1) of `items`.
fn page_of(items: &[Value], page: usize) -> Vec<Value> {
    items.iter().skip((page - 1) * PAGE_SIZE).take(PAGE_SIZE).cloned().collect()
}

#[async_trait]
impl RunArtifacts for StubForge {
    async fn run(&self, _: u64, attempt: Option<u64>) -> Result<Json, EvidenceError> {
        let found = match attempt {
            Some(attempt) => self.attempts.get(&attempt),
            None => self.attempts.values().next_back(),
        };
        found.map(lossless).ok_or_else(|| unavailable(format!("no attempt {attempt:?}")))
    }
    async fn artifact_page(&self, _: u64, page: usize) -> Result<Json, EvidenceError> {
        Ok(lossless(&json!({"total_count": self.listing.len(), "artifacts": page_of(&self.listing, page)})))
    }
    async fn attempt_jobs_page(&self, _: u64, attempt: u64, page: usize) -> Result<Json, EvidenceError> {
        let jobs = self.jobs.get(&attempt).map(Vec::as_slice).unwrap_or_default();
        Ok(lossless(&json!({"total_count": jobs.len(), "jobs": page_of(jobs, page)})))
    }
    async fn pull_request(&self, number: u64) -> Result<Json, EvidenceError> {
        Err(unavailable(format!("no pull request {number}")))
    }
    async fn commit_pulls(&self, _: &str) -> Result<Json, EvidenceError> {
        Ok(lossless(&json!([])))
    }
    async fn commit(&self, sha: &str) -> Result<Json, EvidenceError> {
        let tree = self.trees.get(sha).ok_or_else(|| unavailable(format!("no commit {sha}")))?;
        Ok(lossless(&json!({"sha": sha, "tree": {"sha": tree}})))
    }
    async fn branch_head(&self, branch: &str) -> Result<Json, EvidenceError> {
        Ok(lossless(&json!({"ref": format!("refs/heads/{branch}"), "object": {"sha": self.tip, "type": "commit"}})))
    }
    async fn recent_runs(&self, _: usize) -> Result<Json, EvidenceError> {
        Ok(lossless(&json!({"workflow_runs": []})))
    }
    async fn download(&self, artifact: u64, _: u64) -> Result<Vec<u8>, EvidenceError> {
        self.downloads.lock().expect("lock").push(artifact);
        self.archives.get(&artifact).cloned().ok_or_else(|| unavailable(format!("no archive {artifact}")))
    }
}
