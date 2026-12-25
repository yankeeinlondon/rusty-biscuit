//! Fetch only the objects named by the verified inbox tree. The validator
//! reserves each blob's budget against metadata before its body is fetched.

use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::canonical::{Json, canonical};
use crate::contracts::CONTROL_DOCUMENT_LIMIT;
use crate::git_inputs::{CommitFields, GitObjects, ObjectId, ObjectKind, RawTreeEntry};
use crate::inbox::InboxObjects;
use crate::EvidenceError;

use super::{GitHubForge, InboxFields};

fn object_id(fields: InboxFields<'_>) -> Result<ObjectId, EvidenceError> {
    super::commit(fields.text("sha")?, "sha", fields.source)
}

enum Known {
    Commit,
    Tree,
    Blob(u64),
    Other,
}

pub(super) struct RemoteObjects<'a> {
    forge: &'a GitHubForge,
    git: &'a dyn GitObjects,
    objects: Mutex<BTreeMap<ObjectId, Known>>,
    metadata: Mutex<BTreeMap<ObjectId, Json>>,
}

impl<'a> RemoteObjects<'a> {
    pub(super) fn new(forge: &'a GitHubForge, git: &'a dyn GitObjects, commit: ObjectId) -> Self {
        Self {
            forge, git, objects: Mutex::new(BTreeMap::from([(commit, Known::Commit)])),
            metadata: Mutex::new(BTreeMap::new()),
        }
    }

    async fn load(&self, object: &ObjectId, object_type: &str) -> Result<Option<Json>, EvidenceError> {
        if let Some(known) = self.metadata.lock().expect("metadata lock").get(object).cloned() {
            return Ok(Some(known));
        }
        let path = format!("/git/{object_type}/{}", object.0);
        let Some((response, _)) = self.forge.inbox_get(&path, &[], None).await? else {
            return Ok(None);
        };
        if object_id(InboxFields { value: &response, source: &path })? != *object {
            return Err(EvidenceError::Integrity(format!("GitHub {path}: object SHA does not match the request")));
        }
        if canonical(&response).len() > CONTROL_DOCUMENT_LIMIT {
            return Err(EvidenceError::InvalidInput(format!("GitHub {path}: object metadata exceeds the size limit")));
        }
        self.metadata.lock().expect("metadata lock").insert(object.clone(), response.clone());
        Ok(Some(response))
    }
}

#[async_trait]
impl GitObjects for RemoteObjects<'_> {
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        let Some(response) = self.load(tree, "trees").await? else { return Ok(None) };
        let source = "GitHub inbox tree";
        let fields = InboxFields { value: &response, source };
        if fields.member("truncated")?.as_bool() != Some(false) {
            return Err(EvidenceError::InvalidInput("GitHub truncated the inbox tree".to_owned()));
        }
        let entries = fields.member("tree")?.as_array().ok_or_else(|| fields.invalid("tree"))?;
        let mut known = self.objects.lock().expect("object metadata lock");
        let mut result = Vec::with_capacity(entries.len());
        for entry in entries {
            let fields = InboxFields { value: entry, source };
            let mode = u32::from_str_radix(fields.text("mode")?, 8).map_err(|_| fields.invalid("mode"))?;
            let id = object_id(fields)?;
            let object = match (mode, fields.text("type")?) {
                (0o040000, "tree") => Known::Tree,
                (0o100644, "blob") => Known::Blob(fields.member("size")?.as_u64().ok_or_else(|| fields.invalid("size"))?),
                _ => Known::Other,
            };
            known.entry(id.clone()).or_insert(object);
            result.push(RawTreeEntry { mode, id, name: fields.text("path")?.as_bytes().to_vec() });
        }
        Ok(Some(result))
    }

    async fn blob(&self, object: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        let size = match self.objects.lock().expect("object metadata lock").get(object) {
            Some(Known::Blob(size)) => *size,
            _ => return Ok(None),
        };
        let path = format!("/git/blobs/{}", object.0);
        let url = format!("{}/repos/{}{path}", self.forge.api, self.forge.repository);
        let unavailable = |why| EvidenceError::Unavailable(format!("GitHub GET {path}: {why}"));
        let mut request = self.forge.client.get(url)
            .header("Accept", "application/vnd.github.raw+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "evidence-client");
        if let Some(token) = &self.forge.token {
            request = request.bearer_auth(token);
        }
        let mut response = request.send().await.map_err(|error| unavailable(error.without_url().to_string()))?;
        if !response.status().is_success() {
            return Err(unavailable(format!("HTTP {}", response.status())));
        }
        if response.content_length().is_some_and(|length| length != size) {
            return Err(EvidenceError::Integrity(format!("{path}: wrong response content length")));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| unavailable(error.without_url().to_string()))? {
            if (bytes.len() as u64).saturating_add(chunk.len() as u64) > size {
                return Err(EvidenceError::Integrity(format!("{path}: exceeds the declared object size")));
            }
            bytes.extend_from_slice(&chunk);
        }
        let actual = gix::objs::compute_hash(gix::hash::Kind::Sha1, gix::objs::Kind::Blob, &bytes)
            .map_err(|error| EvidenceError::Integrity(format!("{path}: {error}")))?;
        if object.to_raw().is_none_or(|expected| actual.as_bytes() != expected) || bytes.len() as u64 != size {
            return Err(EvidenceError::Integrity(format!("{path}: raw object does not match its Git identity and size")));
        }
        Ok(Some(bytes))
    }

    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        self.git.commit_tree(commit).await
    }

    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        self.git.is_ancestor(ancestor, descendant).await
    }
}

#[async_trait]
impl InboxObjects for RemoteObjects<'_> {
    async fn inbox_commit(&self, id: &ObjectId) -> Result<Option<CommitFields>, EvidenceError> {
        let Some(response) = self.load(id, "commits").await? else { return Ok(None) };
        let source = "GitHub inbox commit";
        let fields = InboxFields { value: &response, source };
        let tree = object_id(fields.object("tree")?)?;
        let parents = fields.member("parents")?.as_array().ok_or_else(|| fields.invalid("parents"))?
            .iter().map(|value| object_id(InboxFields { value, source })).collect::<Result<Vec<_>, _>>()?;
        let mut known = self.objects.lock().expect("object metadata lock");
        known.entry(tree.clone()).or_insert(Known::Tree);
        for parent in &parents {
            known.entry(parent.clone()).or_insert(Known::Commit);
        }
        Ok(Some(CommitFields { tree, parents }))
    }

    async fn inbox_header(&self, id: &ObjectId) -> Result<Option<(ObjectKind, u64)>, EvidenceError> {
        let (kind, endpoint) = match self.objects.lock().expect("object metadata lock").get(id) {
            Some(Known::Blob(size)) => return Ok(Some((ObjectKind::Blob, *size))),
            Some(Known::Commit) => (ObjectKind::Commit, "commits"),
            Some(Known::Tree) => (ObjectKind::Tree, "trees"),
            _ => return Ok(None),
        };
        Ok(self.load(id, endpoint).await?.map(|data| (kind, canonical(&data).len() as u64)))
    }
}
