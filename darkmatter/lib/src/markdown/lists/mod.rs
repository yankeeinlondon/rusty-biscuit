//! Authored lists: YAML documents whose rows Darkmatter renders (`kind:
//! list`, or a host's registered list kind), and the typed `dm.list.*`
//! failures they report.
//!
//! User documentation: `darkmatter/docs/topics/loading-data.md`.

pub mod error;

pub use error::{
    LIST_CATEGORY, LIST_DIAGNOSTIC_CODES, ListDetailField, ListDetailType, ListError, ListErrorCode, ListReason,
};
