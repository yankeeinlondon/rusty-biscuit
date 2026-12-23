//! Comparing two versions of a source file declaration by declaration.

pub mod facts;
pub(crate) mod matching;
pub(crate) mod compare;

pub use facts::{Atom, ComparisonFacts, DeclarationFacts, FileFacts, Fingerprint};
pub use compare::{
    CachePolicy, CapturedSides, ChangeFileError, ChangeKind, ChangeReport, ChangeRequest, ChangeSide, ChangeSideKind, FileComparison,
    FileLevelChange, SymbolChange, compare_changes,
};
pub use matching::ChangeClass;
pub use crate::package::checkout::{BaseSuggestion, ChangeRequestError};
