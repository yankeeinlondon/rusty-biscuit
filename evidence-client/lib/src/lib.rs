//! CI evidence in the repository's private R2 bucket.
//!
//! The library reads, qualifies, and records the observations hosts, rigs, and
//! hosted jobs produce, and certifies what later work may reuse. Every
//! operation takes its plan, repository, head, and scope explicitly in a
//! request; nothing is inferred from the current directory. Storage, Git,
//! the forge, the clock, and local report bytes are injected through the
//! traits re-exported here, so a test drives every boundary in-process.
//!
//! See `evidence-client/docs/overview.md` for the module map and the order in
//! which the operations become available.

pub mod actions_api;
pub mod activation;
pub mod anchors;
pub mod canonical;
pub mod client;
pub mod config;
pub mod contracts;
pub mod error;
pub mod failure_reports;
pub mod git_inputs;
pub mod github;
pub mod hosted;
pub mod inbox;
pub mod inbox_transport;

pub mod inspection;
pub mod keys;
pub mod migration;
pub mod open_work;
pub mod operator;
pub mod pending;
pub mod plan_contract;
pub mod plan_publication;
pub mod promotion;
pub mod provenance;
pub mod qualification;
pub mod recording;
pub mod release;
pub mod retention;
pub mod run_records;
pub mod storage;

pub use client::{Clock, EvidenceClient, LocalBytes, Services, SystemClock};
pub use error::EvidenceError;
pub use git_inputs::GitObjects;
pub use keys::{CellKey, RepositoryContext, Scope};
pub use promotion::Forge;
pub use qualification::{CellDecision, CellState, VerificationRequest, VerificationResult};
pub use storage::ObjectStore;
