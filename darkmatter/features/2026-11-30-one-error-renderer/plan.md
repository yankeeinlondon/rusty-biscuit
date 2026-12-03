---
kind: plan
total-phases: 2
created: 2026-12-03
status: planned
phase: 2
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- biscuit-file/lib/src/source_position.rs
- biscuit-file/lib/tests/l1/data_locations.rs
- biscuit-terminal/lib/src/components/status_block.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_missing_inputs.rs
- claudine/cli/tests/l1/dry_run_portable_paths.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
- darkmatter/cli/src/args/cli.rs
- darkmatter/cli/src/commands/clean.rs
- darkmatter/cli/src/commands/compose.rs
- darkmatter/cli/src/commands/compose/lifecycle.rs
- darkmatter/cli/src/commands/frontmatter.rs
- darkmatter/cli/src/commands/graph.rs
- darkmatter/cli/src/commands/mod.rs
- darkmatter/cli/src/commands/render.rs
- darkmatter/cli/src/commands/schema/detect.rs
- darkmatter/cli/src/commands/schema/triggers.rs
- darkmatter/cli/src/commands/schema/validate.rs
- darkmatter/cli/src/commands/trigger_findings.rs
- darkmatter/cli/src/io/mod.rs
- darkmatter/cli/src/main.rs
- darkmatter/cli/src/output/command.rs
- darkmatter/cli/src/output/mod.rs
- darkmatter/cli/src/output/report.rs
- darkmatter/cli/src/render_style.rs
- darkmatter/cli/tests/common/protected_env.rs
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
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
- darkmatter/cli/tests/l1/clean_fidelity.rs
- darkmatter/cli/tests/l1/clean_frontmatter.rs
- darkmatter/cli/tests/l1/collection_blocks.rs
- darkmatter/cli/tests/l1/compose_call_warnings.rs
- darkmatter/cli/tests/l1/compose_combined_report.rs
- darkmatter/cli/tests/l1/compose_data_output.rs
- darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
- darkmatter/cli/tests/l1/compose_expression_failures.rs
- darkmatter/cli/tests/l1/compose_file_interpolate.rs
- darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
- darkmatter/cli/tests/l1/compose_interpolation.rs
- darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
- darkmatter/cli/tests/l1/compose_loader_wiring.rs
- darkmatter/cli/tests/l1/compose_member_warnings.rs
- darkmatter/cli/tests/l1/compose_portable_paths.rs
- darkmatter/cli/tests/l1/compose_refs_and_missing.rs
- darkmatter/cli/tests/l1/compose_report_diagnostics.rs
- darkmatter/cli/tests/l1/compose_schema.rs
- darkmatter/cli/tests/l1/compose_schema_enhancements.rs
- darkmatter/cli/tests/l1/compose_shared_observations.rs
- darkmatter/cli/tests/l1/compose_state_set.rs
- darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
- darkmatter/cli/tests/l1/compose_value_provenance.rs
- darkmatter/cli/tests/l1/context_construction_guard.rs
- darkmatter/cli/tests/l1/diagnostic_positions.rs
- darkmatter/cli/tests/l1/dynamic_schema_slots.rs
- darkmatter/cli/tests/l1/error_renderer_corpus.rs
- darkmatter/cli/tests/l1/finding_identity_matrix.rs
- darkmatter/cli/tests/l1/get_set_rm.rs
- darkmatter/cli/tests/l1/hash_kind_save_diff.rs
- darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
- darkmatter/cli/tests/l1/link_titles.rs
- darkmatter/cli/tests/l1/list_data.rs
- darkmatter/cli/tests/l1/load_data.rs
- darkmatter/cli/tests/l1/main.rs
- darkmatter/cli/tests/l1/output_envelope.rs
- darkmatter/cli/tests/l1/policy_verbs.rs
- darkmatter/cli/tests/l1/reference_report.rs
- darkmatter/cli/tests/l1/render_basic.rs
- darkmatter/cli/tests/l1/render_style_carried_warnings.rs
- darkmatter/cli/tests/l1/schema_key_hints.rs
- darkmatter/cli/tests/l1/schema_recursive.rs
- darkmatter/cli/tests/l1/schema_triggers.rs
- darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
- darkmatter/cli/tests/l1/standalone_baseline.rs
- darkmatter/cli/tests/l1/supplied_section_recovery.rs
- darkmatter/cli/tests/l1/validate_refs.rs
- darkmatter/cli/tests/level2/level2_reference_report.rs
- darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
- darkmatter/lib/src/findings/mod.rs
- darkmatter/lib/src/findings/presentation/entry.rs
- darkmatter/lib/src/findings/presentation/generic.rs
- darkmatter/lib/src/findings/presentation/mod.rs
- darkmatter/lib/src/findings/presentation/reference.rs
- darkmatter/lib/src/findings/report.rs
- darkmatter/lib/src/findings/sink.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/transclusion/section_site.rs
- darkmatter/lib/src/markdown/compose/transclusion/types.rs
- darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
- darkmatter/lib/src/markdown/mod.rs
- darkmatter/lib/src/markdown/reference/graph.rs
- darkmatter/lib/src/markdown/reference/report.rs
- darkmatter/lib/src/markdown/reference/types.rs
- darkmatter/lib/src/markdown/reference/validate.rs
- darkmatter/lib/src/markdown/types.rs
- darkmatter/lib/tests/l1/diagnostic_entry.rs
- darkmatter/lib/tests/l1/diagnostic_excerpts.rs
- darkmatter/lib/tests/l1/diagnostic_projection.rs
- darkmatter/lib/tests/l1/findings.rs
- darkmatter/lib/tests/l1/findings_portable_paths.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/lib/tests/l1/report_diagnostics.rs
- darkmatter/lib/tests/l1/shared_diagnostics.rs
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_empty_body_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
- just/devops.just
docs_updated_during_phase_1:
- biscuit-terminal/docs/components/status.md
- claudine/docs/cli/sequence.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/configuration.md
- claudine/docs/topics/error-architecture.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/pre-flight-checks.md
- darkmatter/docs/cli/clean.md
- darkmatter/docs/cli/compose.md
- darkmatter/docs/cli/graph.md
- darkmatter/docs/cli/index.md
- darkmatter/docs/cli/render.md
- darkmatter/docs/cli/schema.md
- darkmatter/docs/cli/validate.md
- darkmatter/docs/errors/README.md
- darkmatter/docs/errors/composition-problems.md
- darkmatter/docs/errors/file-reference-failures.md
- darkmatter/docs/errors/message-standard.md
- darkmatter/docs/inline/call-check.md
- darkmatter/docs/topics/schemas/schema-triggers.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/biscuit-terminal/components.md
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/darkmatter/errors.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/docs/use-skills/use-darkmatter/cli.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
packages:
    - "biscuit-file"
    - "biscuit-terminal"
    - "claudine"
    - "claudine-cli"
    - "darkmatter"
    - "darkmatter-cli"
    - "darkmatter-lsp"
source_files_during_phase_2:
    - "claudine/cli/src/commands/compose/loop_run.rs"
    - "claudine/cli/src/commands/compose/mod.rs"
    - "claudine/cli/src/commands/compose/prep.rs"
    - "claudine/cli/src/commands/document_check/inputs.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/outcome.rs"
    - "claudine/cli/src/commands/document_check/positions.rs"
    - "claudine/cli/src/commands/document_check/preview.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/schema_interactive/mod.rs"
    - "claudine/cli/src/commands/sequence.rs"
    - "claudine/cli/src/commands/wrap/sequence/iterate.rs"
    - "claudine/cli/src/commands/wrap/sequence/jit.rs"
    - "claudine/cli/src/commands/wrap/sequence/mod.rs"
    - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
    - "claudine/cli/src/log.rs"
    - "claudine/cli/src/main.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/src/output/error_walker/tests.rs"
    - "claudine/cli/tests/common/mod.rs"
    - "claudine/cli/tests/l1/characterization_error_routes.rs"
    - "claudine/cli/tests/l1/command_routing.rs"
    - "claudine/cli/tests/l1/compose_caller_file_provenance.rs"
    - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
    - "claudine/cli/tests/l1/compose_presence_parity.rs"
    - "claudine/cli/tests/l1/compose_prompt_tiers.rs"
    - "claudine/cli/tests/l1/compose_removed_grammar.rs"
    - "claudine/cli/tests/l1/compose_schema_cli.rs"
    - "claudine/cli/tests/l1/context_construction_guard.rs"
    - "claudine/cli/tests/l1/ctx_per_run.rs"
    - "claudine/cli/tests/l1/current_pid.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_dropped_optionals.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/dry_run_missing_inputs.rs"
    - "claudine/cli/tests/l1/dry_run_portable_paths.rs"
    - "claudine/cli/tests/l1/dry_run_schema_reference_template.rs"
    - "claudine/cli/tests/l1/effective_diagnostic_render.rs"
    - "claudine/cli/tests/l1/error_renderer_corpus.rs"
    - "claudine/cli/tests/l1/handoff_owners.rs"
    - "claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs"
    - "claudine/cli/tests/l1/inline_prompt_shell_preflight.rs"
    - "claudine/cli/tests/l1/launch_trigger_schemas.rs"
    - "claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs"
    - "claudine/cli/tests/l1/level1_provided_partial_file_pty.rs"
    - "claudine/cli/tests/l1/level1_review_router_partial_pty.rs"
    - "claudine/cli/tests/l1/lifecycle_message_drain.rs"
    - "claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs"
    - "claudine/cli/tests/l1/lifecycle_refusal_reports.rs"
    - "claudine/cli/tests/l1/lifecycle_root_preparation.rs"
    - "claudine/cli/tests/l1/live_recovered_warnings.rs"
    - "claudine/cli/tests/l1/main.rs"
    - "claudine/cli/tests/l1/section_value_origin.rs"
    - "claudine/cli/tests/l1/sequence_dry_run.rs"
    - "claudine/cli/tests/l1/sequence_initialize_include_preflight.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__shared_fact_typed_snapshot.snap"
    - "claudine/cli/tests/l1/supplied_value_origin.rs"
    - "claudine/cli/tests/l1/with_file_provenance.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/cli/tests/level2/level2_explicit_operation_file_miss.rs"
    - "claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs"
    - "claudine/cli/tests/level2/level2_malformed_frontmatter_capture.rs"
    - "claudine/cli/tests/level2/level2_schema_parse_capture.rs"
    - "claudine/cli/tests/level2/level2_typed_error_render_capture.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/mod.rs"
    - "claudine/lib/src/composition/frontmatter_excerpt.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/mod.rs"
    - "claudine/lib/src/composition/report_diagnostics/tests.rs"
    - "claudine/lib/src/composition/report_diagnostics/warning.rs"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/10-sequence-missing-prompt/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/11-sequence-with-key-typo/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/12-sequence-step-missing-name/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.py"
    - "darkmatter/lib/src/findings/report.rs"
    - "darkmatter/lib/tests/l1/diagnostic_excerpts.rs"
docs_updated_during_phase_2:
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/error-architecture.md"
    - "claudine/docs/topics/schemas.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/implementation-log.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/plan.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/spec.md"
docs_created_during_phase_2:
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery-after.md"
skills_files_updated_during_phase_2:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/claudine/architecture.md"
    - ".claude/skills/darkmatter/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/rust-testing/l2-tests.md"
    - "claudine/docs/use-skills/use-claudine/cli.md"
    - "claudine/docs/use-skills/use-claudine/composition.md"
    - "claudine/docs/use-skills/use-claudine/sequences.md"
    - "darkmatter/docs/use-skills/use-darkmatter/library.md"
---

# One error renderer implementation plan

## Summary and Definition of Done

Give Darkmatter and Claudine one terminal entry per reported document finding. Phase 1 delivers the frame, source excerpts, and the Darkmatter migration. Phase 2 shares Claudine's record mapping across checks and real runs and migrates its live command output. The two phases run in order and finish at their technical checkpoints. [Functional specification](./spec.md)

- Each migrated entry shows the record's severity, code, message, evidence, location, and hint through one Darkmatter renderer. A proven authored location shows one source line and a caret at a proven column. Report headings, counts, task context, and grouped skipped checks still describe the run.
- Both CLIs preserve their streams, exit statuses, check order, and failure and cleanup behavior. The data formats serialize the same records in the same order with their existing omissions. Lifecycle handlers receive the same typed failure and `err.*` fields.
- The twelve corpus cases have fixed-width plain snapshots, stream and status assertions, and real-versus-dry comparisons where the facts match. Focused checks cover the routes and output contracts beyond the gallery. The final implementation log links the resulting gallery and records verification for review after Phase 2.

## Phase 1 — Darkmatter and the frame

### Necessary Rules

**Shared presentation**

- Add `StatusBlock::with_rectangle_marker()` in `biscuit-terminal/lib/src/components/status_block.rs`. Use the literal one-cell ■ in the header through both the tree and custom-border terminal paths. The marker and default thick left bar use the same resolved color, including an explicit border-color override. Leave the title in the ordinary foreground. Map Error, Warning, and Info to the matching `StatusState`, whose existing defaults are red, orange, and blue. Keep the constructor's icon header and the existing layout defaults for existing callers. The component already owns both the typed border and its compatibility renderer.
- Add `StatusBlock::body_nodes(Vec<RenderNode>)` for prebuilt literal body blocks, replacing any previous body content just as `body` does. Use the canonical rendering path with the default border for entries. In `darkmatter/lib/src/findings/presentation/entry.rs`, expose `DiagnosticEntry::new(&Diagnostic, Option<&Path>)` and implement `TerminalRenderable` by delegating to the prepared `StatusBlock`. Prepare path labels and URI destinations at construction. Set the entry's outer margins to zero so the calling report controls indentation and the destination width goes to the body. The existing `to_render_node` lowers ordinary `Prose` into body nodes, and branch selection in `TerminalRenderable::render` already preserves the custom-prefix compatibility path.
- Use message, notes, reference and resolution evidence, primary location and excerpt, related locations and any unexpressed trail context, then hint. Use literal text nodes and inline code for explicit tokens. Keep the record's literal backticks in message and hint text. Convert ESC, C0, DEL, and C1 controls to visible escaped text before they reach the fold. Split structured multiline text into literal rows. Use a non-reflowing literal text block for the source and caret pair. The entry example specifies a source gutter without fences. The normal code-block fallback in `biscuit-terminal/lib/src/render_tree/render.rs::render_code` inserts fences. Only application-built destinations may make links.
- Keep `findings::report::launch_relative` for generic and command-entry labels and `presentation::PathDisplay::relative_display` for grouped reference labels. Reuse the reference renderer's file URI and line/column/section parameters for proven locations. Keep absolute or original labels where the current helper does so and render unlabeled virtual input as such. A task or inclusion group heading that already prints a trail supplies that part of the entry's context. `FindingReport::subject_findings` and `ReferencePresentation::groups` already establish the groups and ordering that the renderer uses.
- Have `FindingPresentation::render_terminal` call `FindingReport::render_human` with the destination `Terminal`, the existing launch directory, and the current summary handling. Both generic report paths then render each finding through `DiagnosticEntry`. Preserve the existing grouped `not checked:` context row and subject layout in `render_human`. Keep `as_prose` for portable Markdown and browser output. In `ReferencePresentation::render_terminal`, reuse the current title, grouping, listing, and summary helpers and replace the issue table inside each group with entries. Keep the portable `issue_rows` path for exports. `CombinedReport::render` calls the first adapter and Claudine's `Outcome::human` and `render_preflight_report` call the second, so their human snapshots change in Phase 1.

**Record and source ownership**

- Store terminal-only metadata on `Diagnostic` as a defaultable `DiagnosticDisplay` field with optional `DiagnosticExcerpt` and display notes. An excerpt owns one line, its source file and position, and an optional byte offset within that line for the caret. Exclude display metadata from `Diagnostic::wire`, `LegacyTrailProjection`, and `Diagnostic` equality with the same equality-neutral approach as `FindingIdentity`. Use a location-setting method that clears a stale excerpt. The getter also checks the stored excerpt against the current file, line, column, and inserted flag, since existing callers can assign `Diagnostic::source` directly. `FindingSink::push` and `fill` move the excerpt with a location upgrade and fill a missing excerpt only from an incoming record that proves the held location. Keep the existing equality, identity, order, and wire rules.
- When a proven span already names a byte offset, find the surrounding newline boundaries and copy only that line. For repeated line-number lookups, add `SourcePositions::line(one_based_line) -> Option<&str>` to `biscuit-file/lib/src/source_position.rs` using its existing line-start index and strip the CR belonging to a CRLF terminator. Reuse that index in Claudine's `document_check/positions.rs::SourceLocations` and build one lazily per source or batch where only line numbers exist. `reference/graph.rs::AuthoredLocator` already has line starts and can copy directly. Count the column using the producer's position convention, including the reference locator's first-line BOM adjustment. Carry a proven byte offset into display metadata rather than recomputing an offset from a different column convention.
- Attach excerpts at the same projection that proves the location. For Darkmatter, use `SourceRef::OnDiskSpan` and the parsed `SourceContext` in `report_diagnostics::{leaf_diagnostic,condition_source,parse_failure_source,with_iteration_context}`. Capture the line at `InclusionSite::of_directive` and the authored branch of `section_site`, then carry it through `inclusion_site_source`. In reference validation, carry the line from `AuthoredLocator::location` and the authored section fallback into the reference issue and its record. For `unknown_identifiers::undeclared_warnings`, use the source behind the proven candidate line or authored frontmatter key and keep its line-only record. In `schema_validation.rs`, capture excerpts for positioned authored validation problems while the loaded text and origin are in scope and carry them by problem order to `report_diagnostics::failure_diagnostics`. Required properties with no authored locus retain their existing file-only location.
- A supplied, defaulted, inserted, or unproven position gets no document excerpt. Use `SourceRef::Supplied`, `InclusionSite::supplier`, the source-origin branch that produced a schema problem, and `AuthoredReferenceLocation::inserted` as the gates. Preserve an existing position where the published record has one. Preserve supplier and resolution evidence that previously appeared only in terminal output in display metadata built from `MarkdownError::resolution_failure`, `ComposeWarning::resolution_failure`, and `ReferenceIssue::{detail,supplier}`. `ReferenceOrigin::line` is in the prepared body and `ComposeWarning::line_number` often is too. Both are unsuitable for source excerpts. Never reopen a file or infer ownership from matching text.
- Expand tabs to four-cell stops measured from the start of the displayed source text. Compute the caret using biscuit-terminal's cell widths after tab expansion and visible control escaping. At narrow widths use a single horizontal slice that includes the caret, with an ellipsis at each clipped edge. A line-only excerpt starts at its left edge. Keep gutter and caret aligned after clipping and preserve the location line at every width. Use the same literal block for both rows so paragraph wrapping cannot move one of them.

**Darkmatter routing**

- Use `output/report.rs::failure_records` and its existing projector for failures. Add a terminal document projection in that module that admits the typed document/argument, reference, composition, schema, and style errors already handled by `failure_records`, including `CollectionFailure` and `DocumentArgumentError`. Treat an empty `ClassifiedFailure` as report context, and tag the existing document `ClassifiedFailure` construction sites in `compose.rs`, `render.rs`, `render_style.rs`, `graph.rs`, and `schema/detect.rs` as document failures. `init.rs` uses the same wrapper for configuration, so the wrapper's presence alone is insufficient. Recapture no request state. Deliver document errors at the error return from `run_subcommand` in `cli/src/main.rs::run` while `MdRequest::launch_dir` is available. Respect `ClassifiedFailure`'s final-source bit and use the same document fallback as the data route from the route that already holds the file. Keep clap, `ReportedExit`, interrupts, and the existing non-document fallback paths ahead of or outside this projection. `error_diagnostics` produces a catch-all for arbitrary errors, so it cannot act as a classifier.
- Use `reference_issue_diagnostics` for `md compose` reference-only output, matching `ReportSink::references`. Make the compose projection explicit on `ValidationReportView`. Its default standalone mode uses `reference_issue_legacy_diagnostic` in `md validate refs` and `md graph --validate`. Use the existing reference issue as terminal evidence for detail, supplier, and the already presented missing-target hint in standalone views. Project that evidence once per shown issue, without modifying the legacy record. Reuse the `FindingReport` already assembled by `compose/combined.rs::Collector`, where `reference_issue_row` supplies the combined report's distinct published wording. Keep the current warning visibility, deferred-report split, related locations, and inclusion groups.
- At `ComposeHost::fail` and the terminal branch after `md_host::drive` in `compose/lifecycle.rs`, render typed document records at the existing catch point. Keep `self.reported`, `ReportedExit`, and the conversion to `LifecycleErrorInfo`. The empty classified sentinel from `unresolved_references` is report context and keeps its existing summary. Lifecycle-authored messages continue through `TerminalEffects`. Reuse the warnings already delivered by `PendingTriggerWarnings`, `report_failure_trigger_warnings`, `drop_held_by_references`, and the warning selection in `deliver_check_failure_warnings` and `deliver_refused_check_warnings`. Use existing warning identities and the exact existing early batches to remove records a later projection repeats. Keep the first occurrence in order, including distinct occurrences without an identity. `markdown_error_diagnostics` projects a blocked warning at warning severity, even when the verdict is failure.
- Move the terminal warning branches at `compose.rs::{report_compose_diagnostics,render_reference_warnings,report_failure_trigger_warnings}`, `render.rs::{Render::run,Render::report_style_warnings}`, and `trigger_findings::emit_warnings` to existing records. Keep each route's conditions and use the captured launch directory. Retain `ComposeWarning::terminal_markup` for the library's `markdown/errors/blocks.rs` policy-stop presentation. Remove the CLI's `warning_rows` after its last caller is migrated. Width notices, configuration run notices, and fresh approval-persistence notices follow their existing paths unless already delivered as a document diagnostic by the composition report.
- In `schema/validate.rs::validate_all`, render the failed baseline's existing coded record on stderr. In the terminal/plain result on stdout, replace `FileOutcome::Slots` slot bullets with entries for its existing `diagnostics`, under the current per-file heading. Keep the portable body and all uncoded file outcomes and `files[].problems[]` rows. In `clean.rs::clean_value`, route the load/parse failure and `trigger_findings` through the same entry path, retaining the opened path in the human parse projection. Keep `CleanDiagnostic` suggestions in `report_findings`, and keep transactional notices, the clean report, and save behavior. The spec's standalone-result decision preserves these command-specific results.
- Use `OutputEnvironment::stderr_options` for `md` stderr with its own columns and capabilities. Pin plain when the destination degrades to plain or the request explicitly asks for plain. Standalone stdout reports use their resolved `OutputOptions`. `OutputEnvironment::detect` deliberately ignores `COLUMNS` for piped stderr. For fixed-width process snapshots, add the test-feature-only `MD_TEST_STDERR_COLUMNS` override there, declaring it as a protected rendering input in `cli/tests/common/protected_env.rs` and setting it only through `CliProcessFixture`. Pin it to 80 in the corpus. Add a control with no override for the documented unlimited pipe contract. Claudine uses its existing `TERM_WIDTH=80` plain width on pipes. Neither corpus uses a real terminal.

**Claudine routing**

- Add `claudine/lib/src/composition/report_diagnostics/` with `failure.rs` and `warning.rs`. Export `failure_diagnostics(error, &ReportContext) -> Vec<darkmatter::findings::Diagnostic>` and the typed warning builders from the module. The context borrows the known document and trail and accepts the caller's primary source and its optional excerpt, related source, supplied-value source, and whether the task is a selected row or template. The empty context makes no ownership claims. The mapper is pure. It uses `CompositionError::presented` and explicit typed causes, preserves the dry-run precedence of non-catch-all Darkmatter records and `SchemaSlotFailed::slots`, then uses the Claudine record for clauses the host owns. Keep the existing blacklist message and hint from `Check::push_error_context` for `ShellApprovalUnavailable::Blacklisted`. Keep each already published fallback code, including `composition.failed` for the nameless sequence step. An unknown dry-run error still uses the existing `internal.bug` row. `select_effective_diagnostic` and `LifecycleErrorInfo` retain their current lifecycle contract.
- Move the record construction from `Check::push_error_context`, `task_grammar_message`, and `push_prompt_property_error` into the mapper. Keep CLI ownership of `task_error_address`, `task_error_source`, `authored_read_source`, supplied-value detection, the selection short-circuits, held-config and retired-grammar rows, related permissions, and sequence-state and occurrence deduplication. The dry-run `Check` already has `CheckedTask` and the retained `Locations` cache. Pass the located facts from there. Live callers use typed `SequenceSite`, the existing resolved source in preparation, and the projector's Darkmatter locations. Use the original `MarkdownLoad::Parse` record for a proven YAML position and excerpt. Standalone YAML parse text is eligible only where the loader already holds it. For an unavailable excerpt, render the source the record proves without an excerpt.
- Extract the per-property `composition.missing_properties` record from `document_check/inputs.rs::push_missing_rows`. The dry run still grades the entire cohort with `missing_input_severity`. The live typed `MissingProperties` and `SequenceMissingProperties` failures use Error and the same message and hint for the same facts. Keep declared property and sequence-owner order. Use the existing pointer names in order for the raw-schema path and the same required-input wording without a type or description. In live sequence `CheckFailed`, use the collected report directly. The shared per-property mapper covers the narrower live path without a collected report.
- Extract `dropped_optional_diagnostic` from `preview.rs::dropped_row`, and share a `trigger_warning_diagnostic` with `Check::report_trigger_findings`. Both live and passive composition warnings call Darkmatter's `warning_diagnostics`. Supply an authored value site for `DroppedOptionalSource::Frontmatter` from `document_check::positions` on the passive path and the retained prompt at the dropping site on the live path. `Override` and `Composed` use the prompt file alone. Keep `DroppedOptional::message`, the preview's hint, and existing checks of which drops get reported. The live preparation retains drops and their source in `schema/mod.rs` and `schema/translate.rs`. The late CLI warning emitter receives those facts without rereading the prompt.
- Scope the top-level Claudine entry route to the parsed `Commands::{Compose,InlineCompose,Sequence}` arms in `main.rs::dispatch`. Render at their return boundary using a helper in `output/error_walker.rs`, then return the original error with an eyre context marker named `DocumentDiagnosticEmitted`. `render_top_level_error` writes the test diagnostic snapshot from the original cause chain before suppressing the duplicate display. `async_main` still owns the exit code and shutdown. Reuse `LifecycleEvaluationAlreadyEmitted` for the early evaluation path. For document classification use typed prompt read/parse, schema, grammar, transclusion, and authored lifecycle failures, including document selection errors from document values. Bootstrap configuration, usage or flags, approval prompts and consent decisions, runner or provider execution, rate limiting, handoff, and agent-produced artifact errors retain existing rendering even when they contain a document path. `CheckFailed` takes the collected report before any single-error mapping and retains the existing stopping footer based on the original cause. Non-document failures keep the existing generic walk.
- Change the existing early emit helpers in `output/error_walker.rs` at their existing delivery points. Pass render mode from their document callers in `compose/prep.rs` and `wrap/composition/{pipeline,preflight}.rs`, and through the shared lifecycle call sites in `wrap/harness_orch/loop_control.rs` and its `{control_dispatch,error_routing,proxy}.rs` modules. The shared wrapper engine also runs standalone providers. Thread the document mode from the three composition entry points through their existing invocation context. Keep the order of `failure` and `finalize`, the original typed cause, and the final suppression walk. Keep the real sequence's `with_preflight_report` and `preflight_advisories` in `wrap/sequence/mod.rs`. Use the trigger ledger's delivered prefix for trigger repeats. For other warnings, reuse the already emitted batch from the same preparation or lifecycle catch and consume matches by finding identity, with the original batch's occurrence order for unkeyed warnings. Scope matching to that preparation so a second task can report its own occurrence. Leave the report's collected data and counts intact.
- Use a Claudine stderr terminal helper for migrated entries and their report shells. Retain the plain width override, detect stderr TTY and columns through biscuit-terminal's stderr helper on a terminal, and disable color and hyperlinks on pipes and under `--plain` or `NO_COLOR`. Use `log::message` for the rendered string to preserve `terminal_gate` ordering. Keep `TriggerWarningDrain` and `take_undelivered`, and retain `--silent` behavior for composition and trigger warnings. Drops stay visible where they were always shown. Render the two `AgentAdvisory` codes in `wrap/sequence/mod.rs` from their typed code and message with existing task context, once at the current first-preflight sites.
- Stop displaying `WithFrontmatter`'s multiline appendix on migrated document routes. Keep `FrontmatterExcerpt`, `CompositionError::frontmatter_excerpt`, and the `BlockError` and diagnostic registry implementations used by lifecycle snapshots, tests, and other commands. `composition/lifecycle/context.rs` explicitly copies excerpt metadata into a snapshot. Delete the migrated CLI-only formatting after replacing its callers. There is no DMLS, registry, browser, Markdown-export, template, or classification change in this slice.

**Verification and scope**

- Keep the spec's two phases. No spike is required. The current report, projector, and launch traces establish routing, and the retained text and line indexes establish an excerpt path with no added source opens. No performance comparison outside those assertions is scheduled. The input robustness matrix is out of scope because this work changes presentation and report projection, with no change to what a loader accepts.
- Keep `corpus/gallery.md` as the before record. Use `include_str!` at each package's corpus test with repository-resolvable literals pointing at the current corpus inputs, and write the contents into the isolated per-case fixture. Register `error_renderer_corpus.rs` in each existing CLI `tests/l1/main.rs`. Store plain, 80-column expected stderr snapshots in each CLI's `tests/fixtures/error_renderer/`, with the route and case in the name. Assert stdout payloads, stderr, exit status, launch marker, and relevant machine fields separately. Normalize temporary root and home aliases and CRLF line endings, preserving literal punctuation and the indentation of caret rows. Assert that the captured plain streams contain no escape bytes. Use the two packages' L1 process fixtures and the compiled fake Goose.
- Pin the before-gallery verdicts. For cases 01–09, `md compose` exits 0 for 01 and 1 for the other eight. Real `claudine compose` exits 0 and launches for 01 and 09 and exits 1 without launching for the other seven. All nine Claudine compose dry checks exit 2. For cases 10–12, real sequence exits 1 and dry sequence exits 2, with no provider launch. Compare the entries between modes on common record facts, allowing a proven excerpt or task context unique to a route. Keep the warning grade in cases 01 and 09. The checked-in gallery records the codes, streams, verdicts, and launch observations for these cases.
- Keep `corpus/gallery.py` pointed at the same fixtures. Teach it the new entry header, pin Claudine's plain width, install the fake provider with the host executable suffix, retain Windows process prerequisites and isolated home variables, and decode and write UTF-8 explicitly. Default the output to `gallery-after.md` so the before artifact survives. Set `MD_TEST_STDERR_COLUMNS=80` for gallery runs against the Phase 2 test-feature `md` binary. Generate the after gallery and log the command. For snapshots and claims beyond the corpus, use the repository's corresponding area `just test` and `just lint`. Run existing changed L2 coverage using detached or hidden harnesses. Serialize build and validation jobs on the same host.

### Wave 1

- [x] Rectangle marker
  - Modify biscuit-terminal's component and add unit coverage for the default header, the literal mark, severity colors, custom border path, and plain profile. Prove marker and bar use the same color with an override.
  - Document the opt-in through `biscuit-terminal/docs/components/status.md`.

- [x] Authored excerpts
  - Add the display metadata, excerpt getter and source update method, and the indexed line accessor. Implement capture at the Darkmatter producer sites named above. Update construction of both legacy and current projections without altering their wire fields.
  - Extend the finding tests for merge and location replacement, and the diagnostic-position tests for body and frontmatter expressions, YAML syntax, reference targets, schema validation, a supplied value, an inserted reference, and a line-only warning. Assert serialization and finding identity are unchanged by metadata.

### Shared renderer

- [x] Shared entries
  - Build `DiagnosticEntry` after Wave 1 and migrate `FindingReport::render_human`, `FindingPresentation::render_terminal`, and `ReferencePresentation::render_terminal`. Keep render-tree export paths and `ValidationReportView::as_data` stable.
  - Exercise literal markup and control strings, trusted versus authored links, severity, reference evidence, related locations, narrow width, tabs, wide characters, and the one-line gutter. Test all three severities and the no-color profile.

- [x] Output adapters
  - Establish the CLI failure projector in `output/report.rs` and destination profile in `output/mod.rs` before opening the next wave. Export one document-entry emission helper for the compose, lifecycle, and top-level command callers. Exercise a typed document error, a non-document error, an already-reported result, and an explicitly plain stream.

### Wave 2

- [x] Compose delivery
  - Migrate `md compose`, `compose/combined.rs`, and `compose/lifecycle.rs` using the shared entry and the recorded delivery rules. Confirm the early catch reports an error once before failure or cleanup, preserves earlier warnings, and keeps typed `err.*` and the same command verdict.
  - Keep the success and failure edges in `compose.rs` with the existing options, stop points, and output side effects. Add focused assertions to `compose_lifecycle_refusals.rs`, `compose_member_warnings.rs`, and `compose_data_output.rs`. Change the deny test's old block-heading assertion to one warning entry and exit 1. Use `compose_shared_observations.rs` and `MD_TEST_SOURCE_OPENS` to compare the authored root and child open counts between the terminal and data runs of the same transclusion failure.

- [x] Command diagnostics
  - Own `md`'s top-level classified dispatch and the `render`, `graph`, `validate refs`, `schema validate`, and `clean` adapters. Use the failure projector and destination profile completed before this wave. Keep edits to the compose-specific adapters with Compose delivery.
  - Exercise `md render` through `render_style_carried_warnings.rs` for allowed and denied style warnings, `schema_validate_baseline.rs` for a coded failure, and the standalone schema/clean tests for stable result rows. Assert `validate refs` and `graph --validate` use stdout with legacy data fields. Update `level2_reference_report.rs` from table assertions to the same report groups, link targets, and narrow-width entries. Retain the detached tmux tests and the WezTerm hyperlink test with the default background visibility. Locate that test's OSC 8 sequence on the primary location line instead of the reference-token row.

- [x] Corpus fixtures
  - Wire the nine `md` cases as L1 commands with the fixed plain profile. Run each in human and JSON mode and assert code, grade, wording, location, hint, stream, and exit parity where shared. Cover JSON5, YAML, and TOML using the existing output envelope tests with one warning-then-failure case each. Keep the parsed-data interrupt and empty-stderr assertions.
  - Create the fixture and assertions alongside the command work. Capture the expected terminal snapshots after both CLI tasks are integrated.

### Validation checkpoint

- [x] Publish guidance
  - Update `darkmatter/docs/errors/{README,message-standard,composition-problems,file-reference-failures}.md` and the command examples in `darkmatter/docs/cli/{compose,render,validate,graph,schema,clean}.md` that describe these paths. Include one diagnostic with an honest excerpt, one with only a location, and one grouped report. Keep the documented data contract. Update the Darkmatter README overview and repo skill `errors.md`, its finding-presentation section in `SKILL.md`, and biscuit-terminal's skill component guidance.
  - Update the terminal example in `darkmatter/docs/use-skills/use-darkmatter/cli.md`. Update the Claudine dry-run and preflight examples affected by the Phase 1 frame. Run the Darkmatter and Claudine `just publish-skills` recipes and verify the produced passages.

- [x] Verify Darkmatter
  - Refresh the Claudine shared-report expectations affected by the Phase 1 `render_human` change, including `dry_run_check`, `dry_run_occurrence_matrix`, `sequence_preflight_baselines`, and the report snapshots the full suite exercises. The standalone real-run block remains the Phase 1 expectation.
  - Run `just test` and `just lint` in biscuit-terminal, biscuit-file, and Darkmatter. Run Darkmatter's `just test-l2 level2_reference_report::` and Claudine's `just test` for the shared-report effects. Use `just test-slice '<filterset>'` for interim L1 iterations. Record exact commands and results in `./implementation-log.md`.

## Phase 2 — Claudine

### Wave 3

- [x] Failure projection
  - Implement `composition/report_diagnostics/failure.rs` and wire the dry-run error and missing-input builders to it. Preserve the current ordering of check passes, already-held rows, selection and interactive conditions, per-task context, and JSON facts. Keep typed errors and lifecycle selection independent of this report.
  - Use the retained per-file positions for display metadata. Test a transparent wrapper, a typed wrapper whose report has a specific Darkmatter cause, a multi-problem schema failure, a raw-schema missing input, and a supplied prompt value.

- [x] Warning projection
  - Implement `composition/report_diagnostics/warning.rs` and wire the drop, trigger, and composition warning builders. Own the dry-run warning changes in `document_check/preview.rs` and the live warning paths in `compose/loop_run.rs` and `schema_interactive/mod.rs`. Carry authored drop facts through preparation from the already loaded source. Integrate the `Check::report_trigger_findings` change after the failure task merges its edits to `document_check/mod.rs`.
  - Wire all existing drop call sites in `compose/prep.rs`, `sequence.rs`, and `wrap/sequence/jit.rs`, and the preflight agent advisories in `wrap/sequence/mod.rs`. Preserve `--silent`, trigger ordering and once-per-invocation emission, and no-drop cases. Test both successful-run corpus warnings with a provider launch, plus a strict dry run.

### Wave 4

- [x] Live delivery
  - After Wave 3, connect the shared mapper to the real `compose`, `inline-compose`, and `sequence` error paths in `main.rs` and the early emit sites named in the rules. Use the new stderr terminal helper for their entries and the already migrated report shells in `document_check/{mod,outcome}.rs`. Keep the original typed errors available to the test snapshot and failure handlers, including the cause under `CheckFailed`.
  - Assert ordering against failure and finalize output and one occurrence of each warning or error that the run has already reported. Extend `effective_diagnostic_render.rs`, `lifecycle_refusal_reports.rs`, and the early-evaluation walker tests. Exercise actual `inline-compose` with a document failure and a separate provider-runtime control. Update the affected assertions in `level2_typed_error_render_capture.rs`, `level2_invalid_file_reference_capture.rs`, `level2_malformed_frontmatter_capture.rs`, and `level2_schema_parse_capture.rs`. Replace assertions on the appendix and highlighting with assertions on the proven source line, caret, marker color, and location link. Keep standalone provider, runtime, and approval controls on their current output. Remove the migrated multiline appendix emission and dead CLI formatting, preserving legacy callers.

- [x] Claudine corpus
  - Register the twelve corpus inputs in `claudine/cli/tests/l1/error_renderer_corpus.rs`. Use `CliProcessFixture` and its fake-provider installer, and compare real, dry human, and dry JSON routes. Check the typed handler snapshot alongside one shared-fact report case. Cover a real sequence preflight report with task headings, grouped skipped checks, and the stopping footer where the collected findings have yet to state the cause.
  - Prepare the harness and inputs alongside Live delivery. Capture final snapshots and the after gallery after both are integrated. Compare the captured previews, no-launch results, plain rendering, and each data envelope to the baseline, including machine order and the existing per-mode code differences.

### Validation checkpoint

- [x] Publish guidance
  - Update `claudine/docs/topics/{error-architecture,composition}.md`, `claudine/docs/cli/sequence.md`, and the README overview. Describe the shared report mapping, the existing lifecycle selection, and provider and usage output. Include a failure-handler selector using the existing typed code and a separate terminal report example.
  - Update Claudine's repo skill error and dry-run sections and the caller examples in `claudine/docs/use-skills/use-claudine/{cli,composition,sequences}.md`. Republish with `just publish-skills` and verify the examples. Keep the spec and the original gallery as historical snapshots.

- [ ] Verify Claudine
  - Run `just test` and `just lint` in Claudine, then the four updated capture modules through `just test-l2` using their module-prefix filters, detached tmux, and background WezTerm. Rerun the Darkmatter compose/render corpus and a reference-report L1 slice after all integrations. Record the commands, outcomes, and review artifacts in `./implementation-log.md`.
  - Confirm the original scope with focused controls for unrelated CLI and provider errors, `CheckFailed` cause preservation, optional drops, deny grade, stdout versus stderr, and the no-extra-source-read assertion. Compare the before and after gallery's verdicts and provider launches. Leave the feature active and ready for review.
