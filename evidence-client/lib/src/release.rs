//! Release readiness over all four environments, and the immutable
//! authorization that publication consumes.

use crate::git_inputs::ObjectId;
use crate::keys::RepositoryContext;

#[derive(Debug, Clone)]
pub struct ReleaseRequest {
    pub context: RepositoryContext,
    pub main_head: ObjectId,
    /// Packages whose manifest version is untagged and release-enabled.
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ReadinessReport {}

#[derive(Debug, Clone, Default)]
pub struct PreparedPublication {}
