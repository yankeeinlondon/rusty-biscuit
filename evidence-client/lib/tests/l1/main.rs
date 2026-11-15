//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod client_seams;
mod documents;
mod fixture_corpora;
mod generations;
mod input_identity;
mod keys;
mod parity;
mod test_layout;
