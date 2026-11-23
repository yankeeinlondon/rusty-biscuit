//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod activation;
mod advisory;
mod anchor_history;
mod anchors;
mod append;
mod attempt_proofs;
mod capture;
mod certify_attempt;
mod client_seams;
mod common;
mod cutover;
mod differential;
mod documents;
mod evaluate;
mod execution;
mod fixture_corpora;
mod generations;
mod hosted;
mod inbox;
mod inbox_git;

mod input_identity;
mod keys;
mod lifecycle;
mod migration;
mod observe;
mod operator;
mod parity;
mod pending;
mod plan_generations;
mod producers;
mod promotion;
mod provenance;
mod qualification;
mod readers;
mod real_conditional_writes;
mod recording;
mod release;
mod replay;
mod retention;
mod robustness;
mod run_record_contracts;
mod run_record_storage;
mod run_records;
mod test_layout;
mod transport;
