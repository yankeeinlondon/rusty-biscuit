//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod anchors;
mod append;
mod client_seams;
mod common;
mod cutover;
mod documents;
mod evaluate;
mod fixture_corpora;
mod generations;
mod hosted;
mod input_identity;
mod keys;
mod parity;
mod pending;
mod producers;
mod promotion;
mod qualification;
mod readers;
mod recording;
mod release;
mod retention;
mod robustness;
mod test_layout;
mod transport;
