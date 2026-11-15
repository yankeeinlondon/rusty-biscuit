//! Which revisions, blobs, and snapshots may be removed, certified before any
//! deletion.

use crate::keys::RepositoryContext;

#[derive(Debug, Clone)]
pub struct RetentionRequest {
    pub context: RepositoryContext,
}

#[derive(Debug, Clone, Default)]
pub struct RetentionCertificate {}
