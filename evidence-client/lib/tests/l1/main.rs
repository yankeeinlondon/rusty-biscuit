//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod append;
mod client_seams;
mod common;
mod documents;
mod evaluate;
mod fixture_corpora;
mod generations;
mod input_identity;
mod keys;
mod parity;
mod pending;
mod qualification;
mod recording;
mod retention;
mod robustness;
mod test_layout;
mod transport;
