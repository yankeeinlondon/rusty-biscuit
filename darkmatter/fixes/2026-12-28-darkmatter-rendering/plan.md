---
kind: plan
total-phases: 5
created: 2026-12-28
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - darkmatter/cli/src/args/cli.rs
    - darkmatter/cli/src/args/render/tests.rs
    - darkmatter/cli/src/args/target.rs
    - darkmatter/cli/src/args/wrappers.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/cli/src/render.rs
    - darkmatter/cli/tests/common/level2.rs
    - darkmatter/cli/tests/l1/docs_style_examples.rs
    - darkmatter/cli/tests/l1/help.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/render_page_defaults.rs
    - darkmatter/cli/tests/level2/level2_code_block_styling.rs
    - darkmatter/cli/tests/level2/level2_layout_dimensions.rs
    - darkmatter/cli/tests/level2/level2_render_no_input.rs
    - darkmatter/cli/tests/level2/level2_schema_about.rs
    - darkmatter/lib/src/layout/context.rs
    - darkmatter/lib/src/layout/page/tests.rs
    - darkmatter/lib/src/markdown/code_block.rs
    - darkmatter/lib/src/markdown/highlighting/resolve.rs
    - darkmatter/lib/src/markdown/highlighting/themes.rs
    - darkmatter/lib/src/markdown/output/code_block.rs
    - darkmatter/lib/src/markdown/output/html.rs
    - darkmatter/lib/src/markdown/output/terminal.rs
    - darkmatter/lib/src/markdown/render_tree/code_renderer.rs
    - darkmatter/lib/src/markdown/render_tree/entrypoints.rs
    - darkmatter/lib/src/markdown/yaml_block.rs
    - darkmatter/lib/src/style/presentation.rs
    - darkmatter/lib/src/style/schema/page.rs
    - darkmatter/lib/tests/browser/browser_render.rs
    - darkmatter/lib/tests/l1/html_inversion.rs
    - darkmatter/lib/tests/l1/render_invariants.rs
    - darkmatter/lib/tests/l1/style_effective_lowering.rs
    - darkmatter/lib/tests/level2/level2_render_tree_terminal/support/mod.rs
docs_updated_during_phase_1:
    - darkmatter/README.md
    - darkmatter/docs/cli/index.md
    - darkmatter/lib/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/rendering.md
    - .claude/skills/darkmatter/terminal.md
packages:
    - darkmatter
    - darkmatter-cli
    - biscuit-terminal
    - biscuit-visualized
    - claudine
    - claudine-cli
    - git-wt-cli
    - observed-mqtt-cli
    - tree-hugger-cli
    - renderable
source_files_during_phase_2:
    - biscuit-terminal/lib/src/components/prose/parity.rs
    - biscuit-terminal/lib/src/components/status_block.rs
    - biscuit-terminal/lib/src/components/table/table.rs
    - biscuit-terminal/lib/src/components/two_column.rs
    - biscuit-terminal/lib/src/render_tree/render.rs
    - biscuit-terminal/lib/src/utils/block_constraint.rs
    - biscuit-terminal/lib/src/utils/layout.rs
    - biscuit-terminal/lib/tests/l1/main.rs
    - biscuit-terminal/lib/tests/l1/prose_wrap_containers.rs
    - biscuit-terminal/lib/tests/l1/status_block_parity.rs
    - biscuit-visualized/src/src/tests/component_fallback_tests.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - claudine/lib/src/render/task_stream/tests.rs
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/layout/page/tests.rs
    - darkmatter/lib/src/markdown/output/code_excerpt.rs
    - darkmatter/lib/src/markdown/output/code_excerpt/tests.rs
    - darkmatter/lib/src/markdown/output/mod.rs
    - darkmatter/lib/src/markdown/render_tree/code_renderer.rs
    - darkmatter/lib/tests/l1/diagnostic_entry.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/mermaid_text_line_numbers.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - observed-mqtt/cli/src/output/text.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/symbols/reports.rs
    - worktree/cli/src/commands/list_table.rs
docs_updated_during_phase_2:
    - biscuit-terminal/docs/components/list.md
    - biscuit-terminal/docs/components/status.md
    - biscuit-terminal/docs/output.md
    - tree-hugger/docs/symbol-reports/terminal-output.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/biscuit-terminal/components.md
    - .claude/skills/biscuit-terminal/render-tree.md
    - .claude/skills/darkmatter/rendering.md
source_files_during_phase_3:
    - biscuit-terminal/lib/src/components/status_block.rs
    - claudine/cli/src/commands/wrap/exec/spawn/semantic.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/common/mod.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/config_yaml_wiring.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/darkmatter_config_gate.rs
    - claudine/cli/tests/l1/doctor.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_dropped_optionals.rs
    - claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_launch_refusals.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/launch_refusal_blocks.rs
    - claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/live_recovered_warnings.rs
    - claudine/cli/tests/l1/loop_refusal_sites.rs
    - claudine/cli/tests/l1/missing_key_sites.rs
    - claudine/cli/tests/l1/required_property_dry_run.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/l1/required_property_sequence.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_live_empty_prompt.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/level2/level2_initialize_generated_transclusion.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_malformed_frontmatter_capture.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/cli/tests/level2/level2_schema_parse_capture.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/lib/src/composition/lifecycle/mod.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/harness/report.rs
    - claudine/lib/src/render/console.rs
    - darkmatter/cli/src/output/report.rs
    - darkmatter/cli/tests/common/mod.rs
    - darkmatter/cli/tests/l1/approval_prompt.rs
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_body_excerpt_context.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_file_predicates.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_grammar_refusals.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_loader_wiring.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_style_acceptance.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/generic.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/presentation/reference.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/markdown/reference/report.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/tests/l1/diagnostic_entry.rs
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/user-events.md
source_files_during_phase_4:
    - claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs
    - darkmatter/cli/src/collection_failure.rs
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/commands/graph.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/src/commands/schema/validate/report.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/common/mod.rs
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/clean_frontmatter.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/diagnostic_locations.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/help.rs
    - darkmatter/cli/tests/l1/lifecycle_schema_fallback.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/required_property_schema_validate.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_validate.rs
    - darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_errors.rs
    - darkmatter/cli/tests/level2/level2_layout_dimensions.rs
    - darkmatter/cli/tests/level2/level2_schema_validate.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/output/command/value.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/tests/l1/captured_excerpts.rs
docs_updated_during_phase_4: []
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/darkmatter/testing.md
source_files_during_phase_5:
    - darkmatter/cli/tests/l1/render_dispatch.rs
    - darkmatter/cli/tests/level2/level2_frontmatter_images.rs
    - darkmatter/cli/tests/level2/level2_ordered_lists.rs
    - darkmatter/lib/src/markdown/output/code_excerpt/tests.rs
    - darkmatter/lib/tests/l1/error_contract_domains.rs
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - renderable/src/wrap_policy.rs
docs_updated_during_phase_5:
    - claudine/docs/topics/argv-normalization.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - darkmatter/README.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/output-and-width.md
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
    - darkmatter/docs/inline/interpolation.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/inline/shell-expansion.md
    - darkmatter/docs/rendering/code-highlighting.md
    - darkmatter/docs/rendering/style.md
    - darkmatter/docs/topics/compose-requests.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/layouts-and-style.md
    - darkmatter/docs/topics/list-documents.md
    - darkmatter/docs/topics/numbers.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - darkmatter/docs/topics/schemas/schema-validation.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
docs_created_during_phase_5:
    - darkmatter/fixes/2026-12-28-darkmatter-rendering/review-samples/README.md
skills_files_updated_during_phase_5:
    - .claude/skills/darkmatter/testing.md
    - .claude/skills/darkmatter/user-events.md
source-code:
    - biscuit-terminal/lib/src/components/prose/parity.rs
    - biscuit-terminal/lib/src/components/status_block.rs
    - biscuit-terminal/lib/src/components/table/table.rs
    - biscuit-terminal/lib/src/components/two_column.rs
    - biscuit-terminal/lib/src/render_tree/render.rs
    - biscuit-terminal/lib/src/utils/block_constraint.rs
    - biscuit-terminal/lib/src/utils/layout.rs
    - biscuit-terminal/lib/tests/l1/main.rs
    - biscuit-terminal/lib/tests/l1/prose_wrap_containers.rs
    - biscuit-terminal/lib/tests/l1/status_block_parity.rs
    - biscuit-visualized/src/src/tests/component_fallback_tests.rs
    - claudine/cli/src/commands/wrap/exec/spawn/semantic.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/common/mod.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/config_yaml_wiring.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/darkmatter_config_gate.rs
    - claudine/cli/tests/l1/doctor.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_dropped_optionals.rs
    - claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_launch_refusals.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/launch_refusal_blocks.rs
    - claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/live_recovered_warnings.rs
    - claudine/cli/tests/l1/loop_refusal_sites.rs
    - claudine/cli/tests/l1/missing_key_sites.rs
    - claudine/cli/tests/l1/required_property_dry_run.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/l1/required_property_sequence.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_live_empty_prompt.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - claudine/cli/tests/level2/level2_initialize_generated_transclusion.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_malformed_frontmatter_capture.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/cli/tests/level2/level2_schema_parse_capture.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/lib/src/composition/lifecycle/mod.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs
    - claudine/lib/src/harness/report.rs
    - claudine/lib/src/render/console.rs
    - claudine/lib/src/render/task_stream/tests.rs
    - darkmatter/cli/src/args/cli.rs
    - darkmatter/cli/src/args/render/tests.rs
    - darkmatter/cli/src/args/target.rs
    - darkmatter/cli/src/args/wrappers.rs
    - darkmatter/cli/src/collection_failure.rs
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/commands/graph.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/src/commands/schema/validate/report.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/cli/src/output/report.rs
    - darkmatter/cli/src/render.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/common/level2.rs
    - darkmatter/cli/tests/common/mod.rs
    - darkmatter/cli/tests/l1/approval_prompt.rs
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/clean_frontmatter.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_body_excerpt_context.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_file_predicates.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_grammar_refusals.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_loader_wiring.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/diagnostic_locations.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/docs_style_examples.rs
    - darkmatter/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/help.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/lifecycle_schema_fallback.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_dispatch.rs
    - darkmatter/cli/tests/l1/render_page_defaults.rs
    - darkmatter/cli/tests/l1/render_style_acceptance.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/required_property_schema_validate.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/schema_validate.rs
    - darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_code_block_styling.rs
    - darkmatter/cli/tests/level2/level2_errors.rs
    - darkmatter/cli/tests/level2/level2_frontmatter_images.rs
    - darkmatter/cli/tests/level2/level2_layout_dimensions.rs
    - darkmatter/cli/tests/level2/level2_ordered_lists.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/cli/tests/level2/level2_render_no_input.rs
    - darkmatter/cli/tests/level2/level2_schema_about.rs
    - darkmatter/cli/tests/level2/level2_schema_validate.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/generic.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/presentation/reference.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/layout/context.rs
    - darkmatter/lib/src/layout/page/tests.rs
    - darkmatter/lib/src/markdown/code_block.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/highlighting/resolve.rs
    - darkmatter/lib/src/markdown/highlighting/themes.rs
    - darkmatter/lib/src/markdown/output/code_block.rs
    - darkmatter/lib/src/markdown/output/code_excerpt.rs
    - darkmatter/lib/src/markdown/output/code_excerpt/tests.rs
    - darkmatter/lib/src/markdown/output/command/value.rs
    - darkmatter/lib/src/markdown/output/html.rs
    - darkmatter/lib/src/markdown/output/mod.rs
    - darkmatter/lib/src/markdown/output/terminal.rs
    - darkmatter/lib/src/markdown/reference/report.rs
    - darkmatter/lib/src/markdown/render_tree/code_renderer.rs
    - darkmatter/lib/src/markdown/render_tree/entrypoints.rs
    - darkmatter/lib/src/markdown/yaml_block.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/style/presentation.rs
    - darkmatter/lib/src/style/schema/page.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/tests/browser/browser_render.rs
    - darkmatter/lib/tests/l1/captured_excerpts.rs
    - darkmatter/lib/tests/l1/diagnostic_entry.rs
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/error_contract_domains.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/html_inversion.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - darkmatter/lib/tests/l1/mermaid_text_line_numbers.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/render_invariants.rs
    - darkmatter/lib/tests/l1/style_effective_lowering.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/level2/level2_render_tree_terminal/support/mod.rs
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - observed-mqtt/cli/src/output/text.rs
    - renderable/src/wrap_policy.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/symbols/reports.rs
    - worktree/cli/src/commands/list_table.rs
documentation:
    - .claude/skills/biscuit-terminal/components.md
    - .claude/skills/biscuit-terminal/render-tree.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/rendering.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/darkmatter/terminal.md
    - .claude/skills/darkmatter/testing.md
    - .claude/skills/darkmatter/user-events.md
    - biscuit-terminal/docs/components/list.md
    - biscuit-terminal/docs/components/status.md
    - biscuit-terminal/docs/output.md
    - claudine/docs/topics/argv-normalization.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - darkmatter/README.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/output-and-width.md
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
    - darkmatter/docs/inline/interpolation.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/inline/shell-expansion.md
    - darkmatter/docs/rendering/code-highlighting.md
    - darkmatter/docs/rendering/style.md
    - darkmatter/docs/topics/compose-requests.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/layouts-and-style.md
    - darkmatter/docs/topics/list-documents.md
    - darkmatter/docs/topics/numbers.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - darkmatter/docs/topics/schemas/schema-validation.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/fixes/2026-12-28-darkmatter-rendering/review-samples/README.md
    - darkmatter/lib/README.md
    - tree-hugger/docs/symbol-reports/terminal-output.md
completed-phase: 5
implemented: true
---

# Darkmatter Rendering Implementation Plan

## Summary and Definition of Done

Implement all six fixes in [the specification](./spec.md). Code panels follow the surrounding light
or dark mode by default. Styled CLI pages start with two-column horizontal margins and one-row
vertical margins. Fences have balanced shaded padding and one blank line between adjacent blocks.
Prose wraps once at the available content width and retains its indent and styles. Root help points
readers to the render subcommand, and the Darkmatter README can be composed and rendered without
diagnostics.

Error entries in `md` and `claudine` use a bold severity and title, italic code, a file-only
location, and a syntax-highlighted excerpt around the problem. Plain, Markdown, and HTML have usable
projections of the same captured evidence. Data reports, lifecycle handlers, and DMLS retain exact
authored coordinates. Completion requires the regression checks, package tests and lint, README
commands, documentation parity, and caller-skill publication in Phase 5.

Wave numbers are global. Tasks in a wave have disjoint file ownership and can run concurrently.
Finish each wave before starting its dependents. Run Cargo-backed validation serially on the host.
The input robustness matrix does not apply because all changes concern formatting and presentation
of existing results.

## Phase 1 — Document Rendering and Help

### Necessary Rules

1. **Use the existing excerpt architecture without another spike.** The
   [completed spike](./spike-error-excerpt-pipeline.md) proves one `NodeKind::Code` projection
   through the existing hooks. Its width readings also show the overflowing 80-column token. Spec
   Item 6d settles that result in favor of a strictly bounded excerpt with slash/hash breaks and a
   hard-break fallback. Schedule no timing, wider measurement, or repeated feasibility run. Leave
   `renderable` and the dependency manifests untouched.
2. **Make the code mode default authoritative in the enum.** Move the default marker to `Same` in
   `markdown/highlighting/themes.rs::CodeBlockMode`. Use `unwrap_or_default()` in
   `style/presentation.rs::PresentationDefaults::resolve` and set the Clap value to `same` in
   `cli/src/args/target.rs::SchemaTarget::About`. `args/wrappers.rs::CodeBlockArg` continues to map
   all four values. Move its default help annotation from `Inverse` to `Same`.
   `DarkmatterPage::new`, `TerminalOptions`, `HtmlOptions`, `TerminalCodeRenderer`, `CodeBlock`, and `YamlBlock` already inherit the enum default. Preserve explicit inverse coverage separately
   from default coverage.
3. **Apply margins at the CLI page constructor using the effective target profile.** In both
   `commands/render.rs` callers, the normal render writer and `document_value` for edits, run
   `biscuit_terminal::output::terminal_target_options(target, &output.options)` before constructing
   the terminal for `cli/src/render.rs::terminal_page`. In `terminal_page`, seed
   `with_margin_x(2).with_margin_y(1)` only for a profile that does not degrade to plain, before
   `apply_presentation`. The same constructor serves explicit plain and terminal requests, and raw
   resolved options can still carry color on explicit plain. The prepared style contains only
   selected fields, so existing style application preserves unspecified sides and applies explicit
   zeros. Keep the existing `resolve_output` / `resolve_width` chain for automatic width.
4. **Select flowing or bounded wrapping at the renderer that owns the width.** In
   `utils/block_constraint.rs`, make `wrap_lines` use intact overlong tokens for prose and add
   crate-private `wrap_lines_bounded` over the same scanner with a no-hyphen hard split.
   `WordWrap::None` and truncation keep their existing contracts. `WrapProse` and `BespokeProse`
   keep their normal break rules. Use bounded wrapping for
   `components/table/table.rs::wrap_cell_content` including spanning rows and
   `components/two_column.rs` including the writer's `render_columns` route through it. Apply the
   bounded policy to marked URL runs too, while keeping them atomic in flowing prose. The current
   scanner recognizes CSI, OSC 8 and URL markers, and the table and column callers share the scanner
   but require strict geometry.
5. **Wrap content before adding container chrome.** In `render_tree/render.rs`, give lists distinct
   first and continuation budgets. The first line gets available width minus visible marker and task
   prefix. Hanging lines use that same content budget, while flush lines use the full width. Keep
   the public `wrap_lines(lines, strategy, width)` signature. Add a crate-private
   `wrap_lines_with_widths(lines, strategy, first_width, continuation_width)` entry point to the
   shared scanner for list text and marked headers. Pass no hanging padding into that entry point
   and prepend indentation only after escape balancing. Trailing groups get available width minus
   `indent_children`. Aligned bodies use their computed field width before applying the alignment
   pad, keeping their marker on its own row. `render_list_item` currently skips wrapping those
   latter groups and `render_list_text` supplies the prefix twice by subtracting it and passing a
   hanging indent. At quote and disclosure boundaries, render child blocks once with their reduced
   budget before adding rails. Preserve plain disclosure's unbordered body and styled disclosure's
   dim/italic appearance. The styled quote currently wraps concatenated blocks and disclosure
   currently wraps the already rendered body through `BlockQuote::from`.
6. **Keep spacing at sibling joins.** `Writer::render_list_item` introduces exactly two newlines
   between visible sibling groups touching a `NodeKind::Code`, including consecutive fences. Other
   groups keep the current separator. Existing document block joins already use two newlines. No
   block owns an exterior blank row, so first and last children add none and page margins still
   frame the document. A code-only item emits its marker before the code as a structural row.
   `render_terminal_code_block` owns ordinary fence padding and keeps one shaded row on each side of
   the content, with its language tab above.
7. **Format root help in one place.** Use `Darkmatter CLI` as the common root description and move
   the existing shortcut note verbatim to the end of `ROOT_HELP_TEMPLATE`, after argument sections.
   Hide `style` via the same root `mut_arg(...hide(true))` as the other render fields and delete
   `RENDER_HEADING`. Leave shared flags, `RenderOptions`, and dispatch intact.
   `commands/render.rs::no_input` already renders `Cli::command().render_help()` for both bare and
   explicit-render TTY invocation, so it needs no alternate template.
8. **Keep the README examples literal through fenced blocks.** Use a YAML fence for the `hosts`
   assignment, a text fence for the shell permission shape, and a Markdown fence for the conditional
   `::file` example. Keep each exact example and use ordinary prose to introduce it. Spec Item 6a
   identifies the three authored expressions and confirms that fences protect them through both
   GitHub and composition. Keep the README's separate example of the numbered, user-requested
   code-block feature.
9. **Apply diagnostic typography and spacer only to the rectangle entry path.** In
   `components/status_block.rs`, add the spike's `with_code_renderer(Rc<dyn CodeRenderer>)`
   builder, clone the handle, and retain `Debug` via a presence-only hook field as
   `TerminalRenderOptions` does. Pass the hook to the terminal fold and the browser fragment fold,
   which the HTML page delegates to. Add `with_inline_code_colors(foreground, background)` for the
   same RGB pairs computed by Darkmatter's `themes::inline_code_colors(ThemePair::default(), mode)`.
   Both Darkmatter entries supply the pair from their terminal mode. The plain profile clears it.
   Enable prose wrapping on marked entries and use terminal-only one-row top padding on their quote.
   Retain legacy icon, custom-border, and prose paths. Production search finds only
   `LogEntry::frame` and `DiagnosticEntry::render` using the rectangle builder.
10. **Build semantic headers and put exterior spacing at delivery boundaries.** `LogEntry::frame`
    emits `Strong(severity + title)`, space, `Emphasis((classification))`, and a normal timestamp
    appended as part of the same wrapping header. Marked `StatusBlock` appends its timestamp as
    inline content without premeasuring or right-padding. `DiagnosticEntry` uses a strong severity
    and italic diagnostic code, keeping its existing message in the body because it has no
    independent title or occurrence time. Preserve Debug's gray rail. Leave leaf entry strings free
    of leading blank rows. Emit one leading newline at standalone delivery and join entries with two
    newlines. Group owners insert two newlines between heading and first entry. This matches the
    boundary ownership in `findings/report.rs::render_human_with_timestamps`,
    `ReferencePresentation::render_terminal`, `md`’s `output/mod.rs` and schema slot grouping, and
    Claudine's `error_walker` and subject renderers. Keep Claudine's delivery claims and stream
    routing. Move existing caller-added blank lines to the shared delivery boundary where they would
    duplicate it.
11. **Project location links at the human boundary.** In `findings/presentation/entry.rs` and
    `reference.rs`, use file-only labels for primary, related, data and trail locations and
    reference rows. Use absolute `Url::from_file_path` or existing `PathDisplay` for terminal links,
    with no query or fragment. Keep portable paths and their existing heading fragments. Keep
    structured section, span, line, column, and pointer fields, and show a data pointer as
    explanatory text beside the file link. Without a file or a proven local destination, retain the
    safe location label, such as `(unnamed input)`. `EntryLocation::node`, `location`,
    `inclusion_context`, `ReferencePresentation::location_node`, and `trail_step_text` build the
    current labels and metadata, so a change to the global hyperlink formatter would be too broad.
12. **Remove coordinates from the remaining human projections at their source.**
    `md schema validate` has both `RecordView::Entries` and portable `Bullets`. Cover both,
    including YAML-load and catalog marks, schema problem and list rows, slot rows, callable
    refusals, prompt warnings, and namespace-category related locations. Use the file heading as the
    location for same-file bullets and the linked file for other-file rows. Build excerpts for
    proven schema positions from the input already held by `validate_one`, `validate_yaml`, and
    `catalog_outcome`, or the preexisting capture carried by slot/refusal records. Keep file-only
    evidence where no source range or line can be proved. Preserve the existing report shape and
    data path through `file_record`, `mark_record`, `list_finding_record`, and
    `category_site_record`. For `notice_text` and `report_run_notices`, route located notices
    through the existing entries, keeping a file-only string fallback for other notices. Remove
    generated positional text at the remaining known producers:
    `cli/src/render_style.rs::origin_suffix` and `lib/src/style/layer.rs::StyleProblem::fmt`,
    `CollectionFailure::status_block`, `findings/report.rs::location_text`, and
    `EmptyBodyCause::phrase`. Keep authored message text, developer tracing, and normal code-block
    line numbering. Keep source ranges in Claudine’s blast-radius feature because its result is a report about
    those ranges.
13. **Use one excerpt projection and trust only captured evidence.** In
    `user_events/source.rs::excerpt`, intersect `CapturedSite::marked` with each logical line as
    UTF-8 byte ranges in `ExcerptLine::highlight`, exclusive at the end. Keep the existing `marked`
    flag and capture ordering. In `findings/presentation/entry.rs`, make
    `PlacedExcerpt::nodes(portable)` emit an optional location and one code node with no fence
    modifiers, `max_width: 120ch`, `WrapProse`, and `EXCERPT_HINT` (`darkmatter.code.excerpt`).
    Reuse it for `DiagnosticEntry` via `CapturedSite::from_excerpt`. A legacy caret highlights one
    character. An end-of-line point gets one space in terminal views, and a capture with no caret
    marks the full known line. Resolve language in this order: JSON/JSON5/JSONL as JSON,
    TOML as TOML, captured properties or spans in a proven Markdown frontmatter region as YAML, YAML
    files as YAML, and then the existing syntax by extension with `text` fallback. `EventAnchor` and
    `CapturedSite::region` provide the evidence, and no renderer reopens a file. Keep the template's
    first-placement link and duplicate-suppression logic.
14. **Highlight original lines once and wrap the display atoms.** Implement the spike's
    `CodeExcerptHint`, `CodeExcerptLineHint`, `ExcerptAtom` and `EXCERPT_MAX_WIDTH` in
    `markdown/output/code_block.rs`. Syntax-highlight complete unwrapped logical lines with one
    syntect state, then map highlighted byte runs and offending ranges to display atoms, expanding
    tabs at four-column source stops and escaping ESC/C0/DEL/C1. Reserve the two-cell marker and
    padding from `min(120, inner width)` before wrapping. Prefer whitespace, then the last fitting
    `/` or `#` inside an oversized token, then a clean no-hyphen hard break. Progress at
    UTF-8/display-character boundaries. At exceptionally narrow widths preserve the cap by omitting
    horizontal padding and then the gutter in that order until one content cell fits. Show an
    indivisible wide character by its printable escape only when it cannot fit any row. Styled rows
    use one shaded row above and below the panel and no language tab. Use dark rose-crimson
    `#8E244D` and light soft rose `#F9C6D3`, with bold plus underline. Keep a syntax foreground at
    contrast ≥ 3.5:1 against the span background and otherwise use white on dark and `#1A1A1A` on
    light, accounting for color-depth reduction. Close all span state before each physical boundary.
    Colorless rows have a caret underline under every intersecting wrapped sub-line and no ANSI.
    Markdown uses original fence text, including tabs, with literal escapes for unsafe controls.
    HTML emits `code-block code-block--excerpt`, a language class and semantic
    `mark.excerpt-highlight` containing the corresponding syntax spans. HTML uses escaped text,
    keeps whitespace in the excerpt, and wraps surrounding prose normally.
15. **Give the code hook final authority over prewrapped rows.**
    `TerminalCodeRenderer::render_terminal_code` dispatches the excerpt hint before its no-color
    fallback. `render_browser_code` handles the same hint and `resolve_browser_surface` forwards its
    own code-block mode in the no-HTML-options branch. Support the plain projection in the hook.
    `Writer::render_code_node` skips its ordinary cut for nodes with explicit non-`None` wrapping,
    and styled quote handling lets code, table and thematic-break renderers own their rows. Keep
    ordinary fences on their existing cut path. Use portable `StatusBlock` and browser hooks for
    diagnostic Markdown and HTML and leave standalone CLI stderr delivery independent of the stdout
    output format.
16. **Keep authored data literal in error prose.** Preserve `LogEntry`’s prepared
    `PlanBlock::Prose` nodes and native Markdown links. In the legacy entry, style already
    code and explicit Markdown links in the diagnostic message with CommonMark offset events
    (`pulldown_cmark::Parser::into_offset_iter`, as used in `markdown/render_tree/fold.rs`).
    Emit only `InlineCode` and admitted `Link` nodes and copy intervening ranges as escaped text.
    Keep evidence rows, authored values inserted by templates, and fallback event messages literal.
    Reuse the ordinary link admission and control escaping. A bare link
    follows the resolved profile's OSC 8 capability. This follows `LogEntry::new` and
    `DiagnosticEntry::body_for_target`, which currently take different paths and must retain their
    trust boundaries.

### Wave 1

- [x] **Page Defaults**
  - Implement Rules 2 and 3 across the listed library and CLI entry points. Leave the code
    renderer's excerpt work to Wave 2, and the root help and README to the other task in this wave.
  - Cover dark/light same-mode defaults and all explicit choices, margin precedence including
    partial and zero overrides, bare and explicit render parity, zero defaults for
    plain/piped/HTML/library, and TTY and piped `--width auto` with and without `OUTPUT_COLUMNS`.
    Add browser assertions to the existing Darkmatter browser render suite.
- [x] **Root Help**
  - Implement Rules 7 and 8. Defer the schema-validation README example to Phase 5 so it can use
    actual output.
  - Update `args/render/tests.rs`, `cli/tests/l1/help.rs`, and
    `cli/tests/level2/level2_render_no_input.rs` to verify flags hidden on all root help forms,
    footer order, and unchanged explicit render help. Prove a bare invocation still applies a real
    `--style` file.

## Phase 2 — Shared Rendering and Excerpt Engine

### Wave 2

- [x] **Container Wrapping**
  - Implement Rules 4–6 and the writer changes in Rule 15. Keep width accounting and wrapping in
    `Writer` and the existing wrap utility. Use `sanitize_wrapped_lines` before prefixes so
    continuation rows begin unstyled through nested list indent, quote rail, and page margin. Keep
    internal spaces of inline-code spans available as break points.
  - Verify ordinary and aligned lists, wide prefixes, code-first and code-last items, adjacent
    fences, top-level fences, nested quotes, disclosures, tables, and `TwoColumn`. Assert exact
    cell widths and escape closure/reopening with ANSI/OSC 8, including hyperlinks crossing wrap
    boundaries and marked long URLs in fixed cells.
- [x] **Status Frame**
  - Implement Rule 9 and the marked timestamp behavior in Rule 10. Give the header its normal
    terminal word wrap and semantic portable typography, append the timestamp outside the emphasis
    nodes, and keep the terminal marker-to-body join tight.
  - Verify the terminal and plain empty rail, Markdown/HTML without empty spacer nodes, and legacy
    custom-border and `⤫` behavior in `status_block.rs` and `status_block_parity.rs`.
- [x] **Excerpt Renderer**
  - Implement Rule 14 and the Darkmatter code-renderer dispatch in Rule 15. Keep excerpt hint data
    and raw node value consistent with Rule 13 and use existing theme and syntax-set loading.
  - Exercise the hook with explicit terminal contexts and a browser fragment at widths 54, 80, and
    140, plus an unlimited context. Cover multiline grammar state, span boundaries cutting across
    tokens and wrapped rows, a marked blank row and end point, unsafe controls, Unicode and tabs,
    dark/light contrast, and markup nesting. Include the old README line 12 token as a regression
    input.

## Phase 3 — Diagnostic Entries and Reference Reports

### Wave 3

- [x] **Entry Projection**
  - Own `user_events/{source,presentation}.rs` and `findings/presentation/entry.rs`. Implement
    Rules 10, 11, 13 and 16 on both entry types. Give `DiagnosticEntry` an additive
    `markdown(&self) -> String` method and a `BrowserRenderable` implementation through the same
    shared frame, keeping constructor and terminal signatures. Set `LogEntry` layout to
    `WrapProse(Some(8), None)`.
  - Add regressions in `lib/tests/l1/user_event_presentation.rs` and `diagnostic_excerpts.rs` for
    real captured sites and legacy captures, four classified severities, timestamps, wrapped header
    styling, file-only links, portable heading anchors, no duplicate labels, paragraph links and
    code pills, and preservation of literal data. Assert the direct portable fragment contains a
    structural code block and the plain entry retains its aligned carets.
- [x] **Report Layout**
  - Own `findings/presentation/{reference,generic}.rs`, `findings/{report,mod}.rs`,
    `markdown/reference/report.rs`, and Claudine delivery callers. Apply Rules 10–12 to grouped/reference reports and Claudine's
    `output/error_walker.rs`, including standalone, grouped preflight through
    `commands/document_check/{mod,outcome}.rs`, and status-heading/sequence routes. Cover native
    events through `output/{mod,error_report}.rs`. Keep existing classification, delivery
    deduplication, and placement.
  - Feed the existing portable trees from `FindingPresentation` and `ValidationReportView` to
    `render_browser_document_html` with `TerminalCodeRenderer` in their `CommandOutput::render_html`
    overrides. Those adapters currently provide portable trees but lack the hook used by the leaf
    status blocks. Preserve the existing Markdown fold.
  - Test file-only reference rows and inclusion trails in both link modes. Verify no coordinate keys
    in rendered URIs and that portable anchors survive. Update Claudine output assertions and
    snapshots for one blank row at the start and between entries, excerpts and structured
    authored-site retention. Keep the shared entry tests with Entry Projection.

## Phase 4 — CLI Diagnostic Integration

- [x] **CLI Locations**
  - Apply Rules 10–12 in `darkmatter/cli`. In `output/mod.rs` keep the entry join at two newlines
    and place the standalone leading blank line at `emit_document_entries`. In
    `commands/schema/validate.rs` use the now-available `DiagnosticEntry` portable and terminal
    projections for captured excerpts under the existing validation rows, preserving the file
    headings, messages, and grants. Build portable file-heading and related-file links explicitly
    with the existing path and URL helpers. Use the canonical Markdown/HTML excerpt projection to
    supply `CommandValue::with_markdown` and `with_html` for validation, since rendering a terminal
    report through `prose_document` discards link and excerpt hooks. Keep schema outcomes, status
    codes, and machine records intact. Use the same browser fold and hook for the portable
    `commands/graph.rs` output, which embeds the reference tree beside the graph.
  - For ordinary schema problems, carry display-only capture alongside the existing positions before
    the authored buffer is dropped. Use the proven span where available and the authored line with a
    point column for position-only producers. For missing or unavailable source, retain the file
    heading/location and the existing explanation. Remove the old coordinate suffixes from the human messages.
- [x] **CLI Regression Coverage**
  - Exercise failing `md compose`, `md render` and `md schema validate` through their own entry
    points, including legacy, classified, related and external-file locations. Assert styled OSC 8
    uses a bare file URI, and assert file-only output and aligned carets in explicit plain,
    NO_COLOR, and piped modes. Exercise portable reference and validation report projections and the
    structured error envelopes for JSON/YAML/TOML. Use existing DMLS and Claudine authored-site test
    seams to assert the original line and column values, including a non-ASCII source case.
  - Update `darkmatter/cli/tests/level2/level2_errors.rs` for the new links and excerpt appearance.
    Run PTY cases through the Test Toolkit without raising a terminal window.

## Phase 5 — Documentation and Verification

### Wave 4

- [x] **Canonical Documentation**
  - Update `darkmatter/docs/rendering/{code-highlighting,style}.md`,
    `docs/topics/layouts-and-style.md`, `docs/cli/{index,render,schema,output-and-width}.md`,
    `docs/errors/{README,message-standard,user-events}.md`, and the schema-validation location
    explanation in `docs/topics/schemas/definition.md`. Explain the default and explicit code
    modes, CLI margins and precedence, breaks in text versus fixed cells and diagnostics, root
    versus render help, file links, excerpts, and structured positions. Refresh the index help block
    verbatim from the built binary.
  - Update the schema example and its lead-in in the Darkmatter README using the actual new human
    report. Update `docs/use-skills/use-darkmatter/{authoring,cli}.md`, keeping structured and
    editor guidance accurate, and refresh the stale inverse/default and positioned-notice statements
    in the Darkmatter repo skill. Keep docs standalone and use the spec as a historical record.
- [x] **Cross Target Samples**
  - Prepare review samples from a failing fixture independent of the repaired README. Capture
    dark/light at 80 columns, plain at 54 and 140, and portable Markdown/HTML, plus a list
    containing adjacent fences. Put samples in `review-samples/` beside this plan. Record any
    departures and their concrete effects in `implementation-log.md` beside this plan. Produce the
    samples during implementation and continue to final verification.

### Completion Check

- [x] **Final Verification**
  - After Wave 4, run `just test` and `just lint` in `biscuit-terminal`, `darkmatter`, and
    `claudine`. Run Darkmatter's targeted
    PTY suite with `just test-l2` and confirm the `level2_render_no_input` and `level2_errors` cases
    executed. Use detached tmux on Linux and the existing Test Toolkit byte assertions for raw
    OSC 8, which tmux screen captures omit. Run `BISCUIT_BROWSER_REQUIRED=1 just test-browser` headlessly. Keep all test windows
    unfocused, correct and rerun failures, and check intentional snapshots against the acceptance
    criteria.
  - Use the built worktree `md` for `md compose darkmatter/README.md --deny all` at the root and
    `md compose README.md | md` in `darkmatter/` with pipeline failure propagation. Verify both exit
    successfully, emit no warnings or errors, and preserve the three literal examples. Run doc
    parity, including `index_doc_help_sample_matches_generated_help`, and `just publish-skills` in
    `darkmatter/` with the built binary on PATH.
  - Record commands, results, and the sample locations for review after the final phase. Run
    `git diff --check` and inspect the new files and snapshots for unintended churn. Complete every
    task before handing the implementation over for review.