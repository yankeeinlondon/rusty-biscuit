//! The per-environment note refs and the notes they hold, read through
//! [`GitObjects`] and [`Revisions`] only: nothing here writes a ref.
//!
//! Only `{prefix}{environment}` names are resolved, so any other ref under
//! a note prefix is never read.

use async_trait::async_trait;

use crate::contracts::{ENVIRONMENTS, NOTE_REF_PREFIXES, NoteRef};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, GixObjects, ObjectId};

/// Revision names to object IDs, as `git rev-parse --verify` answers them.
#[async_trait]
pub trait Revisions: Send + Sync {
    /// `Ok(None)` when `name` names nothing.
    async fn resolve(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError>;
}

#[async_trait]
impl Revisions for GixObjects {
    async fn resolve(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError> {
        GixObjects::resolve(self, name)
    }
}

/// One note: the commit it annotates and its blob, on one ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NoteSource {
    pub(crate) reference: String,
    pub(crate) environment: String,
    pub(crate) commit: ObjectId,
    pub(crate) note: ObjectId,
}

/// Every environment note ref that exists, sorted by name.
pub(crate) async fn environment_refs(revisions: &dyn Revisions) -> Result<Vec<NoteRef>, EvidenceError> {
    let mut found = Vec::new();
    for prefix in NOTE_REF_PREFIXES {
        for environment in ENVIRONMENTS {
            let name = format!("{prefix}{environment}");
            if let Some(oid) = revisions.resolve(&name).await? {
                found.push(NoteRef { name, oid: oid.0 });
            }
        }
    }
    found.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(found)
}

/// Every note on `reference`, by annotated commit.
///
/// # Errors
///
/// `Unavailable` when the ref's commit or a tree of its notes tree is not
/// in the repository, so no note can be silently left out.
pub(crate) async fn notes_of(git: &dyn GitObjects, reference: &NoteRef) -> Result<Vec<NoteSource>, EvidenceError> {
    let environment = NOTE_REF_PREFIXES
        .iter()
        .find_map(|prefix| reference.name.strip_prefix(prefix))
        .unwrap_or_default()
        .to_owned();
    let unavailable = |what: &str| EvidenceError::Unavailable(format!("{}: {what} is not in this repository", reference.name));
    let Some(root) = git.commit_tree(&ObjectId(reference.oid.clone())).await? else {
        return Err(unavailable(&format!("its commit {}", reference.oid)));
    };
    let mut found = Vec::new();
    // Notes trees fan out into two-hex-digit directories as they grow; the
    // path through them, joined, is the annotated commit.
    let mut pending = vec![(String::new(), root)];
    while let Some((prefix, tree)) = pending.pop() {
        let Some(entries) = git.tree(&tree).await? else {
            return Err(unavailable(&format!("notes tree {}", tree.0)));
        };
        for entry in entries {
            let Ok(name) = std::str::from_utf8(&entry.name) else { continue };
            let path = format!("{prefix}{name}");
            let hex = path.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
            if entry.is_tree() && hex && path.len() < 40 {
                pending.push((path, entry.id));
            } else if !entry.is_tree() && hex && path.len() == 40 {
                found.push(NoteSource {
                    reference: reference.name.clone(),
                    environment: environment.clone(),
                    commit: ObjectId(path),
                    note: entry.id,
                });
            }
        }
    }
    found.sort_by(|left, right| left.commit.cmp(&right.commit));
    Ok(found)
}
