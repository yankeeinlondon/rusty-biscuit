//! The diagnostics pipeline: stable codes, scheduling tiers, and the push
//! publisher.
//!
//! The diagnostic *analysis* lives in the provider registry
//! ([`crate::providers`], "diagnostics: union"); this module owns the
//! user-facing code taxonomy ([`codes`]), the tier model + publish path
//! ([`DiagnosticsScheduler`]), and the raw notification sender
//! ([`DiagnosticsPublisher`]).

pub(crate) mod call_check;
pub mod codes;
pub mod frontmatter;
pub(crate) mod observed;
pub(crate) mod named_types;
pub(crate) mod nested_span;
mod required_property;
pub mod slots;
pub(crate) mod yaml_document;
mod publisher;
mod scheduler;

pub use publisher::DiagnosticsPublisher;
pub use scheduler::{DiagnosticTier, DiagnosticsScheduler};

pub(crate) mod user_events;

pub(crate) mod document_events;
