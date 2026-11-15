//! [`GixObjects`]: the production [`GitObjects`], reading a local repository's
//! object database through `gix`.

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

use async_trait::async_trait;

use super::objects::{CommitFields, parse_commit, parse_tree};
use super::{GitObjects, ObjectId, RawTreeEntry};
use crate::error::EvidenceError;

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
}
