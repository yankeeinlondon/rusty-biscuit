//! Level 1 integration tests for `darkmatter`, one test binary per
//! execution contract (`2026-09-21-consolidated-test-binaries`).
//!
//! Each module was its own test target before the consolidation and keeps
//! that target's name, which is the first segment of every test path here.
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod coercion_engine_parity;
mod coercion_translator_conformance;
mod function_call_binding;
#[cfg(feature = "effects-instrumentation")]
mod function_dispatch;
#[cfg(feature = "effects-instrumentation")]
mod pure_function_contracts;
#[cfg(feature = "effects-instrumentation")]
mod context_function_contracts;
#[cfg(feature = "effects-instrumentation")]
mod function_binding_registry;
#[cfg(feature = "effects-instrumentation")]
mod function_binding_conversions;
#[cfg(feature = "effects-instrumentation")]
mod function_catalog_parity;
mod user_event_records;
mod document_schema_events;
mod compose_diagnostic_identity;
mod compose_read_set;
mod composition_defaults;
mod file_value_composition;
mod file_value_effects;
mod file_value_reads;
mod file_value_transclusion;
mod list_error_catalog;
mod list_rendering;
mod list_data;
mod list_foreign_checkout;
mod list_yaml_validation;
mod list_row_shapes;
mod list_schema_slots;
mod list_declaration_sites;
mod list_requirement_shapes;
mod load_data_execution;
mod load_data_passive;
mod load_data_destination;
mod load_data_diagnostics;
mod load_data_runtime;
mod load_data_uncontracted;
mod load_data_options;
mod load_data_options_passive;
mod load_data_headerless;
mod load_data_options_remote;
mod network_permission;
mod load_data_options_slots;
mod expression_recovery;
mod expression_recovery_data;
mod expression_recovery_slots;
mod compose_setters;
mod config_fields;
mod config_init;
mod config_inspect_working_file;
mod config_load;
mod config_migration;
mod config_migration_receipt;
mod config_permission_persist;
mod config_permissions;
mod config_widening;
mod config_write;
mod config_write_indentation;
mod markdown_save_indentation;
mod path_candidates;
mod compose_expression_failure_contract;
mod context_construction_guard;
mod context_functions;
mod current_root_documentation_contract;
mod current_root_migration_guard;
mod dasherized_identifier_compose;
mod data_defaults;
mod data_origin;
mod deferred_positions;
mod dependency_direction_guard;
mod directive_authored_lines;
mod inclusion_target_sites;
mod skipped_inclusion_warning_sites;
mod directive_error_document;
mod directive_target_analysis;
mod directive_targets_compose;
mod guarded_inclusion;
mod empty_package_area;
mod entry_point_parity;
mod feature_review_incident;
mod file_tree_roots;
mod find_files_and_try_frontmatter;
// Helpers shared by more than one module are declared once, here.
#[path = "../image_test_support/mod.rs"]
mod image_test_support;
#[path = "../layout_matrix_support/mod.rs"]
mod layout_matrix_support;
#[path = "../request_support/mod.rs"]
mod request_support;
#[path = "../position_fixtures/mod.rs"]
mod position_fixtures;
#[path = "../union_fixtures/mod.rs"]
mod union_fixtures;
#[path = "../content_policy_fixtures/mod.rs"]
mod content_policy_fixtures;
#[path = "../dynamic_slots_fixtures/mod.rs"]
mod dynamic_slots_fixtures;
#[path = "../host_fixtures/mod.rs"]
mod host_fixtures;
// The in-process `md` lifecycle recorder; only this suite drives a run.
#[path = "../host_fixtures/recorder.rs"]
mod host_recorder;
#[path = "../git_prefilter/mod.rs"]
mod git_prefilter;

mod absent_property_contract;
mod additive_triggers;
mod plain_corpus;
mod fm_namespace_contract;
mod hashing_guard;
mod host_globals_compose;
mod host_template_bundle_scope;
mod host_trigger_merge;
mod isolated_inheritance;
mod isolated_keys;
mod registered_list_kinds;
mod registered_yaml_kinds;
mod builtin_namespaces;
mod registration_baseline;
mod shell_child_environment;
mod schemas_effective_presence;
mod schemas_core_type_values;
mod schemas_runtime_parity;
mod side_effect_partial;
mod slot_permissions;
mod permission_parity;
mod slot_support;
mod alias_lookup_once;
mod ambient_ctx_capture;
mod dynamic_slots_fixture_repos;
mod dynamic_schema_slot_captures;
mod dynamic_schema_slot_positions;
mod dynamic_schema_slot_precedence;
mod dynamic_schema_slot_read_order;
mod dynamic_schema_slot_surfaces;
mod dynamic_schema_slot_schema_files;
mod dynamic_schema_slot_template_triggers;
mod dynamic_schema_slot_template_types;
mod dynamic_schema_slots;
mod array_rendering_json;
mod as_block_error_registry;
mod backslash_escape_spans;
mod binding_contract;
mod base_schema_end_to_end;
mod benchmark_fixtures;
mod blast_radius_brackets;
mod blast_radius_events;
mod blast_radius_functions;
mod blast_radius_report;
#[cfg(feature = "effects-instrumentation")]
mod blocking_policy;
mod blockquote_list_spacing;
mod captured_excerpts;
mod clean_compose_equivalence;
mod clean_counters;
mod clean_parity;
mod clean_real_world_prompt;
mod clean_frontmatter_repair;
mod clean_rules;
mod code_link;
mod compose_phase6;
mod compose_reuse_phase5;
mod content_policy_compose_contract;
mod content_policy_disk_baseline;
mod content_policy_duration_parity;
mod content_policy_embedded_baseline;
mod content_policy_editor_schema;
mod cutover_reference;
mod debug_test;
#[cfg(windows)]
mod declined_path_transclusion;
mod diagnostic_positions;
mod disclosure_render_targets;
mod disclosure_transclusion_integration;
mod editor_observation;
mod effects_integration;
mod error_snapshots;
mod expression_regression;
mod expression_strict_equality;
mod expression_type_scope;
mod host_functions;
mod host_namespaces;
mod embedded_registration;
mod host_registration;
mod host_registration_snapshot;
mod host_registration_locations;
mod host_registration_labels;
mod host_registration_companions;
mod host_selection;
mod foreign_document_compose;
#[cfg(feature = "effects-instrumentation")]
mod design_time_call_check;
#[cfg(feature = "effects-instrumentation")]
mod variable_type_projection;
mod member_check;
mod compose_member_warnings;
#[cfg(feature = "effects-instrumentation")]
mod file_predicates;
#[cfg(feature = "effects-instrumentation")]
mod flow_sensitive_narrowing;
#[cfg(feature = "effects-instrumentation")]
mod compose_call_precheck;
#[cfg(feature = "effects-instrumentation")]
mod shared_diagnostics;
mod findings;
mod findings_portable_paths;
mod reference_suggestions;
mod passive_compose;
mod network_approval;
mod recovery_wrappers;
mod passive_shared_observations;
#[cfg(feature = "effects-instrumentation")]
mod report_diagnostics;
mod diagnostic_source_provenance;
mod diagnostic_projection;
mod diagnostic_entry;
mod diagnostic_excerpts;
mod runtime_blocking;
mod frontmatter_coercion_engine;
mod frontmatter_extraction;
mod frontmatter_surface_projection;
mod fs_capability;
mod git_context_integration;
mod global_catalog;
mod glob_consumers;
mod glob_implementation_guard;
mod horizontal_rule_integration;
mod horizontal_rule_snapshots;
mod html_inversion;
mod image_pixel_classification;
mod inline_document_text;
mod inline_envelope_prototype;
mod interpolation_literal_pipeline;
mod layout_matrix;
mod layout_snapshots;
mod lifecycle_boundary;
mod lifecycle_control_flow_spike;
mod lifecycle_edit_action;
mod lifecycle_edit_schema_parity;
mod lifecycle_event_binding;
mod lifecycle_generated_operands;
mod lifecycle_operand_validation;
mod lifecycle_recovery_delay;
mod lifecycle_run_protocol;
mod link_interpolation_integration;
mod literal_token;
mod match_keyword_input_matrix;
mod meta_schema_phase1;
mod meta_schema_phase3;
mod meta_schema_phase4;
mod meta_schema_phase5;
mod meta_schema_phase6;
mod meta_schema_reference_graph;
mod mermaid_automatic_mode;
mod mermaid_embedded_font;
mod mermaid_static_svg;
mod mermaid_syntax_highlighting;
mod mermaid_text_line_numbers;
mod meta_schema_repo_schemas;
mod missing_ctx_capture;
mod missing_inclusion_findings;
mod remedy_guard;
mod more_is_more_literals_and_indexes;
mod not_empty_frontmatter;
mod numeric_admission;
mod object_spread;
mod observed_validation;
mod path_function_contracts;
mod path_lookup_guard;
mod located_diagnostic_guard;
mod nested_composition;
mod persistent_cache_disabled;
mod predict_conflicts;
mod prelude_exports;
mod prose_wrap_parity;
mod raw_root_union_assertions;
mod raw_schema_conversion;
mod recent_commits_shared_type;
mod reference_bare_schema_roots;
mod reference_html_discovery;
mod reference_integration;
mod reference_inclusion_admission;
mod reference_inclusion_targets;
mod reference_inline_and_suppressed_inclusions;
mod reference_malformed_inclusions;
mod section_site_guard;
mod section_value_origin;
mod inherited_frontmatter;
mod supplied_value_origin;
mod reference_missing_target_class;
mod typed_diagnostic_codes;
mod link_title_migration;
mod link_title_warnings;
mod link_titles;
mod reference_provenance;
mod reference_report;
mod reference_root_heading_admission;
mod request_config;
mod request_context_builder;
mod required_context;
mod render_comparison;
mod render_invariants;
mod render_tree_hr_snapshots;
mod render_tree_roundtrip;
mod request_context_epoch;
mod schema_phase_validation;
mod prompt_launch_layers;
mod prompt_launch_placeholders;
mod schema_quoting_safety;
mod schema_embedded_trigger_bundles;
mod shipped_artifacts;
mod prepared_trigger_bundles;
mod effective_default_preparation;
mod effective_schema_layering;
mod layered_validator_identities;
#[cfg(feature = "work-counters")]
mod raw_declaration_projection;
#[cfg(feature = "work-counters")]
mod hot_path_work_counters;
#[cfg(feature = "work-counters")]
mod shared_schema_preparation;
mod schema_enhancements_matrix;
mod schema_extraction_characterization;
mod schema_language_ownership_guard;
mod shipped_corpus_invocation;
mod validation_contract_parity;
mod schema_expression_syntax_checks;
mod schema_grammar_descriptors;
mod schema_nested_template_deferral;
mod schema_reference_parity;
mod schema_roots;
mod schema_yaml_spellings;
mod schemas_conjunctive_lowering;
mod schemas_constraints_block_matrix;
mod schemas_convert_snapshots;
mod schema_json_key_order;
mod schemas_core_type_grammar;
mod schemas_detect_table;
mod schemas_grammar_proptest;
mod schemas_literal_expression;
mod schemas_alphanumeric_check_cache;
mod schemas_named_import_errors;
mod schemas_named_type_memo;
mod schemas_named_type_merge;
mod schemas_required_count_matrix;
mod schemas_union_fixture_controls;
mod schemas_union_postfix;
mod schemas_union_report;
mod schemas_union_coerce;
mod schemas_union_rewrite;
mod schemas_rewrite_arm_validators;
mod schemas_union_clean;
mod schemas_union_completion;
mod schemas_union_typed_consumers;
mod schemas_union_schema_matrix;
mod schemas_source_projection;
mod schemas_validate_table;
mod schemas_validation_summary;
mod schema_validation_timings;
mod schema_cache_validity;
mod scope_site_conformance;
mod semantic_results_never_persist;
mod stored_type_guards;
mod serialized_code_neighbors;
mod recursive_schema_caller_files;
mod recursive_schema_golden;
mod recursive_schema_merge;
mod recursive_schema_types;
mod recursive_schema_validator_probe;
mod recursive_schema_reporting;
mod recursive_schema_clean;
mod schema_key_findings;
mod recursive_schema_conversion;
mod recursive_schema_rewrite;
mod recursive_schema_completion;
mod recursive_schema_typed_consumers;
mod recursive_schema_frozen_fixture;
mod shared_acyclic_consumers;
mod shared_acyclic_definitions;
mod shared_acyclic_selection;
mod shipped_schema_corpus;
mod set_overlay_integration;
mod frontmatter_merge_order;
mod frontmatter_path_edit;
mod yaml_edit;
mod shell_block_integration;
mod shell_expansion_coordinates;
mod shell_result_values;
mod shell_permissions;
mod shell_template_policy;
mod shell_template_discovery;
mod shell_template_execution;
mod shell_template_guards;
mod shell_template_body_guards;
mod preflight_child_state_parity;
mod preflight_ignore_invalid_inclusions;
mod preflight_missing_frontmatter_inclusions;
mod preflight_repository_sigils;
mod shell_probe_preflight;
mod span_compat;
mod simplified_schema_reexports;
mod strict_equality_composition;
mod style_features_baseline;
mod style_features_phase5;
mod style_frontmatter;
mod style_frontmatter_parity;
mod style_layers;
mod style_layer_matrix;
mod style_effective_lowering;
mod suggest_constraint_phase1;
mod suggest_constraint_phase2;
mod suggest_constraint_phase3;
mod suggest_constraint_phase4;
mod tab_indentation_repair_parity;
mod ternary_integration;
mod test_layout;
mod toc_target_read_sites;
mod transcluded_shell_failure;
mod tree_features_characterization;
mod kind_semantic_checks;
mod callable_catalog_validation;
mod trigger_discovery_recovery;
mod yaml_document_loading;
mod yaml_document_selection;
mod yaml_kind_registry;
mod trigger_envelope_claim;
mod trigger_input_matrix;
mod trigger_payload_load_errors;
mod trigger_match_grammar;
mod trigger_selection_parity;
mod trigger_spelling_guard;
mod type_scope_ownership_guard;
mod unknown_identifier_warning;
mod collection_analysis;
mod collection_blocks;
mod collection_discovery;
mod collection_execution;
mod collection_expression_surfaces;
#[cfg(feature = "effects-instrumentation")]
mod collection_effects;
mod url_root_identity;
mod yaml_block_parity;
mod lifecycle_created_files;
mod lifecycle_passive_compose;
mod lifecycle_schema_generation;
mod lifecycle_schema_parity;
mod lifecycle_call_form_schema;
mod yaml_serializer_guard;

mod user_event_authoring;

mod user_event_catalog;

mod user_event_templates;

mod user_event_occurrences;

mod user_event_document_producers;

#[cfg(feature = "effects-instrumentation")]
mod user_event_presentation;

mod shown_positions;
mod html_code_panels;

mod user_event_gallery;

mod document_user_events;

mod document_reference_events;

mod document_data_events;

mod execution_user_events;

mod user_event_lifecycle_refusals;
mod user_event_sentences;
mod user_event_schema_producers;
mod user_event_parameters_producers;
mod user_event_config_producers;
mod user_event_expression_producers;
mod user_event_reference_producers;
mod user_event_orchestration_producers;
mod user_event_sequence_producers;
mod user_event_result_producers;
mod user_event_runtime_producers;
mod user_event_required_property;
mod prompt_completion;

mod user_event_migration;

mod error_contract_domains;
mod error_contract_guards;
mod error_contract_handlers;
mod error_contract_index;
mod error_record_contracts;

mod schema_aggregate_events;
