//! Level 1 integration tests for `ci-planner`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod adapter;
mod admission;
mod apply;
mod candidates;
mod compiled_inputs;
mod context;
mod coverage_components;
mod decisions;
mod diff;
mod discovery;
mod golden;
mod inputs;
mod lint_credit;
mod maintenance;
mod notes;
mod policy;
mod portability;
mod projection;
mod recipes;
mod reference;
mod selection;
mod test_code;
mod test_layout;
mod workspace_audit;
