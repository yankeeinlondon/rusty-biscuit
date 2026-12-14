//! Runtime context capture, formatting, and merge for compose pipeline.
//!
//! This module assembles a rich runtime context from the local clock,
//! environment, repository/monorepo inspection, document discovery,
//! OS, and hardware -- all powered by the `sniff` library.

pub(crate) mod authority;
pub mod catalog;
pub(crate) mod capture;
pub(crate) mod checked;
pub mod current;
pub(crate) mod diagnostics;
pub(crate) mod effective_state;
pub(crate) mod format;
pub(crate) mod launch_spelling;
pub mod merge;
pub(crate) mod options;
pub(crate) mod report;
pub(crate) mod request;
mod repository_scope;
pub(crate) mod runtime;
pub(crate) mod shared_frontmatter;

pub use authority::{ContextAuthority, ContextExtension};
pub use catalog::{context_variable_descriptors, context_variable_groups, ContextValueType, ContextVariableDescriptor, ContextVariableGroup};
pub use capture::{ContextCaptureEvidence, ContextGroup, ContextRequirements, DeferredCapabilities};
pub use current::{CurrentAuthority, CurrentProvider, CurrentRefresh};
pub(crate) use current::CurrentScope;
pub use diagnostics::ContextMergeDiagnostic;
pub use merge::merge_ctx;
pub use repository_scope::repository_scope_catalog;
pub(crate) use repository_scope::PackageMatch;
pub(crate) use repository_scope::RepositoryObservation;
