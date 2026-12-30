//! Level 1 integration tests for `claudine-cli`, one test binary per
//! execution contract (`2026-09-21-consolidated-test-binaries`).
//!
//! Each module was its own test target before the consolidation and keeps
//! that target's name, which is the first segment of every test path here.
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_placement.rs` rejects one.

#[path = "../common/mod.rs"]
mod common;

mod agent_cwd;
#[cfg(unix)]
mod agent_text_is_data;
mod argv_normalization;
mod authored_text_rendering;
mod blast_radius_command;
mod cfg_gate;
mod characterization_error_routes;
mod cli_process_fixture;
mod codex_app_server;
mod command_routing;
#[cfg(feature = "test-fixtures")]
mod config_json5_wiring;
#[cfg(unix)]
mod config_yaml_wiring;
mod darkmatter_config_gate;
#[cfg(feature = "test-fixtures")]
mod current_boundaries;
#[cfg(feature = "test-fixtures")]
mod current_pid;
mod completion_cli;
mod completion_delayed;
mod completion_committed_prompt_schema;
mod completion_compose;
mod completion_contract;
mod completion_inline_compose;
mod completion_ownership;
mod completion_perf;
mod completion_resolution_round_trip;
mod completion_sequence;
mod completion_setter;
mod compose_caller_file_provenance;
#[cfg(unix)]
mod compose_closed_pipe_delivery;
#[cfg(unix)]
mod compose_cli;
#[cfg(unix)]
mod compose_frontmatter_model;
#[cfg(unix)]
mod compose_header_first;
#[cfg(unix)]
mod compose_initialize_acceptance;
#[cfg(unix)]
mod compose_initialize_staged_boot;
#[cfg(unix)]
mod compose_interactive_timeout_cli;
// Copies the compiled fake goose, built only with `test-fixtures`.
#[cfg(feature = "test-fixtures")]
mod compose_named_type_import;
#[cfg(unix)]
mod compose_removed_grammar;
#[cfg(unix)]
mod compose_removed_validation_keys;
#[cfg(unix)]
mod compose_retry_overlay;
mod compose_presence_parity;
mod compose_prompt_tiers;
mod context_construction_guard;
mod compose_repository_context;
mod compose_schema_cli;
#[cfg(unix)]
mod compose_system_prompt_lifetime;
#[cfg(unix)]
mod compose_ttff_perf;
#[cfg(unix)]
mod composition_outputs;
mod composition_seams;
#[cfg(unix)]
mod contamination_probes;
mod context_command;
mod contextual_errors;
mod restored_events;
mod ctx_launch_anchor;
mod ctx_per_run;
mod detached_audio;
mod diagnostic_discovery;
mod dispatch_inventory;
mod doctor;
mod document_check_initialize_guard;
mod dry_run_check;
#[cfg(feature = "test-fixtures")]
mod dry_run_authored_trails;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_launch_hints;
// Installs the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod recovery_delay_entry_points;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_later_state;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_with_defects;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_initialized_files;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_task_turn_writes;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_root_probe;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_root_independent;
#[cfg(feature = "test-fixtures")]
mod dry_run_body_sections;
#[cfg(feature = "test-fixtures")]
mod dry_run_body_source;
#[cfg(feature = "test-fixtures")]
mod dry_run_body_mode;
#[cfg(feature = "test-fixtures")]
mod dry_run_inline_prompt_declarations;
#[cfg(feature = "test-fixtures")]
mod dry_run_empty_inline_prompt;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_duration_flags;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_interactive_session;
// Copies the compiled fake Goose and Codex, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_launch_values;
#[cfg(feature = "test-fixtures")]
mod dry_run_loop_caps;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_launch_refusals;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_launch_identity;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_collection_deferrals;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_group_scope;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_dropped_optionals;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_discovery_shapes;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_schema_reference_template;
mod dry_run_missing_inputs;
mod dry_run_occurrence_matrix;
mod dry_run_one_row_per_cause;
// Grades the check on an injected terminal through the
// `CLAUDINE_TEST_DRY_RUN_TERMINAL` seam, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod dry_run_file_choices;
mod dry_run_independent_references;
mod dry_run_recovered_warnings;
mod dry_run_portable_paths;
mod dry_run_schema_key_occurrences;
mod dry_run_source_effects;
mod dry_run_network_approval;
mod dry_run_recovery_wrappers;
mod dry_run_shared_observations;
mod dry_run_invocation_prerequisites;
// Reads the `CLAUDINE_TEST_DOCUMENT_ENVIRONMENTS` seam, which only
// `test-fixtures` builds compile into the binary.
#[cfg(feature = "test-fixtures")]
mod document_environment_routes;
mod effective_diagnostic_render;
mod invalid_setter_events;
mod entry_point_parity;
mod error_guards;
mod errors_command;
mod exit_site_guard;
mod file_value_contract;
mod first_run_config_layout;
// Reads the `CLAUDINE_TEST_GROUP_BRANCHES` seam, which only `test-fixtures`
// builds compile into the binary.
#[cfg(feature = "test-fixtures")]
mod group_branch_lifetime;
#[cfg(unix)]
mod handle_blocking_output;
mod handle_deadline;
mod handle_message_drain;
mod handle_repo_config;
mod handoff_owners;
mod home_lookup_round_trip;
mod hooks_cli;
// Installs the `claudine-argv-recorder` and `claudine-fake-goose` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod implement_plan_commit_message;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod initialize_state_matrix;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod retry_unknown_agent;
// Installs the compiled `claudine-fake-goose`, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod required_property_dry_run;
#[cfg(feature = "test-fixtures")]
mod required_property_runtime;
#[cfg(feature = "test-fixtures")]
mod required_property_sequence;
#[cfg(unix)]
mod inline_completion_lifecycle;
#[cfg(unix)]
mod inline_compose_cli;
mod inline_compose_hash;
// Installs the `claudine-fake-goose` fixture binary, which only `test-fixtures`
// builds.
#[cfg(feature = "test-fixtures")]
mod inline_compose_indented_frontmatter;
mod inline_compose_sequence_mismatch;
// Agent stubs are `/bin/sh` scripts (`InlineAgentStub`).
#[cfg(unix)]
mod inline_prompt_shell_preflight;
// Installs the `claudine-fake-goose` fixture binary, which only
// `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod invalid_trigger_warnings;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod launch_refusal_blocks;
#[cfg(feature = "test-fixtures")]
mod launch_network_slots;
#[cfg(feature = "test-fixtures")]
mod launch_trigger_schemas;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod section_value_origin;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod wrapper_memory_harness;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod authored_site_context;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod supplied_value_origin;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod task_input_precedence;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod sequence_child_inputs_agreement;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod sequence_supplier_origin;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod supplied_retry_origin;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod caller_schema_override;
// Uses the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod supplied_launch_origin;
#[cfg(feature = "test-fixtures")]
mod shown_positions;
mod sequence_preflight_baselines;
#[cfg(unix)]
mod level1_compose_autocomplete_failure_pty;
#[cfg(unix)]
mod level1_approval_order_pty;
#[cfg(unix)]
mod level1_dry_run_pty;
#[cfg(unix)]
mod level1_inline_compose_mismatch_pty;
#[cfg(unix)]
mod level1_lifecycle_shell_terminal_pty;
#[cfg(unix)]
mod level1_provided_partial_file_pty;
#[cfg(unix)]
mod level1_provider_overlay_home;
#[cfg(unix)]
mod level1_provider_picker_pty;
#[cfg(unix)]
mod level1_ownership_prompt_pty;
#[cfg(unix)]
mod level1_pty_wrapper_summary;
#[cfg(unix)]
mod level1_review_router_partial_pty;
#[cfg(unix)]
mod level1_schema_prompt_pty;
#[cfg(unix)]
mod level1_structured_error_message;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod lifecycle_directive_matrix;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod lifecycle_handoff_state;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod null_invocation_setter;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod container_prep_state;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod container_proxy_state;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod lifecycle_prep;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod lifecycle_call_form_invocation;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod lifecycle_wrapper_identity;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod live_recovered_warnings;
// Records launches with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod lifecycle_initialize_zero_attempts;
mod lifecycle_renamed_events;
// Installs the `claudine-fake-editor` and `claudine-fake-goose` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod lifecycle_edit_action;
// Records launches with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod lifecycle_root_preparation;
mod lifecycle_downgrade_outcome;
mod lifecycle_literal_escapes;
// Records launches with the Unix-only `launch_recorder`; its fixture shells are
// POSIX `sh`.
#[cfg(unix)]
mod lifecycle_traces;
// Records launches with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod resume_settings;
mod lifecycle_message_drain;
mod lifecycle_mutation_root;
// Installs the `claudine-fake-editor` and `claudine-fake-goose` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod lifecycle_failure_causes;
mod lifecycle_refusal_reports;
mod lifecycle_mutation_lifetime;
#[cfg(windows)]
mod lifecycle_message_drain_console_windows;
mod lifecycle_message_drain_interrupt;
mod lifecycle_one_implementation_guard;
mod located_diagnostic_guard;
// Installs the `claudine-argv-recorder` and `claudine-fake-goose` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod guarded_shell_values;
// Installs the `claudine-argv-recorder` and `claudine-fake-goose` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod lifecycle_shell_templates;
#[cfg(unix)]
mod loop_cli;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod loop_config_matrix;
// Records prompts with the Unix-only `launch_recorder`, and orders legs with
// POSIX `sh` loops.
#[cfg(unix)]
mod loop_break;
// Records prompts with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod loop_primitives;
// Its flaky shell steps are POSIX `sh`.
#[cfg(unix)]
mod loop_retry_passes;
// Installs the `claudine-fake-goose` fixture binary on Windows, which only
// `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod loop_gate_ambient;
mod loop_initialize_state;
mod loop_refusal_sites;
// Installs the `claudine-fake-goose` and `claudine-fake-editor` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod loop_startup_source;
mod mcp_cli;
mod missing_key_sites;
mod override_boundary_guard;
mod path_lookup_guard;
mod preflight_execution_parity;
#[cfg(unix)]
mod lifecycle_mixed_span_validation;
mod lifecycle_set_shell_values;
mod shell_approval_prompt;
mod shell_missing_values;
mod literal_glob_hint;
#[cfg(unix)]
mod prompt_reporting;
// Installs the `claudine-fake-pi` fixture binary, which only `test-fixtures`
// builds.
#[cfg(feature = "test-fixtures")]
mod pi_managed_rpc;
// Installs the `claudine-fake-goose` fixture binary, which only `test-fixtures`
// builds.
#[cfg(feature = "test-fixtures")]
mod pr_dirty_frozen;
mod propagated_context_fixtures;
mod prose_escape_guard;
mod protect_cli;
mod provider_error_finalize;
// Installs the compiled fake Claude and reads the `CLAUDINE_TEST_RECOVERY_WAITS`
// seam, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod provider_overload_recovery;
mod provider_tail_launch;
mod provider_tail_notice;
mod provider_tail_ownership;
mod registrations_command;
mod setup_command;
mod run_harness_loop_call_sites;
mod setter_after_switch;
mod sequence_cli;
#[cfg(windows)]
mod sequence_ctrl_c_windows;
mod sequence_errors_cli;
mod sequence_error_blocks;
mod sequence_dry_run;
mod sequence_dry_run_parity;
#[cfg(feature = "test-fixtures")]
mod sequence_live_empty_prompt;
mod steer_cli;
mod task_guards;
// Copies the compiled fake Goose, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod unknown_member_identity;
#[cfg(unix)]
mod sequence_groups;
// Installs the `claudine-fake-goose` fixture binary, which only
// `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod sequence_inline_source_format;
// Reads the `CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT` seam, which only
// `test-fixtures` builds compile into the binary.
#[cfg(feature = "test-fixtures")]
mod sequence_initialize_include_preflight;
#[cfg(unix)]
mod sequence_jit;
#[cfg(unix)]
mod sequence_magic_reference;
#[cfg(unix)]
mod sequence_planned_model;
#[cfg(unix)]
mod sequence_overlay_pty;
#[cfg(unix)]
mod sequence_perf;
// Records launches with the Unix-only `launch_recorder`.
#[cfg(unix)]
mod sequence_masked_providers;
#[cfg(unix)]
mod sequence_prompt_property;
#[cfg(unix)]
mod sequence_schema;
// Installs the `claudine-argv-recorder` and `claudine-fake-goose` fixture
// binaries, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod sequence_shell_templates;
mod sequence_sources_cli;
mod sequence_list_parity;
#[cfg(unix)]
mod sequence_task_providers;
// Installs the compiled fake Claude, which only `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod sequence_task_causes;
mod shipped_prompts;
mod skills_integration;
mod spawn_site_guard;
mod switch_catalog_guard;
mod system_prompt_perf_bench;
mod test_placement;
mod test_seam_gate_guard;
// Reads the `CLAUDINE_TEST_PREWARM` seam, which only `test-fixtures` builds
// compile, and records launches with Unix shell-stub providers.
#[cfg(all(unix, feature = "test-fixtures"))]
mod tts_prewarm;
mod with_file_provenance;
#[cfg(unix)]
mod wrap_antigravity_exit_signal;
mod wrap_basics;
#[cfg(unix)]
mod wrap_compose_agent;
#[cfg(unix)]
mod wrap_compose_exec;
#[cfg(unix)]
mod wrap_compose_preflight;
// Installs the `claudine-fake-goose` fixture binary, which only
// `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod wrap_compose_validation;
mod wrap_ctrl_c_windows;
#[cfg(unix)]
mod wrap_direct_argv;
#[cfg(unix)]
mod wrap_incomplete_subagents;
mod wrap_inline_compose;
#[cfg(unix)]
mod wrap_inline_compose_interactive;
#[cfg(unix)]
mod wrap_opencode;
#[cfg(unix)]
mod wrap_opencode_models;
#[cfg(unix)]
mod wrap_perf;
#[cfg(unix)]
mod wrap_provider_flags;
#[cfg(unix)]
mod wrap_sequence_composition;
#[cfg(unix)]
mod wrap_sigint;
#[cfg(unix)]
mod wrap_structured_stream;
#[cfg(unix)]
mod wrap_watchdog_startup_stall;
#[cfg(unix)]
mod wrap_watchdog_timeout;
#[cfg(unix)]
mod wrapper_option_position;

mod sequence_containers;
mod sequence_frozen_graph;
mod sequence_grammar_matrix;
mod sequence_referenced_state;
mod sequence_selected_source;
mod sequence_deep_cancelled;

mod research_sequence_artifacts;
mod yaml_serializer_guard;

#[cfg(feature = "test-fixtures")]
mod error_renderer_corpus;
#[cfg(feature = "test-fixtures")]
mod user_event_occurrences;
// Installs the compiled fake Goose and argument recorder, which only
// `test-fixtures` builds.
#[cfg(feature = "test-fixtures")]
mod yolo_shell_approval;
