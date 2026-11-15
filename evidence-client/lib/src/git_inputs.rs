//! Committed-input identity: which Git tree entries and recipes a gate reads,
//! hashed from committed objects rather than checkout bytes.

use async_trait::async_trait;

use crate::error::EvidenceError;

/// A 40-hex SHA-1 object ID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub String);

/// One tree entry exactly as Git stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Octal mode as Git prints it (`100644`, `100755`, `120000`, `040000`).
    pub mode: String,
    pub kind: String,
    pub id: ObjectId,
}

/// Read access to committed Git objects. `Ok(None)` means the object is not
/// in the repository the reader can see, which leaves an equivalence unproved
/// rather than failing the evaluation.
#[async_trait]
pub trait GitObjects: Send + Sync {
    /// The root tree of `commit`.
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError>;
    /// The entry at repository-relative `path` in `commit`'s tree.
    async fn tree_entry(
        &self,
        commit: &ObjectId,
        path: &str,
    ) -> Result<Option<TreeEntry>, EvidenceError>;
    /// A blob's bytes.
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError>;
    /// Whether `ancestor` is reachable from `descendant` (a commit is its own
    /// ancestor). `None` when either commit is unavailable.
    async fn is_ancestor(
        &self,
        ancestor: &ObjectId,
        descendant: &ObjectId,
    ) -> Result<Option<bool>, EvidenceError>;
}
