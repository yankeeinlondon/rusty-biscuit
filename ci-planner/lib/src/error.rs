//! The planner's two failure classes.
//!
//! The Python reference raises `SystemExit` (argparse, exit 2) for a usage
//! error and `RuntimeError`/`ValueError` (exit 1) for everything else; the
//! message text is part of the contract the corpus compares.

/// A refused request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    /// The request itself is malformed (exit 2). Nothing was read.
    #[error("{0}")]
    Usage(String),
    /// An input or tool failed, or the result would be invalid (exit 1).
    #[error("{0}")]
    Runtime(String),
}

impl PlanError {
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime(message.into())
    }

    /// The process exit status the CLI reports for this error.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_) => 2,
            Self::Runtime(_) => 1,
        }
    }
}

pub type Result<T, E = PlanError> = std::result::Result<T, E>;
