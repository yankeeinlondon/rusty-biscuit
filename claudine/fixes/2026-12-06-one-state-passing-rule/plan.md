---
kind: plan
total-phases: 6
created: 2026-12-07
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/src/markdown/compose/setters.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/cli/src/commands/compose/prep.rs
docs_updated_during_phase_1:
    - darkmatter/docs/topics/frontmatter-recursion.md
    - darkmatter/docs/topics/compose-requests.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_2:
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/compose/setters.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/document_check/tasks/tests.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/dry_run_collection_deferrals.rs
    - claudine/cli/tests/l1/dry_run_interactive_session.rs
    - claudine/cli/tests/l1/dry_run_later_state.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/provider_tail_ownership.rs
    - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_jit.rs
    - claudine/cli/tests/l1/sequence_planned_model.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/l1/task_input_precedence.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
    - claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/pipeline_spike/tests.rs
    - darkmatter/lib/src/markdown/compose/context/effective_state.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
docs_updated_during_phase_2:
    - darkmatter/docs/topics/frontmatter-recursion.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_3:
    - claudine/cli/src/commands/compose/loop_run.rs
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/compose/prep/tests.rs
    - claudine/cli/src/commands/prep_target.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/wrap/composition/interactivity.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/pipeline/tests.rs
    - claudine/cli/src/commands/wrap/composition/preflight.rs
    - claudine/cli/src/commands/wrap/composition/runner.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/coordinator.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/coordinator_adoption.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/shell_approval.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/unowned_handoff.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/src/commands/wrap/wrapper_stages.rs
    - claudine/cli/src/main.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/lifecycle_handoff_state.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/coordinator/document.rs
    - claudine/lib/src/composition/coordinator/handoff.rs
    - claudine/lib/src/composition/coordinator/mod.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/empty_prompt.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/filesystem_lookup.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/mod.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/prep.rs
    - claudine/lib/src/composition/lifecycle/prep/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/audio_emission.rs
    - claudine/lib/src/composition/lifecycle/tests/break_prep.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/lifecycle/tests/guard_runtime.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_ambient.rs
    - claudine/lib/src/composition/looping/engine/tests/iteration_actions.rs
    - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
    - claudine/lib/src/composition/looping/engine/tests/mod.rs
    - claudine/lib/src/composition/looping/engine/tests/pass_order.rs
    - claudine/lib/src/composition/looping/seed.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/runtime_state.rs
    - claudine/lib/src/composition/runtime_state/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/test_support.rs
    - claudine/lib/tests/l1/agent_errors_fleet.rs
    - claudine/lib/tests/l1/boundary_lint.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/collection_host_compat.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/host.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_4:
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/lifecycle_handoff_state.rs
    - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_planned_model.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_selected_source.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/tests/file_interpolate.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
docs_updated_during_phase_4:
    - claudine/docs/topics/flow-control/sequences.md
    - darkmatter/docs/topics/frontmatter-recursion.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4: []
packages:
    - darkmatter
    - claudine
    - claudine-cli
source_files_during_phase_5:
    - claudine/cli/tests/prompts/shipped_prompts.rs
    - claudine/registration/sequence.yaml
    - claudine/registration/shared.yaml
    - claudine/lib/generated/shipped.json
    - prompts/_prompt.md
    - prompts/_pr/dirty.md
docs_updated_during_phase_5:
    - CLAUDE.md
    - claudine/README.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/topics/frontmatter-recursion.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/module-map.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/library.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_6: []
docs_updated_during_phase_6: []
docs_created_during_phase_6: []
skills_files_updated_during_phase_6: []
source-code:
    - claudine/cli/src/commands/compose/loop_run.rs
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/compose/prep/tests.rs
    - claudine/cli/src/commands/compose/setters.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/document_check/tasks/tests.rs
    - claudine/cli/src/commands/prep_target.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/wrap/composition/interactivity.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/pipeline/tests.rs
    - claudine/cli/src/commands/wrap/composition/preflight.rs
    - claudine/cli/src/commands/wrap/composition/runner.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/coordinator.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/coordinator_adoption.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/shell_approval.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/unowned_handoff.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
    - claudine/cli/src/commands/wrap/wrapper_stages.rs
    - claudine/cli/src/main.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/dry_run_collection_deferrals.rs
    - claudine/cli/tests/l1/dry_run_interactive_session.rs
    - claudine/cli/tests/l1/dry_run_later_state.rs
    - claudine/cli/tests/l1/lifecycle_handoff_state.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/provider_tail_ownership.rs
    - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_jit.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_planned_model.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_selected_source.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/l1/task_input_precedence.rs
    - claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs
    - claudine/cli/tests/prompts/shipped_prompts.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/coordinator/document.rs
    - claudine/lib/src/composition/coordinator/handoff.rs
    - claudine/lib/src/composition/coordinator/mod.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/empty_prompt.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/filesystem_lookup.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/mod.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prep.rs
    - claudine/lib/src/composition/lifecycle/prep/tests.rs
    - claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
    - claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/audio_emission.rs
    - claudine/lib/src/composition/lifecycle/tests/break_prep.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/lifecycle/tests/guard_runtime.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_ambient.rs
    - claudine/lib/src/composition/looping/engine/tests/iteration_actions.rs
    - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
    - claudine/lib/src/composition/looping/engine/tests/mod.rs
    - claudine/lib/src/composition/looping/engine/tests/pass_order.rs
    - claudine/lib/src/composition/looping/seed.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/runtime_state.rs
    - claudine/lib/src/composition/runtime_state/tests.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/pipeline_spike/tests.rs
    - claudine/lib/src/test_support.rs
    - claudine/lib/tests/l1/agent_errors_fleet.rs
    - claudine/lib/tests/l1/boundary_lint.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/collection_host_compat.rs
    - claudine/registration/sequence.yaml
    - claudine/registration/shared.yaml
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/host.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/markdown/compose/context/effective_state.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/setters.rs
    - darkmatter/lib/src/markdown/compose/tests/file_interpolate.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - prompts/_pr/dirty.md
    - prompts/_prompt.md
documentation:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/module-map.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/darkmatter/errors.md
    - CLAUDE.md
    - claudine/README.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/library.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/topics/compose-requests.md
    - darkmatter/docs/topics/frontmatter-recursion.md
completed-phase: 6
implemented: true
---

# Implement one parent-to-child state rule

## Summary and Definition of Done

A Claudine child receives the original invocation setters, its immediate call inputs, its own
authored frontmatter, the sender's live values, and fallbacks in that order. The sender's effective
schema controls implicit inheritance. Darkmatter performs the child-first merge, and Claudine uses
one library entry point for sequence calls, proxy, and prep. Winning values retain their file
context, including leaves of a mapping contributed by different documents.

- The two-file router from the specification launches Codex with `gpt-6.2-sol` and the prompt
  `Review auth.` through initialization proxy and returning prep. Terminal and loop handoffs,
  sequence roots and tasks, and multi-hop calls use the same rules. Rereads and recovery reuse the
  captured inputs, and prep returns to the caller with its original state.
- Inline and extracted lists agree on effective inputs, provider selection, and results. Relative
  paths directly authored in the rows resolve beside those rows. Preview, preflight, and launch
  share the winners and report errors at their suppliers. Unknown runtime inputs are checked when
  they become available.
- Local and HTTP transclusion fixtures pass, including inclusion setters and transclusion's
  treatment of defaults. Claudine and Darkmatter suites pass, the migrated prompts have hermetic
  evidence, and the affected docs and published caller skill describe the shipped behavior.

[Functional specification](./spec.md)

### Refreshed on 2026-12-08 against the current tree

Every cited path and symbol was rechecked after `2026-12-05-event-templates-own-their-messages`
landed. The functions, types, tests, and recipes this plan names still exist with the behavior it
describes, and nothing it says to add exists yet. These points changed.

| Change in the tree | Effect on this plan |
| --- | --- |
| `Supplier` in Darkmatter's `value_origin.rs` is now typed: a `SupplySite` operation, `SupplyFacts` names, typed constructors, and an optional captured site. The operation token is a closed enum in each event template's `$schema.detail`. | Rule 2 now says to carry the typed `Supplier` unchanged, keep the source tier beside it, and stay inside the existing operation tokens. |
| `located_diagnostic_guard.rs` in `claudine/lib/tests/l1/`, `claudine/cli/tests/l1/`, and `darkmatter/lib/tests/l1/` lists every construction of a located diagnostic by file and enclosing item. The Claudine CLI table names `commands/document_check/{mod,preview,selection}.rs`, `commands/compose/prep.rs`, and `wrap/harness_orch/loop_control.rs`, which this plan edits. | Rule 13 now says to update the tables when a listed construction moves or a new one is added. |
| The type that owns `align_state` in Darkmatter's `compose/nested.rs` is `NestedCompose`. | Rule 3 named `NestedComposition`; corrected. |
| `project_caller_flags` has a third caller, `Check::run` in `commands/document_check/mod.rs`, for the passive check. | The Invocation Projection task now names it with the compose and sequence entries. |
| Two files are named `shipped_prompts.rs` (`claudine/cli/tests/l1/` and `claudine/cli/tests/prompts/`), and only the `test-prompts` recipe in `claudine/justfile` accepts a test filter. | The Prompt Migration and Skill Publication tasks now give the full path and the directory. |

## Phase 1 — Establish canonical input layers

Use the current worktree as the source baseline and preserve the existing in-progress edits. Run the
phases in order. Tasks grouped in a wave own disjoint files and converge at the following
checkpoint. The specification settles the product behavior, and its implementation boundaries
explicitly exclude a performance spike.

### Necessary Rules

1. **Use canonical preparation for both merge and provenance.** Add
   `ComposeOptions::with_inherited_frontmatter` in Darkmatter, carrying an ordered value map and a
   shared path-indexed source map. Feed it into `prepare_frontmatter_for_compose` in
   `markdown/compose/util.rs`. Use one merge path for this input and transclusion's existing
   external state, preserving `context::effective_state::deep_merge(..., ConflictWinner::Base)`
   precedence and order. Extend the existing filled-leaf traversal to report the inherited winners
   and their origins. The same utility already feeds composing and shell discovery. An authored
   scalar or list owns the whole subtree, a mapping takes only missing or null leaves from the
   sender, and an authored null yields at any depth. Keep empty maps and lists as authored values. A
   live null travels as data and supplies no defined value for fallback lookup. Keep
   `external_state`, local directive setters, and `remote_child_options` in
   `transclusion/engine.rs` on their current behavior. HTTP keeps its explicit options and receives
   zero ambient state.

2. **Record the winner where it wins.** Extend Darkmatter's `value_origin.rs` and `ComposeReport`
   with a shared winner map keyed by typed `ValuePathSegment` paths, using subtree roots when one
   source owns a whole value. Each entry carries a source tier, `Supplier`, and
   `FileResolutionContext`. `Supplier` is typed: it holds a `SupplySite` operation, the names
   `Supplier::facts` reports, and any captured authored site. Carry the supplier the sender or call
   site already built (`Supplier::task_with`, `Supplier::lifecycle_action`,
   `Supplier::lifecycle_set`, `Supplier::setter`) unchanged, including its `written_at` and
   `with_captured` site, and never rebuild one from its noun. Keep the source tier as its own field
   of the entry. The operation token is a closed enum in each event template's `$schema.detail`, so
   under Rule 13 use the existing `SupplySite` values and add none. Record document, inherited, immediate input, invocation, runtime, data
   default, and schema default winners through `prepare_frontmatter_for_compose`,
   `apply_setter_plan`, `apply_data_defaults`, and schema preparation. Keep data/template status
   independent of tier. Take inherited data from the composed value and use the source map for its
   original context and diagnostics. `apply_data_defaults` already collects the exact winners in
   `data_default_winners`, and `Markdown::record_value_supplier_at` already accepts path-level
   suppliers. Use those seams rather than inferring origin from equality, key spelling, or presence
   in a fallback declaration. A supplied value that disappears during optional-value handling loses
   its winner entry. Treat schema defaults in the sender as live values on its outgoing call. The
   specification preserves fallback priority specifically for `default-values`.

3. **Resolve file values at their winning leaves.** Extend the existing `CallerInput` /
   `CallerProjection` path in Darkmatter's `schema_validation.rs` and its `CallerFileOrigins`
   result. Feed projection the already merged instance and winning origins. Resolve only file leaves
   selected by the receiving schema. Use the existing FileReference authority and the origin's
   captured context for eager, lazy, and validation paths, including root unions and `match()`.
   Retain an already resolved file's identity, raw spelling, and original supplier across calls.
   Carry known winning origins through Darkmatter's local `markdown_child_options` and
   `inherited_child_options`, including the reference graph, preflight collection, and
   `NestedCompose::align_state`. Those are the existing local edges that forward values. This
   preserves the supplier across a chain that ends in a local inclusion, with the remote builder
   still receiving zero ambient data or provenance. Keep directly authored inclusion setter and
   untyped reference behavior. Invocation setters use the launch context, `with:` uses the directive
   or row's context, and runtime mutations use the recorded writer. `RuntimeState::set_batch_from`
   records the writer per top-level replacement. Consequently every leaf of such a replacement
   belongs to that writer, including when the new value equals the old value. `CallerInputRecords`
   currently supplies a single context per top-level key, so a merged mapping must use the
   path-level winners even when only one of its leaves is inherited.

4. **Publish one Claudine builder.** Replace `composition/sequence/caller_values.rs::called_layers`
   with `build_child_inputs` in `composition/child_inputs.rs`.

   ```rust
   pub fn build_child_inputs(
       sender: &DocumentInputSnapshot,
       call: CallInputs<'_>,
       invocation: &InvocationInputLayers,
   ) -> CallerInputLayers
   ```

   Put the borrowed evaluated `with:` map, optional validated call default records, and supplying
   location and file context in `CallInputs`. Store effective document values, winner metadata,
   sender isolation, local fallback declarations, and received fallback records in
   `DocumentInputSnapshot`. Define `InvocationInputLayers` as the immutable invocation setter
   plan/records and launch file context projected at the top-level command. Reuse
   `CallerInputLayers` for the result, with distinct inherited, immediate, and invocation tiers plus
   incoming fallbacks. Keep per-document execution context, approvals, and lexical bindings in the
   existing request or run fields. The builder needs no target document and does no I/O.
   `PrepareOptions`, `canonical_compose_options`, `PreparedComposition`,
   `SequenceDocumentPreparation`, and `OwnerValues` carry and apply the layers or snapshot. Share
   retained data with `Arc`. Implement redacted `Debug` for new value-bearing transports and the
   revised `CallerInputLayers`. Prove that debug output from both handoff records omits supplied
   values.

5. **Apply callable inputs once.** Run the underlay before the top-level data replacement for
   immediate `with:`, then invocation property-path setters, then resolved fallback lookup. Use the
   existing Darkmatter setter plan and supplier tracking. A complete `with:` value replaces the
   complete key. Carry an explicit null as a clear through the setter phase, then let a fallback
   fill it. A clear never reopens the inherited or authored value. Treat evaluated call data as data
   and keep explicit lifecycle control admission and validation in their existing paths.
   `claudine/lib/src/composition/prepare.rs::canonical_compose_options` already applies overrides
   and Darkmatter's fallback machinery, while `LayeredOverrides::proxy_overlay` and the CLI's
   `merge_frontmatter_overlay` currently represent the same call twice. Remove that duplication once
   producers use the layers. Keep the child's loaded Markdown and authored schema source intact.

6. **Resolve isolation once per sender preparation.** Carry the effective isolation set from
   Darkmatter's `PreparedSchemas::isolated_keys_for` / `EffectiveSchema::isolated_keys_shared`,
   including the Darkmatter baseline, registered trigger, and document declarations. Union the
   registered formal YAML contract using `isolated_keys_in_json` on
   `schema::shipped::formal_sequence_kind().json_schema`, the same contract used for whole-YAML
   admission in `sequence/mod.rs`. For an inline container, union
   `PreparedSequenceSchema::isolated_keys` with the cached Darkmatter baseline and the isolated
   attributes of Claudine's registered sequence controls. Derive the Claudine baseline set from the
   shipped formal sequence kind, which extends `common-attributes` and declares the sequence
   controls. An inline container uses that set and its own declaration. A plain extracted list or
   selected rows have no additional document schema and retain their lexical caller's state and
   authority. A whole document owns its outbound authority even when an earlier document supplied
   all its values. Remove child-schema unions from `sequence/caller_values.rs`,
   `preflight/inputs.rs`, `preflight/mod.rs`, and `task/sequence.rs`. Reuse prepared authority
   when rebuilding a source at its existing reread boundary, with no schema discovery at dispatch.

7. **Keep control metadata out of the document snapshot.** Formal sequence declarations and
   normalized row metadata stay in the plan. `RuntimeState::sequence_scope` and
   `composition_host_globals` already supply `seq`, `group`, and `loop` separately. Remove the
   per-site `ROOT_OVERLAY_KEYS` and declaration-name filters at inheritance boundaries. Keep
   reserved-name checks in task grammar and setter admission, and rely on schema isolation for
   actual authored controls such as `loop:` and the formal `sequence:` declaration. Ordinary `index`
   and other same-named frontmatter stay eligible. Keep list document/selected-row rendering with
   `plan_list_document` and Darkmatter's list authority.

8. **Normalize fallback precedence.** The receiving document checks immediate call defaults, the
   sender's own defaults, the sender's incoming defaults from nearest to farthest, its own local
   defaults, then schema defaults. The builder collapses the eligible incoming entries per key in
   that order and the canonical preparation adds receiver-local entries underneath. A null entry
   contributes no candidate and never erases an older candidate. Filter incoming fallback keys by
   the sender's isolation, including call defaults. They are still fallbacks, and `called_layers`
   already applies the sender filter after assembling those records. The receiver's local
   declaration becomes the nearest declaration on its outgoing call, even when it lost on input.
   Read the effective local declaration at fallback lookup and capture any permitted runtime
   replacement at dispatch with its writer's origin. This preserves the declaration behavior from
   lifecycle overlay adoption and `preflight::Loader::call_defaults`'s effective-state read.
   Sequence declaration write refusals still apply. Omit winners taken only from `default-values`
   from the live underlay. Keep authored or runtime-written values with the same bytes in the live
   tier. Delete the competing `sequence::document::handoff_data_defaults` behavior.

9. **Project invocation inputs at the command boundary.** Split
   `compose/setters.rs::project_caller_flags` into a one-time projection result and its application
   at the initial source. Compose and sequence entries capture the unchanged original invocation
   layers once. Place redirected provider/model flags in the initial data sequence's local defaults
   with their launch origins, before its own data defaults are used or exported. Carry that
   projection over rereads of the initial source by invocation role. Once a prep or proxy adopts a
   child, it uses the captured invocation layer, even when the child's document class differs.
   Remove reparsing of projected flags in child entry and the agent/model flag clearing and `set`
   JSON round trip in `CliPrepRunner::run`. Keep existing flag/setter conflict diagnostics and
   invocation-level approval settings.

10. **Select from the winning model record.** Map invocation to `ModelInput::Caller`, immediate
    `with.model` to `ModelInput::With`, local/runtime/inherited to `ModelInput::Defined`, and
    data/schema fallback to `ModelInput::Default`. A higher invocation model wins over an immediate
    model or null. A retained `with.model` becomes an ordinary inherited value at the next call.
    Keep provider-specific environment, generic `MODEL`, effective document hint, and
    provider-configured model fallback in their existing positions below explicit inputs, as
    implemented by `select.rs::resolve_model_with_env`. Use a winning `agent` value for provider
    selection with the established environment and picker fallback. Remove
    `prepare.rs::apply_model_input`'s raw-record override, the special carried model in
    `called_layers`, and late lookup of a losing model or agent from raw enclosing documents. The
    existing prediction in `preflight/providers.rs::predict_key` tries `with` first, and
    `wrap/sequence/providers.rs::enclosing_target` can consult raw enclosing hints. Both must
    consume canonical winners, including clear and deferral evidence.

11. **Keep call snapshots separate from execution recovery.** Capture from the sender's composed
    frontmatter plus its deliberate runtime writes at dispatch, after same-stack writes and before
    cleanup or resets. Domains with attempt-local `retry.with` keep the underlying retained document
    snapshot for outbound calls. Retry values remain visible to the retried prompt and its
    expressions at their existing rank below invocation. Container `retry.with` writes through the
    existing runtime cell and supplies subsequent children with ordinary live state. Prep gets a new
    runtime and ledger, and proxy adopts fresh target state under the existing hop/cycle permission.
    Use the receiving document's own context and permissions. `StackExecutionContext` already
    separates the cross-event live view and the runtime cell from the lexical roots.

12. **Keep extracted rows and file origins independent.** A root reference to a plain list and an
    inline list share the same document state and invocation layers. A whole referenced document is
    prepared as a child before its own template, lifecycle, or tasks read that state. A nested
    inline container gets its own prepared check and becomes a sender. A selected row or plain list
    uses the file that wrote the row for its directly authored references. Use the existing source
    and row provenance through `sequence/source.rs`, `OwnerValues`, and `SequenceSite` to anchor
    `./` and `../` there. Use the original supplier for inherited leaves. The existing resolver
    defines the broader search rules for implicit and repository-rooted references. No new path
    grammar or candidate search order is needed.

13. **Keep the existing input contract and errors.** A malformed load-bearing declaration produces
    the existing located, typed error before the invalid document or child can launch or publish.
    Under dynamic deferral, this happens when the late inputs become known. The only special field
    shapes are omitted `with:` or `default-values:` and explicit empty objects, all of which
    contribute zero entries, and a null entry in a valid map, which clears an immediate input or
    contributes no fallback respectively. A null or scalar at the whole-map position remains
    invalid. Arbitrary shapes inside input maps are data until the receiver's own schema judges the
    winning property, including list element types. `sequence/grammar.rs::validate_default_values`
    already distinguishes missing, empty, null, and reserved entries. Keep that validator and the
    lifecycle action parser, and feed their admitted maps to the builder. Retain existing
    optional-value handling and existing error codes, typed details, attempted target, and supplier
    spans. This is a change to input layering, with no new file loader, format, error code, or DMLS
    taxonomy. The `located_diagnostic_guard.rs` tables in `claudine/lib/tests/l1/`,
    `claudine/cli/tests/l1/`, and `darkmatter/lib/tests/l1/` list every construction of a located
    diagnostic by file and enclosing item. When this work moves a listed construction to another item or adds one, update the table
    in the same change and retain the captured site.

14. **Preserve prompt permissions.** Keep the inputs each PR route passes explicitly and keep the
    authored execution identity on `prompts/commit.md`, `prompts/_reviews/feature-review.md`,
    `prompts/_reviews/review-spec-inline.md`, and `prompts/_rulings/close-rulings.md`. Each
    already pins its provider, model, and permission override. Let the unpinned review and
    implementation targets inherit their router's provider and model. Keep the existing target
    permission settings. The routes in `prompts/review.md` send no `with.yolo`, and
    `review-implementation.md` and `suggestion-review.md` declare no bypass. The router's isolated
    value supplies no target permission. Update the two Codex failover examples in
    `claudine/docs/topics/flow-control/lifecycle.md` to show `with: {model: null}` for a target with
    an authored Codex agent and no pinned model. The existing examples specify the agent alone. The
    audited `prompts/complete.yaml`, `prompts/implement.yaml`, and `prompts/_fix/fix-review.yaml`
    contain no provider/model fallback collision or receiver-side isolation on a transferred
    property. Keep their existing row/reference wiring. Existing unrelated missing legacy references
    in the YAML routers remain outside this change.

- [x] **Darkmatter Merge**
  - Add the inherited input option and winner capture in the common preparation path. Export the
    completed winner and isolation data through `ComposeReport` for frontmatter-only and full
    preparation. Reuse the setter and schema default events and retain the existing projection and
    diagnostic machinery.
  - Include inherited values and semantic origins in the existing graph/cache identity encoders in
    `compose/context/options.rs` wherever external state or caller inputs are identified. Test same
    content under two origins and a shared child prepared twice with different inherited values. Do
    not key on redacted `Debug` or pointer identity.

- [x] **Claudine Layers**
  - Implement the builder and snapshot, wire `PrepareOptions` and canonical composition, and cover
    winner reporting, data-only interpolation, clearing, fallback classification, and registered
    whole-YAML isolation via public preparation results. Leave the old adapters until their
    respective caller migration phases compile.
  - Prove the direct-underlay contract with one mixed mapping, colliding filenames, and a required
    receiving file leaf. Assert key order, file identity, and source attribution. Exercise the
    existing Darkmatter fixtures through
    `just test-slice 'test(/::file_interpolate::/) | test(/compose::tests::transclusion::/)'` in
    `darkmatter/`. Put the new Claudine preparation tests in `composition/child_inputs/tests.rs`
    and run `just test-slice 'test(/composition::child_inputs::tests::/)'` in `claudine/`.

## Phase 2 — Migrate sequence calls and checks

- [x] **Invocation Projection**
  - Convert `commands/compose/setters.rs::project_caller_flags`,
    `compose/prep.rs::run_composition_inner`, `commands/sequence.rs::run_sequence_inner`, and the
    passive check's call in `commands/document_check/mod.rs` (`Check::run`) to create or consume
    the projected invocation inputs. Keep child-entry parameters separate from
    ordinary CLI arguments. Preserve the original `InvocationContext` capture and derive the child's
    source environment through the existing document capture path.
  - Make root `default-values` projection available during both planning and prepared rereads. Leave
    malformed declarations to the existing shape checks. Do not add provider or model keys to a
    target's loaded frontmatter.

- [x] **Sequence Owners**
  - In `sequence/{document,source}.rs` and `sequence/mod.rs::resolve_root_plan`, route
    `owner_values`, `prepared_owner_values`, and whole-root references through the builder before
    rendering a referenced owner's template and checking its lifecycle. In
    `preflight/check.rs::root_plan`, preserve the wrapper's authored location and select the
    referenced document's snapshot for its own work. Keep ordinary list rendering and selected data
    on their existing lexical path.
  - In `preflight/mod.rs`, replace the inline, referenced, and Markdown-task uses of
    `called_layers`, including `called_markdown`, `record_call_inputs`, and the owner
    restore/cache paths. In `preflight/inputs.rs::call_layers`, use the same builder for input
    inventory and slot discovery. Key any prepared observation by both source and call inputs as the
    existing per-call records do. One file referenced at two sites can have different effective
    children.
  - In `sequence/task/mod.rs::call_layers_with_writes`, `prompt_request_with`, and
    `task/sequence.rs::run_sequence_with` / `scoped_child_task`, pass the lexical sender snapshot
    plus the existing ordered runtime mutations and sources. Delete `caller_defined`,
    `authored_default_keys`, receiver isolation unions, and the old name exclusions. Carry each
    prepared nested owner's own isolation forward. Keep row metadata and branch-private group
    runtime scope out of the snapshot.
  - Apply the same layers in CLI `wrap/sequence/{jit,phase1c,iterate,task_run}.rs`. Replace
    `task_run.rs::task_caller_records` and `jit.rs::step_set_overrides`'s assembly of caller inputs
    with the request's retained layers plus local runtime mutations. Cover referenced owner
    judgment, root body steps, Phase 1c missing-input collection, just-in-time target selection, and
    prompt requests that select a sequence. Rereads apply the retained child layers to the current
    source, so the receiver's edited authorship can change a winner without refreshing the parent
    snapshot.

- [x] **Passive Agreement**
  - Route `preflight/providers.rs::{predict,predict_key}`, `wrap/sequence/providers.rs`, and
    `commands/document_check/{tasks,preview,selection}.rs` through the same effective view and
    winner source. A literal inherited string is always data. Keep the dependency/deferral logic for
    late `with:`, runtime writes, and circular selection, and recheck at the existing execution
    boundary. Preserve source sites for refusals and known selection, with no lifecycle dispatch in
    passive dry run.
  - Update approval and shell discovery to consume the same layers as `compose_step_selecting`.
    Prove an inherited required property, a wrong-type winning value, and two branches with distinct
    references or commands. Verify the winning branch's supplier and approval behavior, and prove a
    later runtime write is checked at execution.
  - Run
    `just test-slice 'test(sequence_list_parity) | test(dry_run_file_choices) | test(/sequence_referenced_state::.*_schema_/)'`
    in `claudine/`. Replace `sequence_referenced_state.rs`'s `inline_schema_isolates_both_edges`
    and `referenced_schema_isolates_both_edges` assertions with tests that the child receives
    `parent` and the grandchild receives no topic. Run the proxy cases of that module after Phase 3
    adopts the new layers.

## Phase 3 — Migrate lifecycle handoffs

- [x] **Dispatch Capture**
  - Extend `StackExecutionContext` with the prepared sender snapshot and original invocation inputs.
    For synchronous `prep`, add the executor's current `SharedFrontmatter` to Darkmatter's neutral
    `lifecycle::executor::host::PrepRequest`, supplied by `StackExecutor::run_prep`. In the
    Claudine host method, build child inputs there and pass the owned result in `PrepCall`. Use the
    snapshot plus the current runtime mutation view so same-stack writes and their authors are
    captured. The generic executor keeps the target and overlay evaluation and existing error
    routes.
  - Add `StackExecutionContext::proxy_request` to construct an `EvaluatedProxyRequest` from the
    permitted control with its authored location and captured child inputs, at the originating
    event, before reset or target preparation. Carry the same `Arc<CallerInputLayers>` in that
    request, `ProxyHandoff`, and finally the target preparation. Remove the parallel overlay map
    after callers move over. Keep container and generic lifecycle policy types neutral.
    `commit_proxy` continues to resolve and approve a hop once. Keep the requested source, chain and
    action location, and expose the shared captured inputs through an accessor. Use the exact
    event-time views, excluding prompt retry overlays from the outbound baseline while permitting
    them in explicit call expressions.
  - Update coordinator/lifecycle unit fixtures that construct requests and contexts, including
    redaction tests. Give isolated unit contexts an explicit test snapshot. Production dispatch
    paths receive a prepared or lexical snapshot before firing any action.

### Wave 1

- [x] **Document Handoffs**
  - Wire the captured layers through `wrap/composition/pipeline.rs` bootstrap dispatch,
    `wrap/harness_orch/loop_control/control_dispatch.rs::dispatch_terminal_control`,
    `loop_control/proxy.rs::run_target_initialize`, and
    `composition/looping/engine.rs::execute_loop_with_lifecycle`. Carry them through
    `compose/prep.rs`, `loop_control.rs::surface_or_adopt_terminal_proxy`, and
    `loop_control/coordinator.rs::repoint_prompt_state` when adopting the target.
  - Keep the snapshot in the active preparation and reuse it for initializer rereads, rebuilt
    prompts, terminal recovery, retries, resumes, and loop iterations. Remove merges into
    target-authored maps in `compose/prep.rs` and `wrap/harness_orch/prompt.rs`. In
    `commands/prep_target.rs`, keep target resolution, cycle guard, and direct/inline/sequence
    dispatch. Pass `PrepCall`'s layers to the Phase 2 child entries and let the target prepare,
    validate, and run against its own source context. Return only the result to the caller.

- [x] **Container Handoffs**
  - Wire the same dispatch method into `wrap/sequence/container.rs::RootRun::event` and `run_proxy`, both root dispatch branches in `wrap/sequence/mod.rs`, `iterate.rs::run_step_proxy_loop`,
    `task_run.rs`'s surfaced handoff consumer, and the nested sequence and group dispatchers in
    `sequence/task/{sequence,group}.rs` that call `run_container_proxy`. Preserve existing admitted
    target kinds and traversal scopes.
  - For nested container proxy, replace writing `overlay` into `RuntimeState` with adoption of the
    captured inputs in a fresh target runtime. Preserve the active container-chain guard and branch
    routing, and let the caller publish only the target's ordinary result. Keep the existing
    container retry write path. Remove `handoff_data_defaults` and target frontmatter merges from
    the root/step handoff paths.

### Integration

- [x] **Handoff Checkpoint**
  - Integrate Wave 1, delete `merge_frontmatter_overlay` and the obsolete retained `AnchoredOverlay`
    transport after their last production callers are replaced. Keep attempt-only retry overlay
    representation at its recovery seam. Search `EvaluatedProxyRequest::new`, `StackControl::Proxy`, `commit_proxy`, `PrepCall`, and `ContainerEventDecision::Proxy` and account for every
    producer and consumer against the task list.
  - Run
    `just test-slice 'test(handoff_owners) | test(lifecycle_prep) | test(terminal_routing) | test(overlay_layering) | test(/sequence_referenced_state::.*_proxy_/)'`
    in `claudine/`. Verify target refusal still follows the existing error catch route, hop/cycle
    counting is unchanged, and the original document bytes are intact. In
    `loop_control/tests/overlay_layering.rs`, replace
    `a_second_hop_replaces_the_overlay_rather_than_merging_it` with assertions that the first hop's
    values reach the next target at inherited priority. Keep the attempt-local retry overlay
    assertions.

## Phase 4 — Prove boundary behavior

### Wave 2

- [x] **Lifecycle Regressions**
  - Extend `claudine/cli/tests/l1/{handoff_owners,lifecycle_prep}.rs` with temp-directory
    router/helper fixtures and the existing fake providers. Assert launched provider, model, and
    prompt for initialization and terminal proxy, looping document, root and task handoff, and
    returning prep. Include direct and inline prep plus a YAML prep target. Verify the helper's
    mutation stays private and original file bytes remain equal without a deliberate file effect.
  - Use a mixed three-document route with a retained first-hop `with:`, a same-value runtime
    rewrite with a different directory, and a child-authored override. Prove the last document gets
    inherited priority unless the middle explicitly passes it again. Test withheld prompt
    `retry.with` and exported container retry writes, retained inputs across target
    initialize/reread, and retry, resume, and later loop passes. Assert literal
    interpolation/shell-looking state remains literal with no side effect.
  - Extend the proxy case in `claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs`.
    Use its focus-safe terminal harness to prove the inherited value reaches the target's output
    under the correct task stream owner. Keep other launch checks in L1 with `CliProcessFixture`.

- [x] **Sequence Regressions**
  - Extend `sequence_referenced_state.rs`, `sequence_list_parity.rs`, and `sequence_schema.rs`
    with root and nested inline/extracted pairs, a whole Markdown/YAML owner and a selected-row
    control, and a baseline/registered/document isolation matrix. Assert generated metadata remains
    lexical and ordinary `index` passes. Assert both `./` and `../` resolve only from the authoring
    row in collision fixtures, while inherited leaves still use the sender's origin.
  - Update
    `sequence_planned_model.rs::a_markdown_model_flag_survives_runtime_writes_and_yields_to_a_task_input`
    and the `sequence_task_providers.rs` null and override cases for invocation-first precedence.
    Assert preview and actual launch with provider/model flags on YAML, explicit invocation model
    versus task model and null, provider switch with a child-authored model, and model fallback
    after clear. Compare parent taking a fallback with authorship and a later write of the same
    value. Include conflicting fallbacks at every specified scope and a null entry.
  - Exercise the declaration shapes through `check_sequence_tree` and the crate's public preparation
    API. For the shared root/task `default-values` validator, use a real positive sequence row and
    separate mutations for omitted, empty object, null, non-map, reserved key, and a null-valued
    entry. Add one root/task wiring control per distinct route. For receiver-schema validation, use
    a typed list with one and then all elements invalid, and an empty value accepted by its control
    schema. Exercise `with` omitted and empty, a null entry, a whole-field null, and a scalar
    through the existing action and task admission fixtures. Assert typed error, exact input
    location, and zero launch/publication for invalid rows. Use CLI coverage for the positive case
    and one known invalid shape per distinct affected admission route. Keep the existing YAML,
    JSON/JSON5, and line-delimited loader tests as compatibility checks. This change leaves their
    parsers and format behavior in place.
  - Search the new input path for `#[serde(default)]`, conflated absent/null `Option<T>`,
    `filter_map` on typed elements, `unwrap_or_default()`, and `.ok()` masking parse errors. Fix
    any new masking of load-bearing input. For each matrix defect found during review, report the
    other shapes of the validator and the other validators using that shape.

- [x] **Compatibility Regressions**
  - In Darkmatter's compose tests, assert the common merge still implements nested child-first
    order, child-authored null yield, scalar/list replacement, local explicit inclusion overrides
    including null, and HTTP omission of ambient state with explicit options still active. Keep the
    existing `file_interpolate.rs` body/prologue/epilogue and remote grandchild fixtures. Add
    coverage to the narrow existing test modules, with no real network or provider dependency.
  - Prove that the new path-level origin transport distinguishes two child calls with identical
    values and different file suppliers. Verify missing inherited values are diagnosed with the
    typed reference error and supplier path. Include a Claudine call followed by a local
    transclusion whose receiving schema first declares one inherited string as a file. Keep active
    authored leaves eligible for their usual interpolation and shell scan while the inherited leaves
    remain data.

### Integration

- [x] **Regression Checkpoint**
  - Run targeted slices for the modified modules serially within each area. Inspect test output for
    adopted paths, real fake-provider launches, and no leaked providers or windows. Use the
    consolidated test binaries already declared in the Cargo manifests.

## Phase 5 — Publish documentation and migrate prompts

### Wave 3

- [x] **Document Contract**
  - Put the Mermaid precedence diagram in
    `claudine/docs/topics/flow-control/flow-control-reference.md` and link to it from `sequences.md`. Update the flow-control guide, reference and `lifecycle.md` with inheritance, child
    authorship, explicit inputs, chained handoff, retained state, retry behavior, and the concrete
    Codex failover example. Give a supplier-relative two-leaf mapping example and show handling a
    prep target's missing provider with `when: "err.code == 'agent/missing'"`, the registered code
    already documented for that route.
  - Update `claudine/docs/cli/sequence.md`, `docs/topics/composition.md`, `schemas.md`,
    `frontmatter-properties.md`, and the Claudine README. State the fallback and provider orders,
    sender-only isolation, the clear operation, and extracted-row origin behavior. Link to the
    Claudine examples from `darkmatter/docs/topics/frontmatter-recursion.md`. Clarify `CLAUDE.md`'s existing principle with precedence, sender authority, and the location rule for moved row
    literals.
  - Correct the affected `.claude/skills/{claudine,darkmatter}/SKILL.md` and Claudine caller skill
    sources in
    `claudine/docs/use-skills/use-claudine/{SKILL,cli,lifecycle,sequences,composition,library}.md`.
    Remove old instructions about empty downstream overlays, both schemas filtering, or task model
    beating the invocation setter. Correct the descriptions of task `with:` in
    `claudine/registration/sequence.yaml` and shared `default-values:` in
    `claudine/registration/shared.yaml`. The current descriptions advertise the old order and omit
    prompt fallback forwarding. Keep closed specs as historical records.

- [x] **Prompt Migration**
  - Update `prompts/_prompt.md`'s teaching examples on defaults, provider/model handoffs, and
    isolated permissions. Keep the working routes and their permission policy as established in Rule
    14. Use named copies in `claudine/cli/tests/fixtures/frozen_prompts/` for behavior tests and
    keep live-source comparisons under `claudine/cli/tests/prompts/`. Add a named
    `shipped_review_router_inputs` test in `claudine/cli/tests/prompts/shipped_prompts.rs` that checks the unpinned review
    targets receive the Codex identity without the router's bypass.
  - Verify the audit against `prompts/review.md`, `implement.md`, `finalize-spec.md`,
    `open-rulings.md`, `pr.md`, `_pr/`, and the three YAML routers named in Rule 14. Record the
    audited routes and intentional migration in the implementation log. Use fixture entry points and
    passive composition for verification so these operational prompts cannot commit, push, or send
    notifications during the test.

### Integration

- [x] **Skill Publication**
  - After both Wave 3 tasks integrate, run the root `just shipped-schemas` recipe for the schema
    descriptions, then run `just publish-skills` from `claudine/`. Inspect the installed
    `use-claudine` text for rendered precedence, examples, and literal interpolation, and review the
    recipe's generated research summaries for unrelated drift. Check links and examples in both
    areas and use `just lint-lifecycle-doc-facets` for the Claudine lifecycle docs. From
    `claudine/`, run `just test-prompts shipped_review_router_inputs` and
    `just test-prompts shipped_implement_router_runs_real_proxy_handoff`.

## Phase 6 — Verify the integrated behavior

- [x] **Run Suites**
  - Run `just test` and `just lint` in `claudine/` and `darkmatter/`. Run `just test-l2` in
    `claudine/` with the existing focus-safe terminal harness and `BISCUIT_TEST_LEVEL_REQUIRED=2`
    for the required handoff proof. Use checked-in hermetic fixtures, shared test-toolkit helpers,
    and portable file assertions. Preserve the existing OS gates and use the repo's OS skill before
    investigating an environment-specific failure. Record host and actual executed tiers. Fix and
    rerun failing required checks.
  - Confirm every acceptance criterion has a test or command result across the involved crates.
    Include positive process launch evidence for the spec router, errors with typed detail and
    sourced locations, passive/no-dispatch behavior, and Darkmatter compatibility. Run
    `git diff --check`.

- [x] **Review Evidence**
  - Perform the final call-site audit for handoff producers, prepared rereads, template/approval
    checks, and selection. Confirm one builder, one child-first merge, one outgoing schema
    authority, one invocation flag projection, and no runtime publication of a handoff overlay.
    Review touched Rust docs and comments against the actual code.
  - Complete the implementation log beside this plan with the tests, commands, prompt migrations,
    and the two deliberate precedence changes recorded by the specification. Record any verified
    specification departure alongside the implemented behavior and its evidence. Check off tasks and
    update plan progress through the final phase. Deliver the completed work and evidence for review
    after Phase 6.