---
kind: plan
area: claudine
total-phases: 7
created: 2026-11-23
status: planned
phase: 8
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/seq.yaml
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_exclusive_executable.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_exclusive_executable.snap
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/document_class.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/model.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/reserved.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/schema_key_parity.rs
- claudine/lib/tests/l1/task_grammar.rs
- claudine/registration/sequence.yaml
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/compose/expression/call_binding/translate.rs
- darkmatter/lib/src/markdown/schemas/about.rs
- darkmatter/lib/tests/l1/meta_schema_phase3.rs
- simplified-schema/lib/generated/shipped.json
- simplified-schema/lib/src/lib.rs
- simplified-schema/lib/src/resolve.rs
- simplified-schema/lib/src/resolve/recursive.rs
- simplified-schema/lib/src/schema/export.rs
- simplified-schema/lib/src/shipped/registry.rs
- simplified-schema/lib/src/simplified/convert.rs
- simplified-schema/lib/src/simplified/grammar.rs
- simplified-schema/lib/src/simplified/mod.rs
- simplified-schema/lib/src/simplified/narrowing.rs
- simplified-schema/lib/src/simplified/serialize.rs
- simplified-schema/lib/src/simplified/types.rs
- simplified-schema/lib/src/validate.rs
- simplified-schema/lib/tests/l1/isolated_constraint.rs
- simplified-schema/lib/tests/l1/main.rs
docs_updated_during_phase_1:
- claudine/docs/cli/sequence.md
- claudine/docs/topics/flow-control/sequences.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/claudine/cli-reference.md
- .claude/skills/claudine/module-map.md
- .claude/skills/claudine/SKILL.md
- .claude/skills/simplified-schema/SKILL.md
- claudine/docs/use-skills/use-claudine/sequences.md
packages:
- simplified-schema
- darkmatter
- claudine
- claudine-cli
- darkmatter-lsp
- darkmatter-cli
- sniff
source_files_during_phase_2:
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/lifecycle/tests/nested_span.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/registration/document.yaml
- claudine/registration/formal-sequence-file.yaml
- claudine/registration/inline-composition.yaml
- claudine/registration/linking.yaml
- claudine/registration/sequence-document.yaml
- claudine/registration/shared.yaml
- darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/nested.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/pipeline/phases.rs
- darkmatter/lib/src/markdown/compose/preflight/collect.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/compose/util.rs
- darkmatter/lib/src/markdown/compose/value_origin.rs
- darkmatter/lib/src/markdown/reference/graph.rs
- darkmatter/lib/src/markdown/schemas/isolated.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/lib/tests/content_policy_fixtures/mod.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/data_defaults.rs
- darkmatter/lib/tests/l1/isolated_inheritance.rs
- darkmatter/lib/tests/l1/isolated_keys.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/meta_schema_phase5.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/schemas/partials/fm.yaml
- simplified-schema/lib/src/simplified/types.rs
docs_updated_during_phase_2:
- claudine/docs/cli/sequence.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/composition.md
- darkmatter/docs/schemas/darkmatter-schema.md
- darkmatter/docs/topics/frontmatter-recursion.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/compose.md
source_files_during_phase_3:
- claudine/docs/providers/catalog.json
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/providers/overrides/kilo.yaml
- claudine/docs/providers/overrides/pi.yaml
- claudine/gen/tests/fixtures/generated-artifact-baseline.json
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/src/invocation_context.rs
- claudine/lib/src/invocation_context/document_environment.rs
- claudine/lib/src/json_duplicates.rs
- claudine/lib/src/lib.rs
- claudine/lib/src/provider/antigravity/behavior.rs
- claudine/lib/src/provider/behavior.rs
- claudine/lib/src/provider/claude/behavior.rs
- claudine/lib/src/provider/codex/behavior.rs
- claudine/lib/src/provider/default_model/cache.rs
- claudine/lib/src/provider/default_model/mod.rs
- claudine/lib/src/provider/default_model/plan.rs
- claudine/lib/src/provider/default_model/read.rs
- claudine/lib/src/provider/default_model/tests.rs
- claudine/lib/src/provider/gemini/behavior.rs
- claudine/lib/src/provider/goose/behavior.rs
- claudine/lib/src/provider/kilo/behavior.rs
- claudine/lib/src/provider/kilo/data.rs
- claudine/lib/src/provider/kimi/behavior.rs
- claudine/lib/src/provider/mod.rs
- claudine/lib/src/provider/opencode/behavior.rs
- claudine/lib/src/provider/pi/behavior.rs
- claudine/lib/src/provider/pi/data.rs
- claudine/lib/src/provider/qwen/behavior.rs
- claudine/lib/src/provider/tests.rs
- claudine/lib/src/provider_overlay/plan.rs
- claudine/lib/src/provider_overlay/tests.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/claudine/module-map.md
source_files_during_phase_4:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/document_check/keys.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/sequence/container.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/resolve.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/seq.yaml
- claudine/cli/tests/l1/compose_caller_file_provenance.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_interactive_session.rs
- claudine/cli/tests/l1/dry_run_launch_hints.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_ownership.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
- claudine/cli/tests/l1/supplied_launch_origin.rs
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/lifecycle/executor.rs
- claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
- claudine/lib/src/composition/looping/container.rs
- claudine/lib/src/composition/mismatch.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/resolve.rs
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/model.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
- claudine/lib/src/composition/sequence/preflight/shape.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
- claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/task/group.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/registration/shared.yaml
docs_updated_during_phase_4:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/providers/dispatch-inventory.json
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_5:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/ownership.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/compose/setters.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/outcome.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/selection.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/document_check/tests.rs
- claudine/cli/src/commands/exec_prep/mod.rs
- claudine/cli/src/commands/exec_prep/tests.rs
- claudine/cli/src/commands/prep_target.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/composition/mod.rs
- claudine/cli/src/commands/wrap/composition/pipeline.rs
- claudine/cli/src/commands/wrap/composition/runner.rs
- claudine/cli/src/commands/wrap/composition/target.rs
- claudine/cli/src/commands/wrap/flags.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
- claudine/cli/src/commands/wrap/harness_orch/mod.rs
- claudine/cli/src/commands/wrap/launch_plan.rs
- claudine/cli/src/commands/wrap/launch_plan/tests.rs
- claudine/cli/src/commands/wrap/mod.rs
- claudine/cli/src/commands/wrap/profile/mod.rs
- claudine/cli/src/commands/wrap/profile/opencode.rs
- claudine/cli/src/commands/wrap/profile/resolve.rs
- claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
- claudine/cli/src/commands/wrap/sequence/container.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/resolve.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/commands/wrap/wrapper_stages.rs
- claudine/cli/src/commands/wrap/wrapper_stages/tests.rs
- claudine/cli/src/main.rs
- claudine/cli/src/output/error_report/tests.rs
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/doc.md
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/doc.md
- claudine/cli/tests/l1/context_construction_guard.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_collection_deferrals.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
- claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
- claudine/cli/tests/l1/dry_run_occurrence_matrix.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovered_warnings.rs
- claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_provider_overlay_home.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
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
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/wrap_compose_exec.rs
- claudine/docs/providers/dispatch-inventory.json
- claudine/lib/src/composition/coordinator/invocation.rs
- claudine/lib/src/composition/hints.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/schema/tests.rs
- claudine/lib/src/composition/select.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/runtime.rs
- darkmatter/lib/src/markdown/compose/mod.rs
- darkmatter/lib/src/markdown/compose/nested.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
docs_updated_during_phase_5:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/output.md
- darkmatter/docs/topics/state-management/context-variables.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/module-map.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_6:
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
docs_updated_during_phase_6:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/research/_TEMPLATE.md
- claudine/docs/research/hooks/_fleet.md
- claudine/docs/research/local-ai/local_runners/_fleet.md
- claudine/docs/research/providers/acp/_fleet.md
- claudine/docs/research/providers/agent-errors/_fleet.md
- claudine/docs/research/providers/agent-logging/_fleet.md
- claudine/docs/research/providers/agent-models/_fleet.md
- claudine/docs/research/providers/agent-permissions/_fleet.md
- claudine/docs/research/providers/mcp/_fleet.md
- claudine/docs/research/providers/memory/_fleet.md
- claudine/docs/research/providers/model-config/_fleet.md
- claudine/docs/research/providers/non-interactive-sessions/_fleet.md
- claudine/docs/research/providers/plugins/_fleet.md
- claudine/docs/research/providers/resume/_fleet.md
- claudine/docs/research/providers/signals/_fleet.md
- claudine/docs/research/providers/skills/_fleet.md
- claudine/docs/research/providers/slash-commands/_fleet.md
- claudine/docs/research/providers/steering/_fleet.md
- claudine/docs/research/providers/subagents/_fleet.md
- claudine/docs/research/providers/system-prompt/_fleet.md
- claudine/docs/research/providers/usage/_fleet.md
- claudine/docs/topics/argv-normalization.md
- claudine/docs/topics/cli-pre-parsing.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/execution-flow.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/frontmatter-properties.md
- claudine/docs/topics/non-interactive-sessions.md
- claudine/docs/topics/pre-flight-checks.md
- claudine/docs/topics/provider-metadata.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/README.md
- darkmatter/docs/topics/compose-requests.md
- darkmatter/docs/topics/schemas/schema-constraints.md
- darkmatter/docs/topics/schemas/schema-triggers.md
- darkmatter/docs/transclusion/fm-transclusion.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
- darkmatter/docs/use-skills/use-dmls/schemas.md
- simplified-schema/README.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
docs_created_during_phase_6:
- claudine/docs/topics/default-models.md
skills_files_updated_during_phase_6:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/architecture.md
- .claude/skills/claudine/module-map.md
- .claude/skills/darkmatter/frontmatter.md
- .claude/skills/darkmatter/schema.md
- .claude/skills/simplified-schema/SKILL.md
source_files_during_phase_7:
- claudine/cli/src/commands/compose/setters.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/tests/common/review_screen.rs
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/seq.yaml
- claudine/cli/tests/l1/context_command.rs
- claudine/cli/tests/l1/contextual_errors.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/lifecycle_edit_action.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/sequence_dry_run_parity.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/level2/level2_sequence_review_screen.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/declaration_writes.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/src/doctor/permissions_tests.rs
- claudine/lib/src/doctor/registration_tests.rs
- claudine/lib/src/provider/default_model/mod.rs
- claudine/lib/src/provider/default_model/plan.rs
- claudine/lib/src/provider/default_model/read.rs
- claudine/lib/src/provider/default_model/tests.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/installed_registration.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/task_grammar.rs
- darkmatter/cli/tests/l1/finding_identity_matrix.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/findings/identity.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/toc_linking/filter.rs
- darkmatter/lib/src/markdown/compose/toc_linking/types.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/config_init.rs
- darkmatter/lib/tests/l1/findings_portable_paths.rs
- darkmatter/lib/tests/l1/inclusion_target_sites.rs
- darkmatter/lib/tests/l1/reference_missing_target_class.rs
- darkmatter/schemas/partials/context-variables.yaml
- simplified-schema/lib/tests/l1/shipped_corpus.rs
- sniff/lib/src/programs/windows_shells.rs
docs_updated_during_phase_7:
- claudine/README.md
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/topics/composition.md
- claudine/docs/topics/default-models.md
- claudine/docs/topics/flow-control/sequences.md
- darkmatter/docs/cli/compose.md
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/os/windows.md
- claudine/docs/use-skills/use-claudine/sequences.md
source-code:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/ownership.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/compose/setters.rs
- claudine/cli/src/commands/document_check/keys.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/outcome.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/selection.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/document_check/tests.rs
- claudine/cli/src/commands/exec_prep/mod.rs
- claudine/cli/src/commands/exec_prep/tests.rs
- claudine/cli/src/commands/prep_target.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/composition/mod.rs
- claudine/cli/src/commands/wrap/composition/pipeline.rs
- claudine/cli/src/commands/wrap/composition/runner.rs
- claudine/cli/src/commands/wrap/composition/target.rs
- claudine/cli/src/commands/wrap/flags.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
- claudine/cli/src/commands/wrap/harness_orch/mod.rs
- claudine/cli/src/commands/wrap/launch_plan.rs
- claudine/cli/src/commands/wrap/launch_plan/tests.rs
- claudine/cli/src/commands/wrap/mod.rs
- claudine/cli/src/commands/wrap/profile/mod.rs
- claudine/cli/src/commands/wrap/profile/opencode.rs
- claudine/cli/src/commands/wrap/profile/resolve.rs
- claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
- claudine/cli/src/commands/wrap/sequence/container.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/resolve.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
- claudine/cli/src/commands/wrap/wrapper_stages.rs
- claudine/cli/src/commands/wrap/wrapper_stages/tests.rs
- claudine/cli/src/main.rs
- claudine/cli/src/output/error_report/tests.rs
- claudine/cli/tests/common/review_screen.rs
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/doc.md
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/seq.yaml
- claudine/cli/tests/l1/compose_caller_file_provenance.rs
- claudine/cli/tests/l1/context_command.rs
- claudine/cli/tests/l1/context_construction_guard.rs
- claudine/cli/tests/l1/contextual_errors.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_collection_deferrals.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
- claudine/cli/tests/l1/dry_run_interactive_session.rs
- claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
- claudine/cli/tests/l1/dry_run_launch_hints.rs
- claudine/cli/tests/l1/dry_run_occurrence_matrix.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovered_warnings.rs
- claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_provider_overlay_home.rs
- claudine/cli/tests/l1/lifecycle_edit_action.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_ownership.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/sequence_dry_run_parity.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_json.snap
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
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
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
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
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
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_exclusive_executable.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_exclusive_executable.snap
- claudine/cli/tests/l1/supplied_launch_origin.rs
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/l1/wrap_compose_exec.rs
- claudine/cli/tests/level2/level2_sequence_review_screen.rs
- claudine/docs/providers/catalog.json
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/providers/overrides/kilo.yaml
- claudine/docs/providers/overrides/pi.yaml
- claudine/gen/tests/fixtures/generated-artifact-baseline.json
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/coordinator/invocation.rs
- claudine/lib/src/composition/document_class.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/hints.rs
- claudine/lib/src/composition/lifecycle/executor.rs
- claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
- claudine/lib/src/composition/lifecycle/tests/nested_span.rs
- claudine/lib/src/composition/looping/container.rs
- claudine/lib/src/composition/mismatch.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/resolve.rs
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/schema/tests.rs
- claudine/lib/src/composition/select.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/model.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
- claudine/lib/src/composition/sequence/preflight/shape.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
- claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
- claudine/lib/src/composition/sequence/reserved.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/task/group.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/declaration_writes.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/src/doctor/permissions_tests.rs
- claudine/lib/src/doctor/registration_tests.rs
- claudine/lib/src/invocation_context.rs
- claudine/lib/src/invocation_context/document_environment.rs
- claudine/lib/src/json_duplicates.rs
- claudine/lib/src/lib.rs
- claudine/lib/src/provider/antigravity/behavior.rs
- claudine/lib/src/provider/behavior.rs
- claudine/lib/src/provider/claude/behavior.rs
- claudine/lib/src/provider/codex/behavior.rs
- claudine/lib/src/provider/default_model/cache.rs
- claudine/lib/src/provider/default_model/mod.rs
- claudine/lib/src/provider/default_model/plan.rs
- claudine/lib/src/provider/default_model/read.rs
- claudine/lib/src/provider/default_model/tests.rs
- claudine/lib/src/provider/gemini/behavior.rs
- claudine/lib/src/provider/goose/behavior.rs
- claudine/lib/src/provider/kilo/behavior.rs
- claudine/lib/src/provider/kilo/data.rs
- claudine/lib/src/provider/kimi/behavior.rs
- claudine/lib/src/provider/mod.rs
- claudine/lib/src/provider/opencode/behavior.rs
- claudine/lib/src/provider/pi/behavior.rs
- claudine/lib/src/provider/pi/data.rs
- claudine/lib/src/provider/qwen/behavior.rs
- claudine/lib/src/provider/tests.rs
- claudine/lib/src/provider_overlay/plan.rs
- claudine/lib/src/provider_overlay/tests.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/installed_registration.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/schema_key_parity.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/lib/tests/l1/task_grammar.rs
- claudine/registration/document.yaml
- claudine/registration/formal-sequence-file.yaml
- claudine/registration/inline-composition.yaml
- claudine/registration/linking.yaml
- claudine/registration/sequence-document.yaml
- claudine/registration/sequence.yaml
- claudine/registration/shared.yaml
- darkmatter/cli/tests/l1/finding_identity_matrix.rs
- darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/findings/identity.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/context/runtime.rs
- darkmatter/lib/src/markdown/compose/expression/call_binding/translate.rs
- darkmatter/lib/src/markdown/compose/mod.rs
- darkmatter/lib/src/markdown/compose/nested.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/pipeline/phases.rs
- darkmatter/lib/src/markdown/compose/preflight/collect.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/toc_linking/filter.rs
- darkmatter/lib/src/markdown/compose/toc_linking/types.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/compose/util.rs
- darkmatter/lib/src/markdown/compose/value_origin.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/src/markdown/reference/graph.rs
- darkmatter/lib/src/markdown/schemas/about.rs
- darkmatter/lib/src/markdown/schemas/isolated.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/lib/tests/content_policy_fixtures/mod.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/config_init.rs
- darkmatter/lib/tests/l1/data_defaults.rs
- darkmatter/lib/tests/l1/findings_portable_paths.rs
- darkmatter/lib/tests/l1/inclusion_target_sites.rs
- darkmatter/lib/tests/l1/isolated_inheritance.rs
- darkmatter/lib/tests/l1/isolated_keys.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/meta_schema_phase3.rs
- darkmatter/lib/tests/l1/meta_schema_phase5.rs
- darkmatter/lib/tests/l1/reference_missing_target_class.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/schemas/partials/context-variables.yaml
- darkmatter/schemas/partials/fm.yaml
- simplified-schema/lib/generated/shipped.json
- simplified-schema/lib/src/lib.rs
- simplified-schema/lib/src/resolve.rs
- simplified-schema/lib/src/resolve/recursive.rs
- simplified-schema/lib/src/schema/export.rs
- simplified-schema/lib/src/shipped/registry.rs
- simplified-schema/lib/src/simplified/convert.rs
- simplified-schema/lib/src/simplified/grammar.rs
- simplified-schema/lib/src/simplified/mod.rs
- simplified-schema/lib/src/simplified/narrowing.rs
- simplified-schema/lib/src/simplified/serialize.rs
- simplified-schema/lib/src/simplified/types.rs
- simplified-schema/lib/src/validate.rs
- simplified-schema/lib/tests/l1/isolated_constraint.rs
- simplified-schema/lib/tests/l1/main.rs
- simplified-schema/lib/tests/l1/shipped_corpus.rs
- sniff/lib/src/programs/windows_shells.rs
documentation:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/architecture.md
- .claude/skills/claudine/cli-reference.md
- .claude/skills/claudine/module-map.md
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/darkmatter/compose.md
- .claude/skills/darkmatter/frontmatter.md
- .claude/skills/darkmatter/schema.md
- .claude/skills/os/windows.md
- .claude/skills/simplified-schema/SKILL.md
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/research/_TEMPLATE.md
- claudine/docs/research/hooks/_fleet.md
- claudine/docs/research/local-ai/local_runners/_fleet.md
- claudine/docs/research/providers/acp/_fleet.md
- claudine/docs/research/providers/agent-errors/_fleet.md
- claudine/docs/research/providers/agent-logging/_fleet.md
- claudine/docs/research/providers/agent-models/_fleet.md
- claudine/docs/research/providers/agent-permissions/_fleet.md
- claudine/docs/research/providers/mcp/_fleet.md
- claudine/docs/research/providers/memory/_fleet.md
- claudine/docs/research/providers/model-config/_fleet.md
- claudine/docs/research/providers/non-interactive-sessions/_fleet.md
- claudine/docs/research/providers/plugins/_fleet.md
- claudine/docs/research/providers/resume/_fleet.md
- claudine/docs/research/providers/signals/_fleet.md
- claudine/docs/research/providers/skills/_fleet.md
- claudine/docs/research/providers/slash-commands/_fleet.md
- claudine/docs/research/providers/steering/_fleet.md
- claudine/docs/research/providers/subagents/_fleet.md
- claudine/docs/research/providers/system-prompt/_fleet.md
- claudine/docs/research/providers/usage/_fleet.md
- claudine/docs/topics/argv-normalization.md
- claudine/docs/topics/cli-pre-parsing.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/default-models.md
- claudine/docs/topics/execution-flow.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/frontmatter-properties.md
- claudine/docs/topics/non-interactive-sessions.md
- claudine/docs/topics/output.md
- claudine/docs/topics/pre-flight-checks.md
- claudine/docs/topics/provider-metadata.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/README.md
- darkmatter/docs/cli/compose.md
- darkmatter/docs/schemas/darkmatter-schema.md
- darkmatter/docs/topics/compose-requests.md
- darkmatter/docs/topics/frontmatter-recursion.md
- darkmatter/docs/topics/schemas/schema-constraints.md
- darkmatter/docs/topics/schemas/schema-triggers.md
- darkmatter/docs/topics/state-management/context-variables.md
- darkmatter/docs/transclusion/fm-transclusion.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
- darkmatter/docs/use-skills/use-dmls/schemas.md
- simplified-schema/README.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
completed-phase: 7
implemented: true
---

# Ergonomic sequences implementation plan

## Summary and Definition of Done

Claudine authors can state the operation with `compose:`, `inline-compose:`, or
`sequence:`, or delegate it to `prompt:`. Each call carries overrides and
fallbacks with predictable scope. The same document classification, provider
resolution, and source provenance drive passive previews and real runs.
A child sequence runs the same written inline or referenced by file. Schema annotations
control which keys cross implicit inheritance edges in Claudine and Darkmatter.

- The task and document matrices in [the specification](./spec.md) pass through
  the public library and CLI, including dynamic targets, formal and informal
  sequences, nulls, group legs, immutable task references, and nested trails.
- Recursive preflight finds uncovered tasks before execution. Dry-run exit codes
  are 0 for clean or informational results, 1 for warnings, and 2 for errors.
- All ten provider defaults resolve from bounded, passive config reads.
  Preflight and execution report the same model and its source. The actual
  launch determines whether Tier 6 is forwarded.
- All four generated schema artifacts and provider metadata pass freshness
  checks. The canonical docs, caller skills, and 21 research artifacts reflect
  the new behavior.
- Complete the verification in Phase 7 and leave the work ready for review with
  commands, results, environment evidence, and any spec clarifications recorded.

## Phase 1 — Grammar and schema metadata

### Necessary Rules

1. **Start from the diagnostics prerequisite.** Schedule these phases after the
   code for `2026-11-22-better-errors-and-dry-run` is integrated. Its plan is
   marked planned and this checkout's `ExecutableField` has no `noun` method
   yet. Build on its shared findings sink, loaded-source diagnostics, shared
   task schema, and `removed(...)` work. Preserve the prerequisite snapshot.
   Decision 7 supersedes its severity-to-status mapping, and Decision 1
   retains `prompt:`. Move each affected test expectation with the behavior.
2. **Place isolation on property metadata.** Use `Constraint::Isolated` and
   public `DARKMATTER_ISOLATED_KEYWORD` in Simplified Schema. Model parser,
   export, and resolution wiring on `Generated`. Preserve static `required`,
   reject root `$constraints`, and keep it out of matcher assertions and type
   identity. Matchers in `registration/sequence-document.yaml` therefore keep
   their current annotation-free forms. See Decision 3 and
   [the isolation audit](./spike-isolated-schema.md).
3. **Derive isolation from the existing prepared payloads.** Add the key set to
   runtime `TriggerLayer` and `EffectiveSchema` only. In Darkmatter
   `markdown/schemas/mod.rs`, extract from original JSON or pending root
   before `without_properties`, `checked_layer`, and layer replacement.
   Reuse the registered host's matched payloads before the checked projection.
   A matched pruned or deferred template still contributes authored isolated
   keys without evaluating slots. Keep existing shipped record shapes and
   merge algorithms. Increment Simplified Schema's preparation revision once
   over the integrated prerequisite (4 to 5 on the audited baseline). The
   Darkmatter and Claudine runtime additions and YAML edits use the existing
   owner revisions. Dependency and source digests invalidate their artifacts,
   as described in `simplified-schema/docs/topics/shipped-artifacts.md`.
4. **Use shared annotations for the Markdown trigger overlap.** Isolate common
   controls at their definitions in `shared.yaml`, `document.yaml`, and
   `linking.yaml`. Annotate composition-specific and inline-specific controls
   in `composition.yaml` and `inline-composition.yaml`. Annotate
   `replace`, `tags`, `draft`, `kind`, `sequence`, `template`, `$state`,
   and removed `fail_fast` in the sequence root schemas. Declare the
   isolated `default-values` mapping once in `common-attributes`, so all
   Markdown classes and formal data roots admit the Decision 6 fallback.
   Extend
   `common-attributes@./shared.yaml` in `formal-sequence-file.yaml` and inherit
   the shared `description` declaration there. The Markdown host co-matches
   composition and sequence triggers, and
   `EffectiveSchema::for_yaml_document` selects the formal file schema alone.
   Keep `agent` and `model` unmarked across both roots.
5. **Centralize task options by executable and authored form.** In
   `sequence/{model,reserved,grammar,normalize}.rs` and
   `preflight/mod.rs::parse_task_object`, use the Decision 1.3 allowlist.
   Store the authored executable key on diagnostic provenance. Keep unknown
   domain keys as step data on open steps, and enforce closed standalone-task
   and group-leg shapes through `registration/sequence.yaml`. Preserve
   `kind: task` as the file discriminator. Run the legality check before
   value-shape checks for forbidden options, and give retired keys the
   prerequisite's removed-key diagnostic. Validate allowed `with:` and
   `default-values:` as mappings before cloning values. Reserve
   `default-values` and its dotted and indexed destinations through
   `reserved::declaration_written_by`, including writes from templates,
   setters, step state, and `RuntimeState`.
6. **Classify authored Markdown by non-null key presence.** Add public
   `composition::DocumentClass` and `classify_document(path: &Path, authored:
   Option<&darkmatter::markdown::Frontmatter>) -> Option<DocumentClass>` in
   `composition/document_class.rs`. Variants are `Compose`, `InlineCompose`,
   `ComposeSequence`, `InlineSequence`, and `DataSequence`. The outer
   `None` denotes unsupported format. Use the existing case-insensitive
   `.md`/`.markdown` predicate and supported data extensions, including
   extensionless YAML for sequence references as in `data::SourceFormat`.
   Pass the loaded Markdown's frontmatter by reference. Darkmatter uses a
   `FrontmatterMap` backed by `IndexMap`, so this avoids a JSON map copy.
   Callers classify Markdown after successful load and pass no frontmatter
   for the data-format check. At resolved executable sites distinguish whole
   `kind: list` files and report `composition.list_not_runnable`, including
   before lookup of an entry in a group catalog.
   Classify first and validate shape separately. A non-null malformed marker
   still selects its class and reports the shape error on that marker.
   A `sections`-only document remains Compose. Keep the verbatim
   `capture_frontmatter_yaml` helper and existing specialized top-level
   inline-sequence hint in `commands/compose/mod.rs`. The task dispatcher
   uses Decision 4.2 and reports `composition.operation_mismatch`.
7. **Keep reference syntax and file classification distinct.** In
   `grammar.rs`, reuse the existing span scanner for plain target validation
   and for the full sequence reference grammar. For plain targets reject
   top-level suffixes on authored and resolved text, and reject arrays,
   mappings, empty strings and whole shell expansions with a located target
   error. Keep quoted and expression-internal delimiters literal. A nested
   `sequence: "{{ next_seq }}"` uses reference interpolation and must resolve
   to a file reference. Root whole expressions and shell sources keep their
   existing list-producing semantics in `sequence/mod.rs` and CLI
   `phase1c.rs`. Resolve with `FileReference` from the authoring document.
   Keep `load_prompt` for single documents. Reuse the graph's existing
   Markdown sequence dispatch for `prompt:` and `sequence:` when a deferred
   reference resolves or a source is refreshed.
8. **Carry formal ownership explicitly.** Keep the Markdown-state source
   role distinct from executable dispatch. A Markdown root reads a whole
   `kind: list` as rendered states. A whole `kind: sequence` or unkinded
   `sequence:` wrapper retains the legacy executable route. An offset or
   operator takes precedence over whole-file classification and reads the
   selected data under the consumer's role. A YAML task can call a Markdown
   sequence with either `prompt:` or `sequence:`, using the child's own
   authored action and frontmatter. Explicit `compose:` and `inline-compose:`
   still admit only a single document of their class. Apply executable
   options to YAML tasks, group legs, and `kind: task` files. Apply the
   Markdown state schema to Markdown rows. Keep referenced shape, lifecycle,
   and cycle checks on first read and refresh.
9. **Route top-level data by file format.** Extend
   `commands/sequence.rs::resolve_sequence_source` beyond its current YAML
   fallback. Resolve once with detailed outcomes; dispatch Markdown to its
   existing source loader, formal data mappings to the bodyless document path,
   and bare data arrays to the lenient root plan, preserving the actual
   origin and mapping order. Reuse `sequence/data.rs` for JSON/JSON5, YAML,
   and JSONL/NDJSON, including the YAML aliases and case handling. Do not
   synthesize source text for diagnostics. Reject a data root that supplies
   neither a usable formal declaration nor a bare list. Decision 5 applies
   fallback flags to all supported data formats and uses format before
   inspecting the authored class.
10. **Use one origin-preserving fold.** Add `composition/sequence/caller_values.rs`
    for sequence-specific layering and project the result through the
    existing `CallerInputLayers` / `PrepareOptions` boundary. Retain separate
    authored owner, CLI, live runtime, and current call-site layers through
    the fold. Fold every call in Decision 2.2 order whatever the callee: a
    prompt document, a group leg, or a child sequence written inline or
    referenced by file (Decision 2.4). A child sequence's folded result is
    the live state it passes to its own tasks, preserving CLI and mutation
    origins; its call-site `with:` is part of that result and never mutates
    the enclosing sequence. Do not branch value passing on
    `is_formal_sequence`, inline versus referenced, or file format; today's
    referenced-document path, which reads only the child's own values under
    setters and runtime writes, is replaced by this fold. Pass default
    layers nearest first. Merge at the
    top-level key boundary, matching the shared runtime and caller-input
    maps. An explicit `with:` null replaces the effective pinned value before
    fallback, so no lower defined value is consulted. Authored null and null
    fallback entries mean absence. A standalone prompt can supply its own
    `default-values` as a document-local fallback, below sequence flow
    defaults and above schema defaults. This preserves Decision 2.2's caller
    ranks and satisfies Decision 6's authored fallback case. A child
    sequence's own defaults sit above incoming call and ancestor defaults
    for its tasks per Decision 2.4.
11. **Filter implicit values against both owners.** Use caller ∪ callee ∪
    baseline isolation before projecting implicit defined and inherited fallback
    values. Keep the defaults declaration itself in the dedicated scoped
    channel. Explicit `with:` passes isolated keys but refuses the reserved
    namespaces in Decision 2.3. Keep `seq`, `group`, and `loop` lexical and
    keep `template` on step state. Apply the same rule to initial preflight,
    `phase1c.rs` root rechecks, `sequence/jit.rs` and
    `composition/sequence/task/{sequence,group}.rs` runtime branches. Evaluate the
    callee's isolation against its authored source and matched schema before
    applying caller values, so inputs cannot preempt callee control keys.
    Use this same fold on executable YAML calls into a Markdown sequence.
    A Markdown owner's state source reads that owner's prepared values.
12. **Reuse the caller-file pipeline for winning data defaults.** In Darkmatter
    add `ComposeOptions::with_data_defaults(CallerInputRecords)`. Reuse
    `CallerInputRecord` to hold the value and authoring
    `FileResolutionContext`. Install only winning keys after the effective
    defined merge and before schema fallback/validation. Mark inserted
    leaves as data, skip re-evaluation of expression-shaped contents, and use
    `schema_validation.rs::resolve_caller_file_overrides` for schema-selected
    file occurrences. Remove displaced defined-input provenance for those
    keys and install the winner's context only for inserted occurrences.
    Preserve child-authored paths, including equal text written in two
    different directories. Include the defaults input and origin identity in
    the appropriate options fingerprints in `context/options.rs`. Isolation
    filtering alone needs no new hash input because
    `inherited_child_options` already emits the filtered `external_state`.
13. **Keep a deferred target in the frozen graph.** Represent file calls as a
    resolved action or a deferred reference with authored key, options, origin,
    and trail. Use passive state for static interpolations in
    `preflight/mod.rs::Loader`; use the task's current lexical state in JIT
    for deferred ones. Validate the operation and apply the same dispatch as
    soon as the target resolves. Reuse the existing refresh, cycle, and
    late-shell admission paths. Emit one `dm.check.not_checked` info for a
    deferred check in dry run. No inner shell approval is implied by an
   unresolved reference. A real run uses existing approval policy and
    `--yolo` behavior, including refusal of newly discovered unapproved
    non-interactive commands. Preserve approval-time freezing of static
    targets and shell bytes.
14. **Use the preflight graph for agent availability.** Extend
    `preflight/providers.rs` and Loader's traversal and
    `preflight/containers.rs` with per-branch ordered agent-write evidence,
    keeping existing provider hint dependency prediction. Traverse all
    potential tasks, including guarded tasks. Credit only enclosing/target
    `initialize` and prior sequential `side_effect.set.agent` as specified.
    An explicit null write alone provides no agent evidence. A known null on
    a preceding write invalidates prior conditional evidence on that branch.
    No later, sibling, or child-container write receives static credit.
    Warn once per site relying solely on a set. An unresolved dynamic target
    without a usable upstream agent reports `agent_unverifiable_target`;
    conditional-only upstream coverage reports `agent_conditional_set`.
    Errors for statically invalid provider hints retain their current typed
    diagnostics. Use `Trail` at both preflight and runtime failures. Keep
    `review::review_selections` and seed the picker from `preferred_agent`
    only. Real non-TTY and `--silent` runs fail on known unresolved tasks before
   task execution. Dry run never enters the picker.
    Run the passive structural and known-agent check before the root
    `Initialize` in `wrap/sequence/mod.rs`. Its current graph is built later by
    `execute_sequence_inner` because root templates can read initialize writes.
    Reuse passive discovery and retained sources for the early walk, leaving
    initialize-dependent rows and references deferred. Keep the post-initialize
    plan and recheck before the first task to admit the newly reachable graph.
15. **Normalize flags once at the shared CLI boundary.** After
    `SharedComposeArgs` and positional setters are parsed, inspect both
    setter forms for `agent` and `model` conflicts before applying flags,
    including presence with null. The first `--` ends Claudine argument
    ownership and help keeps its existing precedence. Markdown operations
    inject agent/model flags as CLI-origin defined state. Data sequence flags
    replace only the matching root fallback keys. Ordinary setters stay
    defined everywhere. Delete `explicit_provider` from composition
    `types.rs`, `coordinator/invocation.rs`, and selection arguments in
    `select.rs`; migrate callers in `compose/{ownership,prep}.rs`,
    `wrap/composition/{target,runner}.rs`, and
    `wrap/sequence/{mod,providers,task_run,iterate}.rs`. Use a resolved
    provider for launch and wrap identity. The bare wrapper's fixed provider
    in `wrapper_stages.rs` and harness loop `target_launch.rs` is an execution
    identity, so preserve it as a typed launch input outside the removed
    composition override path. Evidence is the direct-wrapper constructor
    and the loop's separate intent selector.
16. **Resolve the model once per site and preserve its tier.** In
    `composition/select.rs` use one model selection result with model and
    source for CLI/with, declared provider env, generic `MODEL`, defined or
    authored document value, fallback value, and configured default. Store
    CLI model provenance outside the flattened `fm` projection so it stays
    Tier 1 above runtime set for as long as it reaches a task. A non-null
    task `with.model` wins Tier 1. A null `with.model` clears the pinned
    model and its CLI origin at that call, then normal selection starts at
    the env tiers. Authored/runtime models are Tier 4. A schema-supplied
    model belongs at the bottom of Tier 5, consistent with the general
    six-rank value fold. Preserve existing model-list behavior from
    `resolve_model_with_env`. Choose the first catalog match, then the first
    authored entry. An empty list supplies no model. Use explicit context
    model identity for `ctx.model`, carried through JIT and reprepare. Darkmatter
    `context/runtime.rs::values_with_env_agent_overrides` currently derives
    that property from `MODEL`; give explicit context identity priority
    without modifying the captured env or sharing it with child argv.
17. **Implement the audited config matrix.** Add
    `provider/default_model.rs` with the public
    `get_default_model(Provider, &DefaultModelContext<'_>) -> DefaultModelLookup`
    and context, source, unreadable, outcome and lookup types from
    [the config audit](./spike-default-model.md#41-proposed-public-api-in-claudinelib).
    Consume the exact paths, file/key priority, formats, and platform table
    in audit §§1.2–2.3, with Decision 5 taking precedence. Single-directory
    project reads use repo root then cwd as its fallback. Codex project
    reads are passive and ignore trust settings for prediction; document the
    provider's trust precondition. For ancestor-walking providers, start
    at cwd and stop at the repo root inclusive or at 32 directories,
    whichever comes first. An unknown or unrelated repo root limits the
    project search to cwd.
    Invalid path env values produce an informational unreadable entry for
    the env source and do not become candidate paths. A valid absolute
    exclusive redirect terminates its provider's search. For invalid
    `KIMI_CODE_HOME`, skip legacy config because the variable is set and
    probe the current-generation home config. Use the Windows ASCII
    case-insensitive lookup within this explicit config context. Resolve
    collisions with exact spelling first, then lexical key order. Reuse
    `HomeBaseline` for the home and do not discover one in the reader.
18. **Bound config reads before decoding.** Stat candidates before opening
    and skip non-regular files with a located info finding. Use
    `OpenOptionsExt::custom_flags(libc::O_NONBLOCK)` on Unix and check
    handle metadata after opening, then read at most 1 MiB + 1 for the size
    verdict. Claudine already depends on Unix `libc`. This corrects the
    audit's illustrative open-before-stat sequence, which could block at
    `open` on a FIFO. Use component-wise paths, lexical ancestor matching,
    no canonicalization, and no directory enumeration. Move the existing
    `sequence/data.rs::DuplicateScan` to a crate-private `json_duplicates.rs`
    module and use it before value materialization in both readers. Keep
    strict JSON for JSON and inline env candidates and use `Json5` for JSONC.
    Accept the existing local symlink-to-regular-file behavior. Charge a
    wrong-typed model field to the candidate with a typed finding;
    fall through after any malformed candidate. The first valid model ends
    lookup, except Pi's independent two-field merge.
19. **Cache config results and diagnostics for one invocation.** Copy the
    audit §4.2 key scope and env variable lists, include
    `include_project_config`, and normalize cwd/repo to none for Goose,
    Kimi, and Antigravity. Use the same normalized env lookup for candidate
    building and cache keys. Keep full env values out of diagnostics and
    use a shared oversize cache-key marker for values above 1 MiB since they
    all produce the same per-source diagnostic. Cap env input before copying
    it into the cache key. Collapse concurrent same-key misses under the
    invocation cache lock, with one cold lookup and one stored result.
    Share lookup and reported-source sets across group legs through
    `InvocationContext`; key reports by provider plus exact file path/env
    name. Include the same Pi project-config switch in prediction and
    execution using structured mode's `--no-approve` rule in
    `provider/pi/data.rs`.
20. **Forward Tier 6 at final overlay state.** Use the spec's
    `OverlayPlan::hides_native_config` predicate. Evaluate forwarding in
    `exec_prep::resolve_model_and_validate` after overlays, including late
    `ensure_provider_overlay` in `wrap/composition/pipeline.rs`. Update the
    other consumers in `wrap/mod.rs` and `wrap/launch_plan.rs` in the same
    change and retire `WrapperProfile::configured_default_model` and the
    OpenCode-only parser in `profile/opencode.rs`. Bare wrappers preserve
    their existing explicit argv and env selection behavior while using the
    shared passive config reader in place of their old fallback. Composition
    forwards Tiers 1–5, and Tier 6 only for the required non-TTY provider or
    a native-config-hiding overlay. Export child `MODEL` exactly when the
    model is forwarded. For Goose composition launches use its current
    cataloged `goose run --model` flag, documented in
    `docs/research/agent-cli/goose.md`; the old
    `profile/goose.rs::apply_model` env-only behavior stays with the bare
    wrapper. Keep the opaque provider tail intact. A native model flag already
    in that tail owns its value and suppresses the duplicate generated flag.
    Report the Claudine selection and identify the explicit native override
    through the redacted forwarding notice. Only export a generic `MODEL`
    matching the forwarded value. Preserve resolved model and provenance in
    `ctx.model` and logs even when argv omits it. Missing Tier 6 produces
    the display label `default`, or `composition.model_required` for
    non-TTY OpenCode. Keep the placeholder out of argv, child env, and later
    resolution. The existing exec stage converts every provided model to
    `CliSwitch`, so pass the typed result through that stage.
21. **Use shared findings for all severity and exit decisions.** Register the
    six codes in Decision 7 and update its reused diagnostic hints and
    attribution. Reuse the prerequisite's missing-document builder with
    nearby suggestions for confirmed no-match; preserve typed refusals,
    ambiguity and parse errors. Preserve locked lifecycle codes. Map the
    maximum emitted dry-run severity in one CLI boundary, covering human
    and JSON output and all three commands. With no errors, info-only is
    successful and warning-only returns 1. Usage errors and findings with
    any error return 2. Real-run exit and flow semantics stay with the
    existing execution result.
22. **Use committed research fixtures and actual runnable source.** Migrate
    only the named coordinators in Phase 6 and the coordinator example in
    `_TEMPLATE.md`. The template labels itself a prose standard and already
    has a repository artifact test. Validate the first fenced coordinator
    as a temporary Markdown document with the real model-config research
    prompt substituted for `<topic>`. Retain the row-prompt example's
    authored fields. Inject `research_prompt` from each live fleet's root
    initialize setter on dry runs, because the shared roster's `template.prompt`
    reads it and passive preview fires no lifecycle. Leave the three excluded
    fleet files and their research prompts intact.
23. **Use the completed investigations.** Schedule no new spike. The isolation
    audit names the consumers and the config audit supplies candidate order,
    bounds and latency estimates. Phase 3 includes a quick, local measurement
    of the implementation against the target. It uses temporary fixtures for
    all providers and the documented deep Kilo case. Real provider installs,
    system config edits, network probes, and a multi-OS performance campaign
    are outside that measurement. A median at or over 10 ms on a representative
    cold lookup requires correction of extra probes, parsing, or cache work
    before the checkpoint passes.

### Wave 1

- [x] **Lower Isolation**
  - Add the constraint through Simplified Schema's `grammar.rs`,
    `resolve.rs`, `resolve/recursive.rs`, `convert.rs`, `validate.rs`,
    `narrowing.rs`, `serialize.rs`, and `schema/export.rs`. Include
    semantic `schema`, arrays of builtin/import/union types, inline/block
    objects, named references, and YAML-list property unions. Hoist through
    optional `anyOf` and strip arm metadata. Test a single annotated arm
    against every arm annotated, static required parity, rejection at the
    root and in trigger matches, and round-trip export.
  - Add the public keyword constant, bump the Simplified Schema preparation
    revision, and run its targeted L1 tests using source schemas. Phase 2 owns
    the coordinated generated artifact write.
- [x] **Define Task Grammar**
  - Extend `ExecutableField::{key,from_key,noun}` and the canonical reserved
    catalog. Make the form-aware option validator shared by strict and
    lenient normalization, group legs, and standalone task parsing.
    Implement Rules 5–7's pure classifier and reference validators, including
    non-null malformed markers and the inactive `sections` marker. Thread
    both new fields through the existing Markdown prompt arms in
    `preflight/{inputs,mod}.rs`, checking the explicit Markdown class in the
    loader. Phase 4 completes generic sequence and deferred dispatch.
  - Update the common task properties in `registration/sequence.yaml`, keeping
    the prerequisite's open/closed distinction. Register typed operation,
    option and fallback error codes and preserve located source paths and
    properties. Add public grammar controls and negatives from the matrix in
    Phase 7.

### Phase 1 checkpoint

- [x] **Verify Parser Contracts**
  - Run focused L1 tests in Simplified Schema and Claudine using the respective
    package recipes. Confirm that the shared executable list, no-executable
    diagnostic, and authored option partition agree. Check reference examples
    containing literal and top-level suffix delimiters.

## Phase 2 — Effective schemas and Darkmatter composition

### Wave 2

- [x] **Resolve Isolated Keys**
  - Add `EffectiveSchema::isolated_keys()` and
    `darkmatter_baseline_isolated_keys()` over the shipped baseline using
    `OnceLock<Arc<BTreeSet<String>>>`. Add original-payload extraction in
    `resolve_trigger_layers` and `registered_trigger_layers`. Cover
    `for_yaml_document` and effective-schema rebuilds so sticky metadata
    survives layer pruning and projection.
  - Use `PreparedSchemas::isolated_keys_for` to union the fallback baseline.
    Update `call_binding/translate.rs` for inline objects and literals, and
    the four closed parity tests in `markdown/schemas/about.rs`.
    Add the 16 baseline annotations from Decision 3.3.
- [x] **Annotate Host Schemas**
  - Apply Rule 4 to all seven Claudine registration files. Declare
    `default-values` through the shared attributes inherited by each root
    so co-matching schemas agree. Mark `sections`
    isolated while preserving classifier behavior. Add the L1 isolation
    parity checks in `claudine/lib/tests/l1/sequence_schema.rs`, testing
    both trigger overlap and the YAML root.
- [x] **Prepare Default Origins**
  - Apply Rule 12 in the Darkmatter request and schema-validation pipeline.
    Use the same phase order for normal composition, passive preparation,
    and required-input collection. Include default context in cache identity.
  - Test default versus child-authored paths from distinct directories,
    explicit null clearing a value before a fallback, non-file strings with
    expression-shaped data, nested file occurrences, and a required key
    satisfied by a fallback before schema judgment.

### Phase 2 integration

- [x] **Filter Child Inheritance**
  - Pass one computed isolation set per phase into
    `transclusion/engine.rs::render_markdown_transclusion`, the
    `compose/nested.rs` `as_markdown()` path via caller state, and
    `preflight/collect.rs` and `reference/graph.rs::inclusion_child_options`
    via `ComposeReport.isolated_keys`. Populate the report field only for
    inline-pre-only passes, as with `body_data`. Remove the three-key list.
  - Verify baseline-free and deferred/broken-schema safety, each of the
    three pruning traps, body/prologue/epilogue sites, and all six plain
    Darkmatter partial-compatibility keys. Include one public runtime,
    preflight, or reference-graph regression per inheritance entry point.
- [x] **Regenerate Schema Artifacts**
  - Run root `just shipped-schemas` after both schema waves and all metadata
    wiring are integrated. Verify the exact four outputs from spec Decision
    3.3 and use the per-area `just shipped-schemas --check` recipes. Run
    L1 isolation, binding parity, Claudine host schema parity, and shipped
    artifact validation tests. Treat a trigger conflict as a shared
    declaration defect and correct the annotated definition.

## Phase 3 — Passive provider defaults

### Wave 3

- [x] **Read Provider Configs**
  - Implement Rules 17–18, including the audit's default source paths and
    extraction order for all ten providers. Add fixtures independent of the
    live home and provider installs. Cover redirect precedence, project
    switch behavior, Windows path and env rules, the 32-directory bound,
    exact 1 MiB and over-limit input, malformed fallthrough, and FIFO
    refusal on Unix. Use the public lookup matrix in Phase 7.
- [x] **Correct Provider Metadata**
  - Pin `model_env_vars: []` in `claudine/docs/providers/overrides/pi.yaml`
    and `kilo.yaml`. Run the workspace-built
    `claudine providers generate --yes` and `claudine providers generate --check`.
    Verify `antigravity` remains empty and all seven remaining providers
    retain order. Keep unrelated generated mappings out of the diff.
- [x] **Detect Hidden Config**
  - Add the spec's predicate in `provider_overlay/plan.rs`. Cover additive,
    materialized config relocation, config-neutral, and no-op plans with L1
    tests. This task touches overlay planning only. Phase 5 consumes it.

### Phase 3 integration

- [x] **Cache Provider Lookups**
  - Add the invocation cache and synchronized per-source reporting from
    Rule 19. Register `config.provider_default_unreadable` as info. Verify
    repeat lookups, concurrent group-leg reuse, candidate origin
    invalidation, and exact-source reporting deduplication. Ensure diagnostics
    do not echo config text or inline env contents.
  - Run targeted provider, overlay and source-guard L1 suites. Measure
    median cold elapsed time per provider with local fixture configs and a
    fresh lookup per sample, plus the audit's four-level Kilo case. Use 20
    calls per case, one process, and record medians and cached reuse in the
    implementation log. Apply Rule 23 before proceeding.

## Phase 4 — Sequence planning and execution

### Wave 4

- [x] **Fold Caller Values**
  - Implement the Rule 10 fold and per-hop isolation set from Rule 11.
    Add the Darkmatter data-default records to the Claudine preparation
    handoff. Carry the same inputs through prepared owner values, step
    planning, proxy/retry and runtime lifecycles. Keep mutations and branch
    snapshots in `RuntimeState`. Test ranked values, leaf origin, nested
    default ordering, and `with:` null against a selected task value.
  - Validate Decision 2.4 by moving the same executable inline list to a
    referenced YAML file and comparing values, providers, models, outputs,
    and diagnostics. For a called Markdown sequence, verify the same caller
    isolation through `prompt:` and `sequence:`, including explicit inputs
    and inherited defaults where supported. Compare equivalent inline and
    whole-list states under the Markdown owner's prepared values.
- [x] **Wire Source Routes**
  - Wire the shared classifier to `commands/compose/mod.rs` and the
    top-level `commands/sequence.rs` loader. Support bodyless data root
    mappings and arrays with the normal preflight and launch path.
    Verify the existing inline mismatch hint and authored YAML fidelity.
  - Keep the source roles already implemented in `sequence/source.rs` and
    reuse the graph's existing Markdown child planner for executable
    `prompt:` and `sequence:` calls. Verify that the new routes preserve
    Markdown state sources, the whole-wrapper exception, ordering, selection,
    and dynamic sources. Reuse whole-list refusal and explicit
    single-document class checks when targets resolve.

### Phase 4 integration

- [x] **Dispatch Nested Targets**
  - Update `PreflightAction` and `PreflightSequence` in
    `preflight/shape.rs`, and `Loader::{load_task,load_prompt,load_sequence_with}`
    in `preflight/mod.rs`. Update the earlier input discovery walk in
    `preflight/inputs.rs` and the CLI `phase1c.rs` rechecks to consume the
    same classified actions and value layers. Those paths discover owners
    and required inputs before the graph freezes. Extend the existing
    Markdown-sequence action to use the caller fold. Route direct documents
    to the selected composition operation and child sequences to the existing
    sequence container path with the same cycle stack. Apply explicit options
    before falling back to group operation/flow on direct prompts. Keep group
    defaults out of a child sequence's execution state.
  - Carry an unresolved authored target as a deferred graph action. Resolve
    it at the task turn in `sequence/task/mod.rs` and the referenced/nested
    paths in `task/sequence.rs`, `task/group.rs`, and CLI `sequence/jit.rs`.
    Use the same grammar/classification check on the resolved target, its
    actual origin, and existing shell admission and source freshness
    checks. Check both mixed-executable and same-executable cycles. Keep
    effects and publications downstream of validation.
- [x] **Validate Agent Availability**
  - Thread the value fold and ordered evidence through the graph walk described
    in Rule 14. Use the same resolved hints for JIT, preflight and nested
    diagnostics, keeping per-branch state from escaping into parallel siblings.
    Add focused public graph tests for conditional set sources, dynamic
    coverage, and valid/invalid agent hints. Ensure known missing descendants
    are reported before launching an earlier valid step.
  - Update CLI site collection in `wrap/sequence/providers.rs` to consume
    graph results, replacing its enclosing-document fallback with the
    defined/default chain and full trail. Preserve interactive selection
    through `review.rs`, with `--silent` using the non-TTY branch.

## Phase 5 — CLI selection and dry-run parity

### Phase 5 integration

- [x] **Normalize Caller Flags**
  - Wire Rule 15 through the three command entry points and their prep
    targets. Test both shorthand and named provider flags against both
    setter forms for both conflicts. Prove positional order independence,
    help precedence, and provider tail preservation.
  - Replace selectors and request fields with the caller projection. Update
    forced-provider ownership/validation call sites and fixed wrapper
    identity paths listed in Rule 15. In existing provider review tests,
    replace the global-flag fixture with separate Markdown defined and
    data fallback fixtures. Run direct wrappers and loop target launch tests.
- [x] **Resolve Launch Models**
  - Apply the Rule 16 six-tier selector in `select.rs`, passing selected
    provider, typed caller provenance, captured environment and explicit
    config context. Carry the typed result into prep, provider prediction,
    logs, and `ctx.model`. Add the explicit Darkmatter context identity to
    request fingerprinting and preserve it through extension, refresh and
    terminal output. Keep the inherited environment out of the identity
    channel.
  - Implement Rule 20 across the composition pipeline, bare wrapper, and
    harness launch plan. Test tier and source survival into execution, a
    no-`--repo` Codex and Gemini NativeRoot MCP overlay, additive OpenCode
    overlay behavior, non-TTY required-model failure and discovery, and
    child argv/env for all forwarding outcomes.
- [x] **Report Dry Runs**
  - Apply Rule 21. Update shared diagnostics, selection hints, renderers
    and structured fixtures. Reuse the terminal component path for human
    findings and review. Print typed Tier 6 provenance or provider-default
    display text in previews and execution logs.
  - Run focused `claudine/justfile` `test-library` and `test-cli` cases for
    grammar, nested source, owner state, planned model, and dry run. Verify
    0/1/2, both conflicts, a model-less non-TTY OpenCode error, deduplicated
    config info with status 0, and `--silent` fail-fast independent of TTY.
    Assert no provider spawn, lifecycle event or output publication on
    failing real preflight and ordinary dry run.

## Phase 6 — Author documentation and research migration

### Wave 5

- [x] **Migrate Research Fleets**
  - Move root `agent` and `model` into `default-values` for
    `claudine/docs/research/{acp,agent-errors,agent-logging,agent-models,agent-permissions,hooks,mcp,memory,model-config,non-interactive-sessions,plugins,resume,signals,skills,slash-commands,steering,subagents,system-prompt,usage,local_runners}/_fleet.md`.
    Do the same in the coordinator fence of `_TEMPLATE.md`. Preserve values,
    roster, initialize hooks and the row skeleton. Leave
    `agent-cli/_fleet.md`, `reasoning-level/_fleet.md`, and
    `sandboxing/providers/_fleet.md` untouched.
  - Run 20 live coordinators, the extracted coordinator example, and the
    three excluded coordinators through the built CLI `sequence --dry-run`
    using Rule 22. Use isolated fixtures with provider availability and
    config inputs supplied by the test harness. Assert exit 0, the intended
    model/provider on runnable rows, and preserved lexical row names.
    Reuse `research_sequence_artifacts.rs` for repository-source coverage.
- [x] **Document Claudine Behavior**
  - Update Claudine's README overview, the full file list in spec
    “Documentation to update,” and all named Claudine repo and caller skills.
    Give the sequence topic the option and class matrices, CLI flag versus
    setter example, inline-to-file decomposition example and a Mermaid precedence diagram.
    Replace the CLI provider flowchart and report the new diagnostic and
    status behavior. Write `docs/topics/default-models.md` with the full
    cross-platform config matrix from Rule 17 and link it from the model
    resolution topic. Document intentional tier and provenance behavior
    for `with.model`, CLI model, native overlays, and child `MODEL`.
- [x] **Document Schema Inheritance**
  - Update both package README overviews and the Simplified Schema and
    Darkmatter docs named in the spec. Document annotation syntax and
    optional/union behavior, sticky keys, the four inheritance sites,
    baseline-free safety and file-origin examples. Update both repo skills
    and Darkmatter's `use-darkmatter/authoring.md` and `use-dmls` schema
    authoring material. Keep canonical docs self-contained and remove
    planned markers for shipped behavior.

### Phase 6 checkpoint

- [x] **Publish Caller Skills**
  - Run `just publish-skills` in Claudine and Darkmatter. Verify the
    installed composition of `use-claudine`, `use-darkmatter`, and
    `use-dmls`, including examples that need literal expressions.
    Use canonical docs transclusions for duplicate reference material.
    Review symbol and module comments touched by changed behavior.

## Phase 7 — Contract verification

### Input Robustness Matrix

For invalid authored input, return a located error through the public result,
execute nothing, and publish nothing. For a malformed third-party provider
candidate, return a located unreadable info result, continue in priority order
and produce no value from that candidate. Dedicated validation still requires
a model for non-TTY OpenCode. Each group below has a positive control based on
a real fixture and one edit per row. Exercise shared decoding once per loader
and shared field validation once, with a control and one invalid edit at each
other field using the same validator.

| Validator or loader | Positive controls, exceptions, and rejection probes |
| --- | --- |
| Task file target | Omitted field is unselected. No selected executable follows the Markdown-body/data-owner rule. A selected null, empty string, mapping, array, or other wrong scalar is invalid. Use one valid file ref with quoted or interpolated delimiters and a top-level suffix edit. Dispatch mismatch is distinct from missing and invalid file references. |
| Sequence source and task list | Markdown root null behaves as absent for classification. Formal data root requires the declaration or a bare list. Empty plan is a no-op. Test null for required data source and nested executable, wrong root type, mixed invalid entries and all-invalid entries using unsalvageable list/map shapes. Lenient scalar and unnamed-item normalization retains the existing skip/shorthand policy. Assert the normalized plan and located errors. |
| Value-passing mappings | Absence supplies no layer, an empty object explicitly supplies no entries, and a null value inside the map clears a defined key or leaves fallback lookup open. Null in place of the map, wrong whole-field type and reserved keys are errors. Test the validator on `default-values`, then a working object and one invalid shape on `with`, formal roots, inline containers, and closed legs/tasks. Keep illegal-option results separate from allowed-option shape errors. |
| Authored classifier and selection hints | Absent/null `prompt` and `sequence` markers classify as absent; empty or wrong-typed non-null markers are routed to their operation's shape validation. For `agent`/`model`, null is absent; invalid non-null values use existing typed hint diagnostics. Cover native supported hint scalar and provider candidate-list shapes, including invalid member and all-invalid lists through selection. |
| Markdown and YAML sources | Exercise duplicate keys, trailing invalid content within the frontmatter boundary or YAML document, YAML implicit null, and rejection of a second YAML document. For Markdown, the body after the closing fence is valid. Cover the Markdown frontmatter loader and shared YAML data loader independently. |
| JSON-family sequence sources | `.json` and `.json5` share `data::load_document_from_text`'s JSON5 branch. Cover a duplicate, trailing invalid content, and accepted JSON5 comments and trailing commas there. JSONL and NDJSON share `parse_line_delimited`; accept blank lines, reject duplicate keys and garbage with the actual record line. |
| Provider config loaders | Test strict JSON file and inline env with a shared document validator, plus JSONC, TOML and YAML with separate fixtures. Test duplicates and trailing garbage for each, JSONC comments and trailing commas, TOML's legal trailing comment, and YAML implicit null and a second document. Inline env tests add the size limit and an env-name location. Non-regular files, invalid UTF-8, and over-limit bytes are candidate fallthrough cases. |
| Provider config field extraction | A missing model, empty/whitespace-only string, and optional JSON/YAML null produce no candidate value. Wrong root/model type and wrong intermediate type in `model.name` are unreadable. Test string extraction once, then a control and one bad type through flat, nested, Claude's `env.ANTHROPIC_MODEL` priority, and Pi's two independent fields. Pi's valid provider alone yields no model. A missing optional field can use the lower layer. |
| Config environment path fields | Unset env leaves its normal candidates. Whitespace-only or relative overrides are invalid and cannot become file probes. Absolute redirects and exclusive scope follow Rules 17–18. The Goose path list follows platform separators, skips empty components, and probes valid absolute members last-first. One invalid member produces a located info result and the valid members remain usable. |

- [x] **Exercise Public Contracts**
  - Use in-process library preflight, preparation and lookup results for
    matrix coverage. Spawn one CLI control plus one or two representative
    negatives per sequence loader. Assert the rendered location, typed
    diagnostic and no launched work. Provider config is a passive lookup
    surface, so group CLI wiring checks around info fallthrough, fatal
    required-model resolution, and source rendering instead of spawning a
    process per config field.
  - Inspect the changed validators for `#[serde(default)]`, `Option<T>`
    that loses required presence, string-filtering `filter_map`, silent
    `unwrap_or_default()` and discarded parse errors via `.ok()`.
    For a matrix regression record results for the rest of its validator
    or loader row and shape column. Preserve source guard coverage.
- [x] **Verify Package Gates**
  - Use the rust-testing and OS skills and the repository's tier gates.
    Run `just test` and `just lint` in Simplified Schema, Darkmatter and
    Claudine. Run Claudine `just test-l2` for provider review and silent
    behavior with the shared terminal harness and non-focusing spawns.
    Keep L1 provider and config fixtures deterministic and environment-local.
  - Track Linux, macOS, native Windows and WSL2 evidence per package and
    tier. Reuse qualifying exact-tree evidence, run Linux here, and use the
    documented unattended hosts or matching CI runs for the other three.
    Run lint on the four native environments where available, separately
    from CI's Linux lint gate. The documented `just cross-check` recipe
    creates a synthetic commit, so use exact-tree CI/receipts for that
    route and run package recipes on authorized host copies for uncommitted
    validation. Use `BatchMode=yes` and the OS skill's host inventory.
    Missing host/evidence is an environment verification gap, recorded with
    the package, environment, recipe and actual failure or unavailability.
    Continue independent verification. The all-platform criterion requires
    passing evidence.
- [x] **Close Implementation Log**
  - Run the three schema freshness checks and the provider generation check
    against the final tree, then `git diff --check`. Confirm only intended
    outputs and the exact coordinator migration set changed. Record executed
    tests, the performance sample, report examples, and differences from
    the spec for review after Phase 7. Check off completed tasks and record
    the actual verification status. Leave the feature in its active directory.