//! Repository binding, scopes, and cell identity.
//!
//! Object-key encoding (percent-encoded segments, branch and filter digests,
//! input descriptors) belongs here as well; the encoders are not implemented
//! yet.

/// The single repository this client serves, bound in configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryContext {
    /// First key segment of every object (`rb/...`).
    pub segment: String,
    /// GitHub's numeric repository ID; names can be transferred, IDs cannot.
    pub repository_id: u64,
    /// `owner/name` on GitHub.
    pub full_name: String,
}

impl RepositoryContext {
    /// The rusty-biscuit repository's binding.
    pub fn rusty_biscuit() -> Self {
        Self {
            segment: "rb".to_owned(),
            repository_id: 1_131_837_348,
            full_name: "yankeeinlondon/rusty-biscuit".to_owned(),
        }
    }
}

/// Where an observation was recorded, and therefore who may read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Observations at a verified ancestor of `origin/main`.
    Main,
    /// A same-repository pull request, by number.
    PullRequest(u64),
    /// A source branch, by the SHA-256 of its canonical name triple.
    Branch { digest: String },
}

/// One unit of planned work: `{package, environment, gate}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellKey {
    pub package: String,
    pub environment: String,
    pub gate: String,
}
