//! Read access to the GitHub Actions REST API, injected so that anchor
//! certification and the historical-anchor report run without a network in
//! tests.

use async_trait::async_trait;

use crate::canonical::Json;
use crate::error::EvidenceError;

/// Read access to the GitHub REST API: `endpoint` is the path and query
/// after the API root, as `gh api` takes it.
#[async_trait]
pub trait ActionsApi: Send + Sync {
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError>;
}
