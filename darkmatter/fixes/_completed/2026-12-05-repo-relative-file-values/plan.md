---
kind: plan
total-phases: 5
created: 2026-12-06
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: 'true'
source_files_during_phase_1:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/resolve.rs
    - biscuit-file/lib/src/path_text.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/selected_target.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/file_values/tests.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
docs_updated_during_phase_1:
    - biscuit-file/docs/topics/file-references.md
    - biscuit-file/docs/dependencies.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/architecture.md
source_files_during_phase_2:
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/types.rs
    - darkmatter/cli/tests/l1/compose_schema_file_rewrite.rs
    - darkmatter/lib/src/markdown/compose/context/effective_state.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/fs.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/tracked_tests.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/tests/schema.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/tests/l1/data_defaults.rs
    - darkmatter/lib/tests/l1/file_value_composition.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/raw_root_union_assertions.rs
    - darkmatter/lib/tests/l1/recursive_schema_caller_files.rs
    - darkmatter/lib/tests/l1/schemas_rewrite_arm_validators.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/portable/evaluate.rs
    - biscuit-file/lib/src/file_reference/portable/mod.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/stored_reference.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/file_value_cli.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/effects/error.rs
    - darkmatter/lib/src/effects/verbs.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/file_values.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/fs.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/nested.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/site_scope.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/compose_setters.rs
    - darkmatter/lib/tests/l1/data_origin.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/file_value_effects.rs
    - darkmatter/lib/tests/l1/file_value_reads.rs
    - darkmatter/lib/tests/l1/file_value_transclusion.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/user-events/system/file/unrepresentable-reference/event.md
docs_updated_during_phase_3:
    - biscuit-file/docs/topics/file-references.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/biscuit-file/references/api.md
packages:
    - biscuit-file
    - darkmatter
    - claudine
    - simplified-schema
source_files_during_phase_4:
    - biscuit-file/lib/src/file_reference/context.rs
    - biscuit-file/lib/tests/l1/file_tree.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/prep_target.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/fixtures/frozen_prompts/prompts/implement.md
    - claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/composition_seams.rs
    - claudine/cli/tests/l1/ctx_launch_anchor.rs
    - claudine/cli/tests/l1/file_value_contract.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/coordinator/commit.rs
    - claudine/lib/src/composition/coordinator/handoff.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/control.rs
    - claudine/lib/src/composition/lifecycle/control/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/action_dispatch.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/retry_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prep.rs
    - claudine/lib/src/composition/lifecycle/prep/tests.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/container.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/runtime_state.rs
    - claudine/lib/src/composition/runtime_state/tests.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/task/group.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/harness/mod.rs
    - claudine/lib/src/harness/resolve.rs
    - claudine/lib/tests/l1/boundary_lint.rs
    - claudine/lib/tests/l1/lifecycle_control_flow_spike.rs
    - darkmatter/cli/tests/common/fixture.rs
    - darkmatter/cli/tests/l1/file_value_cli.rs
    - darkmatter/lib/src/lifecycle/control.rs
    - darkmatter/lib/src/lifecycle/control/tests.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/host.rs
    - darkmatter/lib/src/lifecycle/executor/outcome.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/policy/tests.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/subtree.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
    - darkmatter/lib/tests/l1/lifecycle_run_protocol.rs
    - prompts/_fix/cycle.yaml
    - prompts/_fix/fix-review.yaml
    - prompts/_fix/handler.md
    - prompts/_implement/implement-plan.md
    - prompts/_implement/implement-review-findings-plan.md
    - prompts/_implement/implement-review.md
    - prompts/_implement/implement-suggestions.md
    - prompts/_implement/review-findings-plan.md
    - prompts/_implement/summarize.md
    - prompts/_reviews/feature-review.md
    - prompts/_reviews/human-rulings.md
    - prompts/_reviews/review-implementation.md
    - prompts/_reviews/review-plan.md
    - prompts/_reviews/review-spec-inline.md
    - prompts/_reviews/suggestion-review.md
    - prompts/complete.yaml
    - prompts/implement.md
    - prompts/plan.md
    - prompts/pr.md
    - prompts/review.md
    - prompts/slow.md
docs_updated_during_phase_4:
    - biscuit-file/docs/topics/file-references.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/os/macos.md
source_files_during_phase_5:
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/generated/shipped.json
    - claudine/lib/generated/shipped.json
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
docs_updated_during_phase_5:
    - biscuit-file/docs/topics/file-references.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/inline/fm-interpolation.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/side-effects.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - simplified-schema/docs/topics/language/types.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/file-references.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/os/SKILL.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source-code:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/resolve.rs
    - biscuit-file/lib/src/path_text.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/selected_target.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/file_values/tests.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/types.rs
    - darkmatter/cli/tests/l1/compose_schema_file_rewrite.rs
    - darkmatter/lib/src/markdown/compose/context/effective_state.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/fs.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/tracked_tests.rs
    - darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/tests/schema.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/tests/l1/data_defaults.rs
    - darkmatter/lib/tests/l1/file_value_composition.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/raw_root_union_assertions.rs
    - darkmatter/lib/tests/l1/recursive_schema_caller_files.rs
    - darkmatter/lib/tests/l1/schemas_rewrite_arm_validators.rs
    - biscuit-file/lib/src/file_reference/portable/evaluate.rs
    - biscuit-file/lib/src/file_reference/portable/mod.rs
    - biscuit-file/lib/tests/l1/stored_reference.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/file_value_cli.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/effects/error.rs
    - darkmatter/lib/src/effects/verbs.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/file_values.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/compose/nested.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/site_scope.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/compose_setters.rs
    - darkmatter/lib/tests/l1/data_origin.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/file_value_effects.rs
    - darkmatter/lib/tests/l1/file_value_reads.rs
    - darkmatter/lib/tests/l1/file_value_transclusion.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/user-events/system/file/unrepresentable-reference/event.md
    - biscuit-file/lib/src/file_reference/context.rs
    - biscuit-file/lib/tests/l1/file_tree.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/prep_target.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/fixtures/frozen_prompts/prompts/implement.md
    - claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/composition_seams.rs
    - claudine/cli/tests/l1/ctx_launch_anchor.rs
    - claudine/cli/tests/l1/file_value_contract.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/coordinator/commit.rs
    - claudine/lib/src/composition/coordinator/handoff.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/control.rs
    - claudine/lib/src/composition/lifecycle/control/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/action_dispatch.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/retry_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prep.rs
    - claudine/lib/src/composition/lifecycle/prep/tests.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/container.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/runtime_state.rs
    - claudine/lib/src/composition/runtime_state/tests.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/task/group.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/harness/mod.rs
    - claudine/lib/src/harness/resolve.rs
    - claudine/lib/tests/l1/boundary_lint.rs
    - claudine/lib/tests/l1/lifecycle_control_flow_spike.rs
    - darkmatter/cli/tests/common/fixture.rs
    - darkmatter/lib/src/lifecycle/control.rs
    - darkmatter/lib/src/lifecycle/control/tests.rs
    - darkmatter/lib/src/lifecycle/executor/host.rs
    - darkmatter/lib/src/lifecycle/executor/outcome.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/policy/tests.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/markdown/compose/subtree.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
    - darkmatter/lib/tests/l1/lifecycle_run_protocol.rs
    - prompts/_fix/cycle.yaml
    - prompts/_fix/fix-review.yaml
    - prompts/_fix/handler.md
    - prompts/_implement/implement-plan.md
    - prompts/_implement/implement-review-findings-plan.md
    - prompts/_implement/implement-review.md
    - prompts/_implement/implement-suggestions.md
    - prompts/_implement/review-findings-plan.md
    - prompts/_implement/summarize.md
    - prompts/_reviews/feature-review.md
    - prompts/_reviews/human-rulings.md
    - prompts/_reviews/review-implementation.md
    - prompts/_reviews/review-plan.md
    - prompts/_reviews/review-spec-inline.md
    - prompts/_reviews/suggestion-review.md
    - prompts/complete.yaml
    - prompts/implement.md
    - prompts/plan.md
    - prompts/pr.md
    - prompts/review.md
    - prompts/slow.md
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
documentation:
    - biscuit-file/docs/topics/file-references.md
    - biscuit-file/docs/dependencies.md
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/architecture.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - .claude/skills/os/macos.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/inline/fm-interpolation.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/side-effects.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - simplified-schema/docs/topics/language/types.md
    - .claude/skills/biscuit-file/references/file-references.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/os/SKILL.md
completed-phase: 5
implemented: true
---

# Repository-relative spelling for resolved file values

## Summary and Definition of Done

Implement the [specification](./spec.md) by carrying a selected local file alongside the string that describes it. In a run launched from `/work/repo`, `spec=mod.md` supplied from `/work/repo/sub` exposes `sub/mod.md` in effective frontmatter, comparisons, prose, and shell arguments. A typed file operand still selects `/work/repo/sub/mod.md` when the receiving document has a shadow at `docs/sub/mod.md`. A plain string containing `sub/mod.md` still follows the receiving document's lookup rules.

- Both compose CLIs compare selected files to all four launch-checkout Git lists using the same spelling. Eager caller, document, default, and `with:` values agree. Caller lazy values bind without requiring a file. Document-owned lazy values retain their authored text. Printed Markdown and Markdown in a data report show the same effective values.
- Direct copies and child calls retain the selected path through nested values, collection reordering, runtime writes, retry, resume, and loop reuse. Overwrites and deletions update both channels. Selected paths take the existing admission and containment checks on each use. Preflight, reference checking, and execution agree on the target for the same occurrence.
- Structured writes emit a reference verified from the destination. Free text uses the visible spelling. A failed projection or root check leaves the destination and live state untouched. Authors can handle the new write failure through `err.code` and DMLS knows its detail fields.
- L1 tests exercise the public behavior, including a native Windows drive-letter reference and Git membership, linked worktrees, separate checkouts, and a symlink escape. Update the canonical docs, regenerate the shipped artifacts and context catalog, and publish caller skills. The final implementation log records the commands, results, and any missing environment evidence for the review that follows implementation.

### Refreshed on 2026-12-08 after event-templates closed

This plan was committed on 2026-12-07, before
`2026-12-05-event-templates-own-their-messages` finished. Every file, symbol,
test, recipe, and package this plan cites was checked in the tree of
2026-12-08 and still exists as described; `biscuit-file/lib/src` has not
changed since 2026-12-03, and no shipped prompt shell consumes a file
parameter (Rule 13). What the refresh changed:

| Change in the tree | Effect on this plan |
| --- | --- |
| Refusals are typed: `ExpressionError::failed` and `functions/fs.rs::expression_other` take a `FunctionFault`, lifecycle actions fail through `lifecycle/executor.rs::StackExecutor::action_fault` with an `ActionFault`, and SimplifiedSchema keywords raise through `format::raise` with a `KeywordFault` (`MatchKeyword::validate` raises `KeywordFault::MatchArm`) | Rules 6 and 8 keep those typed faults on every path they reroute and give any new refusal a typed fault |
| `value_origin.rs` gained `Supplier::facts()` and `SupplyFacts`, which write the supplier members (`setter_argument`, `supplier_action`, `supplier_key`, `supplier_event`) that `parameters/malformed-path` declares | Rule 4's event takes its supplier facts from them |
| A template owns its whole message and a closed `$schema.detail`; a code is registered in `classification_table.rs` as well as `catalog::ACTIVE_CLASSIFICATIONS`; each producer's facts are listed in `PRODUCER_CONTRACTS` with a proof test | Rule 12 names every step for the new code, and Rule 4 lists its new producer |
| `user_events/embedded_templates.rs` is generated by `just user-event-catalog --write` in `darkmatter/`; root `just shipped-schemas` does not write it | Rule 12 and Catalog Artifacts run that recipe first |
| `darkmatter/{lib,cli,dmls}` and `claudine/{lib,cli}` each have a `tests/l1/located_diagnostic_guard.rs` table that must list every production construction of a located position | Rule 12 and Lifecycle Effects update the table for the site they place |
| `ValidationProblem` gained `validator_words_end` and `supplier` | Rule 6's diagnostic reconstruction keeps both |

`2026-12-05-built-in-schema-registration` moves
`darkmatter/schemas/partials/` to `darkmatter/registration/partials/`. When it
is implemented first, Catalog Artifacts edits `context-variables.yaml` there.

## Phase 1 — Establish File Identity

### Necessary Rules

1. **Keep one runtime representation.** Add `FileValue`, `FileValueBindings`, and `EvaluatedValue` under `darkmatter/lib/src/markdown/compose/file_values.rs` and re-export the opaque types and the existing `value_origin::ValuePathSegment` from `markdown::compose`. `FileValue` holds the selected local target, captured `FileResolutionContext`, reference as authored, supplying property/site, and eager or planned-lazy mode. `FileValueBindings` indexes leaves by typed `ValuePathSegment` paths. `EvaluatedValue` pairs a `serde_json::Value` with bindings relative to it, including an empty path for a scalar. Expose the JSON value for text and serialization, the binding at a path for operands, and selection, prefixing, replacement, and filtering for state operations. Keep the bindings sparse and empty by default. Replace `CallerFileOrigins` and `with_caller_file_origins` in `expression/resolve_ctx.rs`, `ComposeReport`, `claudine/lib/src/composition/{types.rs,prepare.rs,sequence/document.rs,sequence/expr.rs,sequence/formal.rs,sequence/source.rs}`. The existing caller record already has the selected path and origin. `SharedFrontmatter` provides the copy-on-write state boundary. Neither a second presentation map nor a scan for equal strings can represent two equal-looking occurrences with different paths.
2. **Expose the selected entry from the resolver.** Add `biscuit_file::SelectedLocalTarget` with accessors for absolute entry path and `RootProvenance`, and with `check_containment()` and `probe_file()` using the captured boundary and raw reference. Expose the selection from `DetailedResolution::selected_local_target()` and add `FileReference::plan_local_target(&FileResolutionContext)` for a no-existence-probe, authoring-base-first selection. Use the existing `candidate_boundary`, `validate_lexical`, `validate_containment`, and `probe_candidate` in `biscuit-file/lib/src/file_reference/resolve.rs`. Retain the typed repository/tree boundary on both direct and recursive selections, including after environment interpolation. The planning entry does lexical checking only and rejects recursive and non-local references. Leave `plan_target` and `candidate_plan_with_order` in place for their existing callers. `DetailedResolution::matched_path` is lexical and already preserves the symlink entry, while `resolve_direct_core` and `resolve_recursive_core` enforce boundaries before following a candidate. Keep the selected path as a `PathBuf` through typed operations so it never has to be parsed back from the displayed text or sent back through a candidate search.
3. **Project against the launch checkout.** Use the root from `ComposeRequest::resolution_context().launch_scope()` and its launch observation, independent of `source_file_context` and `SourceDerivation::OwnRepository`. In `context/request.rs`, add a read of the roots already held by `SourceRepositories`, including the input origin's captured checkout, and treat the deepest known checkout owning the selected entry as its owner. Seed the memo from the frozen launch scope and keep normal source admission as the source of foreign roots. Use `biscuit_file::PathIdentity::strip_prefix` against the launch spelling and a known canonical root alias. Reuse root aliases observed by existing containment/source admission. On an eager lexical miss during execution, memoize the canonical launch root and compare the candidate's ancestor spellings to that root, preserving the suffix from the original candidate. A lazy or passive projection uses only the aliases already in the memo. This does no new checkout walk or Git status/index read. Use the selected path's suffix so root normalization preserves the entry components and case. Qualify an origin's checkout only when it contains the selected entry. Use an absolute spelling for a different known checkout, a path outside the launch root, and a run with no checkout. Keep the symlink entry name even when its target lies elsewhere. `names_another_repository` and `SourceRepositories::own_repository_derivation` distinguish nested roots, and `compose/context/capture/changes.rs` receives the same launch view for `ctx`.
4. **Make separator conversion faithful.** Add `biscuit_file::faithful_path_text(&Path) -> Option<String>` in `path_text.rs`. On Unix, use the UTF-8 native text verbatim because `/` already separates components and `\` can be filename data. On Windows, use the existing `dunce` prefix reduction and slash rendering for reducible paths and native text for irreducible prefixes. Leave the existing display helper `to_forward_slash_string` and its callers intact. File-value projection uses this helper and reports a typed malformed file-reference parameter for a selected path that cannot be expressed as UTF-8, using the existing `parameters/malformed-path` event with the original reference, property, and a `non_utf8_selected_path` failure token. That template's `$schema.detail` is closed: send the token in its declared `failure` string with a `reason` its enum declares (add a value there only when none fits), take the supplier members from `Supplier::facts()`, and list the projection as a producer in `user_events::producer_contracts::PRODUCER_CONTRACTS` with its proof test. Use the helper for the four lists at `capture/changes.rs::populate_file_changes`, retaining their existing UTF-8 replacement behavior for previously unrepresentable Git names, sorting, and membership. Filter dirty source entries by the original `Path` before formatting. The Unix backslash behavior is explicit in `path_text.rs::unix_literal_backslash_in_a_filename_is_converted`. `changes.rs` currently renders native strings, and its package-change logic is separate. Keep `ctx.cwd`, root values, `absolute()`, and link destinations on their existing contracts.
5. **Resolve before a dependent expression consumes the value.** Extend `schema_validation.rs::prepare_caller_projection` and the existing selection logic (`select_file_mode_on_path`, `project_root_arm_caller_values`, and `EffectiveSchema`'s recursive rewrite walk) into one composition binding pass. Reuse `schemas/rewrite.rs`'s recursive field, `$ref`, list, and union walk for document/default candidates. Use eligible literals and selected defaults before pass 1 in `pipeline/mod.rs::prepare_document`. Use the document source context for literal values and inline defaults. Use the named declaration's source context for a referenced, imported, or trigger-schema default, derived from `FilledDefault::applied.origin` and normal source admission. Defaults without a file use the document source. Keep data defaults on their existing `CallerInputRecord::origin` path. `AppliedDefault::origin` already differentiates the declaring named type and the importing schema, and `lib/tests/l1/data_defaults.rs` covers the distinct data-default anchor. Bind a newly concrete eligible leaf before the frontmatter dependency graph releases its consumers in `frontmatter_interpolation.rs::interpolate_frontmatter_impl`. After shell, bind eager outputs before their deferred dependents run. Select files against the effective schema and the raw or selected operands, then expose the spelling. Preserve pending keys and the post-interpolation/post-shell verdict and stability check. For unresolved root-union discriminators, bind only file leaves selected consistently by the surviving arms. When the discriminator becomes concrete, bind newly selected leaves and release dependents through the same dependency graph. A cyclic dependency uses the existing interpolation-cycle behavior. Reuse one preparation's successful selection for identical occurrence, input, origin, and mode across these checkpoints. `prepare_document` already preprojects callers, `ensure_projection_stable` guards changes in applicable arms, and the eager document rewrite currently occurs too late for the `dirty` example.
6. **Keep validation on the selected operand.** Judge file constraints, including `match(...)` on a root union, using the selected path and its originating context. Preserve the value and origin supplied to all ordinary text constraints, diagnostics, and completion. Preserve the established matching rules for missing lazy targets and retain the selected path when a live binding reaches a stricter receiving schema. Add `simplified_schema::validate::with_selected_file_values` around each synchronous validation of the exact instance, including validation of temporary root and property-arm instances. Take entries by JSON Pointer with selected target, origin, and the current preparation's regular-file evidence. Index the borrowed buffers of the bound string leaves for the duration of that call, using their address only as an opaque key. The pinned `jsonschema` 0.55 `Keyword` callbacks receive a borrowed node without an instance path, and its Serde adapter borrows the original string for custom formats. Use the existing scoped guard pattern of `with_unverified_file_checks` to restore the index after nested calls, including unwinds. Look up the occurrence in `format.rs::register_darkmatter_formats_with` and `file_match.rs::MatchKeyword::check` before ordinary resolution, with passive mode first. Keep the typed refusals those keywords raise through `format::raise` (`KeywordFault::MatchArm` for `match(...)`), and raise any new keyword refusal the same way. For diagnostic reconstruction, use the validation error's instance pointer and the same selected operand result, and keep each problem's `evidence`, `validator_words_end`, and `supplier`. Delete the text-keyed `CallerOrigins::with_supplied_values` escape hatch and retain the top-level origin API for ordinary callers. Keep compiled validators reusable by schema and validation context. Do not cache live existence verdicts across preparations. Remove `CallerProjection::authored_copies` and the now-unused presentation map from `EffectiveState`, `EffectiveStateBuilder`, and `interpolation/evaluator.rs`. Drop the map wiring in `pipeline/mod.rs` and `inline/interpolation.rs` and the native caller write-back in `run_with_registry`. For an inherited binding, keep the selected target even when the receiving schema treats it as plain data. A receiving `file(eager)` applies its regular-file checks to that target. A new ambiguous file-or-string value, a plain string, absent, and null generate no binding. `CallerProjection` currently uses equality of supplied strings as a copy heuristic, and `project_root_arm_caller_values` already routes match checks through selected candidates. Keep `EffectiveSchema::normalize_frontmatter` and `rewrite_eager_file_values` as explicit value-only normalization APIs with their existing contract for standalone callers and idempotence tests. Composition shares their schema walk, but no longer calls that writer or promises its anchor for effective frontmatter.
7. **Carry occurrences through evaluation and writes.** Make `expression::evaluate_with_bindings` the tracked entry point and keep `evaluate` as the JSON projection of the same evaluator. Use `EvaluationLookup`, `ResolvedBinding`, `ScopedLookup`, and `LexicalScope` to take bindings from the selected document or local value. Member selection, indexing, parentheses, the returned arm of `?:`, `||`, and `try`, constructors and spreads transfer the corresponding descendants. `map` transfers the result at the output index and `filter` transfers the retained item at its new index. Apply the same rule to collection blocks and their lexical locals. String transforms and completed text templates produce plain text. For `frontmatter_interpolation.rs::rewrite_value`, a whole-value expression copies bindings and mixed text clears them. For `util.rs::prepare_frontmatter_for_compose`, `context/effective_state.rs::deep_merge`, `setters.rs::apply_setter_plan`, `SharedFrontmatter`, and host state, use the merge/write winner at each path. An ordinary write, even with equal text, clears the replaced subtree. Array append, prepend, filter, and reorder reindex by the operation's input positions. Only `fm` and document/local bindings may carry document metadata. `evaluate_selection` already finds the selected member, `evaluate_caller_file_argument` currently special-cases one argument, and `SharedFrontmatter::get_mut` and `get_or_insert_with` expose mutable values that can otherwise leave stale metadata.
8. **Use the existing operation gates.** In `expression/functions/fs.rs` and `expression/data/load.rs`, consume a selected target at the actual file parameter. Preserve value-only path and string functions. The file-aware dispatch set includes the seven named functions in the spec plus `try_frontmatter`, `markdown_title`, `markdown_body_empty`, and `validate_schema`, which share `load_markdown`. `functions/composition.rs::as_markdown_fn` accepts content text and continues to consume the spelling. Its nested composition inherits the tracked parent scope through `nested.rs`. Route `lifecycle/executor.rs::call_with_operand_values` to the same tracked-argument dispatch because it invokes context functions outside the ordinary evaluator. Keep argument binding, return contracts, absence, remote policy, and data/read tracing. Keep the typed fault each rerouted failure carries (`FunctionFault` on an `ExpressionError`, `ActionFault` through `StackExecutor::action_fault`), and give a new refusal a typed fault, never message text alone. Apply `ReadGate`, editor admission/observation, and passive deferral before touching the target. `absolute()` uses the selected path with its existing absolute contract, `relative()` applies its existing projection from the consumer site, and `link()`/`code_link()` retain absolute destinations and the established label rules. Bound lazy existence observes only its selected candidate. Pass checked paths to the existing lifecycle mutation and directive/site checks as well as rechecking the selecting reference's boundary. `resolve_detailed_with_presence`, `ReadGate`, `effects/fs_write.rs::ensure_within`, and `transclusion/resolver.rs::admit_local_target` provide distinct gates. Retaining the selected path grants no filesystem permission.
9. **Key reuse by occurrence and execution inputs.** In `compose/directive_targets.rs::rewrite_directive_targets`, retain a whole-value target's binding alongside the deferred/re-written directive occurrence. Keep surrounding target syntax and trailing selectors handled by their existing grammar. Where a target expression constructs a new string, retain the ordinary text lookup. `preflight/collect.rs::collect_document`, `reference/graph.rs`, `reference/validate.rs::validate_graph_contents`, and `transclusion/engine.rs` share that target input and resolver. Keep canonical target identity for cycles/caches and the selected entry and opening context for child lookup and diagnostics. Include typed bindings and their origins in `context/options.rs::GraphIdentityEncoder` input for reuse across inherited values, and in the preflight visit/cache identity where two same-text scopes can read different files. Use the existing identity encoder and `biscuit-hash`. The older raw-text target cache in `transclusion/engine.rs` applies only to literal targets. Computed targets use the existing occurrence and iteration keys. Honor unresolved, deferred, and changed-target findings at the existing reference and approval boundaries.
10. **Use one child-state rule.** Carry bindings with the values that the current precedence admits. The child starts with its own frontmatter. `isolated` is the only property-level inheritance exclusion. Keep `ctx`/host-owned namespaces and sequence control/declaration fields in their existing channels. Their separate channels keep them outside inherited application state. In `sequence/caller_values.rs::called_layers`, remove value-equality inference for file identity and preserve defined versus default precedence. Treat an explicit `with:` as a replacement even when equal in text. Give a new literal or computed path the context of the document writing the overlay. In `called_layers`, pass `caller_origin` to `CallerInputRecord::new` for explicit values. The current call passes the receiving `origin`. Inherit a projected file's original selection across transclusion, `proxy`, `prep`, compose, prompt, sequence, and group calls, including inline and referenced containers. Reuse the same filtering and overlay semantics for planning and execution. `transclusion/engine.rs::inherited_child_options`, `lifecycle/executor.rs::resolve_with_overlay`, and Claudine's `called_layers` are the current handoffs. A referenced sequence already has its own declaring source via `sequence/document.rs` and `sequence/source.rs`. Preserve the raw `CallerInputRecord` for a fresh preparation of the original input, and pair live runtime writes with their own metadata. At retry or loop re-entry, retain the live overlay's binding and reread the fresh document. Reclassify original caller inputs from their raw record when the active schema requires fresh preparation. A runtime replacement gets its own winning value and provenance.
11. **Verify stored references at the destination.** In `lifecycle/executor.rs::dispatch_side_effect`, resolve and authorize the destination first, then project the structured value before calling a writer. Reuse ordinary source admission to derive the destination context (including a known nested repository and a new file's parent). For a selected entry in that destination checkout, try its checkout-relative text, then `&/` plus that text. Accept only the same selected entry under `FileReference` from the destination. Require normal lookup of an existing file to select that entry. For a missing lazy file, require normal lookup to find no file and the same authoring-base-first plan to select the intended entry. Apply the saved candidate's containment checks before the write. Compare selected entry paths with `biscuit_file::PathIdentity`, preserving the symlink name. Put the three-form writer in `biscuit-file/lib/src/file_reference/portable/evaluate.rs` as `reference_for_stored_file`, sharing the candidate verification step from `verify` with the resolver's selected-path checks. Keep `PortablePath`'s general strategy unchanged because it uses other fallback orders and currently emits `&path`. Cross-checkout values use faithful absolute text immediately. Verify the absolute form with the same lookup or planning rule. Apply leaf-by-leaf to `set_frontmatter`, `merge_frontmatter`, `append_frontmatter`, `prepend_frontmatter`, and `append_jsonl`. Keep `ensure_file` content, `append_line`, editor text, and `http_post` body on the existing text path. Add path-taking internal effect entry points in `effects/verbs.rs` so a checked selected target reaches `load`, `save`, and append guards as `&Path`. Keep the public string entry points for existing callers. For a successful write to the active document, mirror the original live value and its bindings, including correct array indices. `mirror_frontmatter_mutation` already separates writing from the live-state update. Keep its verb semantics and the host's existing template escaping for structured data. Never use pathname projection as the mutation-root check.
12. **Register one specific persistence failure.** Add `EffectError::UnrepresentableFileReference { destination: PathBuf, property: String, reference: String }` and the event `system/file/unrepresentable-reference` at `darkmatter/user-events/system/file/unrepresentable-reference/event.md`. Supply `detail.destination`, `detail.property` (JSON Pointer relative to the structured payload), and `detail.reference` (the authored file reference). Register the code in `user_events/classification_table.rs` and list it in `user_events/catalog.rs::ACTIVE_CLASSIFICATIONS`. Write the template with `title`, `severity`, a closed `$schema.detail` declaring exactly the facts the producer sends (the three above), an `example`, a `detail-usage` entry for each fact the message does not print, and a body that writes the whole message. Route the error through `darkmatter/lib/src/user_events/execution.rs::effect_error` and add the code and its facts to that producer's `PRODUCER_CONTRACTS` entry and proof test, with the action's authored site as `err.location`. Account for that site in the crate's `tests/l1/located_diagnostic_guard.rs` table where it adds or changes a located-position construction. Then run `just user-event-catalog --write` in `darkmatter/` (embedded template inventory, classification partial, gallery fixture) before root `just shipped-schemas`, and add the code to `darkmatter/docs/errors/user-events.md`. Use the registered event machinery for both CLIs and DMLS. `parameters/malformed-path` describes malformed input and `system/file/not-writable` describes a failed write. Here the bound input is valid and projection refuses it before I/O that changes state. Add a failure handler example and test code and detail completion/validation under a matching guard in `darkmatter/dmls/tests/l1/registered_error_codes.rs`.
13. **Use spelling for shell arguments.** The frontmatter shell stages, structured shell templates, body `::shell`, lifecycle shell/`set`, and sequence task shell render the same visible strings. `absolute(spec)` is the opt-in for an argument read from another working directory. Retain existing shell cwd, literal/typed template mode, exact-text approval, and deferred-command behavior. The planning audit of authored shell sites in `prompts/`, `darkmatter/prompts/`, and `claudine/prompts/` found no shipped command consuming a schema-selected file parameter. In particular, `prompts/_implement/implement-plan.md` shells use `ctx.repo_root`, `commit-message`, or literal arguments. Its `spec` and `plan` references there are data, prose, or file operands. The PR prompts' `report` references are messages and file actions. No shipped shell command requires migration. Add a below-root migrated command to the integration fixture and use it in the docs. Keep shell authorization keyed by the rendered bytes and existing execution scope. `claudine/lib/src/composition/preflight/tests.rs::caller_file_origins_do_not_partition_the_exact_command_approval_cache` pins this distinction from reference graph identity.
14. **Use direct verification.** No spike is scheduled. The spec supplies the old runtime observations, and the resolver, request-root, output, and approval seams are established by the code above. Use existing work counters and preflight tests to assert reuse and lack of additional passive probes. No benchmark, new CI work, or broader performance sample is part of this fix. The input robustness matrix does not apply because the implementation starts at decoded frontmatter and existing file-reference and schema validation interfaces. The JSONL change projects data before an existing writer. Prefix new acceptance integration test names `file_value_` so native Windows and WSL2 can run the same portable subset. No loader, parser grammar, deserializer, or configuration field changes. Cover the shared value validator through the public APIs with present, absent, explicit null, wrong scalar or nested leaf type, empty path, lazy missing, eager missing, and ambiguous union cases.

### Wave 1

- [x] **Selected Path API**
  - Implement the resolver selection, boundary recheck, and faithful text API from Rules 2 and 4 in `biscuit-file`. Add focused tests for the lexical winning path, wrong entry kind, missing planned path with a later shadow, recursive selection, boundary recheck following a link, Unix literal backslash, and Windows disk and verbatim forms. Use the existing selected-path and boundary fixtures in `file_reference/resolve.rs` and `path_text.rs`.
  - Verify the older convenience and candidate ordering tests along with the added cases. Keep producer paths distinct from canonical paths used for boundary checks.

- [x] **Occurrence State**
  - Add the Darkmatter types and occurrence operations from Rules 1 and 7. Update `context/shared_frontmatter.rs` with a binding-aware insert, removal, and whole-value snapshot. Make ordinary insert and mutable access drop metadata for that subtree. Keep copy-on-write semantics for branches. Replace raw mutable collection edits that must retain bindings with explicit tracked edits in the corresponding consumer phases.
  - Unit-test nested path escaping, equal string replacement, append/prepend indexing, object merge winners, filtering, and independent branch clones. Work against the agreed `SelectedLocalTarget` shape from the first task. Run dependent compilation after both Wave 1 changes are present.

### Checkout integration

- [x] **Checkout Spelling**
  - After Wave 1, implement the launch projection and Git-list rendering in Rules 3 and 4. Use the captured context and request memo. Test linked worktree roots, a known nested checkout, a sibling checkout, a path outside Git, no checkout, launch-root aliases, and selected symlink entry names. Keep Git list ordering and dirty source filtering covered with representative paths.
  - Checkpoint through `just test-slice` in `biscuit-file/` and `darkmatter/` for the edited resolver, path, and context modules. Each case checks the selected path separately from its display.

## Phase 2 — Bind Values During Composition

- [x] **Tracked Evaluation**
  - Implement Rule 7 in `expression/mod.rs`, `expression/binding.rs`, `expression/iterable.rs`, the collection-block scopes, and the frontmatter and body lookups. Remove `evaluate_caller_file_argument`'s AST-based provenance extraction after the lookup and argument evaluation carry the selected occurrence. Keep the existing absence behavior, lazy evaluation, expression effects, and iteration budget.
  - Exercise nested members, computed indices, shadowing lexical locals, constructor spreads, `map` and `filter` with equal strings at different indices, selected expression branches, and concatenation through the tracked result. Check that ordinary `evaluate` still returns JSON strings with the expected spelling.

- [x] **Schema Binding**
  - Implement Rules 5 and 6 across `schema_validation.rs`, `schemas/rewrite.rs`, `pipeline/mod.rs`, `frontmatter_interpolation.rs`, `util.rs`, `setters.rs`, and the Simplified Schema validation path. Apply bindings as inputs win through merges, defaults, and setters, and return the final occurrence map in `ComposeReport`. Apply the report and accessor rename mechanically at every Claudine caller listed in Rule 1, including the three `PreparedComposition` construction paths in `prepare.rs`. Leave the new host inter-document propagation to Phase 4 so this phase can build independently.
  - Test the public `Markdown::compose_with` path with the dirty expression consuming caller, document, and default values before body rendering, and frontmatter dependencies consuming eager values that become concrete before and after shell. Check a root union with `match(...)`, file-or-string ambiguity, no Git, remote values, a nested default or setter, `isolated` metadata, and missing/invalid values per Rule 14. In `composition_defaults.rs`, give the receiving document and an imported schema colliding schema-default targets and assert that the declaration's file wins. Update native-path assertions and add identity assertions in `data_defaults.rs`, `compose_setters.rs`, and the CLI provenance fixtures. Confirm raw caller text is reused against a fresh schema and a stale projection is rejected by the existing verdict route. Keep `EffectiveSchema::normalize_frontmatter`'s explicit API tests intact.
  - Checkpoint `just test-slice` in `darkmatter/` for the evaluator and binding cases and in `simplified-schema/` for file validation. Check passive validation and completion cases against existing observation counters. This phase must show that effective frontmatter contains the new spelling before file-operand integration.

## Phase 3 — Use Selected File Operands

### Wave 2

- [x] **Expression Reads**
  - Own `expression/functions/fs.rs`, `expression/data/load.rs` and the context-dependent dispatch in `expression/mod.rs`. Route checked selected targets through Rule 8 and use the original reference for diagnostics. Keep `load_data` memo keys and file format detection on the path read. Preserve the `try`/missing behavior, remote arm, `absolute` and link destination contracts, and file read observation order.
  - Add public compose controls with a shadowed `spec`, a same-text plain string, and a missing planned candidate. Assert body text, `contains`, `absolute`, `relative`, `file_exists`, `frontmatter`, `load_data`, `link`, and `code_link`. Ensure missing lazy and guarded/denied paths never probe the shadow. Verify target and error contracts with a virtual editor buffer and the existing slot-grant tests.

- [x] **Directive Targets**
  - Own `directive_targets.rs`, `transclusion/{resolver,code,engine}.rs`, `preflight/collect.rs`, `reference/{graph,validate}.rs`, and graph-key encoding. Implement Rules 8 and 9. Use the same retained target in checked and live paths for `::file`, `::code`, and the existing file-bearing frontmatter directives. At `inherited_child_options` and the nested compose builder, pass the winning state and matching bindings through the existing layer merge. Apply the child schema's isolation using the same composition state rule as other children.
  - Extend `darkmatter/lib/tests/l1/reference_report.rs` and the existing `compose/tests/transclusion.rs` fixture coverage. Assert the graph edge, executed body/code, inherited child `absolute(spec)`, isolated/explicit replacements, source spans, and typed boundary failures. Use two equal text values at distinct iteration occurrences to catch cached target cross-talk and a constructed string to prove old lookup still runs.

- [x] **Lifecycle Effects**
  - Own `lifecycle/executor.rs`, `lifecycle/executor/outcome.rs`, `lifecycle/preflight/shell_walk.rs`, and `effects/`. Carry whole-value `set`, `WithValue`, control targets, and action operands as tracked values through evaluation and binding. In `resolve_effect_path`, `resolve_edit_target`, and `mutation_target`, run the original boundary and mutation-root checks for the selected path. At `dispatch_side_effect`, apply Rule 11 before any writer or live-state change. Emit the event from Rule 12, register its code, template, and facts as that rule lists, and update the located-diagnostic guard table for its site. Update `commit_set` and `mirror_frontmatter_mutation` so write/delete/append/prepend semantics are reflected atomically in the tracked in-memory value.
  - Extend existing `darkmatter/lib/tests/l1/effects_integration.rs` and executor tests. Persist and reread unshadowed relative text, `&/` for an existing shadow, `&/` for lazy planning from a different directory, and an absolute reference for a destination in a nested checkout inside the mutation root. Assert stored text and selected path on reread. Include nested values and JSONL, a write to the active document, an outside-root target, and an unrepresentable structured leaf that leaves the disk bytes and live state untouched. Bind that leaf through an eager recursive basename search under a directory whose literal name is `{{UNDECLARED_FILE_ROOT}}`, with that environment variable absent from the captured context. Each storage candidate contains the literal directory component, which `FileReference` would interpret as an environment expansion. Assert typed failure details from the real lifecycle path.

### Darkmatter integration

- [x] **Read Write Parity**
  - After Wave 2, run the Darkmatter slices for the modified readers, guarded references, effects, and lifecycle. In `darkmatter/cli/src/commands/compose/{combined,lifecycle,initialized}.rs` and `darkmatter/lib/src/lifecycle/{md_host,runtime}.rs`, pair bootstrap and resolved frontmatter with the report bindings through both passive and live execution. Keep plain serialization at the existing `md compose --frontmatter` output seam, including the Markdown carried in a data report.
  - Run L1 CLI coverage through `darkmatter/cli/tests/l1/{compose_value_provenance,compose_transclusion,compose_lifecycle,compose_data_output}.rs`. Assert dry-run/reference-check target parity and the structured write event. Add a proper L1 fixture registration only for a new consolidated module. Leave passive deferrals and shell approval outcomes intact.

## Phase 4 — Carry Bindings Across Claudine Calls

- [x] **Runtime State**
  - Implement the common handoff in `claudine/lib/src/composition/{runtime_state.rs,prepare.rs,lifecycle/mod.rs,types.rs}`. Extend `CallerInputRecord` and `LayeredOverrides` to hold occurrence bindings where their values won. Carry bindings through `RuntimeSnapshot`, lifecycle `commit_set`, temporary overlays and `apply_to`. Keep runtime values out of the serialized session/report data except for their JSON spelling.
  - Feed passive launch, initialization, and post-initialize checks the tracked scope in `composition/preflight.rs`, `composition/initializer_writes.rs`, `claudine/cli/src/commands/{compose/prep.rs,document_check/}`, and the wrap preparation seams. Reuse ordinary write inference for literal targets and the tracked operand for values the passive scope can establish. Preserve deferrals for unavailable inputs.

### Wave 3

- [x] **Sequence Calls**
  - Own `claudine/lib/src/composition/sequence/`. Implement Rule 10 at `caller_values.rs::called_layers`, `document.rs`, `formal.rs`, `source.rs`, `preflight/{mod,inputs}.rs`, `expr.rs`, and `task/{mod,sequence,group,templates}.rs`. Carry tracked values through computed rows/lexical inputs, `PromptCallInputs`, planned task arguments, and `call_layers_with_writes`. Pass the declaring scope's origin for relative values authored inside referenced sequences. Keep parallel leg write isolation and existing branch merge ordering.
  - Use the same typed overlay construction for preflight and execution. Assert inline/referenced parity, receiving shadow behavior, default versus explicit input precedence, explicit supply of an isolated value, and same-text replacement after a group state merge. Extend `claudine/cli/tests/l1/{sequence_dry_run_parity,sequence_containers,with_file_provenance}.rs` and use the existing fake provider fixtures.

- [x] **Control Calls**
  - Own Claudine's remaining runtime and CLI adapters in `composition/{looping/engine,lifecycle/runtime}.rs`, `cli/src/commands/compose/{prep,loop_run}.rs`, and `cli/src/commands/wrap/{composition/pipeline,harness_orch/{loop_control/{proxy,control_dispatch},prompt,types}}.rs`. Consume the shared handoff from Runtime State for `proxy` and `prep`. Carry live binding metadata in `pending_retry_overlay` and the active attempt/iteration snapshot. Preserve resume's lack of a `with:` overlay, replace retry overlays per attempt, and keep the live binding through re-entry until a real write displaces it. Feed `StackControl` the typed target and checked opening context from Darkmatter.
  - Extend `claudine/cli/tests/l1/{lifecycle_prep,loop_cli,retry_unknown_agent,preflight_execution_parity}.rs` using hermetic fake providers. Cover inherited proxy and prep with a shadow, a fresh retry or loop preparation retaining a bound file with a shadow, resume retaining the active binding, and an equal-text plain write clearing identity. Assert passive and runtime selection and keep existing approval and no-launch checks.

### Claudine integration

- [x] **CLI Contract**
  - After Wave 3, share a fixture shape across both compose CLIs using their own `CliProcessFixture` and isolated Git directories. From the launch root and a subdirectory, supply implicit, explicit, and absolute references to the same dirty file, and assert a clean control, the staged/untracked/dirty-source lists, and identical effective/printed frontmatter. Use fake argv capture for a launch-root shell receiving `sub/mod.md` and a below-root shell receiving `absolute(spec)`. Check authorization and the actual execution arguments through the L1 shell template/preflight fixture path. Run `just test-slice` in both areas for these entry-point tests.
  - Add a native Windows drive-letter membership test that creates its own checkout and compares Git's forward-slash path to the displayed value. Reuse the existing Git fixture and L1 gating. Use a Unix symlink escape and positive selected-entry test alongside this platform-specific Windows acceptance case. No test opens a terminal or browser window.

## Phase 5 — Publish and Verify

### Wave 4

- [x] **Author Documentation**
  - Update `darkmatter/docs/topics/{schemas/definition,frontmatter,darkmatter-expressions,side-effects,transclusion}.md`, `darkmatter/docs/topics/lifecycle/error-handling.md`, and `darkmatter/docs/cli/{compose,data-contracts}.md`. Show a dirty comparison, a typed read, a below-root shell using `absolute(spec)`, a shadow-safe structured write and `err.code` handler, and the printed-copy limit. Include a brief diagram in the lifecycle or transclusion topic showing selection, inheritance, and the consumer path check.
  - Update `simplified-schema/docs/topics/language/types.md` to describe parsing and validation and point to Darkmatter for effective text. Update `claudine/docs/topics/{composition,flow-control/{flow-control-reference,sequences,looping}}.md` and `claudine/docs/cli/sequence.md` with the receiving-shadow example and inline/referenced parity. Update the Darkmatter, Claudine, and Simplified Schema area READMEs as overviews. Update the repo skill topics `.claude/skills/{darkmatter/compose,claudine/SKILL,os/SKILL}.md` and the affected caller sources under `darkmatter/docs/use-skills/{use-darkmatter,use-dmls}/` and `claudine/docs/use-skills/use-claudine/`. Include the biscuit-file resolver API in its reference and repo skill since the new API is public.

- [x] **Catalog Artifacts**
  - Update the four descriptions in `darkmatter/schemas/partials/context-variables.yaml` (under `darkmatter/registration/partials/` once `2026-12-05-built-in-schema-registration` has moved it). In `darkmatter/` run `just user-event-catalog --write`, which regenerates the embedded template inventory, the classification partial, and the gallery fixture for Rule 12's new event. Then from the root run `just shipped-schemas`, which builds in dependency order and writes the shipped schema artifacts and Claudine's lifecycle artifact, and finish with `just user-event-catalog --check` in `darkmatter/`. Use the freshly built `md schema about --verbose --output markdown` context catalog to replace the marked block in `darkmatter/docs/topics/state-management/context-variables.md`. The `darkmatter/cli/src/commands/schema/about.rs` equality test is the byte-level check for the block.
  - Add the DMLS assertions specified in Rule 12 to `registered_error_codes.rs`, covering completion and validation of the code and all detail fields as well as a misspelling. Use the regenerated registry and the same guarded `err` view an author uses. Run the DMLS registered-code and generated catalog slices after the artifacts are present.

### Completion checks

- [x] **Final Evidence**
  - After Wave 4, run `just publish-skills` in `darkmatter/` and `claudine/` and verify that the composed caller skills render the examples as literal examples. Keep source changes in this worktree. In `biscuit-file/`, `simplified-schema/`, `darkmatter/`, and `claudine/`, run `just build`, `just test`, and `just lint` with their canonical area features. Run `cargo check --all-targets -p biscuit-file -p simplified-schema -p darkmatter -p darkmatter-cli -p darkmatter-lsp -p claudine -p claudine-cli -p claudine-gen`, including the existing normalization benches. Compile the unchanged direct consumers of the touched Darkmatter API using `cargo check -p messenger -p messenger-cli -p playa-cli -p sniff-detection-cli -p biscuit-terminal-cli -p biscuit-icon-cli -p research -p biscuit-speaks-cli` with package IDs from the manifests. No workspace-wide build or test gate.
  - Use the configured Windows rig for the native drive-letter fixture with `./scripts/cross-check.sh --os windows darkmatter -E 'test(/(^|::)file_value_/)'` and `./scripts/cross-check.sh --os windows claudine -E 'test(/(^|::)file_value_/)'`. Run the same commands with `--os wsl` for WSL2. Invoke the script directly so the shell preserves the filter as one argument. The root Just alias expands its variadic arguments into unquoted shell text. Run the rigs sequentially per the OS skill. Follow the current normal CI schedule for the remaining cross-platform coverage. A rig failure gets the repository's matching-host diagnosis and a retry of the failed slice for a transient runner failure. Record an unavailable rig as missing evidence after using the documented non-interactive recovery, and continue independent verification. Keep test tier and CI configuration intact.
  - Review the eight spec acceptance criteria against concrete tests, including public results for same-text operands, missing lazy behavior, isolated values, round-trip writes, and the data report. Check the diff for unmanaged generated changes, stale native-effective-path promises, stale binding accessors, and any new work outside the owned paths. Record contract/API decisions and actual verification in `implementation-log.md`. Mark all completed tasks in the plan. The final outcome is implementation complete and ready for review.