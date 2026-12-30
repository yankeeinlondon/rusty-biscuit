//! The inputs of a comparison besides the two commits.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gix::ObjectId;

/// What one repository contributes to a comparison, read once before any
/// count and never read again.
///
/// Whoever builds one guarantees that every field was read completely: a ref
/// store or object format the reader cannot handle, or a malformed record, is
/// an error and not an absent value. Paths are absolute.
#[derive(Debug)]
pub(crate) struct RepositorySnapshot {
    /// For in-process object reads. It applies the source's own history
    /// overrides, so it is usable for history only when this snapshot has none.
    pub(crate) repository: gix::ThreadSafeRepository,
    pub(crate) object_hash: gix::hash::Kind,
    /// The selected checkout's Git directory; equal to `common_dir` outside a
    /// linked worktree.
    pub(crate) git_dir: PathBuf,
    pub(crate) common_dir: PathBuf,
    /// `None` for a bare repository.
    pub(crate) work_tree: Option<PathBuf>,
    /// The repository's own store first, then every alternate, as
    /// `object_stores::resolve` returns them.
    pub(crate) object_stores: Vec<PathBuf>,
    /// The selected worktree's effective configuration, includes resolved.
    pub(crate) config: gix::config::File,
    /// Active replacements, original to direct replacement. Empty when
    /// `core.useReplaceRefs` disables them. Chains are kept as they are.
    pub(crate) replacements: BTreeMap<ObjectId, ObjectId>,
    /// The common directory's `shallow` file; `None` when there is none.
    pub(crate) shallow: Option<Vec<u8>>,
    /// The common directory's `info/grafts` file; `None` when there is none.
    pub(crate) grafts: Option<Vec<u8>>,
    /// Whether missing objects could be fetched from a promisor remote.
    pub(crate) has_promisor: bool,
}

impl RepositorySnapshot {
    /// The directories whose contents the compared repository controls.
    pub(crate) fn repository_roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.git_dir.clone(), self.common_dir.clone()];
        roots.extend(self.work_tree.clone());
        roots
    }
}
