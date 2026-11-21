//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod anchors;
mod append;
mod client_seams;
mod common;
mod cutover;
mod differential;
mod documents;
mod evaluate;
mod fixture_corpora;
mod generations;
mod hosted;
mod inbox;
mod inbox_git;

mod input_identity;
mod keys;
mod migration;
mod operator;
mod parity;
mod pending;
mod producers;
mod promotion;
mod provenance;
mod qualification;
mod readers;
mod real_conditional_writes;
mod recording;
mod release;
mod retention;
mod robustness;
mod test_layout;
mod transport;
