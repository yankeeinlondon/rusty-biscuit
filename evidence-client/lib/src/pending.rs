//! Locally retained bundles awaiting upload, and their replay.
//!
//! A bundle is persisted before any byte is sent, so an interrupted upload is
//! resumed from local bytes rather than reconstructed.

use crate::keys::RepositoryContext;

#[derive(Debug, Clone)]
pub struct PendingBundle {
    pub context: RepositoryContext,
    /// Content-derived bundle name; also the directory under
    /// `pending-upload/<segment>/`.
    pub bundle_id: String,
}

/// What an append published.
#[derive(Debug, Clone, Default)]
pub struct AppendResult {
    /// Index keys whose revision now includes the bundle's observations.
    pub indexes: Vec<String>,
}
