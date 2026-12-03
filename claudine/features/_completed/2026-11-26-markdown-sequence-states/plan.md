---
kind: plan
area: claudine
total-phases: 5
created: 2026-11-30
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1: []
docs_updated_during_phase_1:
- claudine/features/2026-11-26-markdown-sequence-states/plan.md
docs_created_during_phase_1:
- claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
- claudine/features/2026-11-26-markdown-sequence-states/baseline/capture.sh
- claudine/features/2026-11-26-markdown-sequence-states/baseline/before/
skills_files_updated_during_phase_1: []
packages:
- claudine
- claudine-cli
- darkmatter
- darkmatter-cli
- darkmatter-lsp
source_files_during_phase_2:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/rows.yaml
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/rows.yaml
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/review.md
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/review.md
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/review.md
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/review.md
- claudine/cli/tests/fixtures/check/codes/sequence_undefined/control/prompt.md
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/registration/published.rs
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/expr.rs
- claudine/lib/src/composition/sequence/formal.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/shape.rs
- claudine/lib/src/composition/sequence/removed.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/states.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/diagnostics/mod.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/claudine_schemas_embedded.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/registration_formats.rs
- claudine/lib/tests/l1/registration_inventory.rs
- claudine/lib/tests/l1/sequence_list_parity.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/registration/markdown-sequence-state.yaml
- claudine/registration/sequence-document.yaml
- claudine/registration/sequence.yaml
- darkmatter/cli/src/output/mod.rs
- darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/config/registration.rs
- darkmatter/lib/src/config/registration/bundle.rs
- darkmatter/lib/src/config/registration/manifest.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/lists/render.rs
- darkmatter/lib/tests/l1/diagnostic_projection.rs
- darkmatter/lib/tests/l1/report_diagnostics.rs
- darkmatter/lib/tests/l1/shared_diagnostics.rs
- darkmatter/schemas/darkmatter-host.yaml
docs_updated_during_phase_2:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/topics/flow-control/lifecycle.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/schemas.md
- claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
- claudine/features/2026-11-26-markdown-sequence-states/plan.md
- darkmatter/docs/topics/host-registration.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/claudine/SKILL.md
source_files_during_phase_3:
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/site.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/composition/sequence/formal.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/states.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/observed.rs
- darkmatter/dmls/src/diagnostics/yaml_document.rs
- darkmatter/dmls/src/overlay/error_codes.rs
- darkmatter/dmls/src/overlay/event_views.rs
- darkmatter/dmls/src/overlay/hosts.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/overlay/sequence_states.rs
- darkmatter/dmls/src/overlay/yaml_contract.rs
- darkmatter/dmls/src/overlay/yaml_document.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/frontmatter.rs
- darkmatter/dmls/src/router.rs
- darkmatter/dmls/src/slot_jobs.rs
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/lists/reference.rs
- darkmatter/lib/src/markdown/schemas/slots/observe.rs
- darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
- darkmatter/lib/tests/l1/list_yaml_validation.rs
docs_updated_during_phase_3:
- claudine/docs/topics/flow-control/sequences.md
- claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
- claudine/features/2026-11-26-markdown-sequence-states/plan.md
- darkmatter/docs/topics/host-registration.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
source_files_during_phase_4:
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.trace
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.trace
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.trace
- claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.yaml
- claudine/cli/tests/l1/agent_text_is_data.rs
- claudine/cli/tests/l1/compose_caller_file_provenance.rs
- claudine/cli/tests/l1/compose_initialize_staged_boot.rs
- claudine/cli/tests/l1/ctx_per_run.rs
- claudine/cli/tests/l1/current_pid.rs
- claudine/cli/tests/l1/document_environment_routes.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_collection_deferrals.rs
- claudine/cli/tests/l1/dry_run_discovery_shapes.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/dry_run_duration_flags.rs
- claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_group_scope.rs
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_initialized_files.rs
- claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
- claudine/cli/tests/l1/dry_run_interactive_session.rs
- claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
- claudine/cli/tests/l1/dry_run_later_state.rs
- claudine/cli/tests/l1/dry_run_launch_hints.rs
- claudine/cli/tests/l1/dry_run_launch_identity.rs
- claudine/cli/tests/l1/dry_run_launch_refusals.rs
- claudine/cli/tests/l1/dry_run_launch_values.rs
- claudine/cli/tests/l1/dry_run_loop_caps.rs
- claudine/cli/tests/l1/dry_run_missing_inputs.rs
- claudine/cli/tests/l1/dry_run_network_approval.rs
- claudine/cli/tests/l1/dry_run_occurrence_matrix.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovered_warnings.rs
- claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
- claudine/cli/tests/l1/dry_run_root_independent.rs
- claudine/cli/tests/l1/dry_run_root_probe.rs
- claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
- claudine/cli/tests/l1/dry_run_schema_reference_template.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/dry_run_source_effects.rs
- claudine/cli/tests/l1/dry_run_task_turn_writes.rs
- claudine/cli/tests/l1/dry_run_with_defects.rs
- claudine/cli/tests/l1/group_branch_lifetime.rs
- claudine/cli/tests/l1/guarded_shell_values.rs
- claudine/cli/tests/l1/handoff_owners.rs
- claudine/cli/tests/l1/inline_completion_lifecycle.rs
- claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
- claudine/cli/tests/l1/invalid_trigger_warnings.rs
- claudine/cli/tests/l1/launch_network_slots.rs
- claudine/cli/tests/l1/launch_refusal_blocks.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_approval_order_pty.rs
- claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs
- claudine/cli/tests/l1/lifecycle_edit_action.rs
- claudine/cli/tests/l1/lifecycle_message_drain.rs
- claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
- claudine/cli/tests/l1/lifecycle_mutation_lifetime.rs
- claudine/cli/tests/l1/lifecycle_mutation_root.rs
- claudine/cli/tests/l1/lifecycle_prep.rs
- claudine/cli/tests/l1/lifecycle_refusal_reports.rs
- claudine/cli/tests/l1/lifecycle_traces.rs
- claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
- claudine/cli/tests/l1/loop_break.rs
- claudine/cli/tests/l1/loop_primitives.rs
- claudine/cli/tests/l1/loop_retry_passes.rs
- claudine/cli/tests/l1/loop_startup_source.rs
- claudine/cli/tests/l1/preflight_execution_parity.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_notice.rs
- claudine/cli/tests/l1/provider_tail_ownership.rs
- claudine/cli/tests/l1/section_value_origin.rs
- claudine/cli/tests/l1/sequence_cli.rs
- claudine/cli/tests/l1/sequence_containers.rs
- claudine/cli/tests/l1/sequence_ctrl_c_windows.rs
- claudine/cli/tests/l1/sequence_deep_cancelled.rs
- claudine/cli/tests/l1/sequence_dry_run.rs
- claudine/cli/tests/l1/sequence_dry_run_parity.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_grammar_matrix.rs
- claudine/cli/tests/l1/sequence_groups.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_jit.rs
- claudine/cli/tests/l1/sequence_live_empty_prompt.rs
- claudine/cli/tests/l1/sequence_perf.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_shell_templates.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/setter_after_switch.rs
- claudine/cli/tests/l1/setter_over_task_with.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
- claudine/cli/tests/l1/supplied_launch_origin.rs
- claudine/cli/tests/l1/supplied_value_origin.rs
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/tts_prewarm.rs
- claudine/cli/tests/l1/unknown_member_identity.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/l1/wrap_compose_validation.rs
- claudine/cli/tests/l1/wrap_sequence_composition.rs
- claudine/cli/tests/level2/level2_file_resolution_capture.rs
- claudine/cli/tests/level2/level2_ownership_prompt_capture.rs
- claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs
- claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/formal/tests.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/preflight/tests/scaling.rs
- claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
- claudine/lib/src/composition/sequence/task/container_regressions.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/authoring_documents.rs
- claudine/lib/src/composition/sequence/task/tests/branch_admission.rs
- claudine/lib/src/composition/sequence/task/tests/container_state.rs
- claudine/lib/src/composition/sequence/task/tests/group_freshness.rs
- claudine/lib/src/composition/sequence/task/tests/inline_check.rs
- claudine/lib/src/composition/sequence/task/tests/leg_views.rs
- claudine/lib/src/composition/sequence/task/tests/nested_source.rs
- claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs
- claudine/lib/src/composition/sequence/task/tests/referenced_documents.rs
- claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
- claudine/lib/src/composition/sequence/task/tests/stale_admission.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/tests/fixtures/schema_keys/sequence.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-group.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-seq.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-group.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-seq.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-kinds.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-published-outputs.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-sibling-cancellation.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-teardown-migration.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-tolerant-group.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-loops-looping-prompt-step.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-loops-task-guard.yaml
- claudine/lib/tests/fixtures/sequence-schema/group-execution.yaml
- claudine/lib/tests/fixtures/sequence-schema/group-misspelled-max-parallel.yaml
- claudine/lib/tests/fixtures/sequence-schema/level1-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level1-valid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level2-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level2-valid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level3-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level3-valid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level4-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/root-fail-fast.yaml
- claudine/lib/tests/fixtures/sequence-schema/step-data.yaml
- claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/claudine_schemas_embedded.rs
- claudine/lib/tests/l1/container_schema_recursion.rs
- claudine/lib/tests/l1/registration_inventory.rs
- claudine/lib/tests/l1/schema_key_parity.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/lib/tests/l1/shared_type_validation_baseline.rs
- darkmatter/cli/tests/l1/claudine_schema_bundle.rs
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs
- darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
docs_updated_during_phase_4:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/getting-started/index.md
- claudine/docs/topics/flow-control/lifecycle.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/pre-flight-checks.md
- claudine/features/2026-11-18-ergonomic-sequences/plan.md
- claudine/features/2026-11-18-ergonomic-sequences/spec.md
- claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
- claudine/features/2026-11-26-markdown-sequence-states/plan.md
- darkmatter/docs/research/parsing/_fleet_future.md
docs_created_during_phase_4:
- claudine/docs/examples/sequence-containers.yaml
skills_files_updated_during_phase_4:
- .claude/skills/claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_5:
- claudine/cli/tests/fixtures/sequence-states/forbidden-actions.yaml
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- darkmatter/dmls/src/diagnostics/observed.rs
- darkmatter/dmls/src/router.rs
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
docs_updated_during_phase_5:
- claudine/docs/topics/flow-control/sequences.md
- claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
- claudine/features/2026-11-26-markdown-sequence-states/plan.md
- claudine/features/2026-11-26-markdown-sequence-states/spec.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/claudine/SKILL.md
source-code:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/rows.yaml
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/rows.yaml
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/review.md
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/review.md
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/review.md
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/review.md
- claudine/cli/tests/fixtures/check/codes/sequence_undefined/control/prompt.md
- claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.trace
- claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.trace
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.trace
- claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.yaml
- claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.trace
- claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.yaml
- claudine/cli/tests/fixtures/sequence-states/forbidden-actions.yaml
- claudine/cli/tests/l1/agent_text_is_data.rs
- claudine/cli/tests/l1/compose_caller_file_provenance.rs
- claudine/cli/tests/l1/compose_initialize_staged_boot.rs
- claudine/cli/tests/l1/ctx_per_run.rs
- claudine/cli/tests/l1/current_pid.rs
- claudine/cli/tests/l1/document_environment_routes.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_collection_deferrals.rs
- claudine/cli/tests/l1/dry_run_discovery_shapes.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/dry_run_duration_flags.rs
- claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_group_scope.rs
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_initialized_files.rs
- claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
- claudine/cli/tests/l1/dry_run_interactive_session.rs
- claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
- claudine/cli/tests/l1/dry_run_later_state.rs
- claudine/cli/tests/l1/dry_run_launch_hints.rs
- claudine/cli/tests/l1/dry_run_launch_identity.rs
- claudine/cli/tests/l1/dry_run_launch_refusals.rs
- claudine/cli/tests/l1/dry_run_launch_values.rs
- claudine/cli/tests/l1/dry_run_loop_caps.rs
- claudine/cli/tests/l1/dry_run_missing_inputs.rs
- claudine/cli/tests/l1/dry_run_network_approval.rs
- claudine/cli/tests/l1/dry_run_occurrence_matrix.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovered_warnings.rs
- claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
- claudine/cli/tests/l1/dry_run_root_independent.rs
- claudine/cli/tests/l1/dry_run_root_probe.rs
- claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
- claudine/cli/tests/l1/dry_run_schema_reference_template.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/dry_run_source_effects.rs
- claudine/cli/tests/l1/dry_run_task_turn_writes.rs
- claudine/cli/tests/l1/dry_run_with_defects.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/group_branch_lifetime.rs
- claudine/cli/tests/l1/guarded_shell_values.rs
- claudine/cli/tests/l1/handoff_owners.rs
- claudine/cli/tests/l1/inline_completion_lifecycle.rs
- claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
- claudine/cli/tests/l1/invalid_trigger_warnings.rs
- claudine/cli/tests/l1/launch_network_slots.rs
- claudine/cli/tests/l1/launch_refusal_blocks.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_approval_order_pty.rs
- claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs
- claudine/cli/tests/l1/lifecycle_edit_action.rs
- claudine/cli/tests/l1/lifecycle_message_drain.rs
- claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
- claudine/cli/tests/l1/lifecycle_mutation_lifetime.rs
- claudine/cli/tests/l1/lifecycle_mutation_root.rs
- claudine/cli/tests/l1/lifecycle_prep.rs
- claudine/cli/tests/l1/lifecycle_refusal_reports.rs
- claudine/cli/tests/l1/lifecycle_traces.rs
- claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
- claudine/cli/tests/l1/loop_break.rs
- claudine/cli/tests/l1/loop_primitives.rs
- claudine/cli/tests/l1/loop_retry_passes.rs
- claudine/cli/tests/l1/loop_startup_source.rs
- claudine/cli/tests/l1/preflight_execution_parity.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_notice.rs
- claudine/cli/tests/l1/provider_tail_ownership.rs
- claudine/cli/tests/l1/section_value_origin.rs
- claudine/cli/tests/l1/sequence_cli.rs
- claudine/cli/tests/l1/sequence_containers.rs
- claudine/cli/tests/l1/sequence_ctrl_c_windows.rs
- claudine/cli/tests/l1/sequence_deep_cancelled.rs
- claudine/cli/tests/l1/sequence_dry_run.rs
- claudine/cli/tests/l1/sequence_dry_run_parity.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_grammar_matrix.rs
- claudine/cli/tests/l1/sequence_groups.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_jit.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_live_empty_prompt.rs
- claudine/cli/tests/l1/sequence_perf.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_shell_templates.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/setter_after_switch.rs
- claudine/cli/tests/l1/setter_over_task_with.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
- claudine/cli/tests/l1/supplied_launch_origin.rs
- claudine/cli/tests/l1/supplied_value_origin.rs
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/tts_prewarm.rs
- claudine/cli/tests/l1/unknown_member_identity.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/l1/wrap_compose_validation.rs
- claudine/cli/tests/l1/wrap_sequence_composition.rs
- claudine/cli/tests/level2/level2_file_resolution_capture.rs
- claudine/cli/tests/level2/level2_ownership_prompt_capture.rs
- claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/error/site.rs
- claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/registration/published.rs
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/expr.rs
- claudine/lib/src/composition/sequence/formal.rs
- claudine/lib/src/composition/sequence/formal/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs
- claudine/lib/src/composition/sequence/preflight/shape.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/preflight/tests/scaling.rs
- claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
- claudine/lib/src/composition/sequence/removed.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/states.rs
- claudine/lib/src/composition/sequence/task/container_regressions.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/authoring_documents.rs
- claudine/lib/src/composition/sequence/task/tests/branch_admission.rs
- claudine/lib/src/composition/sequence/task/tests/container_state.rs
- claudine/lib/src/composition/sequence/task/tests/group_freshness.rs
- claudine/lib/src/composition/sequence/task/tests/inline_check.rs
- claudine/lib/src/composition/sequence/task/tests/leg_views.rs
- claudine/lib/src/composition/sequence/task/tests/nested_source.rs
- claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs
- claudine/lib/src/composition/sequence/task/tests/referenced_documents.rs
- claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
- claudine/lib/src/composition/sequence/task/tests/stale_admission.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/diagnostics/mod.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/tests/fixtures/schema_keys/sequence.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-group.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-seq.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-group.yaml
- claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-seq.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-kinds.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-published-outputs.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-sibling-cancellation.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-teardown-migration.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-containers-tolerant-group.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-loops-looping-prompt-step.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.yaml
- claudine/lib/tests/fixtures/sequence-schema/example-loops-task-guard.yaml
- claudine/lib/tests/fixtures/sequence-schema/group-execution.yaml
- claudine/lib/tests/fixtures/sequence-schema/group-misspelled-max-parallel.yaml
- claudine/lib/tests/fixtures/sequence-schema/level1-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level1-valid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level2-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level2-valid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level3-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level3-valid.yaml
- claudine/lib/tests/fixtures/sequence-schema/level4-invalid.yaml
- claudine/lib/tests/fixtures/sequence-schema/root-fail-fast.yaml
- claudine/lib/tests/fixtures/sequence-schema/step-data.yaml
- claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/claudine_schemas_embedded.rs
- claudine/lib/tests/l1/container_schema_recursion.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/registration_formats.rs
- claudine/lib/tests/l1/registration_inventory.rs
- claudine/lib/tests/l1/schema_key_parity.rs
- claudine/lib/tests/l1/sequence_list_parity.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/lib/tests/l1/shared_type_validation_baseline.rs
- claudine/registration/markdown-sequence-state.yaml
- claudine/registration/sequence-document.yaml
- claudine/registration/sequence.yaml
- darkmatter/cli/src/output/mod.rs
- darkmatter/cli/tests/l1/claudine_schema_bundle.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/observed.rs
- darkmatter/dmls/src/diagnostics/yaml_document.rs
- darkmatter/dmls/src/overlay/error_codes.rs
- darkmatter/dmls/src/overlay/event_views.rs
- darkmatter/dmls/src/overlay/hosts.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/overlay/sequence_states.rs
- darkmatter/dmls/src/overlay/yaml_contract.rs
- darkmatter/dmls/src/overlay/yaml_document.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/frontmatter.rs
- darkmatter/dmls/src/router.rs
- darkmatter/dmls/src/slot_jobs.rs
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs
- darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/config/registration.rs
- darkmatter/lib/src/config/registration/bundle.rs
- darkmatter/lib/src/config/registration/manifest.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/lists/reference.rs
- darkmatter/lib/src/markdown/lists/render.rs
- darkmatter/lib/src/markdown/schemas/slots/observe.rs
- darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
- darkmatter/lib/tests/l1/diagnostic_projection.rs
- darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
- darkmatter/lib/tests/l1/list_yaml_validation.rs
- darkmatter/lib/tests/l1/report_diagnostics.rs
- darkmatter/lib/tests/l1/shared_diagnostics.rs
- darkmatter/schemas/darkmatter-host.yaml
documentation:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/examples/sequence-containers.yaml
- claudine/docs/getting-started/index.md
- claudine/docs/topics/flow-control/lifecycle.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/pre-flight-checks.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/sequences.md
- claudine/features/2026-11-18-ergonomic-sequences/plan.md
- claudine/features/2026-11-18-ergonomic-sequences/spec.md
- claudine/features/2026-11-26-markdown-sequence-states/baseline/before/
- claudine/features/2026-11-26-markdown-sequence-states/baseline/capture.sh
- claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
- claudine/features/2026-11-26-markdown-sequence-states/plan.md
- claudine/features/2026-11-26-markdown-sequence-states/spec.md
- darkmatter/docs/research/parsing/_fleet_future.md
- darkmatter/docs/topics/host-registration.md
completed-phase: 5
implemented: true
---

# Markdown sequence states implementation plan

## Summary and Definition of Done

A Markdown sequence runs its document's action for each state row. The row
source can be inline, a whole Darkmatter list, a selection, or a computed
value. YAML sequences continue to dispatch tasks. A Markdown reference to
a whole executable sequence or an unkinded `sequence:` wrapper preserves
the existing fleet behavior.

- Inline and whole-list states produce the same rendered values, order,
  identifiers, provider choices, and outputs with equal effective inputs.
  The shared fields match `load_data`. Both YAML call routes use the same
  child frontmatter and schema isolation rules.
- Live execution, dry run, and DMLS agree on the new codes, structured
  detail, and authored locations for the facts each can observe. Empty
  lists, malformed declarations, blocked lifecycle routing, inherited
  values, and deferred sources have public-entry-point coverage.
- Whole-list dispatch is refused on all supported executable routes.
  Explicit selections keep their existing raw-data interpretation.
  Research and other shipped fleets produce equivalent dry-run plans.
- Executable examples and fixtures use YAML task grammar, the canonical
  docs and caller skill describe the shipped behavior, and regenerated
  schema artifacts pass freshness checks. Record verification and the
  compatibility decisions in `./implementation-log.md`.

## Phase 1 — Shared contracts and baseline

### Necessary Rules

1. **Build on the two prerequisites; implement neither.** This plan starts
   after `2026-11-18-ergonomic-sequences` Phases 1 and 2 (the `isolated`
   constraint, effective isolated keys, host annotations, and filtered
   child inheritance) and the whole `2026-11-26-list-documents` plan (the
   renderer in `darkmatter::markdown::lists`, the built-in YAML kind,
   format 4 host-list registration, `dm.list.*` codes, `load_data`
   rendering, editor observations, the formal-row adapter in Claudine, and
   the `kind: list` trigger exclusions). Use those APIs as landed. Claudine
   owns call-site layering in this feature. The checkout's
   `sequence/document.rs::prepared_owner_values`,
   `task/sequence.rs::referenced_owner_values`, and
   `preflight/mod.rs::Loader::supplied_layers` currently carry invocation
   layers without a per-hop isolation set. Build on the diagnostic machinery
   from `2026-11-22-better-errors-and-dry-run` already present in those
   paths and in `document_check`. Keep the existing findings, source
   snapshots, and supplied-value origins.

2. **Classify source and consumer separately.** Add
   `SequenceSourceRole::{MarkdownStates, ExecutableTasks}` to Claudine's
   `sequence/source.rs` planning boundary and classify whole references
   there before `select_items`. A Markdown owner's whole YAML `kind: list`
   is a formal state list. A whole mapping with `kind: sequence` or with
   absent/null `kind` and an authored `sequence` key takes the legacy
   executable route, including a mapping projected from Markdown
   frontmatter. An explicit offset or operator always uses foreign data,
   even on a list or sequence document. Other references retain the
   existing root-array, line-delimited, and selected-value rules. A
   `kind: list` with an erroneous `sequence:` key still selects the list
   route. Keep original `is_formal_sequence` behavior for other executable
   YAML routes. Evidence comes from `source.rs::is_formal_sequence`,
   `select_items`, `plan_referenced`, `data.rs::SourceFormat`, and the
   specification's compatibility decision.

3. **Check authored action sources before lifecycle entry.** Share a
   non-effectful action-source check across live admission, passive
   checking, and DMLS. A non-null authored `prompt` selects inline
   composition and takes the existing typed validation path. A null
   `prompt` selects compose, as does an absent prompt with a nonblank body
   or non-null `prologue` or `epilogue`. Those declarations still go
   through normal validation and composition. An invalid `sequence` source
   declaration retains its own grammar diagnostic. For a bare whole-file
   reference with no authored action, assume the compatibility exception
   and read nothing early. When the file is read and classified at its
   existing time, a whole `kind: sequence` or unkinded wrapper confirms
   the exception; any other kind runs the check then and reports the
   missing action at the owner through the post-initialize failure route.
   A passive check classifies the file when it can observe it and
   otherwise stays deferred. Inline, explicit selection,
   expression, and shell sources need no lookup to prove the missing
   action. Caller values and setters cannot create an authored source.
   Apply this check even for zero rows. Evidence comes from the spec's
   pre-initialize requirement and exception, `sequence.rs::run_sequence_inner`,
   `wrap/sequence/mod.rs::execute_sequence`, and
   `compose/mod.rs::authored_prompt`, which currently treats null as wrong
   type.

4. **Use the current action catalog.** Check every present key against
   `reserved::EXECUTABLE_KEYS` before value validation, including nulls and
   multiple action keys on one object. Check template keys before template
   values or schema preparation. Emit one finding per authored offending
   key, in authored row and key order where available. A template finding
   names the declaration once with no row. Continue to report independent
   structural, task-option, reserved-root, and retired-key defects through
   their existing typed checks. Treat `name` as state, along with other
   permitted data fields. Only Markdown-state rows use this restriction.
   The current `ExecutableField` and `registration/sequence.yaml` have six
   actions. The ergonomic change adds `compose` and `inline-compose` to
   the same catalog when dispatch ships. Keep `sections` on its existing
   validation-only route because `registration/inline-composition.yaml`
   explicitly says section execution is unbuilt. This plan adds neither
   operation nor section orchestration.

5. **Check states before the shared renderer.** The list-documents plan
   already routes inline states, whole lists, and authored executable YAML
   lists through one Darkmatter render and attaches run state afterward.
   Run this feature's Markdown-state key checks on authored rows and
   templates before that render, and on foreign, selected, and expression
   rows after projection and before task creation. Foreign rows retain the
   existing scalar coercion and missing-name ordinal, including the current
   null-item and null-name errors. Never send rendered generated fields
   through the authored-key refusal.

6. **Shell sources stay text.** A `$( … )` source produces string rows
   through the existing text-list splitter, so it cannot carry action keys
   and needs no new check or decoder. Add no structured shell output.
   Evidence: `resolve_shell_source` and `biscuit_file::classify_list`
   produce strings only, and the specification adds no shell-output format.

7. **Use one child document and one caller-value fold.** For YAML
   `prompt: ./child.md` and `sequence: ./child.md`, classify a whole
   Markdown target with a sequence as a nested sequence and produce the
   existing `PreflightAction::Sequence`. Add
   `markdown_action: Option<CompositionMode>` to `PreflightSequence`.
   Store the authored compose or inline-prompt mode there and reuse the
   captured child document from `NestedSources`. An ordinary Markdown
   prompt remains a leaf. A Markdown owner's row-source reference
   is still data or the legacy
   whole wrapper, independent of the YAML call classification. Use
   `sequence/caller_values.rs` to build origin-carrying
   `CallerInputLayers` for both routes. Start from the child's authored
   frontmatter. Filter inherited parent values and inherited defaults at
   the call edge using caller, callee, and baseline `isolated` metadata.
   Apply explicit call inputs where existing YAML grammar admits them
   (`prompt.with`) and keep existing invocation setter semantics. An
   explicit input can supply an isolated property, while the implicit
   propagation of the same value is refused. Preserve path contexts and
   use `prepare_sequence_document_values` before the child's
   `initialize`. Render state rows after its writes. Both inline and
   whole list forms receive the same prepared owner values and the same
   caller-input records. A `kind: list` contributes declarations and a
   source context, while an executable referenced YAML owner keeps its
   document preparation. Evidence comes from `Loader::load_prompt`, which
   currently refuses any sequence, `Loader::load_sequence_with`, which
   does not register the referenced Markdown body as a runnable row action,
   `task/sequence.rs::run_sequence_attempts`, and the ergonomic plan's
   Rules 10 and 11. Use that plan's scoped fallbacks only where available
   in the existing grammar and keep its held dispatch features out of this
   change.

8. **Reject list dispatch at the resolved target.** Return
   `CompositionError::ListNotRunnable` for whole-list targets before
   operation, task-shape, or kind-mismatch checks. Cover the public
   `resolve_sequence_plan_with` entry, `reject_non_sequence_kind`,
   CLI `resolve_sequence_source` and `run_sequence_inner`,
   `Loader::{load_prompt,load_sequence_with,load_external_task,load_group}`,
   and their `preflight/inputs.rs` discovery cousins. For `group:`
   catalog syntax, classify the resolved file before looking for an
   entry. For `sequence:` with explicit selectors, let selection and
   existing executable rules apply. Use the parsed target at every site,
   including references produced by supported templating. A group leg's
   direct reference shares the same dispatch. Add future explicit actions
   to this boundary in the ergonomic work. Evidence comes from
   `preflight/mod.rs::expect_kind`, `select_catalog_group`, and the
   caller graph above. Use an unkinded YAML root for the root-reference
   control because `formal-sequence-file.yaml` declares its own
   `sequence` as inline rows. Preserve the distinction between that
   shipped authoring schema and the runner's root reference handling.

9. **Publish a single diagnostic contract.** Add
   `MarkdownRowAction`, `MarkdownSequenceWithoutAction`, and
   `ListNotRunnable` to `CompositionError`, its site accessors, and
   diagnostic/render projections. Register author-correctable error codes
   with `dry_run_report: true` in
   `claudine/lib/src/diagnostics/registry.rs`. Row detail includes
   `document`, `source`, `property`, optional one-based numeric `row`,
   and optional string `name`. No-action detail includes `document` and
   `property: sequence`. List-dispatch detail includes `source` and the
   referring `document` and dispatch `property` where authored. Follow
   the existing registry convention for null-valued unavailable fields.
   Keep primary spans on the authored key, template key, or root
   `sequence` declaration. Relate the owner's reference for external
   sources. On an explicit selection, map row keys through the original
   offset and file pointer. A `::map` projection that creates the
   forbidden key blames its authored suffix at the owner and relates
   the source row. A computed row without a source span points to the
   expression or shell reference. Whole-list dispatch points at the
   target kind and relates the calling key. Existing
   `CompositionError::locate_sequence`, `SequenceSite`,
   `document_check/{mod,positions,tasks}.rs`, and the registry's
   `dry_run_check::codes` guard define the integration points.
   For a blocking set with multiple findings, expose the first in source
   order as the lifecycle error and retain the full ordered set in the
   existing preflight findings report.
   Preserve Darkmatter's `dm.list.*` identity and source detail across
   translation.

10. **Extend the verified host bundle for DMLS.** Keep DMLS independent of
    Claudine, as enforced by
    `dmls/tests/l1/claudine_schema_discovery.rs::dmls_has_no_claudine_dependency`.
    Ship one Markdown-state descriptor beside the prerequisite's YAML
    list-kind metadata in the version-4 manifest. Generate its forbidden
    keys and typed error descriptors from the Claudine catalogs, with
    `name` excluded from the task-options refusal. Version 3 remains
    readable without these facts. Put the pure authored-row checks and
    suffix/projection primitives needed by both consumers in Darkmatter's
    list module, parameterized by registered keys. Keep source routing,
    runtime lookup, and task planning in Claudine. The editor runs its
    check over buffer/observed values only, reusing the list dependency's
    observation worker, read gates, revision checks, and budgets. For
    an operator requiring evaluation, use only a projected row already
    proved by the passive input and evaluation context. A source that
    requires runtime evaluation stays deferred, as do missing, denied,
    stale, or execution-generated source observations. Use the registered
    typed error facts for `err.code` completion and literal validation
    and `err.detail` member
    completion and validation in the discriminated failure branch. Give
    un-narrowed detail the optional union of visible registered fields.
    The current `HostView` selects profiles and global catalogs but
    carries no per-code detail descriptors.

11. **Keep approval and lifecycle boundaries.** An authored root refusal
    emits no events. A flaw first known after `initialize` enters the
    existing blocked/failure/finalize route, with no `start`, row action,
    or row approval. An approved shell source can run to produce rows.
    Passive checking cannot run it or simulate events. For called
    Markdown, make available structural refusals visible during parent
    preflight and resolve execution-dependent rows before the child's
    `start`. Register a child's authored shell source with the existing
    sequence approval before entering it and invoke only the approved
    source runner after its `initialize`. Preserve the closed-approval
    checks for nested rereads. A retry or loop uses the first successful
    state plan and its stable identifiers and template values. Keep
    ordinary lifecycle, provider discovery, and inline write-back checks.
    Evidence comes from `wrap/sequence/{mod,phase1c}.rs`,
    `TaskExecution::{run_sequence_attempts,verify_nested_graph}`, and
    the `PassiveSession` created/changed-reference deferrals.

12. **Preserve the shipped fleet corpus and the downstream hold.** Keep
    all research fleets, both task rosters, the six named state rosters,
    `biscuit-tui/components.yaml`, the style-guide and terminal fleet
    drivers, and `research_sequence_artifacts.rs` byte-for-byte as the
    list-documents implementation leaves them.
    `shipped_fleet_graphs_resolve_per_row_prompt_lifecycles` proves the
    templates in the action rosters resolve to executable research
    prompts. `biscuit-tui/components.yaml` is an unkinded wrapper.
    `darkmatter/docs/research/parsing/_fleet_future.md` already labels its
    type and directive as future syntax. Add a prominent non-runnable
    draft label to remove any ambiguity and preserve the sketch. In the
    downstream ergonomic spec and held plan, apply only the three
    corrections the specification lists and leave everything else,
    including that plan's research-fleet migration, unchanged. List those
    edits in the implementation log for the author's review. Preserve that
    plan's hold before its Phase 4.
    All phases of this plan run through verification.

13. **Use the repository baseline as the compatibility oracle.** Capture
    fleet dry-run plans before modifying behavior and compare them after
    integration. This is a regression baseline. Schedule no spike or
    performance measurement because the specification has no performance
    threshold. Build from the checkout and use the directly inspected
    source for the caller trace. The GitNexus index is stale.

### Wave 1

- [x] **Capture Fleet Plans**
  - Build the pre-change Claudine CLI and stubs in the session worktree
    with `cargo build --locked -p claudine-cli --features test-fixtures --bins`.
    In a hermetic fixture with the existing provider stubs, run
    `claudine sequence <fleet> --dry-run --json` for the full fleet case
    list in `research_sequence_artifacts.rs` plus
    `biscuit-tui/docs/style-guide/_style-guide.md`,
    `biscuit-terminal/docs/research/{multiplexing,terminals}/_fleet.md`,
    `darkmatter/docs/research/parsing/overview.md`, and
    `biscuit-tui/docs/components/_build.md`. The parsing directory's
    `_fleet.md` is empty. Use the declared
    `initialize.set.research_prompt` value as an explicit
    `research_prompt=<value>` setter for each fleet that sets it.
  - Save the input revisions, command lines, status, ordered task tree,
    provider selection, prompt-source paths, outputs and findings, as
    exposed by the report. Normalize only machine-local absolute roots
    and invocation-generated IDs. Keep these before/after records in the
    implementation log or its temporary evidence referenced by the log.

- [x] **Map Fixture Coverage**
  - Record the fixture-to-test mapping for the named corpus and L1
    modules in Phase 4 in the implementation log. Use the existing
    positive and negative assertions as the migration oracle. Write the
    expected task outcome or diagnostic beside each mapped fixture so
    the post-migration suite can prove the same behavior.

## Phase 2 — Claudine planning and execution

### Wave 2

- [x] **Register Sequence Errors**
  - Implement Rule 9 in the Claudine diagnostic catalog, error types,
    renderers, lifecycle error projection, and passive findings bridge.
    Give the three passive codes their registered plain and JSON
    dry-run fixture pairs. Update the fixed catalog-count assertions and
    diagnostic reference through the existing generation path.
  - Publish the typed shapes as verified version-4 registration metadata.
    Keep row-key and reference provenance available to both the live
    terminal representation and DMLS related information.

- [x] **Define State Schema**
  - Add `claudine/registration/markdown-sequence-state.yaml` with the
    open Markdown state-row mapping, string shorthand and a source type
    with the same reference/computed string arm as `sequence.yaml`.
    Wire that type into `sequence-document.yaml`. Keep
    `formal-sequence-file.yaml`, standalone task files and group leg
    schemas on the executable grammar. Use host key metadata to report
    reserved keys with their specific diagnostics even on null values.
  - Keep `composition.yaml` responsible for the root prompt and lifecycle
    fields (the `kind: list` trigger exclusions already landed with the
    list-documents plan). Keep authored state-field completion and YAML task completion
    separate by schema. Keep the declaration placement rules for
    `template` and `$state`.

### Route integration

- [x] **Resolve State Sources**
  - Implement Rules 2–5 and 9 in
    `sequence/{mod,source,data,formal,normalize,declarations,document}.rs`.
    Pass the mode from the public resolver, root live preparation,
    `check.rs::root_plan`, `inputs.rs::walk_referenced`, and
    `Loader::load_sequence_with`. Share source classification and
    validation, retaining passive recovery of valid siblings and source
    byte ranges. Track original ordinals even across recovered rows.
  - Replace the CLI's inline task-grammar loop in
    `commands/sequence.rs::run_sequence_inner` with shared authored
    admission. Pass the accepted envelope through `RootSequence` into
    `phase1c.rs::prepare_root_plan`. Keep format detection from the
    original path/YAML parse because the CLI represents YAML as Markdown
    with frontmatter and no body. Adjust the sequence-specific clauses in
    `compose/mod.rs::authored_prompt` and document-check launch routing to
    use the authored null and prompt rules. Keep empty-render failures on
    the ordinary composed-body path.
  - Reuse request-owned parsed bytes and declaration preparation across
    owner discovery and rendering. Classify a whole-file source once, when
    it is first read at the existing live preflight boundary (after any
    `initialize` that creates or changes it), and use that same revision
    for row planning. A non-exception kind with no authored action fails
    there through the post-initialize failure route (Rule 3). File or expression inputs
    supplied by initialization are available to the row source at
    preflight. Supply the captured effective owner context, including
    setters and writes, to Markdown `expression_source_items` and
    operator lookups. Honor the passive created/changed data deferrals.

- [x] **Wire Called Sequences**
  - Implement Rules 7, 8, and 11 in `preflight/{mod,inputs,shape}.rs`
    and `sequence/task/{mod,sequence}.rs`. Route the YAML prompt call
    and explicit sequence call through one nested implementation.
    Make `Loader::load_prompt` remain the single-prompt loader and
    classify its generic `prompt` call site before selecting that loader.
    Run list-kind rejection from the same classification for literal and
    evaluated references before task/group loaders inspect the shape.
  - Populate called Markdown rows without per-row executables. Use the
    existing body-only branch in `TaskExecution::run_sequence_attempts`
    and the existing prompt runner for both compose and inline-compose.
    Carry the child's action mode, authored document and owner input
    records through preview, shell discovery, provider selection,
    write-back checks, and launch. Propagate new refusal details as
    `LifecycleErrorInfo`. Preserve one nested array output and one
    container lifecycle for the child.
  - Regenerate the host bundle and shipped definitions with root
    `just shipped-schemas` after the route and schema changes. Use the
    generated bundle for the focused route tests and Phase 3.
  - Add in-process controls for both YAML callers and the direct
    Markdown entry, strict/formal versus foreign naming, selected raw
    `sequence` data, and preserved YAML task templates. Use the
    fake-provider boundary for one direct and one called execution per
    action mode. Check the native outputs and no unintended launches.

## Phase 3 — Passive and editor parity

### Wave 3

- [x] **Wire Passive Planning**
  - Update `preflight/check.rs::{check_sequence_tree,root_plan}`,
    `preflight/inputs.rs::{discover_inputs,walk_executable_unlocated,walk_referenced}`
    and CLI `document_check::{tasks,inputs,launch,positions}`.
    Emit provable findings even when another independent source is
    deferred. Use the same finding identity at collection, recovery, and
    render to suppress duplicate projections of each violation. An
    invalid row contributes a finding with its original row ordinal and
    no runnable preview. Preserve independent sibling diagnostics and
    the existing status-code contract.
  - Use projection and assertion cases for malformed or null action
    values, a template on an empty list, a YAML root or task reference to
    a list, raw selected data, shell-source deferral, and a file or
    expression established at initialization. Compare paths,
    reference locations, `detail`, and inert effects against live.

- [x] **Wire Editor Checks**
  - Use the versioned descriptor in `overlay/hosts.rs::HostView`,
    `overlay/yaml_contract.rs`, `diagnostics/{frontmatter,yaml_document,observed}.rs`,
    and `providers/frontmatter.rs`. Publish list-use context with the
    observation for a literal target, across Markdown buffers, YAML
    source, and dispatch references. Run the shared structural checks
    against authored inline rows, whole formal list source and template,
    and effective literal selections. Use the installed host's data
    when the whole-YAML document does not select a Markdown trigger.
  - Preserve referenced primary locations in their file, and project a
    reference diagnostic with the source as related information for the
    open referring buffer. Reuse the same code/detail payload in both
    views. Keep dynamic sources unavailable. Project `$state` fields,
    declared template keys and observed row keys into Markdown state
    completion alongside `name`. Keep task-only keys in YAML
    completions. Use `overlay/event_views.rs` and the expression
    validation/completion providers for registered `err.*` fields and
    guarded detail types.
  - Run headless L1 tests through the language server with an installed
    registration. Verify state and YAML task completions, the error-code
    and detail completion/validation, source and owner ranges, a changed
    unsaved buffer, stale observation, and a computed source that remains
    deferred. Keep `dmls_has_no_claudine_dependency` green.

### Input robustness matrix

- [x] **Verify Input Shapes**
  - Apply the matrix to the whole-list YAML contract and the Markdown
    sequence configuration fields, plus the shared loaders touched by
    the change. Invalid shapes produce a located public error, execute
    no row, and publish no row result. Keep a positive control per
    validator and loader. Report absence, explicit null, wrong whole
    type, one bad member, all bad members, and explicit empty at the
    validating boundary where each shape applies.
  - Exceptions are fixed. An omitted Markdown `sequence` on an
    ordinary document is outside sequence invocation, an explicit
    invocation without it gets `composition.sequence_undefined`, and
    explicit null on a sequence invocation keeps the source-shape error.
    Inline `[]`, formal `list: []`, selected empty arrays, empty shell
    output, and computed null are valid zero-row results. Array elements
    use the authored or foreign rules of Rule 5. A formal `list` key
    that is missing, null or non-array gets `dm.list.invalid_root`.
    Absent declarations have no effect, empty mapping declarations are
    valid, null or wrong-type `template`, `$state` and list `$schema`
    retain the declaration error. A permitted state field's explicit
    null is data and blocks its template default. A forbidden action
    field's explicit null is presence. A missing foreign `name` gets
    its ordinal, while a null name keeps its typed error. An absent or
    null prompt marker is absent for source detection. A non-null
    malformed or empty declaration goes through existing validation.
    Include the prologue-only control and whitespace-only body refusal.
  - Test YAML duplicate keys, trailing invalid content, second document
    and implicit `key:` null once through the Claudine
    `biscuit_file::Yaml` loader used by both `load_yaml_data` and
    `load_yaml_document_from_text`. Exercise the same document shapes
    at Darkmatter's built-in whole-YAML contract, which uses the
    distinct Simplified Schema `load_yaml_document` admission path.
    Cover Markdown frontmatter once through the existing public Markdown
    boundary and reuse its loaded value for inline-field checks.
    Exercise the shared JSON/JSON5 branch with
    duplicates, invalid trailing content, comments and trailing commas.
    Cover line-delimited duplicate and malformed records and accepted
    blank lines once for JSONL/NDJSON. Keep positive shell text
    classification controls. Use in-process `resolve_sequence_plan_with`,
    `check_sequence_tree`, and Darkmatter's public load/validation
    surfaces. Spawn only the positive CLI wiring case and at most two
    invalid wiring cases per loader outside the registered code
    fixture pairs.
  - Audit changed reads of load-bearing fields for `#[serde(default)]`,
    lossy `Option<T>`, `filter_map(…as_str())`, `unwrap_or_default()`,
    and `.ok()`. Record which validator or loader owns each test and
    cover the related row and column together during review fixes.

## Phase 4 — Migrations and documentation

### Wave 4

- [x] **Migrate Executable Fixtures**
  - Move the runnable example to
    `claudine/docs/examples/sequence-containers.yaml`, the frozen
    review-loop to
    `claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml`,
    and the schema example companion to
    `claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.yaml`.
    Preserve root values, lifecycle, relative reference directory, order,
    and expected outputs. Convert Markdown body explanation in the
    executable example to YAML comments. Keep looping review tests'
    provider and stage assertions. The actual agent prompt corpus has no
    tracked executable `review-loop.md` outside these fixture copies.
  - Move the action-bearing
    `claudine/cli/tests/fixtures/lifecycle_traces/` cases
    `sequence-nested-group`, `cancelled-root-sequence`,
    `cancelled-not-opted-in`, `cancelled-with-handler`,
    `cancelled-without-handler`, `retry-in-initialize-group-leg`, and
    `retry-in-initialize-root-sequence` to complete `kind: sequence`
    YAML files. Update the path-aware CLI trace harness and the
    Darkmatter boundary replay together, preserving event traces and
    cancellation semantics. Move the action-bearing sequence schema
    corpus and schema-key parity fixtures to the whole-YAML contract
    where their assertions describe tasks. Keep Markdown trigger and
    completion tests on state-only replacements, with intentional
    Markdown action refusals in their negative controls. Update
    `sequence_schema.rs`, `claudine_schema_shipped_corpus.rs`,
    `schema_key_parity.rs`, `dry_run_schema_key_occurrences.rs`,
    `darkmatter/cli/tests/l1/claudine_schema_bundle.rs`, and
    `darkmatter/dmls/tests/l1/{claudine_schema_discovery,claudine_schema_key_parity}.rs`.
    Update `every_shipped_document_has_one_test` to inventory the two
    moved whole-YAML documents along with its Markdown corpus and run
    their assertions through the whole-YAML contract.
  - Apply the same rule to inline fixtures in
    `sequence_containers.rs`, `sequence_dry_run_parity.rs`,
    `dry_run_root_independent.rs`, the recoverable error-code fixtures
    such as `sequence_undefined/control/prompt.md`, and the library
    `sequence/{tests,preflight/tests,task/tests}` suites. Include the CLI
    `sequence_{cli,errors_cli,frozen_graph,grammar_matrix,groups,jit,perf,shell_templates,sources_cli,task_providers}`,
    `guarded_shell_values`, `task_guards`, `preflight_execution_parity`,
    `loop_retry_passes`, and `with_file_provenance` modules. Use a YAML root
    for executable task, group, option, guard, and shell tests. For
    intentionally mixed body and executable cases, extract the former
    body to a same-directory Markdown prompt and use a YAML `prompt`
    task. Keep genuine Markdown state, composition, and early-refusal
    tests on Markdown. Assert the same failure class, action, event or
    result the original test covered. Update compile-time input paths and
    fixture registration sites in their owning L1 modules.

- [x] **Update Author Docs**
  - Update `claudine/README.md`,
    `docs/topics/flow-control/{sequences,lifecycle}.md`,
    `docs/cli/sequence.md`, `docs/getting-started/index.md`, and links
    to the runnable container example. Show the three useful routes
    with short examples: Markdown state-only rows, a whole list file,
    and executable YAML tasks calling a Markdown sequence. Document
    selectors, empty sequences, the legacy
    wrapper exception, and the timing of authoring and preflight
    checks. Link to Darkmatter's list and loading-data documentation.
    Include a failure handler for the new row-action code using
    `err.detail.property`, triggered by a preflight expression row.
  - Update `.claude/skills/claudine/` and the canonical caller material
    in `claudine/docs/use-skills/use-claudine/sequences.md`. Update the
    downstream ergonomic spec and plan per Rule 12, covering
    classification, caller isolation, executable-only task options,
    explicit action single-document restrictions, and `kind: list`
    refusal. Mark the parsing research sketch as proposed. Keep
    references in current docs on behavior and canonical topic pages.

### Publication checkpoint

- [x] **Regenerate Shipped Artifacts**
  - Run root `just shipped-schemas` in dependency order and verify
    Simplified Schema, Darkmatter, Claudine schema and lifecycle
    artifacts with the areas' `just shipped-schemas --check` recipes.
    Inspect both generated schema variants and the versioned bundle
    manifest. Use the standard republish fixtures for installed
    registrations. Run `just publish-skills` from Claudine and
    Darkmatter using the checkout's `md`. Check the generated caller
    skill shows literal expression examples and points to current docs.

## Phase 5 — End-to-end verification

### Wave 5

- [x] **Prove Runtime Parity**
  - Compare inline, whole-list, and `load_data` rendered rows at the
    public boundary with the same authored states and prepared inputs,
    setters, initialization writes, and caller-supplied path origins.
    Use duplicate names with ID suffix collisions, permissions,
    template defaults, and a schema coercion that leaves the returned
    value unchanged. Compare per-row provider selection and native
    outputs after normalizing only run IDs, extra run fields and source
    positions. For both YAML call routes test inherited input,
    inherited isolated input, explicit `prompt.with` and both list
    forms. Verify frozen order and template values on retry and loop.
  - Use marker events and a fake provider to prove no events fire on
    authored root refusal, an initialized computed failure runs
    blocked/failure/finalize with the typed detail, and no row or
    provider launches. Exercise a called scope failure and a denied
    shell source without granting any new approvals.
  - Re-run the Phase 1 dry-run commands against the new binary and
    compare the normalized reports field by field. Preserve the
    established tests in `research_sequence_artifacts.rs`. Prove the
    migrated container example still produces
    `["outer", ["inner"], {"lint": "clean"}]`.

- [x] **Prove Diagnostic Parity**
  - Compare the same authored rows through live, passive JSON, and
    headless DMLS. Assert code, typed optional fields, primary key
    position, and related location. Cover multiple action keys, null,
    a template with an otherwise failing expression, malformed
    `kind: list` consumed versus dispatched, foreign selection with
    and without projection, an empty actionless sequence, computed
    rows, and a `dm.list.*` error. Ensure the editor reports only
    observed facts and stale edits clear previous findings.
  - Verify dry-run deferrals never fire lifecycle events or evaluate
    shell sources. Retain separate positive controls for a prologue-only
    compose action and an inline prompt. Check `dm.compose.empty_body`
    on a declared source that becomes empty.

### Final checkpoint

- [x] **Verify Package Gates**
  - Run the scoped checks once after all waves converge. Use
    `just test claudine darkmatter simplified-schema` from the root and
    `just lint` in each affected area. Use the regular L1 nextest
    recipes and the Test Toolkit's hermetic fixtures. No real providers,
    focus-stealing terminals, or browser windows are required. Use
    portable paths and host-independent output assertions.
  - Inspect the final diff for untouched fleet data, single-sourced
    action catalog, preserved old bundle readability, all caller-site
    classifications, and prerequisite schema freshness. Record commands,
    results, environment, fleet comparison, migration coverage, and the
    timing and blank-shorthand decisions in `./implementation-log.md`.
    Leave the implementation ready for review.