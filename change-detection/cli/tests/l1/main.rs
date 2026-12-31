//! Level 1 integration tests for `change-detection-cli`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod cli;
mod loaders;
mod test_layout;
