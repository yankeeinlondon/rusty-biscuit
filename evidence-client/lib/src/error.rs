//! The one error type every library operation returns.
//!
//! Variants stay distinct because callers act on them differently: a missing
//! object leaves work scheduled, an authorization failure is a configuration
//! defect, a malformed record is an integrity finding, and a transport failure
//! is retried before it becomes [`EvidenceError::Unavailable`].

use thiserror::Error;

/// Exit status of a completed evaluation, including one whose cells all miss.
pub const EXIT_COMPLETED: i32 = 0;
/// Exit status for input rejected before any execution or publication.
pub const EXIT_INVALID_INPUT: i32 = 2;
/// Exit status for a document or protocol generation this client does not read.
pub const EXIT_INCOMPATIBLE_VERSION: i32 = 6;
/// Exit status when evidence storage or a required service cannot answer.
pub const EXIT_UNAVAILABLE: i32 = 7;

#[derive(Debug, Error)]
pub enum EvidenceError {
    /// The request or a document it names is invalid; nothing ran.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// A document carries a `schema_version` (or a protocol a version) this
    /// client does not read. Checked before any field.
    #[error("incompatible {kind} version {found}; this client reads {supported}")]
    IncompatibleVersion {
        kind: String,
        found: String,
        supported: String,
    },
    /// A stored object exists but does not validate.
    #[error("malformed {key}: {reason}")]
    Malformed { key: String, reason: String },
    /// A required object is absent.
    #[error("missing object {0}")]
    Missing(String),
    /// The store refused the credentials it was given.
    #[error("not authorized for {0}")]
    Unauthorized(String),
    /// Different bytes already exist under an immutable, content-named key.
    #[error("integrity conflict at {0}")]
    Integrity(String),
    /// Appending would grow a cell's record past the revision bound. The
    /// index is left as it was and the cell stays unproved; retrying cannot
    /// succeed until retention compacts the record, so this is not
    /// [`EvidenceError::Unavailable`].
    #[error("record full at {key}: {reason}")]
    RecordFull { key: String, reason: String },
    /// Retries are exhausted; the answer is unknown, so reuse is refused and
    /// work stays scheduled.
    #[error("evidence unavailable: {0}")]
    Unavailable(String),
    /// The operation has no implementation in this build of the client.
    #[error("{0} is not implemented in this build of evidence-client")]
    Unimplemented(&'static str),
}

impl EvidenceError {
    /// The CLI exit status this error maps to.
    ///
    /// Only the evaluation exit contract is fixed here; commands whose callers
    /// already depend on other codes (scope miss, producer refusals) map their
    /// own outcomes before falling back to this.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::InvalidInput(_) => EXIT_INVALID_INPUT,
            Self::IncompatibleVersion { .. } => EXIT_INCOMPATIBLE_VERSION,
            Self::Malformed { .. }
            | Self::Missing(_)
            | Self::Unauthorized(_)
            | Self::Integrity(_)
            | Self::RecordFull { .. }
            | Self::Unavailable(_)
            | Self::Unimplemented(_) => EXIT_UNAVAILABLE,
        }
    }
}
