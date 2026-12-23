//! Level 1 integration tests for `claudine`, one test binary per
//! execution contract (`2026-09-21-consolidated-test-binaries`).
//!
//! Each module was its own test target before the consolidation and keeps
//! that target's name, which is the first segment of every test path here.
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod additive_registration;
mod agent_errors_fleet;
mod assistant_stream_width;
mod boundary_lint;
mod canonical_dispatch;
mod claudine_schema_shipped_corpus;
mod schema_key_parity;
mod claudine_schemas;
mod claudine_schemas_embedded;
mod claudine_schemas_matrix;
mod claudine_trigger_selection_parity;
mod collection_host_compat;
mod conemu_roster;
mod config_indentation;
mod config_json_conversion;
mod config_keyed_entries;
mod config_schema_matrix;
mod container_schema_recursion;
mod darkmatter_setup;
mod context_construction_guard;
mod deprecated_compatibility;
mod diagnostic_detail_conformance;
mod error_contract_domains;
mod host_catalog;
mod host_publication;
mod installed_registration;
mod installed_registration_agreement;
mod claudine_identification;
mod invalid_trigger_findings;
mod prompt_launch_contract;
mod kimi_wire;
mod lifecycle_control_flow_spike;
mod lifecycle_lift_ready_guard;
mod lifecycle_one_implementation_guard;
mod located_diagnostic_guard;
mod messaging_delivery;
mod messaging_spawn_guard;
mod model_catalog_integration;
mod network_transclusion;
mod opencode_stderr_lifecycle;
mod parser_snapshot;
mod path_lookup_guard;
mod protocol_fixture_replay;
mod semantic_fidelity;
mod registration_formats;
mod registration_inventory;
mod embedded_inventory_preflight;
mod list_sequence_routes;
mod sequence_list_parity;
mod sequence_schema;
mod task_grammar;
mod shell_permission_parity;
mod shipped_artifacts;
mod shared_type_validation_baseline;
mod single_loop_engine;
mod status_report_caller_files;
mod test_layout;
mod tts_phase1_contract;
mod tts_phase5_contract;
mod type_scope_ownership_guard;
mod typed_stream_protocols;
mod claudine_schema_parity;
mod yaml_serializer_guard;
mod validator_refusal_guard;

mod user_event_migration;
