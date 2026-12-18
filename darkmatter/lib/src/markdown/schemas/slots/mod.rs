//! Darkmatter's side of schema slots (`{{ … }}` inside a schema): passive
//! admission, evaluation on the expression engine, and the diagnostic codes.
//!
//! The language side (grammar, the pending template, substitution, the
//! [`SlotHost`](simplified_schema::slots::SlotHost) hook) is in the
//! `simplified-schema` crate; nothing there names a Darkmatter type.
//!
//! - [`admission`] decides passively which bindings and functions a slot may
//!   reach.
//! - [`evaluator`] runs one admitted slot in its defining file's context and
//!   reports what it depended on.
//! - [`grants`] holds this run's read approvals, the read gate that judges
//!   them with the captured `permissions.file-read`, and matching.
//! - [`host`] joins them as [`DarkmatterSlotHost`].
//! - [`dependencies`] records what evaluations consumed besides the files
//!   they observed (captured calls, volatility, context inputs), for the
//!   cache.
//! - [`observe`] evaluates a document's whole-value frontmatter
//!   properties for an editor, on guarded reads that never ask or fetch.
//! - [`observations`] captures the structured observations a slot's calls
//!   read, when a slot first needs them.
//! - [`session`] resolves a command's templates, pinning one snapshot per
//!   template and sharing results across commands through `cache`.
//! - [`pending_report`] names the property an unresolved slot belongs to.
//! - [`codes`] holds the `dm.schema.slot_*` codes.

pub(crate) mod admission;
pub(crate) mod cache;
pub mod codes;
pub(crate) mod dependencies;
pub(crate) mod evaluator;
pub mod grants;
pub mod host;
pub mod observe;
pub(crate) mod observations;
pub(crate) mod pending_report;
pub mod session;

pub use codes::SLOT_DIAGNOSTIC_CODES;
pub use host::DarkmatterSlotHost;
pub use session::{SessionMode, SlotSession};

#[cfg(test)]
mod approval_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod scope_tests;
