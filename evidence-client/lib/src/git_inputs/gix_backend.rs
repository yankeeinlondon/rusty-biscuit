//! [`GixObjects`]: the production [`GitObjects`], reading a local repository's
//! object database through `gix`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use async_trait::async_trait;

use super::objects::{CommitFields, ObjectKind, parse_commit, parse_tree};
use super::{GitObjects, ObjectId, RawTreeEntry};
use crate::error::EvidenceError;
use crate::inbox::InboxObjects;

/// Committed objects of one local repository. Only the object database is
/// read; the index and the working tree never are.
///
/// Reads are synchronous inside the async methods: they are local and short,
/// and the library carries no runtime of its own.
pub struct GixObjects {
    repository: gix::ThreadSafeRepository,
}

impl GixObjects {
    /// Open the repository at `path`, its work tree or its `.git` directory.
    /// The caller names the repository; nothing is discovered from the current
    /// directory or the environment, and system and global Git configuration
    /// are ignored. A repository owned by another user is refused, as `sniff`
    /// refuses it.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] when `path` is not an openable, trusted
    /// repository.
    pub fn open(path: &Path) -> Result<Self, EvidenceError> {
        let options = gix::open::Options::isolated().bail_if_untrusted(true);
        let repository = gix::ThreadSafeRepository::open_opts(path, options).map_err(|error| {
            EvidenceError::InvalidInput(format!("open Git repository {}: {error}", path.display()))
        })?;
        Ok(Self { repository })
    }

    /// An object's kind and bytes, or `None` when absent.
    fn read(&self, id: &ObjectId) -> Result<Option<(gix::object::Kind, Vec<u8>)>, EvidenceError> {
        let Some(raw) = id.to_raw() else {
            return Ok(None);
        };
        let repository = self.repository.to_thread_local();
        let object = repository
            .try_find_object(gix::ObjectId::from_bytes_or_panic(&raw))
            .map_err(|error| EvidenceError::Unavailable(format!("read Git object {}: {error}", id.0)))?;
        Ok(object.map(|object| (object.kind, object.detach().data)))
    }

    /// What `name` names, as `git rev-parse --verify` answers for the two
    /// spellings callers pass: a full 40-hex object ID (any case; returned
    /// lowercased and, like Git, not looked up), or a reference (`HEAD`, a
    /// full ref, or a short name Git's lookup rules expand) peeled to the
    /// object it finally names. `None` for anything else, including an
    /// abbreviated ID or a `~`/`^` suffix.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::Unavailable`] when the reference store cannot be read.
    pub fn resolve(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError> {
        if name.len() == 40 && name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(Some(ObjectId(name.to_ascii_lowercase())));
        }
        if name.is_empty() || name.contains(['~', '^', ':', '@']) {
            return Ok(None);
        }
        let repository = self.repository.to_thread_local();
        let unavailable = |error: &dyn std::fmt::Display| EvidenceError::Unavailable(format!("resolve {name}: {error}"));
        let Ok(found) = repository.try_find_reference(name) else {
            // An invalid reference name names nothing.
            return Ok(None);
        };
        match found {
            Some(mut reference) => {
                let id = reference.peel_to_id().map_err(|error| unavailable(&error))?;
                Ok(Some(ObjectId(id.detach().to_hex().to_string())))
            }
            None => Ok(None),
        }
    }

    /// Every local branch and remote-tracking reference, peeled, as
    /// `(full name, commit)` sorted by name, branches first.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::Unavailable`] when the reference store cannot be read.
    pub fn branch_references(&self) -> Result<Vec<(String, ObjectId)>, EvidenceError> {
        let repository = self.repository.to_thread_local();
        let unavailable = |error: &dyn std::fmt::Display| EvidenceError::Unavailable(format!("list references: {error}"));
        let platform = repository.references().map_err(|error| unavailable(&error))?;
        let mut found = Vec::new();
        for iterator in [platform.local_branches(), platform.remote_branches()] {
            let mut group = Vec::new();
            for reference in iterator.map_err(|error| unavailable(&error))? {
                let mut reference = reference.map_err(|error| unavailable(&error))?;
                let name = reference.name().as_bstr().to_string();
                // A symbolic `refs/remotes/origin/HEAD` names a branch already listed.
                if name.ends_with("/HEAD") {
                    continue;
                }
                if let Ok(id) = reference.peel_to_id() {
                    group.push((name, ObjectId(id.detach().to_hex().to_string())));
                }
            }
            group.sort();
            found.extend(group);
        }
        Ok(found)
    }

    /// A commit object's raw bytes; `None` when absent or not a commit.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::Unavailable`] when the object database cannot be read.
    pub fn commit_object(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(match self.read(id)? {
            Some((gix::object::Kind::Commit, data)) => Some(data),
            _ => None,
        })
    }

    /// Write the protocol tree and synthetic commit without modifying a ref,
    /// index, working tree, or any ambient author metadata.
    pub(crate) fn write_inbox_objects(
        &self, parent: &ObjectId, members: &BTreeMap<String, Vec<u8>>,
    ) -> Result<ObjectId, EvidenceError> {
        let raw = parent.to_raw().ok_or_else(|| EvidenceError::InvalidInput("invalid inbox parent ID".to_owned()))?;
        let repository = self.repository.to_thread_local();
        let parent = gix::ObjectId::from_bytes_or_panic(&raw);
        let unavailable = |error: &dyn std::fmt::Display| EvidenceError::Unavailable(format!("write Git inbox objects: {error}"));
        let entry = |name: &str, mode: gix::objs::tree::EntryKind, oid| gix::objs::tree::Entry {
            mode: mode.into(), filename: name.into(), oid,
        };
        let write_tree = |mut entries: Vec<gix::objs::tree::Entry>| {
            entries.sort();
            repository.write_object(gix::objs::Tree { entries })
                .map(|id| id.detach()).map_err(|error| unavailable(&error))
        };
        use gix::objs::tree::EntryKind::{Blob, Tree};
        let mut collections = Vec::new();
        let mut blobs = Vec::new();
        let mut root = Vec::new();
        for (path, bytes) in members {
            let id = repository.write_blob(bytes).map_err(|error| unavailable(&error))?.detach();
            if let Some(name) = path.strip_prefix("collections/") {
                collections.push(entry(name, Blob, id));
            } else if let Some(name) = path.strip_prefix("blobs/sha256/") {
                blobs.push(entry(name, Blob, id));
            } else {
                root.push(entry(path, Blob, id));
            }
        }
        root.push(entry("collections", Tree, write_tree(collections)?));
        if !blobs.is_empty() {
            let sha256 = entry("sha256", Tree, write_tree(blobs)?);
            root.push(entry("blobs", Tree, write_tree(vec![sha256])?));
        }
        let tree = write_tree(root)?;
        let signature = gix::actor::Signature {
            name: "Evidence Client".into(), email: "evidence-client@invalid".into(), ..Default::default()
        };
        let commit = gix::objs::Commit {
            tree, parents: [parent].into_iter().collect(), author: signature.clone(), committer: signature,
            encoding: None, message: "CI evidence submission\n".into(), extra_headers: Vec::new(),
        };
        repository.write_object(commit).map(|id| ObjectId(id.to_hex().to_string())).map_err(|error| unavailable(&error))
    }

    fn malformed(id: &ObjectId, kind: &str) -> EvidenceError {
        EvidenceError::Malformed { key: format!("git:{}", id.0), reason: format!("unparsable {kind} object") }
    }

    fn commit(&self, id: &ObjectId) -> Result<Option<CommitFields>, EvidenceError> {
        match self.read(id)? {
            Some((gix::object::Kind::Commit, data)) => {
                parse_commit(&data).map(Some).ok_or_else(|| Self::malformed(id, "commit"))
            }
            _ => Ok(None),
        }
    }
}

#[async_trait]
impl GitObjects for GixObjects {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.commit(commit)?.map(|fields| fields.tree))
    }

    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        match self.read(tree)? {
            Some((gix::object::Kind::Tree, data)) => {
                parse_tree(&data).map(Some).ok_or_else(|| Self::malformed(tree, "tree"))
            }
            _ => Ok(None),
        }
    }

    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        match self.read(id)? {
            Some((gix::object::Kind::Blob, data)) => Ok(Some(data)),
            _ => Ok(None),
        }
    }

    /// A breadth-first walk of `descendant`'s history. Any commit the walk
    /// has to read but cannot (a shallow boundary, a missing parent) makes
    /// the answer `None`, unless `ancestor` was already found.
    async fn is_ancestor(
        &self,
        ancestor: &ObjectId,
        descendant: &ObjectId,
    ) -> Result<Option<bool>, EvidenceError> {
        if self.commit(ancestor)?.is_none() {
            return Ok(None);
        }
        let mut seen = BTreeSet::from([descendant.clone()]);
        let mut queue = VecDeque::from([descendant.clone()]);
        let mut incomplete = false;
        while let Some(id) = queue.pop_front() {
            if &id == ancestor {
                return Ok(Some(true));
            }
            let Some(fields) = self.commit(&id)? else {
                incomplete = true;
                continue;
            };
            for parent in fields.parents {
                if seen.insert(parent.clone()) {
                    queue.push_back(parent);
                }
            }
        }
        Ok((!incomplete).then_some(false))
    }

    async fn commit_parents(&self, commit: &ObjectId) -> Result<Option<Vec<ObjectId>>, EvidenceError> {
        Ok(self.commit(commit)?.map(|fields| fields.parents))
    }
}

#[async_trait]
impl InboxObjects for GixObjects {
    async fn inbox_commit(&self, id: &ObjectId) -> Result<Option<CommitFields>, EvidenceError> {
        let Some(data) = self.commit_object(id)? else { return Ok(None) };
        let trees = data.split(|byte| *byte == b'\n').take_while(|line| !line.is_empty())
            .filter(|line| line.starts_with(b"tree ")).count();
        if trees != 1 {
            return Err(Self::malformed(id, "inbox commit"));
        }
        parse_commit(&data).map(Some).ok_or_else(|| Self::malformed(id, "inbox commit"))
    }

    async fn inbox_header(&self, id: &ObjectId) -> Result<Option<(ObjectKind, u64)>, EvidenceError> {
        let Some(raw) = id.to_raw() else { return Ok(None) };
        let repository = self.repository.to_thread_local();
        let header = repository.try_find_header(gix::ObjectId::from_bytes_or_panic(&raw))
            .map_err(|error| EvidenceError::Unavailable(format!("read Git object header {}: {error}", id.0)))?;
        Ok(header.map(|header| {
            let kind = match header.kind() {
                gix::object::Kind::Blob => ObjectKind::Blob,
                gix::object::Kind::Tree => ObjectKind::Tree,
                gix::object::Kind::Commit => ObjectKind::Commit,
                gix::object::Kind::Tag => ObjectKind::Tag,
            };
            (kind, header.size())
        }))
    }
}
