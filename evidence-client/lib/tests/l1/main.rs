//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod client_seams;
mod fixture_corpora;
mod generations;
mod test_layout;
