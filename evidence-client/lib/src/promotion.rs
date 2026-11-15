//! Promotion of merged pull-request evidence onto `main/`, and the forge seam
//! it reads merge facts through.

use async_trait::async_trait;

use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::RepositoryContext;

/// Facts about a pull request as the forge reports them, never as a payload
/// claims them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestFacts {
    pub number: u64,
    /// The numeric ID of the repository the head branch lives in.
    pub head_repository_id: u64,
    pub head_ref: String,
    pub head_sha: ObjectId,
    /// The commit that landed on the base branch, once merged.
    pub merge_commit: Option<ObjectId>,
}

#[async_trait]
pub trait Forge: Send + Sync {
    /// `Ok(None)` when the forge has no such pull request.
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError>;
}

#[derive(Debug, Clone)]
pub struct PromotionRequest {
    pub context: RepositoryContext,
    /// The `main` commit promotion runs up to.
    pub main_head: ObjectId,
}

/// The durable record of the last completed promotion.
#[derive(Debug, Clone)]
pub struct PromotionBoundary {
    pub main_head: ObjectId,
}
