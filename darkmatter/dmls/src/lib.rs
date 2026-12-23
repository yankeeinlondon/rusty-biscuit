//! DMLS — the Darkmatter Language Server.
//!
//! Speaks standard LSP 3.17 over stdio (`lsp-server` + `lsp-types`) with full
//! document sync. The Darkmatter library remains the semantic authority for
//! Markdown, frontmatter, schemas, and compose semantics; this crate owns the
//! protocol loop, source maps, client profiles, and workspace state.
//!
//! Architecture: `darkmatter/features/2026-07-04-dmls/design.md`. The router
//! shape is adapted from the Apache-2.0 `iwes` language server (IWE project,
//! Dmytro Halichenko) per the AD-1 decision record; see module-level notes in
//! [`router`].

pub mod bench;
pub mod capabilities;
pub mod clock;
pub mod config;
pub mod config_contracts;
pub mod context;
pub mod corpus;
pub mod diagnostics;
mod index_build;
pub mod graph;
mod inbox;
pub mod index_store;
pub mod log_capture;
pub mod overlay;
pub mod providers;
mod registry_jobs;
pub mod request_timing;
pub mod router;
pub mod semantic_legend;
pub mod slot_jobs;
pub mod source_map;
mod symbol_jobs;
pub mod wiki;
pub mod work_counters;
pub mod validation_timing;
pub mod workspace;

/// Darkmatter's registered-host fixtures (format 3 bundles and a temporary
/// install), shared by the unit tests that select a registered host.
#[cfg(test)]
#[path = "../../lib/tests/host_fixtures/mod.rs"]
mod host_fixtures;

pub use bench::{BenchReport, bench_index};
pub use capabilities::{ClientProfile, negotiate_position_encoding, server_capabilities};
pub use config::{ConfigState, DmlsConfig};
pub use corpus::{CorpusTier, generate_corpus};
pub use diagnostics::{DiagnosticsScheduler, DiagnosticTier};
pub use overlay::{DocumentOverlay, OverlayState};
pub use providers::{DocumentContext, Provider, ProviderRegistry};
pub use registry_jobs::{RegistryJobKind, StartupPhase};
pub use router::{RunOptions, ServerError, StartupEvent, StartupHooks, run_server};
pub use source_map::{PositionEncoding, Region, SourceMap};
