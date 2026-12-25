//! Classified facts and finished messages shared by user-event consumers.
//!
//! These records coexist with the legacy diagnostics until the coordinated
//! public contract switch. Preparing a message must not change its facts.

pub mod classification;
mod classification_table;
mod record;

pub use classification::{Classification, ClassificationPrefix};
pub use record::{
    EventApp, EventDisposition, EventFacts, EventFactsError, EventLocation, EventOrigin,
    EventRelated, EventSeverity, EventTrailFrame, EventTrailLabel, UserEvent,
    UserEventCause, calculate_retry_at,
};

/// Embedded message catalog and shared finished occurrences.
pub mod catalog;
mod embedded_templates;
/// The per-code contract of a public error record.
pub mod contracts;
/// The shared passive type view for lifecycle event expressions.
pub mod inspection;
/// Passive preparation and restricted message evaluation.
pub mod template;
/// Authored source captured with an occurrence.
pub mod source;
/// Which detail paths each real producer supplies.
pub mod producer_contracts;

/// Passive identification for schema and editor authoring routes.
pub mod authoring;

/// Typed runtime and passive evidence for undefined value reads.
pub mod interpolation;

/// Shared terminal, browser, data, and editor presentation.
pub mod presentation;

/// Typed document verdict placement and evidence capture.
pub mod document;

/// Typed reference-verdict projection.
pub mod document_reference;

/// Typed document-schema, list, and heading observations.
pub mod document_schema;

/// Typed execution verdicts shared by reports and lifecycle state.
pub mod execution;

/// The registered finding for a required prompt property at completion.
pub mod prompt_completion;

/// Exact selector replacements retained until all public readers switch.
pub mod migration;
