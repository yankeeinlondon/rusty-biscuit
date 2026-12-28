//! Level 1 integration tests for `evidence-client-cli`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod activation;
mod capture;
mod common;
mod compatibility;
mod cutover;
mod failure_reports;
mod hosted;
mod maintenance;
mod migration;
mod open_work;
mod operator;
mod plan_candidates;
mod producers;
mod readers;
mod release;
mod test_layout;
