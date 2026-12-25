//! Level 1 integration tests for `ci-planner-cli`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod prebuilt_smoke;
mod test_layout;
mod wiring;
