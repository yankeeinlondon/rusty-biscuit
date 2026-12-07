---
kind: plan
total-phases: 6
created: 2026-12-05
status: planned
phase: 7
agent: codex/gpt-6.1-sol
yolo: 'true'
source_files_during_phase_1:
    - claudine/cli/src/commands/document_check/outcome.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/dry_run_root_independent.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/lifecycle_directive_matrix.rs
    - claudine/cli/tests/l1/lifecycle_initialize_zero_attempts.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/loop_break.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_grammar_matrix.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/coordinator/active.rs
    - claudine/lib/src/composition/coordinator/mod.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/mod.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/diagnostics/restored.rs
    - claudine/lib/src/diagnostics/user_events.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/dmls/src/diagnostics/document_events.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/observed.rs
    - darkmatter/dmls/src/overlay/analysis.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/mod.rs
    - darkmatter/dmls/src/workspace/documents.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/document_user_events.rs
    - darkmatter/dmls/tests/l1/user_event_occurrences.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/record.rs
    - darkmatter/lib/src/user_events/template/expressions.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/l1/user_event_records.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/error.yaml
    - darkmatter/schemas/partials/user-event-template.yaml
    - darkmatter/schemas/partials/user-event.yaml
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - simplified-schema/lib/src/positions.rs
    - simplified-schema/lib/tests/l1/main.rs
    - darkmatter/dmls/src/providers/frontmatter/event_template.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/src/user_events/template/completion.rs
    - darkmatter/lib/src/user_events/template/directives.rs
    - darkmatter/lib/src/user_events/template/usage.rs
    - darkmatter/lib/tests/l1/captured_excerpts.rs
    - darkmatter/lib/tests/l1/user_event_lifecycle_refusals.rs
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - simplified-schema/lib/tests/l1/exact_ranges.rs
    - 'claudine/cli/tests/l1/snapshots/ (45 insta snapshots: dry_run_check, error_renderer_corpus)'
    - 'darkmatter/user-events/**/event.md (all other 153 templates: mechanical `err.` root prefix)'
docs_updated_during_phase_1:
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/pre-flight-checks.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/index.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/user-events.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
    - simplified-schema
    - renderable
source_files_during_phase_2:
    - claudine/cli/src/commands/document_check/choice.rs
    - claudine/cli/src/commands/document_check/keys.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/commands/wrap/profile/opencode.rs
    - claudine/cli/src/commands/wrap/profile/resolve.rs
    - claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
    - claudine/cli/src/commands/wrap/resume.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_report/tests.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/l1/agent_cwd.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_named_type_import.rs
    - claudine/cli/tests/l1/compose_removed_validation_keys.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_body_source.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_file_choices.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
    - claudine/cli/tests/l1/dry_run_launch_values.rs
    - claudine/cli/tests/l1/dry_run_network_approval.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_root_independent.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/dry_run_schema_reference_template.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs
    - claudine/cli/tests/l1/invalid_trigger_warnings.rs
    - claudine/cli/tests/l1/level1_compose_autocomplete_failure_pty.rs
    - claudine/cli/tests/l1/level1_provided_partial_file_pty.rs
    - claudine/cli/tests/l1/level1_review_router_partial_pty.rs
    - claudine/cli/tests/l1/literal_glob_hint.rs
    - claudine/cli/tests/l1/loop_config_matrix.rs
    - claudine/cli/tests/l1/provider_tail_launch.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_grammar_matrix.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/shell_missing_values.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
    - claudine/cli/tests/l1/supplied_value_origin.rs
    - claudine/cli/tests/l1/wrap_basics.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/closure.rs
    - claudine/lib/src/composition/closure/tests.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/registration/published.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/warning.rs
    - claudine/lib/src/composition/schema/translate.rs
    - claudine/lib/src/config/json_conversion.rs
    - claudine/lib/src/config/load.rs
    - claudine/lib/src/diagnostics/user_events.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/init.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/src/io/tests.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/clean_frontmatter.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_refs_and_missing.rs
    - darkmatter/cli/tests/l1/compose_remedy_matrix.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_setters.rs
    - darkmatter/cli/tests/l1/compose_shell.rs
    - darkmatter/cli/tests/l1/compose_shell_template.rs
    - darkmatter/cli/tests/l1/compose_state_set.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slots.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/property_paths.rs
    - darkmatter/cli/tests/l1/render_dispatch.rs
    - darkmatter/cli/tests/l1/render_style_acceptance.rs
    - darkmatter/cli/tests/l1/render_style_wiring.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_trigger_rename.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/document_user_events.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs
    - darkmatter/lib/src/config/init.rs
    - darkmatter/lib/src/config/load.rs
    - darkmatter/lib/src/config/load/entries.rs
    - darkmatter/lib/src/config/load/error.rs
    - darkmatter/lib/src/config/load/reference.rs
    - darkmatter/lib/src/config/migration.rs
    - darkmatter/lib/src/config/network.rs
    - darkmatter/lib/src/config/permissions.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/bundle.rs
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/config/schema.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
    - darkmatter/lib/src/markdown/compose/expression/data/contract.rs
    - darkmatter/lib/src/markdown/compose/expression/data/error.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/compose/setters.rs
    - darkmatter/lib/src/markdown/errors/blocks.rs
    - darkmatter/lib/src/markdown/hash/mod.rs
    - darkmatter/lib/src/markdown/hash/write.rs
    - darkmatter/lib/src/markdown/lists/declaration.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/src/markdown/types.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/document_data_events.rs
    - darkmatter/lib/tests/l1/document_schema_events.rs
    - darkmatter/lib/tests/l1/document_user_events.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/inline_document_text.rs
    - darkmatter/lib/tests/l1/list_error_catalog.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/recursive_schema_types.rs
    - darkmatter/lib/tests/l1/schema_aggregate_events.rs
    - darkmatter/lib/tests/l1/schema_expression_syntax_checks.rs
    - darkmatter/lib/tests/l1/schema_grammar_descriptors.rs
    - darkmatter/lib/tests/l1/schemas_alphanumeric_check_cache.rs
    - darkmatter/lib/tests/l1/schemas_named_type_merge.rs
    - darkmatter/lib/tests/l1/schemas_union_postfix.rs
    - darkmatter/lib/tests/l1/shared_acyclic_selection.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
    - darkmatter/lib/tests/l1/trigger_spelling_guard.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_config_producers.rs
    - darkmatter/lib/tests/l1/user_event_parameters_producers.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/user-events/config/invalid-value/event.md
    - darkmatter/user-events/config/malformed-path/event.md
    - darkmatter/user-events/config/malformed/event.md
    - darkmatter/user-events/config/missing-file/event.md
    - darkmatter/user-events/frontmatter/malformed/event.md
    - darkmatter/user-events/integration/always-true/event.md
    - darkmatter/user-events/integration/ambiguous/event.md
    - darkmatter/user-events/integration/conflict/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/integration/missing-file/event.md
    - darkmatter/user-events/integration/not-approved/event.md
    - darkmatter/user-events/list/cycle/event.md
    - darkmatter/user-events/list/empty/event.md
    - darkmatter/user-events/list/invalid-type/event.md
    - darkmatter/user-events/list/invalid-value/event.md
    - darkmatter/user-events/list/malformed/event.md
    - darkmatter/user-events/list/missing/event.md
    - darkmatter/user-events/list/not-allowed/event.md
    - darkmatter/user-events/list/runaway/event.md
    - darkmatter/user-events/list/unknown/event.md
    - darkmatter/user-events/parameters/ambiguous/event.md
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - darkmatter/user-events/schema/conflict/event.md
    - darkmatter/user-events/schema/cycle/event.md
    - darkmatter/user-events/schema/empty/event.md
    - darkmatter/user-events/schema/invalid-type/event.md
    - darkmatter/user-events/schema/malformed-path/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/schema/missing-file/event.md
    - darkmatter/user-events/schema/not-allowed/event.md
    - darkmatter/user-events/schema/not-approved/event.md
    - darkmatter/user-events/schema/not-readable/event.md
    - darkmatter/user-events/schema/unknown/event.md
    - simplified-schema/lib/src/coercion/engine.rs
    - simplified-schema/lib/src/coercion/mod.rs
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/inspect.rs
    - simplified-schema/lib/src/resolve/recursive.rs
    - simplified-schema/lib/src/resolve/select.rs
    - simplified-schema/lib/src/schema/layer.rs
    - simplified-schema/lib/src/schema/mod.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/src/yaml_documents/registry.rs
    - simplified-schema/lib/tests/l1/isolated_constraint.rs
    - simplified-schema/lib/tests/l1/object_composition.rs
    - simplified-schema/lib/tests/l1/shared_error_order.rs
docs_updated_during_phase_2:
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/hash.md
    - darkmatter/docs/cli/init.md
    - darkmatter/docs/cli/policy.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/configuration.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/list-documents.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/permissions.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
    - simplified-schema/docs/topics/simplified-schema-struct.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/frontmatter.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/simplified-schema/SKILL.md
    - claudine/docs/use-skills/use-claudine/config.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
source_files_during_phase_3:
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/ctx_per_run.rs
    - claudine/cli/tests/l1/current_boundaries.rs
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_sections.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_discovery_shapes.rs
    - claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/dry_run_network_approval.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
    - claudine/cli/tests/l1/dry_run_root_independent.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
    - claudine/cli/tests/l1/live_recovered_warnings.rs
    - claudine/cli/tests/l1/research_sequence_artifacts.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_grammar_matrix.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_live_empty_prompt.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
    - claudine/cli/tests/l1/task_guards.rs
    - claudine/cli/tests/l1/task_input_precedence.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
    - claudine/cli/tests/prompts/shipped_prompt_contract.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/error/empty_prompt.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/provider.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/tests/l1/host_catalog.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_after_initialize.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_collection_controls.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_file_predicates.rs
    - darkmatter/cli/tests/l1/compose_foreign_documents.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_interpolation.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_refs_and_missing.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_state_set.rs
    - darkmatter/cli/tests/l1/compose_terminal_detection.rs
    - darkmatter/cli/tests/l1/compose_transclusion.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/config_notices.rs
    - darkmatter/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/expression_recovery.rs
    - darkmatter/cli/tests/l1/layout_style_frontmatter.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/literal_glob_hint.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_basic.rs
    - darkmatter/cli/tests/l1/render_dispatch.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/supplied_section_recovery.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_errors.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/document_events.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/nested_span.rs
    - darkmatter/dmls/src/overlay/directives.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/providers/collections.rs
    - darkmatter/dmls/src/providers/diagnostics.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/wiki.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/document_user_events.rs
    - darkmatter/dmls/tests/l1/lifecycle_event_views.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/typed_load_data_editor.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/cleanup/link_titles.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/error.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/current_member_check.rs
    - darkmatter/lib/src/markdown/compose/expression/data/error.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/data/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/data/options.rs
    - darkmatter/lib/src/markdown/compose/expression/data/parse.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/member_check.rs
    - darkmatter/lib/src/markdown/compose/icmp.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/src/markdown/compose/link_title_warnings.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/transclusion/mod.rs
    - darkmatter/lib/src/markdown/compose/transclusion/parser.rs
    - darkmatter/lib/src/markdown/compose/transclusion/types.rs
    - darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
    - darkmatter/lib/src/markdown/normalize/mod.rs
    - darkmatter/lib/src/markdown/normalize/types.rs
    - darkmatter/lib/src/markdown/output/code_block.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/src/markdown/types.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/style/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/document_reference.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/interpolation.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/current_root_migration_guard.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/diagnostic_source_provenance.rs
    - darkmatter/lib/tests/l1/document_reference_events.rs
    - darkmatter/lib/tests/l1/document_schema_events.rs
    - darkmatter/lib/tests/l1/document_user_events.rs
    - darkmatter/lib/tests/l1/error_snapshots/deferred_set.rs
    - darkmatter/lib/tests/l1/error_snapshots/transclusion.rs
    - darkmatter/lib/tests/l1/load_data_execution.rs
    - darkmatter/lib/tests/l1/load_data_options.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_document_producers.rs
    - darkmatter/lib/tests/l1/user_event_expression_producers.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_parameters_producers.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/l1/user_event_reference_producers.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/user-events/body/empty/event.md
    - darkmatter/user-events/code-block/unknown/event.md
    - darkmatter/user-events/collection/invalid-type/event.md
    - darkmatter/user-events/collection/not-iterable/event.md
    - darkmatter/user-events/collection/untyped-source/event.md
    - darkmatter/user-events/condition/undefined-untyped/event.md
    - darkmatter/user-events/data/ambiguous/event.md
    - darkmatter/user-events/data/invalid-option/event.md
    - darkmatter/user-events/data/invalid-type/event.md
    - darkmatter/user-events/data/malformed/event.md
    - darkmatter/user-events/data/not-allowed/event.md
    - darkmatter/user-events/data/unsupported/event.md
    - darkmatter/user-events/directive/invalid-option/event.md
    - darkmatter/user-events/directive/malformed/event.md
    - darkmatter/user-events/directive/not-allowed/event.md
    - darkmatter/user-events/directive/unclosed/event.md
    - darkmatter/user-events/directive/unknown/event.md
    - darkmatter/user-events/directive/unopened/event.md
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/invalid-type/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/expression/not-allowed/event.md
    - darkmatter/user-events/expression/runaway/event.md
    - darkmatter/user-events/expression/unknown/event.md
    - darkmatter/user-events/heading/conflict/event.md
    - darkmatter/user-events/heading/invalid-value/event.md
    - darkmatter/user-events/image/empty/event.md
    - darkmatter/user-events/image/malformed-url/event.md
    - darkmatter/user-events/image/missing-file/event.md
    - darkmatter/user-events/image/unsupported/event.md
    - darkmatter/user-events/interpolate/not-allowed/event.md
    - darkmatter/user-events/interpolate/undefined-untyped/event.md
    - darkmatter/user-events/link/deprecated/event.md
    - darkmatter/user-events/link/empty/event.md
    - darkmatter/user-events/link/malformed-url/event.md
    - darkmatter/user-events/link/malformed/event.md
    - darkmatter/user-events/link/missing-anchor/event.md
    - darkmatter/user-events/link/missing-file/event.md
    - darkmatter/user-events/link/not-portable/event.md
    - darkmatter/user-events/style/conflict/event.md
    - darkmatter/user-events/style/deprecated/event.md
    - darkmatter/user-events/style/empty/event.md
    - darkmatter/user-events/style/invalid-type/event.md
    - darkmatter/user-events/style/invalid-value/event.md
    - darkmatter/user-events/style/unknown/event.md
    - darkmatter/user-events/transclude/conflict/event.md
    - darkmatter/user-events/transclude/cycle/event.md
    - darkmatter/user-events/transclude/invalid-option/event.md
    - darkmatter/user-events/transclude/malformed-path/event.md
    - darkmatter/user-events/transclude/malformed-url/event.md
    - darkmatter/user-events/transclude/missing-file/event.md
    - darkmatter/user-events/transclude/missing/event.md
    - darkmatter/user-events/transclude/not-approved/event.md
    - darkmatter/user-events/transclude/not-readable/event.md
    - darkmatter/user-events/transclude/not-ready/event.md
    - renderable/src/output/link_metadata.rs
docs_updated_during_phase_3:
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/policy.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/preflight-checks.md
    - darkmatter/docs/inline/toc-linking.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/topics/hyperlinking.md
    - darkmatter/docs/topics/loading-data.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/expressions.md
    - .claude/skills/darkmatter/library-surfaces.md
    - .claude/skills/darkmatter/user-events.md
source_files_during_phase_4:
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/setters.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/flags.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/terminal_routing.rs
    - claudine/cli/src/commands/wrap/system_prompt.rs
    - claudine/cli/src/commands/wrap/system_prompt/tests.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/characterization_error_routes.rs
    - claudine/cli/tests/l1/compose_presence_parity.rs
    - claudine/cli/tests/l1/compose_prompt_tiers.rs
    - claudine/cli/tests/l1/contamination_probes.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_body_sections.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_duration_flags.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_loop_caps.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/dry_run_root_independent.rs
    - claudine/cli/tests/l1/dry_run_root_probe.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/error_guards.rs
    - claudine/cli/tests/l1/handoff_owners.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs
    - claudine/cli/tests/l1/invalid_setter_events.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs
    - claudine/cli/tests/l1/lifecycle_directive_matrix.rs
    - claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs
    - claudine/cli/tests/l1/lifecycle_edit_action.rs
    - claudine/cli/tests/l1/lifecycle_prep.rs
    - claudine/cli/tests/l1/lifecycle_refusal_reports.rs
    - claudine/cli/tests/l1/lifecycle_renamed_events.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
    - claudine/cli/tests/l1/lifecycle_set_shell_values.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/loop_cli.rs
    - claudine/cli/tests/l1/loop_initialize_state.rs
    - claudine/cli/tests/l1/loop_primitives.rs
    - claudine/cli/tests/l1/loop_startup_source.rs
    - claudine/cli/tests/l1/mcp_cli.rs
    - claudine/cli/tests/l1/provider_tail_notice.rs
    - claudine/cli/tests/l1/provider_tail_ownership.rs
    - claudine/cli/tests/l1/restored_events.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_dry_run_parity.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_grammar_matrix.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_prompt_property.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/setter_after_switch.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap
    - claudine/cli/tests/l1/wrap_basics.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/cli/tests/l1/wrap_inline_compose.rs
    - claudine/cli/tests/l1/wrap_perf.rs
    - claudine/cli/tests/l1/wrap_provider_flags.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/closure.rs
    - claudine/lib/src/composition/closure/persist.rs
    - claudine/lib/src/composition/completion.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/sequence_loop.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/result_facts.rs
    - claudine/lib/src/composition/error/user_events/result_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/sequence_facts.rs
    - claudine/lib/src/composition/error/user_events/sequence_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/lib/src/composition/lifecycle/context/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/diagnostics/user_events.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - darkmatter/cli/src/commands/frontmatter.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_foreign_documents.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_setters.rs
    - darkmatter/cli/tests/l1/editor_service.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/property_paths.rs
    - darkmatter/cli/tests/l1/rm.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/overlay/sequence_states.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/src/editor/mod.rs
    - darkmatter/lib/src/editor/service.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/context.rs
    - darkmatter/lib/src/lifecycle/context/tests.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/run_guard.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/effects_integration.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/list_error_catalog.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/lib/tests/l1/user_event_result_producers.rs
    - darkmatter/lib/tests/l1/user_event_sequence_producers.rs
    - darkmatter/user-events/changes/missing/event.md
    - darkmatter/user-events/changes/unexpected/event.md
    - darkmatter/user-events/command/invalid-type/event.md
    - darkmatter/user-events/command/invalid-value/event.md
    - darkmatter/user-events/command/malformed-url/event.md
    - darkmatter/user-events/command/malformed/event.md
    - darkmatter/user-events/lifecycle/conflict/event.md
    - darkmatter/user-events/lifecycle/failed/event.md
    - darkmatter/user-events/lifecycle/invalid-type/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
    - darkmatter/user-events/lifecycle/unknown/event.md
    - darkmatter/user-events/loop/never-ends/event.md
    - darkmatter/user-events/output/empty/event.md
    - darkmatter/user-events/output/invalid-value/event.md
    - darkmatter/user-events/output/missing/event.md
    - darkmatter/user-events/output/unchanged/event.md
    - darkmatter/user-events/sequence/conflict/event.md
    - darkmatter/user-events/sequence/invalid-type/event.md
    - darkmatter/user-events/sequence/missing-file/event.md
    - darkmatter/user-events/sequence/missing/event.md
    - darkmatter/user-events/sequence/not-allowed/event.md
docs_updated_during_phase_4:
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/user-events.md
source_files_during_phase_5:
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/selection_trace.rs
    - claudine/cli/src/commands/wrap/system_prompt.rs
    - claudine/cli/src/commands/wrap/system_prompt/tests.rs
    - claudine/cli/src/commands/wrap/tests.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_report/tests.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/src/output/mod.rs
    - claudine/cli/tests/common/mutation_paths.rs
    - claudine/cli/tests/l1/codex_app_server.rs
    - claudine/cli/tests/l1/compose_interactive_timeout_cli.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/document_environment_routes.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_discovery_shapes.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_interactive_session.rs
    - claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
    - claudine/cli/tests/l1/dry_run_launch_values.rs
    - claudine/cli/tests/l1/implement_plan_commit_message.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/launch_refusal_blocks.rs
    - claudine/cli/tests/l1/level1_ownership_prompt_pty.rs
    - claudine/cli/tests/l1/lifecycle_edit_action.rs
    - claudine/cli/tests/l1/lifecycle_mutation_root.rs
    - claudine/cli/tests/l1/lifecycle_refusal_reports.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/loop_cli.rs
    - claudine/cli/tests/l1/pi_managed_rpc.rs
    - claudine/cli/tests/l1/preflight_execution_parity.rs
    - claudine/cli/tests/l1/provider_tail_launch.rs
    - claudine/cli/tests/l1/provider_tail_ownership.rs
    - claudine/cli/tests/l1/retry_unknown_agent.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_selected_source.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/setter_after_switch.rs
    - claudine/cli/tests/l1/shell_approval_prompt.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/l1/task_guards.rs
    - claudine/cli/tests/l1/task_input_precedence.rs
    - claudine/cli/tests/l1/wrap_compose_agent.rs
    - claudine/cli/tests/l1/wrap_compose_preflight.rs
    - claudine/cli/tests/l1/wrap_inline_compose.rs
    - claudine/cli/tests/l1/wrap_inline_compose_interactive.rs
    - claudine/cli/tests/l1/wrap_opencode.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/agent_facts.rs
    - claudine/lib/src/composition/error/user_events/agent_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/system_facts.rs
    - claudine/lib/src/composition/error/user_events/system_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/guardrails.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/lib/src/composition/lifecycle/context/tests.rs
    - claudine/lib/src/composition/lifecycle/report.rs
    - claudine/lib/src/composition/lifecycle/runtime.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/warning.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/reapproval.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/diagnostics/restored/tests.rs
    - claudine/lib/src/diagnostics/user_events.rs
    - claudine/lib/src/diagnostics/user_events/runtime_facts.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - claudine/lib/src/harness/error.rs
    - claudine/lib/src/harness/error/tests.rs
    - claudine/lib/src/harness/shell.rs
    - claudine/lib/src/invocation_context/tests.rs
    - darkmatter/cli/src/approval.rs
    - darkmatter/cli/src/commands/clean.rs
    - darkmatter/cli/src/commands/init.rs
    - darkmatter/cli/src/commands/schema/detect.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/src/io/tests.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/l1/approval_prompt.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_collection_controls.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_nested_markdown.rs
    - darkmatter/cli/tests/l1/compose_remote_caching.rs
    - darkmatter/cli/tests/l1/compose_shell.rs
    - darkmatter/cli/tests/l1/compose_shell_template.rs
    - darkmatter/cli/tests/l1/compose_transclusion.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/hash_entry_precedence.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/output_commands.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/dmls/src/providers/diagnostics.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/tests/l1/document_user_events.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/src/config/permissions/persist.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/write.rs
    - darkmatter/lib/src/editor/service.rs
    - darkmatter/lib/src/effects/fs_write.rs
    - darkmatter/lib/src/findings/identity.rs
    - darkmatter/lib/src/lifecycle/cancellation.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/template/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/template/target.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/types.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/document_reference.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/document_schema_events.rs
    - darkmatter/lib/tests/l1/effects_integration.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/inclusion_target_sites.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/shell_permissions.rs
    - darkmatter/lib/tests/l1/slot_permissions.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/user-events/agent/exited/event.md
    - darkmatter/user-events/agent/launch-failed/event.md
    - darkmatter/user-events/agent/malformed/event.md
    - darkmatter/user-events/agent/missing/event.md
    - darkmatter/user-events/agent/not-authorized/event.md
    - darkmatter/user-events/agent/not-installed/event.md
    - darkmatter/user-events/agent/out-of-credit/event.md
    - darkmatter/user-events/agent/plan-capped/event.md
    - darkmatter/user-events/agent/plan-capped/weekly/event.md
    - darkmatter/user-events/agent/rate-limited/event.md
    - darkmatter/user-events/agent/unknown/event.md
    - darkmatter/user-events/agent/unsupported/event.md
    - darkmatter/user-events/config/invalid-value/event.md
    - darkmatter/user-events/internal/bug/event.md
    - darkmatter/user-events/lifecycle/failed/event.md
    - darkmatter/user-events/session/conflict/event.md
    - darkmatter/user-events/session/context/low/event.md
    - darkmatter/user-events/session/incomplete/event.md
    - darkmatter/user-events/session/interrupted/event.md
    - darkmatter/user-events/session/runaway/event.md
    - darkmatter/user-events/session/timed-out/event.md
    - darkmatter/user-events/shell/allowlist/malformed/event.md
    - darkmatter/user-events/shell/allowlist/missing-file/event.md
    - darkmatter/user-events/shell/failed/event.md
    - darkmatter/user-events/shell/malformed/event.md
    - darkmatter/user-events/shell/not-approved/event.md
    - darkmatter/user-events/shell/timed-out/event.md
    - darkmatter/user-events/system/file/not-allowed/event.md
    - darkmatter/user-events/system/file/not-readable/event.md
    - darkmatter/user-events/system/file/not-writable/event.md
    - darkmatter/user-events/system/network/error-response/event.md
    - darkmatter/user-events/system/network/failed/event.md
    - darkmatter/user-events/system/network/slow/event.md
    - darkmatter/user-events/system/network/unreachable/event.md
    - darkmatter/user-events/system/program/launch-failed/event.md
docs_updated_during_phase_5:
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/argv-normalization.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/repo-isolation.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/index.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/os/SKILL.md
source_files_during_phase_6:
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.md
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.trace
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/dry_run_body_sections.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_file_choices.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/setup_command.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_interpolation.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_shared_observations.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/usage.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/document_user_events.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/user-events/condition/undefined-untyped/event.md
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/expression/not-allowed/event.md
    - darkmatter/user-events/interpolate/undefined-untyped/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
docs_updated_during_phase_6:
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/render.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/darkmatter-rendering-pipeline.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/call-check.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language-core.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/os/build-hosts.md
    - .claude/skills/os/macos.md
    - .claude/skills/simplified-schema/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-darkmatter/library.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source-code:
    - 'claudine/cli/tests/l1/snapshots/ (45 insta snapshots: dry_run_check, error_renderer_corpus)'
    - 'darkmatter/user-events/**/event.md (all other 153 templates: mechanical `err.` root prefix)'
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/setters.rs
    - claudine/cli/src/commands/document_check/choice.rs
    - claudine/cli/src/commands/document_check/keys.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/outcome.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/flags.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/terminal_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/profile/opencode.rs
    - claudine/cli/src/commands/wrap/profile/resolve.rs
    - claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
    - claudine/cli/src/commands/wrap/resume.rs
    - claudine/cli/src/commands/wrap/selection_trace.rs
    - claudine/cli/src/commands/wrap/system_prompt.rs
    - claudine/cli/src/commands/wrap/system_prompt/tests.rs
    - claudine/cli/src/commands/wrap/tests.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_report/tests.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/src/output/mod.rs
    - claudine/cli/tests/common/mutation_paths.rs
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.md
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.trace
    - claudine/cli/tests/l1/agent_cwd.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/characterization_error_routes.rs
    - claudine/cli/tests/l1/codex_app_server.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/compose_interactive_timeout_cli.rs
    - claudine/cli/tests/l1/compose_named_type_import.rs
    - claudine/cli/tests/l1/compose_presence_parity.rs
    - claudine/cli/tests/l1/compose_prompt_tiers.rs
    - claudine/cli/tests/l1/compose_removed_validation_keys.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/contamination_probes.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/ctx_per_run.rs
    - claudine/cli/tests/l1/current_boundaries.rs
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/document_environment_routes.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_body_sections.rs
    - claudine/cli/tests/l1/dry_run_body_source.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_discovery_shapes.rs
    - claudine/cli/tests/l1/dry_run_duration_flags.rs
    - claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
    - claudine/cli/tests/l1/dry_run_file_choices.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_interactive_session.rs
    - claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
    - claudine/cli/tests/l1/dry_run_launch_values.rs
    - claudine/cli/tests/l1/dry_run_loop_caps.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/dry_run_network_approval.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
    - claudine/cli/tests/l1/dry_run_root_independent.rs
    - claudine/cli/tests/l1/dry_run_root_probe.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/dry_run_schema_reference_template.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - claudine/cli/tests/l1/error_guards.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/handoff_owners.rs
    - claudine/cli/tests/l1/implement_plan_commit_message.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs
    - claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/invalid_setter_events.rs
    - claudine/cli/tests/l1/invalid_trigger_warnings.rs
    - claudine/cli/tests/l1/launch_refusal_blocks.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/level1_compose_autocomplete_failure_pty.rs
    - claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs
    - claudine/cli/tests/l1/level1_ownership_prompt_pty.rs
    - claudine/cli/tests/l1/level1_provided_partial_file_pty.rs
    - claudine/cli/tests/l1/level1_review_router_partial_pty.rs
    - claudine/cli/tests/l1/lifecycle_directive_matrix.rs
    - claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs
    - claudine/cli/tests/l1/lifecycle_edit_action.rs
    - claudine/cli/tests/l1/lifecycle_initialize_zero_attempts.rs
    - claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
    - claudine/cli/tests/l1/lifecycle_mutation_root.rs
    - claudine/cli/tests/l1/lifecycle_prep.rs
    - claudine/cli/tests/l1/lifecycle_refusal_reports.rs
    - claudine/cli/tests/l1/lifecycle_renamed_events.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
    - claudine/cli/tests/l1/lifecycle_set_shell_values.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/literal_glob_hint.rs
    - claudine/cli/tests/l1/live_recovered_warnings.rs
    - claudine/cli/tests/l1/loop_break.rs
    - claudine/cli/tests/l1/loop_cli.rs
    - claudine/cli/tests/l1/loop_config_matrix.rs
    - claudine/cli/tests/l1/loop_initialize_state.rs
    - claudine/cli/tests/l1/loop_primitives.rs
    - claudine/cli/tests/l1/loop_startup_source.rs
    - claudine/cli/tests/l1/mcp_cli.rs
    - claudine/cli/tests/l1/pi_managed_rpc.rs
    - claudine/cli/tests/l1/preflight_execution_parity.rs
    - claudine/cli/tests/l1/provider_tail_launch.rs
    - claudine/cli/tests/l1/provider_tail_notice.rs
    - claudine/cli/tests/l1/provider_tail_ownership.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/research_sequence_artifacts.rs
    - claudine/cli/tests/l1/restored_events.rs
    - claudine/cli/tests/l1/retry_unknown_agent.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_dry_run_parity.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_grammar_matrix.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_live_empty_prompt.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_prompt_property.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_selected_source.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/setter_after_switch.rs
    - claudine/cli/tests/l1/setup_command.rs
    - claudine/cli/tests/l1/shell_approval_prompt.rs
    - claudine/cli/tests/l1/shell_missing_values.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/l1/supplied_value_origin.rs
    - claudine/cli/tests/l1/task_guards.rs
    - claudine/cli/tests/l1/task_input_precedence.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/cli/tests/l1/wrap_basics.rs
    - claudine/cli/tests/l1/wrap_compose_agent.rs
    - claudine/cli/tests/l1/wrap_compose_preflight.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/cli/tests/l1/wrap_inline_compose.rs
    - claudine/cli/tests/l1/wrap_inline_compose_interactive.rs
    - claudine/cli/tests/l1/wrap_opencode.rs
    - claudine/cli/tests/l1/wrap_perf.rs
    - claudine/cli/tests/l1/wrap_provider_flags.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/cli/tests/prompts/shipped_prompt_contract.rs
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/closure.rs
    - claudine/lib/src/composition/closure/persist.rs
    - claudine/lib/src/composition/closure/tests.rs
    - claudine/lib/src/composition/completion.rs
    - claudine/lib/src/composition/coordinator/active.rs
    - claudine/lib/src/composition/coordinator/mod.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/empty_prompt.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/provider.rs
    - claudine/lib/src/composition/error/render/sequence_loop.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/agent_facts.rs
    - claudine/lib/src/composition/error/user_events/agent_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/result_facts.rs
    - claudine/lib/src/composition/error/user_events/result_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/sequence_facts.rs
    - claudine/lib/src/composition/error/user_events/sequence_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/system_facts.rs
    - claudine/lib/src/composition/error/user_events/system_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/guardrails.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/lib/src/composition/lifecycle/context/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/mod.rs
    - claudine/lib/src/composition/lifecycle/report.rs
    - claudine/lib/src/composition/lifecycle/runtime.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
    - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/registration/published.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/warning.rs
    - claudine/lib/src/composition/schema/translate.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/reapproval.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/config/json_conversion.rs
    - claudine/lib/src/config/load.rs
    - claudine/lib/src/diagnostics/restored.rs
    - claudine/lib/src/diagnostics/restored/tests.rs
    - claudine/lib/src/diagnostics/user_events.rs
    - claudine/lib/src/diagnostics/user_events/runtime_facts.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - claudine/lib/src/harness/error.rs
    - claudine/lib/src/harness/error/tests.rs
    - claudine/lib/src/harness/shell.rs
    - claudine/lib/src/invocation_context/tests.rs
    - claudine/lib/tests/l1/host_catalog.rs
    - darkmatter/cli/src/approval.rs
    - darkmatter/cli/src/commands/clean.rs
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/commands/frontmatter.rs
    - darkmatter/cli/src/commands/init.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/detect.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/src/io/tests.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/approval_prompt.rs
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/clean_frontmatter.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_after_initialize.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_collection_controls.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_file_predicates.rs
    - darkmatter/cli/tests/l1/compose_foreign_documents.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_interpolation.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
    - darkmatter/cli/tests/l1/compose_nested_markdown.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_refs_and_missing.rs
    - darkmatter/cli/tests/l1/compose_remedy_matrix.rs
    - darkmatter/cli/tests/l1/compose_remote_caching.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_setters.rs
    - darkmatter/cli/tests/l1/compose_shared_observations.rs
    - darkmatter/cli/tests/l1/compose_shell.rs
    - darkmatter/cli/tests/l1/compose_shell_template.rs
    - darkmatter/cli/tests/l1/compose_state_set.rs
    - darkmatter/cli/tests/l1/compose_terminal_detection.rs
    - darkmatter/cli/tests/l1/compose_transclusion.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/config_notices.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slots.rs
    - darkmatter/cli/tests/l1/editor_service.rs
    - darkmatter/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/expression_recovery.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/hash_entry_precedence.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/layout_style_frontmatter.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/literal_glob_hint.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/output_commands.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/property_paths.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_basic.rs
    - darkmatter/cli/tests/l1/render_dispatch.rs
    - darkmatter/cli/tests/l1/render_style_acceptance.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/render_style_wiring.rs
    - darkmatter/cli/tests/l1/rm.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_trigger_rename.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/supplied_section_recovery.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_errors.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/document_events.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/nested_span.rs
    - darkmatter/dmls/src/diagnostics/observed.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/src/overlay/analysis.rs
    - darkmatter/dmls/src/overlay/directives.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/sequence_states.rs
    - darkmatter/dmls/src/providers/collections.rs
    - darkmatter/dmls/src/providers/diagnostics.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/event_template.rs
    - darkmatter/dmls/src/providers/mod.rs
    - darkmatter/dmls/src/providers/wiki.rs
    - darkmatter/dmls/src/workspace/documents.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/document_user_events.rs
    - darkmatter/dmls/tests/l1/lifecycle_event_views.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs
    - darkmatter/dmls/tests/l1/typed_load_data_editor.rs
    - darkmatter/dmls/tests/l1/user_event_occurrences.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/init.rs
    - darkmatter/lib/src/config/load.rs
    - darkmatter/lib/src/config/load/entries.rs
    - darkmatter/lib/src/config/load/error.rs
    - darkmatter/lib/src/config/load/reference.rs
    - darkmatter/lib/src/config/migration.rs
    - darkmatter/lib/src/config/network.rs
    - darkmatter/lib/src/config/permissions.rs
    - darkmatter/lib/src/config/permissions/persist.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/bundle.rs
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/config/schema.rs
    - darkmatter/lib/src/config/write.rs
    - darkmatter/lib/src/editor/mod.rs
    - darkmatter/lib/src/editor/service.rs
    - darkmatter/lib/src/effects/fs_write.rs
    - darkmatter/lib/src/findings/identity.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/cancellation.rs
    - darkmatter/lib/src/lifecycle/context.rs
    - darkmatter/lib/src/lifecycle/context/tests.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
    - darkmatter/lib/src/lifecycle/run_guard.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/cleanup/link_titles.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/error.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/current_member_check.rs
    - darkmatter/lib/src/markdown/compose/expression/data/contract.rs
    - darkmatter/lib/src/markdown/compose/expression/data/error.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/data/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/data/options.rs
    - darkmatter/lib/src/markdown/compose/expression/data/parse.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/member_check.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/icmp.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/src/markdown/compose/link_title_warnings.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/compose/setters.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/template/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/template/target.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/types.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/transclusion/mod.rs
    - darkmatter/lib/src/markdown/compose/transclusion/parser.rs
    - darkmatter/lib/src/markdown/compose/transclusion/types.rs
    - darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/src/markdown/errors/blocks.rs
    - darkmatter/lib/src/markdown/hash/mod.rs
    - darkmatter/lib/src/markdown/hash/write.rs
    - darkmatter/lib/src/markdown/lists/declaration.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/src/markdown/normalize/mod.rs
    - darkmatter/lib/src/markdown/normalize/types.rs
    - darkmatter/lib/src/markdown/output/code_block.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/markdown/types.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/style/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/document_reference.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/interpolation.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/record.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/src/user_events/template/completion.rs
    - darkmatter/lib/src/user_events/template/directives.rs
    - darkmatter/lib/src/user_events/template/expressions.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/src/user_events/template/usage.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/captured_excerpts.rs
    - darkmatter/lib/tests/l1/current_root_migration_guard.rs
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/diagnostic_source_provenance.rs
    - darkmatter/lib/tests/l1/document_data_events.rs
    - darkmatter/lib/tests/l1/document_reference_events.rs
    - darkmatter/lib/tests/l1/document_schema_events.rs
    - darkmatter/lib/tests/l1/document_user_events.rs
    - darkmatter/lib/tests/l1/effects_integration.rs
    - darkmatter/lib/tests/l1/error_snapshots/deferred_set.rs
    - darkmatter/lib/tests/l1/error_snapshots/transclusion.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/inclusion_target_sites.rs
    - darkmatter/lib/tests/l1/inline_document_text.rs
    - darkmatter/lib/tests/l1/list_error_catalog.rs
    - darkmatter/lib/tests/l1/load_data_execution.rs
    - darkmatter/lib/tests/l1/load_data_options.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/recursive_schema_types.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/schema_aggregate_events.rs
    - darkmatter/lib/tests/l1/schema_expression_syntax_checks.rs
    - darkmatter/lib/tests/l1/schema_grammar_descriptors.rs
    - darkmatter/lib/tests/l1/schemas_alphanumeric_check_cache.rs
    - darkmatter/lib/tests/l1/schemas_named_type_merge.rs
    - darkmatter/lib/tests/l1/schemas_union_postfix.rs
    - darkmatter/lib/tests/l1/shared_acyclic_selection.rs
    - darkmatter/lib/tests/l1/shell_permissions.rs
    - darkmatter/lib/tests/l1/slot_permissions.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
    - darkmatter/lib/tests/l1/trigger_spelling_guard.rs
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_config_producers.rs
    - darkmatter/lib/tests/l1/user_event_document_producers.rs
    - darkmatter/lib/tests/l1/user_event_expression_producers.rs
    - darkmatter/lib/tests/l1/user_event_lifecycle_refusals.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/lib/tests/l1/user_event_parameters_producers.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/l1/user_event_records.rs
    - darkmatter/lib/tests/l1/user_event_reference_producers.rs
    - darkmatter/lib/tests/l1/user_event_result_producers.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/lib/tests/l1/user_event_sequence_producers.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/error.yaml
    - darkmatter/schemas/partials/user-event-template.yaml
    - darkmatter/schemas/partials/user-event.yaml
    - darkmatter/user-events/agent/exited/event.md
    - darkmatter/user-events/agent/launch-failed/event.md
    - darkmatter/user-events/agent/malformed/event.md
    - darkmatter/user-events/agent/missing/event.md
    - darkmatter/user-events/agent/not-authorized/event.md
    - darkmatter/user-events/agent/not-installed/event.md
    - darkmatter/user-events/agent/out-of-credit/event.md
    - darkmatter/user-events/agent/plan-capped/event.md
    - darkmatter/user-events/agent/plan-capped/weekly/event.md
    - darkmatter/user-events/agent/rate-limited/event.md
    - darkmatter/user-events/agent/unknown/event.md
    - darkmatter/user-events/agent/unsupported/event.md
    - darkmatter/user-events/body/empty/event.md
    - darkmatter/user-events/changes/missing/event.md
    - darkmatter/user-events/changes/unexpected/event.md
    - darkmatter/user-events/code-block/unknown/event.md
    - darkmatter/user-events/collection/invalid-type/event.md
    - darkmatter/user-events/collection/not-iterable/event.md
    - darkmatter/user-events/collection/untyped-source/event.md
    - darkmatter/user-events/command/invalid-type/event.md
    - darkmatter/user-events/command/invalid-value/event.md
    - darkmatter/user-events/command/malformed-url/event.md
    - darkmatter/user-events/command/malformed/event.md
    - darkmatter/user-events/condition/undefined-untyped/event.md
    - darkmatter/user-events/config/invalid-value/event.md
    - darkmatter/user-events/config/malformed-path/event.md
    - darkmatter/user-events/config/malformed/event.md
    - darkmatter/user-events/config/missing-file/event.md
    - darkmatter/user-events/data/ambiguous/event.md
    - darkmatter/user-events/data/invalid-option/event.md
    - darkmatter/user-events/data/invalid-type/event.md
    - darkmatter/user-events/data/malformed/event.md
    - darkmatter/user-events/data/not-allowed/event.md
    - darkmatter/user-events/data/unsupported/event.md
    - darkmatter/user-events/directive/invalid-option/event.md
    - darkmatter/user-events/directive/malformed/event.md
    - darkmatter/user-events/directive/not-allowed/event.md
    - darkmatter/user-events/directive/unclosed/event.md
    - darkmatter/user-events/directive/unknown/event.md
    - darkmatter/user-events/directive/unopened/event.md
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/invalid-type/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/expression/not-allowed/event.md
    - darkmatter/user-events/expression/runaway/event.md
    - darkmatter/user-events/expression/unknown/event.md
    - darkmatter/user-events/frontmatter/malformed/event.md
    - darkmatter/user-events/heading/conflict/event.md
    - darkmatter/user-events/heading/invalid-value/event.md
    - darkmatter/user-events/image/empty/event.md
    - darkmatter/user-events/image/malformed-url/event.md
    - darkmatter/user-events/image/missing-file/event.md
    - darkmatter/user-events/image/unsupported/event.md
    - darkmatter/user-events/integration/always-true/event.md
    - darkmatter/user-events/integration/ambiguous/event.md
    - darkmatter/user-events/integration/conflict/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/integration/missing-file/event.md
    - darkmatter/user-events/integration/not-approved/event.md
    - darkmatter/user-events/internal/bug/event.md
    - darkmatter/user-events/interpolate/not-allowed/event.md
    - darkmatter/user-events/interpolate/undefined-untyped/event.md
    - darkmatter/user-events/lifecycle/conflict/event.md
    - darkmatter/user-events/lifecycle/failed/event.md
    - darkmatter/user-events/lifecycle/invalid-type/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
    - darkmatter/user-events/lifecycle/unknown/event.md
    - darkmatter/user-events/link/deprecated/event.md
    - darkmatter/user-events/link/empty/event.md
    - darkmatter/user-events/link/malformed-url/event.md
    - darkmatter/user-events/link/malformed/event.md
    - darkmatter/user-events/link/missing-anchor/event.md
    - darkmatter/user-events/link/missing-file/event.md
    - darkmatter/user-events/link/not-portable/event.md
    - darkmatter/user-events/list/cycle/event.md
    - darkmatter/user-events/list/empty/event.md
    - darkmatter/user-events/list/invalid-type/event.md
    - darkmatter/user-events/list/invalid-value/event.md
    - darkmatter/user-events/list/malformed/event.md
    - darkmatter/user-events/list/missing/event.md
    - darkmatter/user-events/list/not-allowed/event.md
    - darkmatter/user-events/list/runaway/event.md
    - darkmatter/user-events/list/unknown/event.md
    - darkmatter/user-events/loop/never-ends/event.md
    - darkmatter/user-events/output/empty/event.md
    - darkmatter/user-events/output/invalid-value/event.md
    - darkmatter/user-events/output/missing/event.md
    - darkmatter/user-events/output/unchanged/event.md
    - darkmatter/user-events/parameters/ambiguous/event.md
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - darkmatter/user-events/schema/conflict/event.md
    - darkmatter/user-events/schema/cycle/event.md
    - darkmatter/user-events/schema/empty/event.md
    - darkmatter/user-events/schema/invalid-type/event.md
    - darkmatter/user-events/schema/malformed-path/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/schema/missing-file/event.md
    - darkmatter/user-events/schema/not-allowed/event.md
    - darkmatter/user-events/schema/not-approved/event.md
    - darkmatter/user-events/schema/not-readable/event.md
    - darkmatter/user-events/schema/unknown/event.md
    - darkmatter/user-events/sequence/conflict/event.md
    - darkmatter/user-events/sequence/invalid-type/event.md
    - darkmatter/user-events/sequence/missing-file/event.md
    - darkmatter/user-events/sequence/missing/event.md
    - darkmatter/user-events/sequence/not-allowed/event.md
    - darkmatter/user-events/session/conflict/event.md
    - darkmatter/user-events/session/context/low/event.md
    - darkmatter/user-events/session/incomplete/event.md
    - darkmatter/user-events/session/interrupted/event.md
    - darkmatter/user-events/session/runaway/event.md
    - darkmatter/user-events/session/timed-out/event.md
    - darkmatter/user-events/shell/allowlist/malformed/event.md
    - darkmatter/user-events/shell/allowlist/missing-file/event.md
    - darkmatter/user-events/shell/failed/event.md
    - darkmatter/user-events/shell/malformed/event.md
    - darkmatter/user-events/shell/not-approved/event.md
    - darkmatter/user-events/shell/timed-out/event.md
    - darkmatter/user-events/style/conflict/event.md
    - darkmatter/user-events/style/deprecated/event.md
    - darkmatter/user-events/style/empty/event.md
    - darkmatter/user-events/style/invalid-type/event.md
    - darkmatter/user-events/style/invalid-value/event.md
    - darkmatter/user-events/style/unknown/event.md
    - darkmatter/user-events/system/file/not-allowed/event.md
    - darkmatter/user-events/system/file/not-readable/event.md
    - darkmatter/user-events/system/file/not-writable/event.md
    - darkmatter/user-events/system/network/error-response/event.md
    - darkmatter/user-events/system/network/failed/event.md
    - darkmatter/user-events/system/network/slow/event.md
    - darkmatter/user-events/system/network/unreachable/event.md
    - darkmatter/user-events/system/program/launch-failed/event.md
    - darkmatter/user-events/transclude/conflict/event.md
    - darkmatter/user-events/transclude/cycle/event.md
    - darkmatter/user-events/transclude/invalid-option/event.md
    - darkmatter/user-events/transclude/malformed-path/event.md
    - darkmatter/user-events/transclude/malformed-url/event.md
    - darkmatter/user-events/transclude/missing-file/event.md
    - darkmatter/user-events/transclude/missing/event.md
    - darkmatter/user-events/transclude/not-approved/event.md
    - darkmatter/user-events/transclude/not-readable/event.md
    - darkmatter/user-events/transclude/not-ready/event.md
    - renderable/src/output/link_metadata.rs
    - simplified-schema/lib/src/coercion/engine.rs
    - simplified-schema/lib/src/coercion/mod.rs
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/positions.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/inspect.rs
    - simplified-schema/lib/src/resolve/recursive.rs
    - simplified-schema/lib/src/resolve/select.rs
    - simplified-schema/lib/src/schema/layer.rs
    - simplified-schema/lib/src/schema/mod.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/src/yaml_documents/registry.rs
    - simplified-schema/lib/tests/l1/exact_ranges.rs
    - simplified-schema/lib/tests/l1/isolated_constraint.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/object_composition.rs
    - simplified-schema/lib/tests/l1/shared_error_order.rs
documentation:
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/argv-normalization.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/repo-isolation.md
    - claudine/docs/topics/schemas.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/hash.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/init.md
    - darkmatter/docs/cli/policy.md
    - darkmatter/docs/cli/render.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/darkmatter-rendering-pipeline.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/call-check.md
    - darkmatter/docs/inline/preflight-checks.md
    - darkmatter/docs/inline/toc-linking.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/topics/configuration.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/hyperlinking.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/topics/lifecycle/index.md
    - darkmatter/docs/topics/list-documents.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/permissions.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language-core.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
    - simplified-schema/docs/topics/simplified-schema-struct.md
completed-phase: 6
implemented: true
---

# Event templates own their messages: implementation plan

## Summary and Definition of Done

Move successful classified messages into their Markdown templates. Producers
capture typed facts and authored evidence; passive preparation checks every
read and declaration; one prepared presentation plan supplies terminal, HTML,
and editor output. Machine records and lifecycle messages contain prose without
source excerpts. Preserve classifications, severity, observation time, cause,
delivery identity, launch refusal, and cleanup behavior, with the two specified
new lifecycle child classifications.

The starting inventory is 154 templates in 30 families. The two new templates
bring it to 156. This work changes Darkmatter's library, CLI, DMLS, and schemas;
Claudine's library, CLI, and host artifacts; and one source-position API in
Simplified Schema. It adds no dependency, CI job, benchmark, or runtime spike.

Completion means:

- All 156 templates pass the shared passive verifier and explicit example
  rendering. No declaration or successful message carries producer-generated
  explanations, remedies, or supporting sentences. Authored and external
  quotations have explicit evidence names and retain existing redaction.
- Every active producer, including immediate causes, supplies its selected
  closed contract. Nested declarations and inherited templates are checked;
  unread facts have proven `detail-usage` consumers. No production example
  succeeds through the literal preparation-failure fallback.
- Templates read `err.*`, use admitted pure built-ins, conditional `::block`,
  restricted `::map`, `template_value(err.location)`, and the three specified
  `::code` targets. Inactive branches receive the same passive checks.
- Captured property/text anchors provide context excerpts in template order,
  with all offending lines marked and no line-number gutter. Every placed
  excerpt uses its own retained source. Presentation performs no source read.
- The resume and initialize-shell refusals select their new nested codes
  through real producer paths. Resume keeps comparison order and compatibility
  decisions, exposes safe typed changes, launches nothing, and preserves the
  existing failure/finalize order. The parent remains raisable.
- Ordinary DMLS validation, completion, and hover expose the new syntax,
  classifications, and precise detail members. Published snapshots retain
  their original evidence and protocol/action identities.
- The existing gallery contains every template plus focused edge cases.
  Catalog, shipped schemas, and Claudine lifecycle artifacts are current;
  docs and skills describe the implementation. Affected L1 and lint checks
  pass, and the required terminal regressions execute without gaining focus.

All phases execute without human gates. Rendered examples and documented
departures are final review artifacts, not prerequisites for continuing.
Keep changes in this worktree. Do not commit, run `cargo fmt`, move the fix to
`_completed`, or run `just complete`.

## Phase 1 — Build the mechanism and prove the two refusals

### Necessary Rules

1. **One passive implementation owns template semantics.** Extend
   `user_events/template/{mod,expressions,schema}.rs`, adding `directives.rs`
   for the restricted body program and `usage.rs` for declaration accounting.
   `PreparedTemplate::parse`, `parse_declaration`, `PreparedCatalog::parse`,
   `DarkmatterSchemas::prepare_user_event_template`, catalog verification,
   and DMLS use these same checks. `parse_declaration` remains usable while
   body text is incomplete; full preparation checks the whole body.
   Do not invoke ordinary composition to render a message.
   **Evidence:** `PreparedTemplate::parse_unlocated` already performs passive
   slot preparation; `authoring.rs` identifies the route;
   `markdown/schemas/mod.rs` and DMLS `diagnostics/frontmatter.rs` call it.

2. **Use the existing record beneath one `err` root.** Keep the serialized
   facts schema distinct from an expression scope wrapping it as `{err: …}`;
   do not serialize an extra `err` wrapper. Change `FactsLookup`, title/body
   examples, and DMLS template completion to that scope. Remove root-level
   `detail`, `code`, and other old template bindings without aliases.
   A directive map adds the local `i` binding. Pure callback expressions retain
   their existing lexically bound callback arguments. Missing optional values
   retain the evaluator's existing null/empty-string behavior. Prefix existing
   template fact reads mechanically in Wave 2 before family wording migration;
   do not leave old-root aliases in the evaluator.
   **Evidence:** `template/schema.rs::facts_schema`,
   `template/mod.rs::FactsLookup`, and
   `providers/frontmatter.rs::user_event_template_completion` currently expose
   root facts; specification ruling 3 requires the lifecycle spelling.

3. **Reporting application is an explicit record fact.** Add exported
   `EventApp::{Md, Claudine, Dmls}`, serialized as `md`, `claudine`, `dmls`,
   to `EventFacts` and the shared `event_common` declaration. Preserve
   `EventFacts::new` with `Md` as the built-in library default; add
   `EventOccurrence::with_app(EventApp)` as an idempotent host projection.
   A changed app creates a new preparation cell, recursively projects the
   immediate cause, and preserves observation time and delivery claim.
   Apply Claudine attribution before public delivery in
   `CompositionError::attach_user_event`, `diagnostics::user_events` capture
   and restored paths, and lifecycle context/emitter adapters; apply DMLS
   attribution before snapshot storage in its diagnostic projection paths.
   A document's selected registered host does not determine its reporting app:
   `md` examining a Claudine document still reports `md`.
   `normalize_example` fills an omitted example app with `md`; explicit null,
   an unknown app, and a non-string app are refused. Real `EventFacts` always
   serialize the typed app, including causes and restored snapshots.
   **Evidence:** `record.rs` has no app; `catalog.rs` already has the analogous
   `with_severity` view operation. Claudine reuses Darkmatter occurrences, and
   DMLS `diagnostics/{user_events,document_events,observed}.rs` stores them
   before hover. Specification ruling 9 names the three reporting tools.

4. **Admit built-ins by their actual registry entry.** Add a built-in-only
   registration/class query and dispatch path in
   `markdown/compose/expression/functions/mod.rs`. Admit registered
   `SlotClass::Pure` built-ins, their existing aliases/case normalization,
   pure lazy functions, and pure callback functions with recursively checked
   callback bodies. Refuse host and test-injected functions and every
   non-pure class before evaluation. Carry an evaluator dispatch policy
   `FunctionDispatch::{Standard, PureBuiltins}` through `EvaluationLookup`
   with `Standard` as its default; the template lookup selects
   `PureBuiltins`; scoped/callback lookup wrappers forward the policy. Ordinary
   composition keeps its present behavior. Infer callback local types through
   the existing call binder and attribute their member reads to the source
   collection for usage checking.
   `template_value` is a template intrinsic, lowered to an internal captured
   input before evaluation; it is not a global callable or a host function.
   **Evidence:** `functions/mod.rs::slot_class` explicitly calls host/test
   functions pure, so using it alone would admit forbidden functions.
   `function_registration` and `find_binding` already isolate built-ins;
   `expression/mod.rs::evaluate_function` owns dispatch and lazy evaluation.

5. **Compile directives into a private template program.** Use the existing
   directive scanner, block pairing, expression parser, and collection-header
   lexical rules; keep the restricted program in `template/directives.rs`.
   Its nodes are Markdown fragments, `Block { condition, children }`,
   `Map { source, children }`, and `Excerpt { target, context }`, with source
   spans. `::block` admits exactly one `when` expression; ordinary nesting of
   blocks is allowed. `::map` admits one declared array at `err.detail.…`
   or exactly `err.related`, binds `i`, preserves array order, and emits
   nothing for an empty array. A map within another map is refused even
   through a block. Callback arguments and all other map options are refused.
   Blocks inside maps and maps inside blocks are supported.
   All branches are admitted before any condition is evaluated. Fenced
   examples remain literal; HTML, executable fences, structural tokens, and
   every other directive remain refused.
   **Evidence:** `template/expressions.rs::prepare` currently rejects all
   directives; `collection_blocks/parser.rs` and `page_blocks/parser.rs`
   already provide the lexical conventions. Specification rulings 5 and 7
   require these restricted constructs, not the full composition engines.

6. **Excerpt syntax has no coercions.** Accept only standalone body
   `::code {{ err.location }}`, `::code {{ err.related[N] }}`, and
   `::code {{ err.cause.location }}`. `N` is a nonnegative integer literal.
   The sole option is `context`, a nonnegative decimal integer fitting
   `usize`; its default is 2. Reject duplicate/unknown options, negative,
   fractional, overflowing, computed, and extra arguments during preparation.
   Clip context against captured line bounds with saturating arithmetic;
   never allocate a buffer sized by the authored context number.
   Missing sites or captured text emit no excerpt and retain normal location
   links. The intrinsic signature is exactly
   `template_value(err.location) -> string`; no other target or arity is
   admitted. It returns the captured value's authored lexical text, without
   decoding or evaluating expressions, and returns `""` without that capture.
   **Evidence:** specification decision 3 exhaustively defines these forms;
   existing slot substitution inserts literal `Text`/`InlineCode` nodes.

7. **Anchors and captures are display data, not wire fields.** Add
   `user_events/source.rs` with `EventAnchor::Property(PropertyPath)` and
   `EventAnchor::Text { written, span }`; each captured site also retains its
   proven authoring file, shared `Arc<str>`, authored-region range, marked
   byte range, and optional proven caret. The span disambiguates repeated
   identical text within that capture; a line number is never the anchor.
   Keep `EventLocation`'s existing serialized link coordinates. Add primary
   and related captured-site storage to `DiagnosticDisplay`, with equality
   still neutral; an immediate cause retains its own occurrence's evidence.
   Use `EventOccurrence::new_with_source(facts, captured_source)` to freeze
   source inputs needed by message preparation. Keep `new(facts)` for
   genuinely sourceless observations.
   **Evidence:** `DiagnosticExcerpt` currently owns one line only;
   `SourceContext` already shares `Arc<str>`; `EventLocation` is the public
   link shape. Specification ruling 6 requires property/text anchors and
   expressly preserves line numbers only in location links.

8. **Resolve YAML anchors through the existing position tree.** Add
   `PositionMap::exact_range(&self, segments: &[String], key: Option<&str>)
   -> Option<Range<usize>>` in `simplified-schema/lib/src/positions.rs`;
   delegate to its existing `locate_range_in(..., exact=true)` and implement
   `exact_offset` through the new method. Obtain the key range and the entire
   value range from the same tree. A property's marked range spans its key
   and value; its `template_value` input is only the lexical value range.
   Alias tokens may be located, but an alias-expanded descendant without an
   authored token gets no invented range. Keep absent values absent.
   **Evidence:** `PositionMap::byte_range` already retains whole YAML node
   spans, while `exact_offset` discards the range end. This is a query API
   addition to the current parser, not a new parser or a format change.

9. **Capture at the producer's proved authoring site.** Reuse
   `loaded_source_context_for_errors`, `BodyOrigin` projection,
   `Supplier::at`, `ValidationProblemSite`, and `ProblemOrigins` rather than
   searching composed text for a key. Extend the supplier/provenance payload
   to retain the source and property path at the existing parent, transclusion,
   and overlay capture boundaries. A value from an overlay points at the
   overlay's supplier; a value with no authored supplier has a file-only or
   supplied location and no excerpt. The inline-compose mismatch captures
   the authored `sequence` property through
   `composition/report_diagnostics/failure.rs` and
   `CompositionError::enrich_supplied_frontmatter`.
   **Evidence:** `value_origin.rs::Supplier::written_at` currently retains a
   file/span but no source; `body_origin.rs::BodyOrigin::project` already
   proves authored body ranges. Claudine's `frontmatter_excerpt.rs` retains
   focused lines, insufficient for arbitrary template context. The spec
   explicitly calls out parent, transclusion, and inline-compose provenance.

10. **Bound excerpts by captured authored regions.** A frontmatter region
    includes both Markdown fences, a body region starts after frontmatter,
    and plain YAML/data uses its captured file region. Select up to `context`
    lines around the entire marked range using captured offsets. Trim blank
    context at the outer edges, preserve blank marked lines, and show all
    marked lines. A line-only legacy capture supplies its one available line
    without fetching neighbors. Preserve tab stops, Unicode display widths,
    control escaping, and caret clipping from the existing entry renderer.
    Templates cannot read `line` coordinates, including through constant
    indexes, related-map items, trail members, or whole-object formatting.
    Keep link coordinates available to lifecycle handlers and machine readers.
    **Evidence:** `findings/presentation/entry.rs::PreparedExcerpt` already
    implements the display-column rules; `biscuit_file::frontmatter` exposes
    `block_span` and `body_span`. Specification decision 3 defines all bounds.

11. **Freeze prose inputs separately from late display evidence.** Source
    inputs for `template_value` are fixed by `new_with_source` before the
    first message preparation. `with_evidence` and evidence-only placement
    refinements may add excerpt context but never alter those frozen inputs
    or replace the shared finished-message cell. A location change invalidates
    an incompatible captured site. A capture absent at observation yields an
    empty intrinsic result even after display evidence is enriched.
    **Evidence:** `catalog.rs::EventOccurrence::with_evidence` shares its
    `Arc<OnceLock<Arc<UserEvent>>>`; existing tests require refinements before
    and after preparation to reuse that message. The spec requires the same
    behavior with added evidence. This separates message input capture from
    presentation enrichment without rewording an already published record.

12. **Retain the presentation program beside the finished record.** Extend
    `PreparedMessage` with a `PresentationPlan` holding prose tree fragments
    and typed excerpt placements. Retain that plan in a serialization-skipped
    `Arc` on `UserEvent`; preserve it when creating `UserEventCause`.
    `PreparedCatalog::finish` and lazy `finish_embedded` retain it, and
    `LogEntry::new` lowers it with the current occurrence's captured evidence.
    Derive `message` from the same evaluated prose fragments with placements
    omitted. Never reconstruct successful human content from `event.message()`.
    Only fallback records without a plan use literal text nodes. Add
    `EventOccurrence::source_for(ExcerptTarget)` to select primary, indexed
    related, or immediate-cause capture by the compiled typed target; it never
    falls through from a missing site to another site's source.
    Pair related fact rows with opaque captured-site handles through merge and
    refresh; resolve the literal related index through that pairing, never by
    searching for a matching filename or line number.
    Link each placed site once, suppress its appended evidence link, and
    retain unplaced links/trail/neutral related labels in their existing order.
    Deduplicate links per site, not per filename. During migration, an entry
    containing an excerpt placement suppresses the old automatic excerpt.
    **Evidence:** `PreparedMessage` already holds a render `Document`, but
    `catalog.rs::finish_template` drops it and `presentation.rs::LogEntry::new`
    reparses only the message. Specification decision 3 requires a separate
    presentation plan and unchanged machine prose.

13. **Count usage at declared leaf paths.** Walk parsed title, body, block
    conditions, pure-call operands/callback bodies, and both conditional
    branches. Normalize constant indexes and map-item paths into declaration
    paths. Reading a container establishes that container, not all its member
    declarations. Each nested leaf must be read or justified independently;
    optional branches count. Fenced and escaped examples do not count.
    `err.cause.detail` uses independent exact-code/type guards and the existing
    `inspection::EventTypeCatalog` narrowing; an unproven member read is an
    `expression/unknown` refusal. Prepare only explicitly referenced cause
    templates and ancestors, never the whole catalog on a short runtime path.
    **Evidence:** `template/expressions.rs::admit` already walks all expression
    variants and constant indexes; `inspection.rs` supplies guarded member
    queries. Current `PreparedCatalog::verify` only rewrites example codes for
    descendants, which does not prove real descendant payload compatibility.

14. **`detail-usage` is one optional checked mapping.** Its keys are
    declaration paths relative to detail, such as `certain` and
    `validation_problems[].schema_default.path`; values are exactly `lifecycle`
    or `report`. Do not add a consumer-list form. Reuse the expression path
    parser for member segments and normalize `[]` as a collection element.
    A leaf entry justifies only that leaf; a scalar-collection entry justifies
    its elements, while an object-collection entry does not justify sibling
    members. Reject unknown/unused entries, entries on read fields, unknown
    consumers, unproved supplied fields, and incompatible inherited contracts.
    Parent fields retain exactly their type, constraints, and presence;
    overriding children justify their own unread inherited leaves.
    **Evidence:** specification ruling 4 gives scalar consumer values and
    requires nested accounting; `PreparedTemplate::check_inherits` already
    compares normalized parent fields and requiredness. The current
    `user-event-template.yaml` envelope must gain this kebab-case property.

15. **Producer support is an explicit, tested index of paths.** Add
    `user_events/producer_contracts.rs` containing stable producer IDs,
    active exact codes, and supplied declaration leaf paths, with source
    owner names. It contains no types or message text: the template remains
    the sole detail schema. `PreparedTemplate` usage checking consults the
    selected code's support; catalog verification unions support across active
    descendants selecting an inherited body. Add a public inspection helper
    that validates a captured occurrence against a producer ID and returns
    observed paths. Tests in the owning Darkmatter and Claudine crates call
    real producer projection paths to prove every indexed support claim;
    catalog examples cannot prove producer support. Reserved codes without
    active producers cannot justify unread fields through this index.
    **Evidence:** `catalog.rs::ACTIVE_CLASSIFICATIONS` separates active from
    future detectors, and `verify` currently has no producer-supply information.
    Darkmatter cannot import Claudine because Claudine already depends on it;
    a small path index plus owner tests avoids that cycle and a second schema.

16. **Use specific existing error classifications with typed reasons.** Add
    structured `TemplateProblem` data to `TemplateError` and `CatalogProblem`:
    declaration/read path, source span, typed reason, and applicable member,
    consumer, directive, option, or function. Use the mapping below. Project
    these facts through DMLS and catalog errors; do not send `error.message`
    as `detail.reason`. Human text remains native `Display` or template text.
    No new classification beyond the two lifecycle children is required.
    **Evidence:** `TemplateError` currently contains classification, path,
    offset, and message only; `diagnostics/frontmatter.rs` republishes its
    free-form message. The existing registry already supplies all categories
    below, so a template-specific catch-all would add no useful distinction.

    | Refusal | Classification | Typed reason vocabulary |
    | --- | --- | --- |
    | Bad expression syntax | `expression/malformed` | `invalid_expression` |
    | Undeclared root/member or map item | `expression/unknown` | `unknown_root`, `undeclared_member` |
    | Forbidden effect, coordinate read, structural substitution | `expression/not-allowed` | `effectful_call`, `host_call`, `coordinate_read`, `unsafe_substitution` |
    | Pure-call binding failure | existing `expression/arguments/*` | existing typed binding failure |
    | Unknown directive | `directive/unknown` | `unknown_directive` |
    | Disallowed directive, nested map, callback map | `directive/not-allowed` | `forbidden_directive`, `nested_map`, `map_callback` |
    | Invalid target/header/options | `directive/invalid-option` | `invalid_target`, `unknown_option`, `duplicate_option`, `invalid_context`, `invalid_source`, `missing_condition` |
    | Missing or unmatched closing directive | `directive/unclosed`, `directive/unopened` | existing structural reason |
    | Metadata type/shape failure | `schema/invalid-type` | `invalid_detail_usage_shape`, `invalid_consumer_type` |
    | Unknown declaration/usage path or consumer | `schema/unknown` | `unknown_usage_path`, `unknown_consumer` |
    | Unread or falsely justified declaration | `schema/not-allowed` | `unread_detail`, `read_usage_entry`, `unproven_usage_entry` |
    | Changed inherited contract | `schema/conflict` | `inherited_contract_changed` |

17. **Migrate facts semantically, including display-only prose.** Remove
    automatic hint/note copying in `document::attach_with_origin`,
    `document::evidence`, and `Diagnostic::with_note` for classified records.
    Classified `LogEntry` never appends generic `DiagnosticDisplay.notes`.
    Generated note content becomes typed facts selected by the family
    template; authored/provider/OS text becomes named literal quotations.
    Ordinary legacy diagnostics retain their current note behavior.
    Use native error-variant identities as snake_case `reason` tokens and
    carry their operands. Replace free-form semantic reason strings at their
    originating error type with typed variants; keep native `Display` output.
    Do not turn a whole native error's `to_string()` into an external quote.
    Only external parser/OS/provider messages and authored descriptions qualify.
    No additional code splits are planned: existing family codes use typed
    reason branches for their established remedies.
    **Evidence:** `Placement::new` in
    `markdown/compose/report_diagnostics/document_events.rs` and the shared
    Darkmatter/Claudine adapters currently publish `to_string()`/record prose.
    The note call sites listed below also generate diagnostic sentences.

18. **Keep supporting evidence structured.** Preserve `certain`, supplier
    identity, reference search roots/candidates/suggestions, grants,
    schema-default provenance, and validation cohorts where a real producer
    supplies them. Declare them only on those codes. Use `detail-usage` for
    facts consumed only by lifecycle/report readers. Replace
    `validation_problems[].reason/hint/message` and completion
    `problems[].message` with typed per-problem kind, property, constraints,
    expected/actual types, and named authored descriptions. Preserve item
    order and first-problem selection. Keep locations in canonical record or
    problem-location objects; remove duplicate top-level `detail.file` where
    it merely repeats `err.location.file`. A target/contributing file remains
    a fact distinct from the primary location.
    **Evidence:** `document_schema.rs::{validation_summaries,validation_detail}`
    already capture constraint evidence, but also serialize message/hint text;
    Claudine `CompositionError::attach_user_event` constructs completion
    problems from strings. `document.rs` currently injects the same broad
    supporting fields into many unrelated contracts.

19. **Register the children without changing parent selection.** Move
    `Lifecycle::NotAllowed` from registry leaves to
    `optional { NotAllowed(LifecycleRefusalKind) … }` with `Resume` and `Shell`.
    Add `lifecycle/not-allowed/resume` and `lifecycle/not-allowed/shell` to
    active classifications and create their templates. Migrate the parent
    template and all its producers with these children in Phase 1; inherited
    fields cannot remain the old union. The common detail vocabulary is
    `reason` (typed refusal token), optional `action`, `event`, `property`,
    and `certain`; children keep this exact contract and add their own facts.
    Each template accounts for these fields through text or justified usage.
    Existing parent refusal tokens derive from its native variants: action
    placement/order, unsupported with/function key-values, no live session,
    unsupported setup recovery/defer, break outside loop, unavailable prep,
    proxy without coordinator, misplaced when, and loop write refusal.
    Add `resume_incompatible` and `initialize_shell` for the child producers.
    Retain exact-code equality and segment/prefix matching unchanged.
    **Evidence:** `classification_table.rs` already models optional children
    for plan caps/approvals. Parent producers are enumerated in
    `execution.rs::lifecycle_error`, `attach_run_failure`, and Claudine
    `composition/error/user_events.rs::classification`.

20. **Capture resume changes in the comparison itself.** Change
    `SessionCompatibilityKey::incompatibilities` to return
    `Vec<SessionCompatibilityChange>`, whose property is a typed
    `SessionCompatibilityProperty` and whose `before`/`after` are optional
    safe JSON values. Tokens, in existing order, are `provider`, `model`,
    `binary`, `resume_protocol`, `workspace_cwd`, `permission_mode`,
    `interactivity`, `structured_output`, `system_prompt`, `mcp_servers`,
    `overlay`, then `extra:<key>` in the current deterministic extra-key
    traversal order. An `Extra(String)` enum variant owns the last form.
    Publish redacted before/after values for provider, present model, binary,
    resume protocol, workspace, permission mode, interactivity, and structured
    output. An absent optional model omits that side. Omit both sides for
    system prompt, MCP identities, overlay, and extra values: those encodings
    contain content/digests, arguments, environment patches, or opaque data.
    Retain their property tokens. No whole compatibility key is serialized.
    `LifecycleResumeIncompatible` replaces `facets` with `changed`; the
    schema requires a nonempty list with required `property` and optional
    `before`/`after`. The template owns token labels and the retry remedy.
    **Evidence:** `coordinator/active.rs::incompatibilities` compares all
    twelve facets, not five; `harness_orch/session_key.rs` shows the unsafe
    composite encodings. `harness_orch/loop_control.rs` is the sole runtime
    comparison caller; coordinator tests, session-key tests, and
    `composition/error/render/lifecycle.rs` also consume its old labels.

21. **Classify shell only from a proved initialize action.** In
    `execution.rs::lifecycle_error` and Claudine's `classification`, match
    typed `LifecycleActionPlacement { action: shell, event: initialize, … }`
    before the general parent arm. Supply `reason: initialize_shell`, action,
    event, property, and proven supplier. `ShellRunError::BeforePreflight`
    alone proves no initialize event and stays on the raisable parent with
    `reason: before_preflight`; carry initialize context from the action
    boundary for the real initialize-shell case. Preserve shell approval
    order and the target's refusal of an overlay action.
    **Evidence:** `execution.rs` currently groups all placement errors and
    `BeforePreflight` under the parent. Claudine's lifecycle grammar/runtime
    tests retain typed event/action/property fields. The spec applies the
    child to direct and proxied initialize-shell actions, not every early run.

22. **Migration is explicit and temporary.** Add an exact-prefix
    `LEGACY_DETAIL_USAGE` set in `catalog.rs`, initially naming only the
    unmigrated shipped templates. It downgrades unread-declaration findings
    to reported migration findings, never unknown reads, schema closure,
    inheritance, effects, invalid usage maps, or new syntax. Edited families
    leave the set in the same change as their producer/schema migration.
    New templates are always strict. The set is removed in Phase 6.
    Runtime remains lazy by selected template/ancestor, including during
    migration. Build scripts retain only their current inventory check.
    **Evidence:** the spec explicitly permits temporary unread findings and
    mandates the final removal; `embedded_template_at` caches selected
    templates/ancestors and `inventory_check.rs` is a separate build-time check.

23. **Use the existing artifact and gallery chain.** Keep the sole gallery at
    `darkmatter/lib/tests/fixtures/user_event_gallery.md`, generated by the
    current example/recipe. Update `lib/tools/user_event_inventory.py` outputs
    through `just user-event-catalog --write`; run root `just shipped-schemas`
    after shared partial changes, then area `just shipped-schemas --check`.
    The root generator already includes Claudine's shipped schemas and
    `globals.lifecycle.json`; do not regenerate them with an alternative tool
    or publish registrations into the developer's installed home.
    **Evidence:** `scripts/shipped_schemas.py` is the dependency-ordered root
    recipe; Claudine's `regen-lifecycle-artifact` delegates to it.
    `publish-registrations` instead writes installed runtime registration.

24. **Validation is local, bounded by affected areas, and non-interactive.**
    Run the two specified full L1 baselines before behavior edits, sequentially
    on this host; retain all failures. Iterate with canonical `test-slice`
    recipes. The first broad family rewrite gets complete no-fail-fast results;
    final checks cover Darkmatter, Claudine, and Simplified Schema's changed
    position API. Use background terminal harnesses for L2, no OS input or
    focus changes. Preserve work/effect-counter bounds rather than measuring
    new performance targets. No spike is scheduled: code reading settled the
    caller/type questions, and the spec explicitly excludes benchmarks.
    **Evidence:** the area's `just test` recipes include DMLS and their fixture
    features; `rust-testing` requires nextest through these recipes. The spec
    names ten existing Claudine L2 regressions and no new CI work.

### Migration ownership

Paths below are repository-relative. Counts describe existing templates;
Phase 1 adds the two children. Ancestors and descendants migrate together.
Shared adapter files have one owner per wave; no concurrent workers edit them.

| Phase | Template families | Existing count | Producer owners and primary seams |
| --- | --- | ---: | --- |
| 1 | `lifecycle/not-allowed` and its new children | 1 | Darkmatter `user_events/execution.rs::{lifecycle_error,attach_run_failure}`; Claudine `composition/error/user_events.rs::{classification,wrapper_facts}`, coordinator comparison, CLI `harness_orch/loop_control.rs` |
| 2 | `parameters`, `schema`, `list`, `frontmatter` | 29 | Darkmatter `user_events/document_schema.rs`, `markdown/lists/error.rs`, `compose/schema_validation.rs`, `report_diagnostics/document_events.rs::markdown_placement`; Simplified Schema typed validation evidence; Claudine `composition/schema/findings.rs`, `composition/error/user_events.rs`, document-check inputs/keys/tasks |
| 2 | `config`, `integration` | 10 | Darkmatter `user_events/execution.rs::{config_error,config_problem}`, registration diagnostics and schema projection; Claudine `diagnostics/user_events.rs::{from_config_problem,from_claudine_error}` |
| 3 | `expression`, `interpolate`, `condition`, `collection` | 16 | Darkmatter `report_diagnostics/document_events.rs::{expression_placement,call_placement,condition_placement,collection_placement}`, `user_events/interpolation.rs`, `unknown_identifiers.rs`, `member_sites.rs`; DMLS call/DSL/collection producers |
| 3 | `directive`, `transclude`, `data`, `link`, `image`, `code-block`, `heading`, `style`, `body` | 43 | Darkmatter remaining typed `document_events.rs` placements, `user_events/document_reference.rs`, `document_schema.rs::normalization_records`, `execution.rs`; Claudine reference/report adapters and body/composition errors |
| 4 | remaining `lifecycle`, `sequence`, `loop`, `command`, `changes`, `output` | 22 | Darkmatter lifecycle errors/run failures/warnings; Claudine `composition/error/{mod,user_events}.rs`, `report_diagnostics/{failure,warning}.rs`, lifecycle runtime/context, document-check launch/selection/choice/tasks, CLI wrap flags and output adapters |
| 5 | `agent`, `session`, `shell`, `system`, `internal` | 33 | Darkmatter execution/effect/shell projections; Claudine `diagnostics/user_events.rs::{from_signal,from_runtime_kind,from_harness_error,from_snapshot}`, signals capture, termination messages, composition wrapper projections |

The note migration includes every current call site in:

- Darkmatter `findings/reference.rs`, `findings/presentation/reference.rs`,
  and `markdown/compose/report_diagnostics.rs`, including searched locations,
  resolution class, supplier, glob guidance, and shell exclusion/stderr notes.
- Claudine `composition/report_diagnostics/{failure,warning}.rs`, including
  reference candidates/search roots, missing-property context, dropped optional
  evidence, and both inline-compose mismatch notes.
- Claudine CLI `commands/document_check/{launch,selection,tasks,choice}.rs`,
  including caller-supplied values, candidate listings/counts, and real-run
  refusal context. Keep routine findings outside the classified migration.

### Input Robustness Matrix

The text grammar and render program are covered by semantic tests below, not a
configuration matrix. The new YAML frontmatter metadata `detail-usage` and
normalization of `example.app` do change a structured reader, so they receive
this narrowly scoped matrix.

Default outcome: every invalid metadata or document shape returns a located,
typed public preparation error, renders no prepared message, runs no action,
and publishes no successful event. DMLS may publish the corresponding error
diagnostic. Test through `PreparedTemplate::parse` and the normal
`DarkmatterSchemas` authoring result, not only private helpers.

- `detail-usage` absent means no unread declarations are justified; `{}` is an
  explicit empty map with the same authorization result. Preserve that
  distinction in the parsed metadata so neither shape masks a present null.
- `detail-usage: null`, a scalar/list whole field, and a map with a null,
  number, object, list, or empty-string consumer are errors. A map mixing a
  valid entry with an invalid entry must fail as a whole.
- A nonempty consumer is valid only as `lifecycle` or `report`. Test the
  shared entry validator once across shapes; each consumer gets a positive
  control and one invalid wiring case. A syntactically valid but unknown,
  read, or producer-unproved path is a semantic refusal, not an empty map.
- An omitted `example.app` defaults to `md`. The three named tool strings are
  positive controls; null, number/object/list/boolean, empty string, and an
  unknown string fail the shared scalar/enum validator. A non-string
  `detail-usage` path key also fails, rather than being stringified.
- The existing single YAML-map loader in `template/schema.rs::frontmatter`
  remains authoritative. Once per loader, test duplicate top-level and nested
  usage keys, invalid YAML, trailing invalid content inside frontmatter, and
  a YAML document-end marker followed by another mapping before the closing
  fence. YAML `key:` is explicit null and fails the field validator. An exact
  `---` line closes frontmatter; following text is a legal template body,
  not a second YAML document for this loader. Test that boundary as a positive
  control. Reuse existing duplicate/loader tests that already prove the public
  result.
- Derive each case from one valid shipped template fixture with one edit.
  Keep its positive control. One CLI schema-validation control plus one null
  and one duplicate-key failure prove route/location wiring; do not spawn a
  CLI for every matrix cell.
- Before closing the matrix, search touched readers for `#[serde(default)]`,
  `Option<T>`, `filter_map` with `as_str`, `unwrap_or_default()`, and `.ok()`.
  No load-bearing failure may become absent or empty. Record the observed
  state of the remaining row and column for every matrix finding.

### Wave 1 — Baseline and migration record

- [x] **Capture baselines**
  - Run `just test --no-fail-fast` from `darkmatter/`, then from `claudine/`,
    before behavior changes. Save full logs and failing test identities under
    this fix's implementation record; include exit status and host environment.
    A baseline failure remains a failure to diagnose, not permission to discard
    its assertion.
- [x] **Record contracts**
  - In parallel with baseline execution, create `implementation.md` beside
    this plan. Populate the family/template checklist from the ownership table
    and record each removed prose field, replacement fact paths, producer ID,
    affected handler/report/example readers, and focused test identity.
  - Document the producer path-index entries from the named native match arms
    and current typed payloads without editing source during the baseline.
    Record the current 154 templates and the 156-template final target. This
    is a migration ledger, not another message snapshot store.

### Wave 2 — Shared contracts

- [x] **Define interfaces**
  - Implement the record/app, capture, prepared-presentation, typed-template-
    problem, and producer-support interfaces fixed by the rules. Add the
    temporary exact-prefix migration set and update existing construction
    helpers to keep the pre-migration catalog working.
  - Separate machine facts validation from the `err` expression scope. Add
    `app` and `detail-usage` to shared partials. Regenerate the shipped artifact
    chain after this schema change, without broad template wording edits.
    Update root admission and lookup together in this cutover; the old
    `expressions::admit` prohibition of `err` cannot survive until Wave 3.
  - In the same interface cutover, mechanically prefix fact reads in all
    existing titles/bodies and template-authoring fixtures with `err.`.
    Preserve their current producer prose and schemas until their assigned
    family migration. Update the existing pure-call rejection tests to use
    an effectful/host call; allowed pure calls now get their own positive tests.
  - Checkpoint: the old templates remain admitted through the explicit
    migration set, existing closed-schema/inheritance/effect failures still
    fail, and new templates cannot enter that set implicitly.

### Wave 3 — Independent foundation work

- [x] **Capture anchors**
  - Implement the Simplified Schema `exact_range` query and Darkmatter
    `source.rs` capture/slicing rules. Extend source-bearing diagnostic and
    supplier paths, keeping their source ownership and neutral equality.
  - Update capture seams in `report_diagnostics.rs`, schema provenance,
    inclusion/reference evidence, and Claudine `frontmatter_excerpt.rs` /
    frontmatter enrichment. Capture one shared source per loaded document.
  - Validate exact paths, whole multiline values, alias limits, frontmatter
    fences, plain YAML, body boundaries, CRLF, Unicode/tabs, blank anchored
    lines, first/last lines, unavailable neighbors, and a site without a caret.
    Test inherited, transcluded, authored-overlay, and sourceless-supplied
    values through public producer results.
- [x] **Prepare language**
  - In parallel with anchor work, implement the restricted template program,
    built-in-only dispatch, intrinsic lowering, leaf usage verification,
    typed refusal mapping, and metadata matrix in the template/expression
    files. Do not edit the anchor worker's files.
  - Extend `lib/tests/l1/{user_event_templates,user_event_authoring,user_event_catalog}.rs`.
    Cover nested and indexed reads, whole-container accounting, every inactive
    branch, escaped/fenced examples, inheritance and descendant payloads,
    valid maps with zero/one/many items, illegal nested/callback maps,
    forbidden host/effect calls, and allowed pure calls with normal binding
    errors. Include a claimed unread fact absent from all active producers.
  - Checkpoint: both workers' focused slices pass; passive preparation has
    zero evaluation/effect calls and correct source spans on refusals.

### Wave 4 — Presentation and worked producers

- [x] **Render placements**
  - Retain `PresentationPlan` through finishing and lower it in `LogEntry`.
    Reuse `StatusBlock`, `TerminalRenderable`, and literal render-tree nodes.
    Isolate the existing legacy one-line excerpt renderer from classified
    placement rendering; apply temporary duplicate suppression.
  - Extend `user_event_presentation.rs`, `user_event_occurrences.rs`, and
    `diagnostic_excerpts.rs`. Compare prose/order/evidence in terminal, HTML,
    Markdown hover, and plain hover; compare JSON and lifecycle records
    without snippets/markers. Show literal fences, directives, expressions,
    and HTML in both inserted facts and captured source.
  - Prove evidence enrichment before/after preparation preserves the same
    finished `Arc`, time, facts, cause, and delivery claim. Prove changed or
    removed source files do not alter retained rendering. Use effect counters,
    read-set assertions, and a source guard against direct filesystem reads
    in template preparation/presentation so unrecorded reads cannot pass.
- [x] **Migrate refusals**
  - In parallel with presentation work, implement typed resume changes and
    update the runtime comparison caller, error variant, native rendering,
    and coordinator/session-key tests. Use fixtures with sentinel credentials
    and environment/system-prompt content to prove omitted/redacted values.
  - Migrate the parent and its producers atomically, register both children,
    and write the two worked templates using `err`, blocks, map, app-specific
    wording, and placed excerpts. Parent and child declarations must pass
    inheritance without legacy usage exemptions.
  - Prove actual resume and initialize-shell refusals select their templates
    with no fallback, plus a surviving parent refusal. Preserve no-launch,
    target policy, and failure/finalize assertions. Test exact equality,
    parent prefix, and type/subtype family selection separately.
  - The presentation task owns `catalog.rs`, including the two active-code
    additions and the parent's migration-set removal specified here. This
    task owns the registry table, templates, producer index, and Claudine
    producer files. Join both tasks before running their integrated slices;
    do not have two workers edit `catalog.rs`.

### Wave 5 — Editor integration

- [x] **Wire authoring**
  - Extend DMLS `providers/frontmatter.rs`, `providers/dsl.rs`,
    `diagnostics/frontmatter.rs`, and `overlay/error_codes.rs` to use the
    shared admitted syntax and typed problems. Complete only `err`, local
    `i` in maps, admitted pure functions/intrinsic, legal directives/options,
    and declared detail/usage paths. Refuse coordinate access in templates.
  - Retain `dmls`-attributed occurrences and evidence in
    `diagnostics/{user_events,document_events,observed}.rs`,
    `overlay/analysis.rs`, and `workspace/documents.rs` before publication.
    Keep `router.rs` hover on that capture and existing `ClientProfile` views.
  - Extend ordinary LSP request tests in
    `dmls/tests/l1/{user_event_templates,user_event_occurrences,document_user_events}.rs`:
    both new codes, narrowed detail/causes, maps/blocks/options/intrinsic,
    positioned typed failures, snapshot changes/removal, protocol severity,
    ranges, and code-action data identity. Do not evaluate authoring examples.
  - Checkpoint: focused library, Claudine producer, and DMLS slices pass;
    worked messages use the new templates, machine output is excerpt-free,
    and the migration ledger marks the parent/children strict.

## Phase 2 — Migrate validation and configuration messages

### Wave 6 — Validation contracts

- [x] **Migrate validation**
  - Migrate all 29 `parameters`, `schema`, `list`, and `frontmatter` templates
    with the producer owners in the table. Replace generated prose at its
    typed origin; retain list reason tokens, constraints, schema references,
    coercion/default provenance, property identity, and supplier facts.
  - Update `validation_detail`, `validation_summaries`, aggregate handling,
    schema-error/slot projections, list detail, and Claudine collected checks.
    Preserve complete ordered cohorts and first-problem classification.
    Render per-problem explanations with template-owned map bodies; fields
    used only by handlers/reports get proven leaf-level usage entries.
  - Shrink each closed declaration to its actual producer union and inherited
    contract, write a specific explanation/remedy and identifying title, and
    place captured excerpts explicitly. Include removed-key `pre_checks`
    and the authored sequence mismatch source capture in focused examples.
  - Update real producer tests and existing consumer assertions together;
    remove these exact prefixes from the migration set.

### Wave 7 — Configuration contracts

- [x] **Migrate configuration**
  - Migrate all ten `config`/`integration` templates and their Darkmatter
    registration/config and Claudine configuration producers. Preserve
    typed refusal reason, path, host/member identity, expected/actual shape,
    permission remedy facts, and named external parser quotations.
  - Keep passive registration/config checks passive. Do not broaden these
    changes into the actual configuration formats or permission behavior.
    Add real producer support proofs and remove their migration entries.

### Wave 8 — Broad regression checkpoint

- [x] **Collect regressions**
  - After this first broad rewrite, run Darkmatter and Claudine
    `just test --no-fail-fast` sequentially to completion. Save complete failure
    lists, reconcile them with the baselines, and fix migration-caused contract
    failures in this phase. Update wording assertions without weakening
    refusal-before-launch, ordering, identity, or cleanup assertions.
  - Checkpoint: all 39 migrated templates pass strict semantic checks,
    their actual producer examples validate without fallback, and their
    rendered cases are added to the existing gallery inputs.

## Phase 3 — Migrate document and expression messages

### Wave 9 — Expressions and collections

- [x] **Migrate expressions**
  - Migrate the 16 `expression`, `interpolate`, `condition`, and `collection`
    templates with `document_events` call/expression/condition/collection
    adapters, `UndefinedValue`, and ordinary DMLS producers.
  - Preserve function/argument names, arity/signature facts, member declared
    types, suggestions, certainty, and actual missing-read consequences.
    Do not manufacture a consequence from a passive member prediction.
    Project typed binder/rejection operands rather than binder `Display` text.
  - Keep exact call categories and severity, and use `template_value` only
    where an authored property value was captured. Add an undefined function
    case showing different `md`/`claudine` guidance from `err.app`.
  - Update existing expression/template/editor cases and support proofs;
    remove the 16 prefixes from the temporary set.

### Wave 10 — Other document families

- [x] **Migrate documents**
  - Migrate the remaining 43 families' templates listed for this phase,
    with reference, transclusion, data, heading, style, body, and directive
    producers and their Claudine adapters.
  - Replace generated notes with structured failure/candidate/search/supplier
    evidence. Templates own reference remedies and suggestion lists; preserve
    captured candidate order and existing terminal-only suggestion searches
    at their producer boundary. Neither templates nor hover start a search.
  - Keep data locations distinct from call-site locations, transcluded source
    attribution intact, missing/malformed references distinct, and heading
    issue order intact. External decoder errors are quoted as `parser_error`;
    typed failure kinds and format/options remain separate facts.
  - Remove generic note copying for migrated classified paths while retaining
    ordinary diagnostic rendering. Update corresponding snapshots, producer
    contracts, and gallery cases; remove all 43 prefixes from the set.
  - Checkpoint: all 59 migrated templates pass their strict slices, literal
    insertion/effect proofs pass, and no generated supporting sentence is
    hidden in display notes or `related[].note`.

## Phase 4 — Migrate execution orchestration messages

### Wave 11 — Lifecycle and sequence

- [x] **Migrate orchestration**
  - Migrate the remaining six lifecycle templates, all five sequence templates,
    and the loop template. Update both packages' lifecycle parse/run adapters,
    Claudine `CompositionError` typed wrappers, selected native diagnostics,
    and sequence/document-check producer sites.
  - Capture action/event/property, arity, operands, task/group identity,
    target, constraint/budget values, and typed refusal tokens. Preserve
    original occurrences through transparent wrappers, suppressed duplicate
    delivery, proxy supplier attribution, and selected aggregate errors.
  - Retain authored lifecycle `error(...)` text as `authored_message` and
    shell/provider causes as immediate classified causes, not a regenerated
    wrapper explanation. Preserve one-level cause rules.
  - Replace the inline-compose mismatch's two display-note explanations with
    template text and typed command/kind/key facts. The remedy uses
    `claudine sequence`; omit the old speculative unavailable-sections advice.
  - Update resume and initialize-shell L1 integration expectations affected by
    the completed parent migration. Remove these twelve prefixes from the set.

### Wave 12 — Commands and results

- [x] **Migrate result messages**
  - Migrate the four command, two changes, and four output templates. Update
    argument ownership/retired flag adapters, completion validation problems,
    unchanged-body checks, and the document-check note call sites.
  - Preserve authored switch/value, replacement command/key, expected/actual
    result kinds, ordered completion problems, and separate missing versus
    unchanged outcomes. Remove generated problem messages from nested detail.
  - Keep native snapshots available for persistence, with successful catalog
    messages coming only from templates. Update lifecycle examples and
    exact-code conditions affected by the two new child codes; parent-family
    examples use the specified type/subtype expression.
  - Checkpoint: all 22 migrated templates and their producer support proofs
    pass, including no-launch/cleanup regression assertions. Remove their
    migration entries and update deterministic gallery inputs.

## Phase 5 — Migrate provider, session, shell, and system messages

### Wave 13 — Runtime facts

- [x] **Migrate runtime families**
  - Migrate all 33 `agent`, `session`, `shell`, `system`, and `internal`
    templates with the signal, runtime-kind, harness, snapshot, shell,
    effect, and composition producers in the ownership table.
  - Preserve provider, model, operation, limits, retry/reset time, exit status,
    stream, timeout/repetition measures, permission-rule identity, and known
    resource counts. A provider/OS quotation uses `provider_message` or
    `os_error` after existing secret masking. Internal native error prose
    becomes typed invariant/operation facts, not `os_error`.
  - Remove prose fallbacks in `from_runtime_kind` and `from_snapshot` that
    currently become successful detail fields. Restore from retained typed
    discriminators only; ambiguous legacy snapshot classifications retain
    the existing unclassified behavior. Do not infer categories from text.
  - Migrate the `agent/plan-capped` parent and weekly override together.
    Preserve the five-hour child's inheritance and all other existing
    approval/session inheritance constraints.
  - Reserved templates without detectors keep only displayed example facts;
    do not mark them active or invent a producer to justify unused fields.
  - Checkpoint: all active real producer and cause payloads validate against
    selected templates, no migrated success uses fallback, and the temporary
    set is empty. Gallery inputs now cover all 156 templates.

## Phase 6 — Enforce the contract, regenerate, document, and validate

### Wave 14 — Enforcement and documentation

- [x] **Enforce final contracts**
  - Remove `LEGACY_DETAIL_USAGE` and its downgrade/report path. Make catalog,
    passive schema authoring, DMLS, and required L1 checks fail on every
    remaining usage violation. Finish producer-index proof coverage for active
    descendants and immediate causes. Retain the build-time inventory check.
  - Remove automatic excerpt appending only from classified user entries;
    remove the temporary duplicate suppression path. Ordinary legacy
    `DiagnosticEntry` excerpt behavior remains covered by its existing tests.
  - Finish removal of generated classified note/hint paths and dead prose
    fields. Search declarations, producers, nested problem payloads, causes,
    docs, handler examples, and host artifacts for old readers. Inspect
    semantic usage, not merely names: typed `reason` tokens remain legal.
  - Preserve the literal preparation-failure fallback, original severity,
    time, cause, delivery claim, and original operation result. Test a deliberate
    preparation failure without recursively rendering a template-failure event.
- [x] **Document contracts**
  - In parallel with enforcement, update
    `darkmatter/docs/errors/{user-events,message-standard,README}.md`,
    `darkmatter/docs/darkmatter-rendering-pipeline.md`, and
    `darkmatter/docs/topics/lifecycle/error-handling.md`, plus
    `claudine/docs/topics/error-architecture.md` and lifecycle topic examples.
    Lead with author tasks and examples for typed facts, usage entries,
    maps, conditional blocks, intrinsic quoting, anchors/context, and machine
    versus human content. Include a lifecycle `when: "err.code == '…'"`
    handling example for both children and each newly exercised verifier
    classification; show typed detail reasons and family handling separately.
  - Update Simplified Schema's position-query API docs and repo skill for
    `exact_range`; update the Darkmatter and Claudine repo skills and the
    canonical `docs/use-skills/use-darkmatter`, `use-dmls`, and `use-claudine`
    sources. Replace old root-detail, hint/notes, and one-line-excerpt advice
    on the changed surfaces. Keep READMEs as overviews with concise pointers.
    Do not rewrite historic specs or link current docs to this fix.
  - Add a compact flow diagram for capture → passive preparation → prose
    record/presentation plan → human views. Update comments on every changed
    behavioral symbol; remove inaccurate commentary without adjacent cleanup.

### Wave 15 — Deterministic artifacts

- [x] **Regenerate outputs**
  - Extend `lib/examples/user_event_gallery.rs` in place. Retain deterministic
    time/offset/width and existing terminal/HTML/JSON/err views; add Markdown
    and plain-hover comparisons to its existing entries. Add focused cases
    for distinct typed remedies, absent optional facts, zero/one/many map
    items, both applications' guidance, primary/related/cause placements,
    missing captures, multiline values, and the two real refusal payloads.
    Every template must have an example; additional examples share this store.
  - Run `just user-event-catalog --write` from Darkmatter, root
    `just shipped-schemas`, then `just user-event-catalog --check` and
    Darkmatter/Claudine `just shipped-schemas --check`. Run the same generation
    chain a second time and verify it changes no tracked output. Inspect the
    existing lazy-preparation/work-counter tests against these artifacts.
  - Run `just publish-skills` in Darkmatter and Claudine from the current
    worktree and inspect published literal examples. Publication is already
    authorized by the spec; use non-interactive recipes and edit canonical
    sources only. Do not publish installed host registrations.
  - Checkpoint: catalog counts, classification partial, embedded inventory,
    gallery, shipped artifacts, lifecycle code/detail catalog, and caller
    skills agree. No stale artifact triggers source preparation at startup.

### Wave 16 — Final behavior evidence

- [x] **Verify public boundaries**
  - Use existing `CliProcessFixture` helpers for a real `md` removed-key or
    undefined-function invocation and Claudine's resume/initialize-shell
    refusal paths. Assert selected shipped wording/code, typed detail,
    excerpt placement, machine exclusion, and no fallback. Do not create
    one process per template.
  - Run affected slices while fixing failures. Then run `just test` and
    `just lint` from Simplified Schema, Darkmatter, and Claudine, sequentially
    on this host. The shared query addition warrants Simplified Schema's own
    tests; Darkmatter's area suite includes its CLI and DMLS, and Claudine's
    includes its dependent catalog/contract/generator packages. Do not run a
    workspace-wide suite. A failed gate is repaired and rerun before closure.
  - Use each area's `just test-l2` recipe for relevant terminal coverage.
    Claudine must execute these existing ten cases with their original
    failing inputs and behavioral assertions preserved:

    | File under `claudine/cli/tests/level2/` | Cases |
    | --- | --- |
    | `level2_lifecycle_control.rs` | `level2_lifecycle_resume_refuses_when_refresh_changes_model`, `…_provider`, `…_interactivity`, `…_permission_mode`, `…_mcp_server_set`, `…_an_interpolated_mcp_tag` |
    | `level2_lifecycle_control.rs` | `level2_lifecycle_overlay_installed_initialize_shell_is_denied_by_target_policy`, `level2_lifecycle_overlay_initialization_shell_cannot_be_whitelisted` |
    | `level2_removed_validation_key_capture.rs` | `level2_tmux_removed_key_renders_styled_diagnostic_with_yaml` |
    | `level2_inline_compose_mismatch_capture.rs` | `level2_tmux_mismatch_renders_styled_diagnostic_with_yaml` |

  - Load `biscuit-test-harness` and `os` before running terminal backends;
    use background spawns and the existing test-toolkit gating. Save actual
    executed/skipped evidence. A skipped required case is reported as missing
    evidence and exercised on the documented unattended backend/host; it is
    never described as a pass. No terminal or browser may gain focus.

### Wave 17 — Completion record

- [x] **Close implementation record**
  - Reconcile all 156 templates against the ledger, producer path proofs,
    note migration list, and actual descendant/cause coverage. Review every
    generated message for a specific explanation/remedy and meaningful title;
    fix generic repeated closing sentences before finishing.
  - Record final gate results, baseline reconciliation, gallery location,
    platform evidence, and concrete spec departures in `implementation.md`.
    Mark tasks complete only on their observable checkpoints. The terminal
    state is implementation complete, ready for review; keep the active fix
    in place and make no commit.