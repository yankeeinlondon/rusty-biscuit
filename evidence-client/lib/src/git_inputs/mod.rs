//! Committed-input identity: which Git tree entries and recipes a gate reads,
//! hashed from committed objects rather than checkout bytes.
//!
//! This is the only implementation of the identity: the planner writes what
//! it refines into a plan, evidence readers recompute it, and the Git-note
//! scripts ask for it through `ci-planner notes-helper`. The shared tables
//! come from `scripts/ci/gate-input-policy.json` ([`policy`]). See
//! `evidence-client/docs/input-identity.md`.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

mod gix_backend;
mod identity;
pub mod just;
mod ls_tree;
mod objects;
mod policy;
pub mod routes;

use async_trait::async_trait;

use crate::error::EvidenceError;

pub use gix_backend::GixObjects;
#[cfg(feature = "test-fixtures")]
pub use identity::v1 as identity_v1;
pub use identity::{
    CellInputs, InputIdentity, PackageClosure, Unproved, cell_inputs, committed_routes, gate_input_identity,
    path_identity, refined_inputs,
};
pub use ls_tree::{Listing, ls_tree, quote_path};
pub use objects::{CommitFields, LooseObject, ObjectKind, parse_commit, parse_loose, parse_tree};
#[cfg(feature = "test-fixtures")]
pub use policy::install_for_replay;
pub use policy::{
    GateInputPolicy, IDENTITY_ALGORITHM, POLICY_JSON, POLICY_SCHEMA_VERSION, gate_global_inputs, planner_gate_of, policy, policy_digest,
};

/// A 40-hex SHA-1 object ID, lowercase.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub String);

impl ObjectId {
    /// The hex form of a 20-byte binary ID, as tree objects store it.
    pub fn from_raw(raw: &[u8; 20]) -> Self {
        Self(to_hex(raw))
    }

    /// The 20 binary bytes, or `None` unless this is 40 lowercase hex digits.
    pub fn to_raw(&self) -> Option<[u8; 20]> {
        let hex = self.0.as_bytes();
        if hex.len() != 40 {
            return None;
        }
        let mut raw = [0_u8; 20];
        for (index, pair) in hex.chunks(2).enumerate() {
            raw[index] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        Some(raw)
    }
}

fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

fn to_hex(raw: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(raw.len() * 2);
    for byte in raw {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// One tree entry exactly as Git stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Octal mode as Git prints it (`100644`, `100755`, `120000`, `040000`).
    pub mode: String,
    pub kind: String,
    pub id: ObjectId,
}

/// One entry of a tree object, undecoded: `mode` is the octal number the tree
/// stores (which Git canonicalizes before printing, see [`Self::canonical_mode`])
/// and `name` the raw bytes, which need not be UTF-8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTreeEntry {
    pub mode: u32,
    pub name: Vec<u8>,
    pub id: ObjectId,
}

const S_IFMT: u32 = 0o170000;
const S_IFDIR: u32 = 0o040000;
const S_IFREG: u32 = 0o100000;
const S_IFLNK: u32 = 0o120000;
const S_IFGITLINK: u32 = 0o160000;

impl RawTreeEntry {
    /// The mode `git ls-tree` prints: Git's `canon_mode`, so a legacy
    /// `100664` reads as `100644` and any unknown type as a gitlink.
    pub fn canonical_mode(&self) -> u32 {
        match self.mode & S_IFMT {
            S_IFREG => S_IFREG | if self.mode & 0o100 != 0 { 0o755 } else { 0o644 },
            S_IFLNK => S_IFLNK,
            S_IFDIR => S_IFDIR,
            _ => S_IFGITLINK,
        }
    }

    /// `tree`, `commit` (a submodule), or `blob` (files and symlinks).
    pub fn kind(&self) -> &'static str {
        match self.canonical_mode() {
            S_IFDIR => "tree",
            S_IFGITLINK => "commit",
            _ => "blob",
        }
    }

    pub fn is_tree(&self) -> bool {
        self.canonical_mode() == S_IFDIR
    }
}

/// Finish a read whose [`GitObjects`] answers synchronously, as
/// [`GixObjects`] does, in a caller that runs no async runtime.
///
/// # Panics
///
/// When the reader has to wait for something.
pub fn read_now<T>(read: impl Future<Output = T>) -> T {
    match pin!(read).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("read_now was given a reader that waits"),
    }
}

/// Read access to committed Git objects. `Ok(None)` means the object is not
/// in the repository the reader can see, which leaves an equivalence unproved
/// rather than failing the evaluation. `Err` is reserved for a reader that
/// could not answer at all (I/O, a corrupt object).
#[async_trait]
pub trait GitObjects: Send + Sync {
    /// The root tree of `commit`; `None` when `commit` is absent or not a
    /// commit.
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError>;
    /// A tree's entries in stored order; `None` when `tree` is absent or not a
    /// tree.
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError>;
    /// A blob's bytes.
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError>;
    /// Whether `ancestor` is reachable from `descendant` (a commit is its own
    /// ancestor). `None` when either commit, or a commit the walk needs, is
    /// unavailable.
    async fn is_ancestor(
        &self,
        ancestor: &ObjectId,
        descendant: &ObjectId,
    ) -> Result<Option<bool>, EvidenceError>;

    /// A commit's parents, in order. `None` when `commit` is absent, or when
    /// this reader cannot walk history at all (the default): a caller
    /// enumerating ancestry must then treat its enumeration as incomplete.
    async fn commit_parents(&self, commit: &ObjectId) -> Result<Option<Vec<ObjectId>>, EvidenceError> {
        let _ = commit;
        Ok(None)
    }

    /// The entry at repository-relative `path` (`/`-separated) in `commit`'s
    /// tree. `None` when the path is absent or an object on the way is.
    async fn tree_entry(
        &self,
        commit: &ObjectId,
        path: &str,
    ) -> Result<Option<TreeEntry>, EvidenceError> {
        let Some(mut tree) = self.commit_tree(commit).await? else {
            return Ok(None);
        };
        let components: Vec<String> =
            path.split('/').filter(|part| !part.is_empty()).map(str::to_owned).collect();
        for (index, component) in components.iter().enumerate() {
            let Some(entries) = self.tree(&tree).await? else {
                return Ok(None);
            };
            let Some(entry) = entries.into_iter().find(|entry| entry.name == component.as_bytes())
            else {
                return Ok(None);
            };
            if index + 1 == components.len() {
                return Ok(Some(TreeEntry {
                    mode: format!("{:06o}", entry.canonical_mode()),
                    kind: entry.kind().to_owned(),
                    id: entry.id,
                }));
            }
            if !entry.is_tree() {
                return Ok(None);
            }
            tree = entry.id;
        }
        Ok(None)
    }
}
