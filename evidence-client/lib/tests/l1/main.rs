//! Level 1 integration tests for `evidence-client`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod activation;
mod advisory;
mod anchor_history;
mod anchors;
mod append_protocol;
mod attempt_proofs;
mod capture;
mod certify_attempt;
mod client_seams;
mod common;
mod coverage_components;
mod cutover;
mod differential;
mod documents;
mod evaluate;
mod execution;
mod failure_report_delivery;
mod failure_report_inputs;
mod failure_report_rehearsal;
mod failure_reports;
mod failure_report_render;
mod failure_report_state;
mod fixture_corpora;
mod generations;
mod hosted;
mod inbox;
mod inbox_git;

mod input_identity;
mod keys;
mod lifecycle;
mod maintenance_evidence;
mod migration;
mod observe;
mod operator;
mod parity;
mod pending;
mod plan_contract;
mod plan_generations;
mod plan_publication;
mod plan_transport;
mod producers;
mod promotion;
mod provenance;
mod qualification;
mod qualified_observations;
mod readers;
mod real_conditional_writes;
mod recording;
mod release;
mod release_comparison;
mod replay;
mod report_forge_transport;
mod retention;
mod retention_plans;
mod robustness;
mod run_record_contracts;
mod run_record_storage;
mod run_records;
mod test_layout;
mod transport;
