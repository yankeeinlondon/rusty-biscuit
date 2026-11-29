---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-11-22-better-errors-and-dry-run/spec.md"
plan: "claudine/features/2026-11-22-better-errors-and-dry-run/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/trail.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/site.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/types.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/report_diagnostics.rs
    - darkmatter/lib/tests/l1/shared_diagnostics.rs
    - darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
    - claudine/lib/src/composition/sequence/model.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/commands/mod.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/outcome.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/tests.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/composition_seams.rs
    - claudine/cli/tests/l1/context_construction_guard.rs
    - claudine/cli/tests/l1/switch_catalog_guard.rs
    - claudine/cli/tests/l1/error_guards/transport-allow.toml
    - claudine/cli/tests/fixtures/check/fleet-run1/renderers/_fleet.yaml
    - claudine/cli/tests/fixtures/check/fleet-run1/renderers/_find.md
    - claudine/cli/tests/fixtures/check/fleet-run2/renderers/_fleet.yaml
    - claudine/cli/tests/fixtures/check/fleet-run2/renderers/_find.md
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
docs_updated_during_phase_1:
    - claudine/docs/cli/sequence.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/inline/preflight-checks.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/claudine/SKILL.md
    - darkmatter/docs/use-skills/use-darkmatter/library.md
source_files_during_phase_2:
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/sequence_groups.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/removed.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/tests/fixtures/schema_keys/expected.json
    - claudine/lib/tests/fixtures/schema_keys/sequence.md
    - claudine/lib/tests/l1/claudine_schemas.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/lifecycle_one_implementation_guard.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/registration_inventory.rs
    - claudine/lib/tests/l1/schema_key_parity.rs
    - claudine/lib/tests/l1/sequence_schema.rs
    - claudine/registration/formal-sequence-file.yaml
    - claudine/registration/group-catalog-file.yaml
    - claudine/registration/group-file.yaml
    - claudine/registration/sequence-document.yaml
    - claudine/registration/sequence.yaml
    - claudine/registration/task-file.yaml
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/position_parity_tests.rs
    - darkmatter/dmls/src/diagnostics/observed.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/schema_key_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/errors/blocks.rs
    - darkmatter/lib/src/markdown/schemas/bound_operands.rs
    - darkmatter/lib/src/markdown/schemas/clean.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/tests/l1/error_snapshots/markdown_error.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/schema_key_findings.rs
    - darkmatter/lib/tests/l1/schema_phase_validation.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/outcome.rs
    - simplified-schema/lib/src/prepared.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/composition.rs
    - simplified-schema/lib/src/schema/export.rs
    - simplified-schema/lib/src/schema/mod.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/validation/suggest.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/tests/l1/key_declarations.rs
    - simplified-schema/lib/tests/l1/main.rs
docs_updated_during_phase_2:
    - claudine/docs/topics/schemas.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/simplified-schema/SKILL.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
source_files_during_phase_3:
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/formal.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/tests.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/main.rs
- claudine/lib/tests/l1/lifecycle_one_implementation_guard.rs
docs_updated_during_phase_3:
- claudine/docs/cli/sequence.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/claudine/SKILL.md
source_files_during_phase_4:
- darkmatter/lib/src/markdown/compose/passive.rs
- darkmatter/lib/src/markdown/compose/mod.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
- darkmatter/lib/src/markdown/compose/expression/error.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
- darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
- darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
- darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
- darkmatter/lib/src/markdown/compose/frontmatter_shell_expansion.rs
- darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
- darkmatter/lib/src/markdown/compose/conditions.rs
- darkmatter/lib/src/markdown/compose/inline/shell_expansion.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/schemas/slots/session.rs
- darkmatter/lib/src/findings/mod.rs
- darkmatter/lib/tests/l1/passive_compose.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/findings.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_positions.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/prepare/tests.rs
- claudine/lib/src/composition/guardrails.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/provider.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/composition_seams.rs
- claudine/lib/src/doctor/registration_tests.rs
docs_updated_during_phase_4:
- darkmatter/docs/inline/preflight-checks.md
- darkmatter/docs/topics/caching.md
- claudine/docs/cli/sequence.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- darkmatter/docs/use-skills/use-darkmatter/library.md
- .claude/skills/claudine/SKILL.md
source_files_during_phase_5:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/compose/prep/tests.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/selection.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/document_check/tests.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/composition/dry_run.rs
- claudine/cli/src/commands/wrap/composition/dry_run/tests.rs
- claudine/cli/src/commands/wrap/composition/mod.rs
- claudine/cli/src/commands/wrap/composition/pipeline.rs
- claudine/cli/src/commands/wrap/composition/preflight.rs
- claudine/cli/src/commands/wrap/composition/runner.rs
- claudine/cli/src/commands/wrap/composition/target.rs
- claudine/cli/src/commands/wrap/harness_orch/shell_options.rs
- claudine/cli/src/commands/wrap/mod.rs
- claudine/cli/src/commands/wrap/selection_trace.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/report.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/main.rs
- claudine/cli/src/perf/report.rs
- claudine/cli/tests/fixtures/check/codes/invalid_arguments/control/args.txt
- claudine/cli/tests/fixtures/check/codes/invalid_arguments/control/doc.md
- claudine/cli/tests/fixtures/check/codes/invalid_arguments/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/invalid_arguments/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/model_required/control/args.txt
- claudine/cli/tests/fixtures/check/codes/model_required/control/doc.md
- claudine/cli/tests/fixtures/check/codes/model_required/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/model_required/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/multiple_executables/control/args.txt
- claudine/cli/tests/fixtures/check/codes/multiple_executables/control/ask.md
- claudine/cli/tests/fixtures/check/codes/multiple_executables/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/multiple_executables/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/multiple_executables/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/multiple_executables/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/no_executable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/no_executable/control/metadata.md
- claudine/cli/tests/fixtures/check/codes/no_executable/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/no_executable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/no_executable/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/provider_not_installed/control/args.txt
- claudine/cli/tests/fixtures/check/codes/provider_not_installed/control/doc.md
- claudine/cli/tests/fixtures/check/codes/provider_not_installed/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/provider_not_installed/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/provider_unknown/control/args.txt
- claudine/cli/tests/fixtures/check/codes/provider_unknown/control/doc.md
- claudine/cli/tests/fixtures/check/codes/provider_unknown/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/provider_unknown/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/provider_unresolved/control/args.txt
- claudine/cli/tests/fixtures/check/codes/provider_unresolved/control/doc.md
- claudine/cli/tests/fixtures/check/codes/provider_unresolved/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/provider_unresolved/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/selection_key_as_data/control/args.txt
- claudine/cli/tests/fixtures/check/codes/selection_key_as_data/control/ask.md
- claudine/cli/tests/fixtures/check/codes/selection_key_as_data/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/selection_key_as_data/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/selection_key_as_data/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/selection_key_as_data/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/sequence_shape/control/args.txt
- claudine/cli/tests/fixtures/check/codes/sequence_shape/control/ask.md
- claudine/cli/tests/fixtures/check/codes/sequence_shape/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/sequence_shape/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/sequence_shape/finding/seq.yaml
- claudine/cli/tests/l1/argv_normalization.rs
- claudine/cli/tests/l1/authored_text_rendering.rs
- claudine/cli/tests/l1/completion_committed_prompt_schema.rs
- claudine/cli/tests/l1/completion_resolution_round_trip.rs
- claudine/cli/tests/l1/compose_cli.rs
- claudine/cli/tests/l1/compose_frontmatter_model.rs
- claudine/cli/tests/l1/compose_prompt_tiers.rs
- claudine/cli/tests/l1/compose_repository_context.rs
- claudine/cli/tests/l1/context_construction_guard.rs
- claudine/cli/tests/l1/ctx_launch_anchor.rs
- claudine/cli/tests/l1/ctx_per_run.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/entry_point_parity.rs
- claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_dry_run_pty.rs
- claudine/cli/tests/l1/lifecycle_renamed_events.rs
- claudine/cli/tests/l1/literal_glob_hint.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_notice.rs
- claudine/cli/tests/l1/registrations_command.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/sequence_cli.rs
- claudine/cli/tests/l1/sequence_dry_run.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_jit.rs
- claudine/cli/tests/l1/sequence_overlay_pty.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/setter_after_switch.rs
- claudine/cli/tests/l1/wrap_compose_agent.rs
- claudine/cli/tests/l1/wrap_compose_preflight.rs
- claudine/cli/tests/l1/wrap_compose_validation.rs
- claudine/cli/tests/l1/wrap_inline_compose.rs
- claudine/cli/tests/l1/wrap_perf.rs
- claudine/cli/tests/l1/wrap_sequence_composition.rs
- claudine/cli/tests/level2/level2_dry_run_approval_capture.rs
- claudine/cli/tests/level2/level2_dry_run_metadata_capture.rs
- claudine/cli/tests/level2/level2_explicit_operation_file_miss.rs
- claudine/cli/tests/level2/level2_lifecycle_dispatch.rs
- claudine/cli/tests/level2/level2_perf_capture.rs
- claudine/cli/tests/level2/main.rs
- claudine/lib/src/composition/agent_message.rs
- claudine/lib/src/composition/coordinator/invocation.rs
- claudine/lib/src/composition/coordinator/tests.rs
- claudine/lib/src/composition/error/render/selection.rs
- claudine/lib/src/composition/looping/frame.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/preflight/tests.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/prepare/bootstrap.rs
- claudine/lib/src/composition/prepare/bootstrap/tests.rs
- claudine/lib/src/composition/prepare/service/tests.rs
- claudine/lib/src/composition/schema/tests.rs
- claudine/lib/src/composition/select.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/task/group.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/sequence/task/tests/inline_check.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/config/json_conversion.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/dispatch/loader.rs
- claudine/lib/src/dispatch/loader/tests.rs
- claudine/lib/src/harness/shell.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/tests/l1/report_diagnostics.rs
- claudine/lib/tests/l1/path_lookup_guard.rs
docs_updated_during_phase_5:
- claudine/cli/README.md
- claudine/docs/cli/index.md
- claudine/docs/cli/sequence.md
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/topics/composition.md
- claudine/docs/topics/execution-flow.md
- claudine/docs/topics/flow-control/flow-control-reference.md
- claudine/docs/topics/flow-control/flow-control.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/frontmatter-properties.md
- claudine/docs/topics/output.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/architecture.md
- .claude/skills/claudine/cli-commands.md
- .claude/skills/claudine/cli-reference.md
- claudine/docs/use-skills/use-claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/sequences.md
source-code:
    - claudine/lib/src/doctor/registration_tests.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/trail.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/site.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/types.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/report_diagnostics.rs
    - darkmatter/lib/tests/l1/shared_diagnostics.rs
    - darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
    - claudine/lib/src/composition/sequence/model.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/commands/mod.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/outcome.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/tests.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/composition_seams.rs
    - claudine/cli/tests/l1/context_construction_guard.rs
    - claudine/cli/tests/l1/switch_catalog_guard.rs
    - claudine/cli/tests/l1/error_guards/transport-allow.toml
    - claudine/cli/tests/fixtures/check/fleet-run1/renderers/_fleet.yaml
    - claudine/cli/tests/fixtures/check/fleet-run1/renderers/_find.md
    - claudine/cli/tests/fixtures/check/fleet-run2/renderers/_fleet.yaml
    - claudine/cli/tests/fixtures/check/fleet-run2/renderers/_find.md
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
    - claudine/cli/tests/l1/sequence_groups.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/removed.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/tests/fixtures/schema_keys/expected.json
    - claudine/lib/tests/fixtures/schema_keys/sequence.md
    - claudine/lib/tests/l1/claudine_schemas.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/lifecycle_one_implementation_guard.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/registration_inventory.rs
    - claudine/lib/tests/l1/schema_key_parity.rs
    - claudine/lib/tests/l1/sequence_schema.rs
    - claudine/registration/formal-sequence-file.yaml
    - claudine/registration/group-catalog-file.yaml
    - claudine/registration/group-file.yaml
    - claudine/registration/sequence-document.yaml
    - claudine/registration/sequence.yaml
    - claudine/registration/task-file.yaml
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/position_parity_tests.rs
    - darkmatter/dmls/src/diagnostics/observed.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/schema_key_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/errors/blocks.rs
    - darkmatter/lib/src/markdown/schemas/bound_operands.rs
    - darkmatter/lib/src/markdown/schemas/clean.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/tests/l1/error_snapshots/markdown_error.rs
    - darkmatter/lib/tests/l1/schema_key_findings.rs
    - darkmatter/lib/tests/l1/schema_phase_validation.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/outcome.rs
    - simplified-schema/lib/src/prepared.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/composition.rs
    - simplified-schema/lib/src/schema/export.rs
    - simplified-schema/lib/src/schema/mod.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/validation/suggest.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/tests/l1/key_declarations.rs
    - simplified-schema/lib/tests/l1/main.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/sequence/normalize.rs
    - claudine/lib/src/composition/sequence/declarations.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/sequence/providers.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - darkmatter/lib/src/markdown/compose/passive.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
    - darkmatter/lib/src/markdown/compose/frontmatter_shell_expansion.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/conditions.rs
    - darkmatter/lib/src/markdown/compose/inline/shell_expansion.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/tests/l1/passive_compose.rs
    - darkmatter/lib/tests/l1/dynamic_schema_slot_positions.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/guardrails.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/provider.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/prep/tests.rs
    - claudine/cli/src/commands/wrap/composition/dry_run.rs
    - claudine/cli/src/commands/wrap/composition/dry_run/tests.rs
    - claudine/cli/src/commands/wrap/composition/mod.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/preflight.rs
    - claudine/cli/src/commands/wrap/composition/runner.rs
    - claudine/cli/src/commands/wrap/composition/target.rs
    - claudine/cli/src/commands/wrap/harness_orch/shell_options.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/selection_trace.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/report.rs
    - claudine/cli/src/commands/wrap/sequence/review/tests.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/src/perf/report.rs
    - claudine/cli/tests/fixtures/check/codes/invalid_arguments/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/invalid_arguments/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/invalid_arguments/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/invalid_arguments/finding/doc.md
    - claudine/cli/tests/fixtures/check/codes/model_required/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/model_required/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/model_required/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/model_required/finding/doc.md
    - claudine/cli/tests/fixtures/check/codes/multiple_executables/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/multiple_executables/control/ask.md
    - claudine/cli/tests/fixtures/check/codes/multiple_executables/control/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/multiple_executables/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/multiple_executables/finding/ask.md
    - claudine/cli/tests/fixtures/check/codes/multiple_executables/finding/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/no_executable/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/no_executable/control/metadata.md
    - claudine/cli/tests/fixtures/check/codes/no_executable/control/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/no_executable/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/no_executable/finding/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/provider_not_installed/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/provider_not_installed/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/provider_not_installed/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/provider_not_installed/finding/doc.md
    - claudine/cli/tests/fixtures/check/codes/provider_unknown/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/provider_unknown/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/provider_unknown/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/provider_unknown/finding/doc.md
    - claudine/cli/tests/fixtures/check/codes/provider_unresolved/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/provider_unresolved/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/provider_unresolved/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/provider_unresolved/finding/doc.md
    - claudine/cli/tests/fixtures/check/codes/selection_key_as_data/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/selection_key_as_data/control/ask.md
    - claudine/cli/tests/fixtures/check/codes/selection_key_as_data/control/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/selection_key_as_data/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/selection_key_as_data/finding/ask.md
    - claudine/cli/tests/fixtures/check/codes/selection_key_as_data/finding/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/sequence_shape/control/args.txt
    - claudine/cli/tests/fixtures/check/codes/sequence_shape/control/ask.md
    - claudine/cli/tests/fixtures/check/codes/sequence_shape/control/seq.yaml
    - claudine/cli/tests/fixtures/check/codes/sequence_shape/finding/args.txt
    - claudine/cli/tests/fixtures/check/codes/sequence_shape/finding/seq.yaml
    - claudine/cli/tests/l1/argv_normalization.rs
    - claudine/cli/tests/l1/authored_text_rendering.rs
    - claudine/cli/tests/l1/completion_committed_prompt_schema.rs
    - claudine/cli/tests/l1/completion_resolution_round_trip.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/compose_frontmatter_model.rs
    - claudine/cli/tests/l1/compose_prompt_tiers.rs
    - claudine/cli/tests/l1/compose_repository_context.rs
    - claudine/cli/tests/l1/ctx_launch_anchor.rs
    - claudine/cli/tests/l1/ctx_per_run.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/level1_dry_run_pty.rs
    - claudine/cli/tests/l1/lifecycle_renamed_events.rs
    - claudine/cli/tests/l1/literal_glob_hint.rs
    - claudine/cli/tests/l1/provider_tail_launch.rs
    - claudine/cli/tests/l1/provider_tail_notice.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/research_sequence_artifacts.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_dry_run.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_jit.rs
    - claudine/cli/tests/l1/sequence_overlay_pty.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/setter_after_switch.rs
    - claudine/cli/tests/l1/wrap_compose_agent.rs
    - claudine/cli/tests/l1/wrap_compose_preflight.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/cli/tests/l1/wrap_inline_compose.rs
    - claudine/cli/tests/l1/wrap_perf.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/cli/tests/level2/level2_dry_run_approval_capture.rs
    - claudine/cli/tests/level2/level2_dry_run_metadata_capture.rs
    - claudine/cli/tests/level2/level2_explicit_operation_file_miss.rs
    - claudine/cli/tests/level2/level2_lifecycle_dispatch.rs
    - claudine/cli/tests/level2/level2_perf_capture.rs
    - claudine/cli/tests/level2/main.rs
    - claudine/lib/src/composition/agent_message.rs
    - claudine/lib/src/composition/coordinator/invocation.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/render/selection.rs
    - claudine/lib/src/composition/looping/frame.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/prepare/bootstrap/tests.rs
    - claudine/lib/src/composition/prepare/service/tests.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/select.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/task/group.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/tests/inline_check.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/config/json_conversion.rs
    - claudine/lib/src/diagnostics/registry.rs
    - claudine/lib/src/dispatch/loader.rs
    - claudine/lib/src/dispatch/loader/tests.rs
    - claudine/lib/src/harness/shell.rs
    - claudine/lib/tests/l1/path_lookup_guard.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/alias.rs
    - darkmatter/lib/src/markdown/compose/shell_blocks/mod.rs
    - Cargo.lock
    - claudine/cli/src/completion/operation_file.rs
    - claudine/cli/src/completion/operation_file/recovery_tests.rs
    - claudine/cli/src/completion/walker.rs
    - claudine/lib/src/composition/resolve.rs
    - darkmatter/cli/schemas/output/clean.yaml
    - darkmatter/cli/schemas/output/code-block.yaml
    - darkmatter/cli/schemas/output/compose.yaml
    - darkmatter/cli/schemas/output/delta.yaml
    - darkmatter/cli/schemas/output/edit.yaml
    - darkmatter/cli/schemas/output/get.yaml
    - darkmatter/cli/schemas/output/graph.yaml
    - darkmatter/cli/schemas/output/hash.yaml
    - darkmatter/cli/schemas/output/init.yaml
    - darkmatter/cli/schemas/output/list-themes.yaml
    - darkmatter/cli/schemas/output/render.yaml
    - darkmatter/cli/schemas/output/rm.yaml
    - darkmatter/cli/schemas/output/schema-about.yaml
    - darkmatter/cli/schemas/output/schema-detect.yaml
    - darkmatter/cli/schemas/output/schema-triggers.yaml
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/schemas/output/set.yaml
    - darkmatter/cli/schemas/output/toc.yaml
    - darkmatter/cli/schemas/output/validate-refs.yaml
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_clean_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_clean_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_clean_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_empty_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_empty_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/output_commands.rs
    - darkmatter/cli/tests/l1/reference_report_baselines.rs
    - darkmatter/lib/Cargo.toml
    - darkmatter/lib/src/findings/presentation/generic.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/presentation/reference.rs
    - darkmatter/lib/src/findings/reference/basename.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/markdown/reference/report.rs
    - darkmatter/lib/tests/l1/collection_blocks/budget.rs
    - darkmatter/lib/tests/l1/collection_blocks/provenance.rs
    - darkmatter/lib/tests/l1/collection_discovery.rs
    - darkmatter/lib/tests/l1/collection_execution.rs
    - darkmatter/lib/tests/l1/directive_authored_lines.rs
    - darkmatter/lib/tests/l1/expression_recovery.rs
    - darkmatter/lib/tests/l1/glob_implementation_guard.rs
    - darkmatter/lib/tests/l1/load_data_diagnostics.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/reference_suggestions.rs
    - darkmatter/cli/tests/fixtures/findings/notes.md
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/tests/l1/error_guards.rs
    - claudine/cli/tests/l1/error_guards/sequence_scope.rs
    - claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
    - claudine/cli/tests/l1/compose_removed_grammar.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/catalog-types/src/acp_server_mode.rs
    - claudine/catalog-types/src/cli_switch.rs
    - claudine/catalog-types/src/signal_table.rs
    - claudine/cli/src/commands/signals.rs
    - claudine/cli/src/commands/wrap/exec/wiring/tests.rs
    - claudine/cli/src/commands/wrap/profile/codex.rs
    - claudine/cli/src/commands/wrap/profile/pi.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/sequence_error_blocks.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_empty.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_exclusive_executable.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_external_wrong_type.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_invalid.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_null_item.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_reference_not_found.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_reference_not_found_unlocated.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_source_parse_unknown_field_noun.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_source_parse_yaml.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_source_read.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_step_name_missing.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_unknown_task_field_near_miss.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_unknown_task_field_no_near_miss.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_empty.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_exclusive_executable.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_external_wrong_type.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_invalid.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_null_item.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_reference_not_found.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_reference_not_found_unlocated.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_source_parse_unknown_field_noun.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_source_parse_yaml.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_source_read.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_step_name_missing.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_unknown_task_field_near_miss.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_unknown_task_field_no_near_miss.snap
    - claudine/cli/tests/level2/level2_initialize_generated_transclusion.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/docs/providers/catalog.json
    - claudine/docs/providers/facts/antigravity.yaml
    - claudine/docs/providers/facts/claude.yaml
    - claudine/docs/providers/facts/pi.yaml
    - claudine/docs/providers/steering-activation.yaml
    - claudine/docs/research/providers/agent-cli/_schema.yaml
    - claudine/docs/research/providers/agent-cli/_types.yaml
    - claudine/docs/research/providers/reasoning-level/_schema.yaml
    - claudine/docs/research/providers/sandboxing/providers/_schema.yaml
    - claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml
    - claudine/docs/research/providers/signals/_schema.yaml
    - claudine/gen/src/agent_errors_check.rs
    - claudine/gen/src/agent_errors_check/review6_tests.rs
    - claudine/gen/src/inputs.rs
    - claudine/gen/src/main.rs
    - claudine/gen/src/signals.rs
    - claudine/gen/src/signals/emit.rs
    - claudine/gen/src/steering_catalog.rs
    - claudine/gen/src/steering_check.rs
    - claudine/gen/src/vocabulary.rs
    - claudine/gen/src/vocabulary/tests.rs
    - claudine/gen/tests/fixtures/generated-artifact-baseline.json
    - claudine/gen/tests/l1/agent_errors_check.rs
    - claudine/gen/tests/l1/cli_switches.rs
    - claudine/gen/tests/l1/fixtures_provenance.rs
    - claudine/gen/tests/l1/generate_ux.rs
    - claudine/gen/tests/l1/model_config_research.rs
    - claudine/gen/tests/l1/pipeline.rs
    - claudine/gen/tests/l1/signals_sidecar_mirror.rs
    - claudine/gen/tests/l1/signals_validation.rs
    - claudine/gen/tests/l1/steering_activation.rs
    - claudine/gen/tests/l1/steering_check.rs
    - claudine/lib/src/composition/error/render/sequence.rs
    - claudine/lib/src/composition/error/render/sequence_loop.rs
    - claudine/lib/src/composition/error/site.rs
    - claudine/lib/src/composition/sequence/data.rs
    - claudine/lib/src/composition/sequence/declarations/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/reapproval.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/mcp/inject.rs
    - claudine/lib/src/mcp/inject/tests.rs
    - claudine/lib/src/opencode_config.rs
    - claudine/lib/src/provider/antigravity/data.rs
    - claudine/lib/src/provider/pi/data.rs
    - claudine/lib/src/signals/bespoke.rs
    - claudine/lib/src/signals/bespoke/tests.rs
    - claudine/lib/src/signals/generated.rs
    - claudine/lib/src/signals/harvest.rs
    - claudine/lib/src/signals/hub.rs
    - claudine/lib/src/signals/mod.rs
    - claudine/lib/src/signals/projection_equivalence_tests.rs
    - claudine/lib/src/signals/semantics_tests.rs
    - claudine/lib/src/steering/generated.rs
    - claudine/lib/src/steering/native/claude_registry.rs
    - claudine/lib/src/stream/logs/opencode/bridge/tests/signal_projection.rs
    - claudine/lib/src/stream/protocol/kimi/tests.rs
    - claudine/lib/src/stream/protocol/pi/rpc.rs
    - claudine/lib/src/stream/protocol/qwen.rs
    - claudine/lib/src/stream/providers/kimi/tests.rs
    - claudine/lib/src/stream/providers/qwen.rs
    - claudine/lib/src/stream/providers/vocabulary.rs
    - claudine/lib/tests/l1/agent_errors_fleet.rs
    - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/config_notices.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slot_template_types.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slots.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/lib/src/markdown/compose/transclusion/resolver.rs
    - darkmatter/lib/src/markdown/compose/transclusion/types.rs
    - darkmatter/lib/src/markdown/reference/mod.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/missing_inclusion_findings.rs
    - darkmatter/lib/tests/l1/schema_enhancements_matrix/envelope.rs
    - darkmatter/lib/tests/l1/shipped_corpus_invocation.rs
    - simplified-schema/lib/tests/l1/shipped_corpus.rs
documentation:
    - claudine/docs/cli/sequence.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/inline/preflight-checks.md
    - claudine/docs/topics/schemas.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
    - darkmatter/docs/topics/caching.md
    - claudine/cli/README.md
    - claudine/docs/cli/index.md
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/execution-flow.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/output.md
    - .claude/skills/claudine/SKILL.md
    - darkmatter/docs/use-skills/use-darkmatter/library.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/simplified-schema/SKILL.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/cli-reference.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/dependencies.md
    - darkmatter/docs/errors/composition-problems.md
    - docs/dependencies.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/README.md
    - claudine/docs/getting-started/index.md
    - claudine/docs/pipeline.md
    - claudine/docs/rendezvous/current-state.md
    - claudine/docs/research/README.md
    - claudine/docs/research/local-ai/local_runners/_fleet.md
    - claudine/docs/research/local-ai/local_runners/_research.md
    - claudine/docs/research/providers/acp/_fleet.md
    - claudine/docs/research/providers/acp/_research.md
    - claudine/docs/research/providers/acp/qwen.md
    - claudine/docs/research/providers/agent-cli/_fleet.md
    - claudine/docs/research/providers/agent-cli/_research.md
    - claudine/docs/research/providers/agent-errors/_fleet.md
    - claudine/docs/research/providers/agent-errors/_pilot-codex.md
    - claudine/docs/research/providers/agent-errors/_research.md
    - claudine/docs/research/providers/agent-logging/_fleet.md
    - claudine/docs/research/providers/agent-logging/_research.md
    - claudine/docs/research/providers/agent-logging/codex.md
    - claudine/docs/research/providers/agent-models/_fleet.md
    - claudine/docs/research/providers/agent-models/_research.md
    - claudine/docs/research/providers/agent-permissions/_fleet.md
    - claudine/docs/research/providers/agent-permissions/_research.md
    - claudine/docs/research/providers/mcp/_fleet.md
    - claudine/docs/research/providers/mcp/_research.md
    - claudine/docs/research/providers/memory/_fleet.md
    - claudine/docs/research/providers/memory/_research.md
    - claudine/docs/research/providers/model-config/_fleet.md
    - claudine/docs/research/providers/model-config/_research.md
    - claudine/docs/research/providers/model-config/antigravity.md
    - claudine/docs/research/providers/non-interactive-sessions/_fleet.md
    - claudine/docs/research/providers/non-interactive-sessions/_research.md
    - claudine/docs/research/providers/plugins/_fleet.md
    - claudine/docs/research/providers/plugins/_research.md
    - claudine/docs/research/providers/reasoning-level/_fleet.md
    - claudine/docs/research/providers/reasoning-level/_research.md
    - claudine/docs/research/providers/reasoning-level/kilo.md
    - claudine/docs/research/providers/reasoning-level/qwen.md
    - claudine/docs/research/providers/resume/_fleet.md
    - claudine/docs/research/providers/resume/_research.md
    - claudine/docs/research/providers/sandboxing/providers/_fleet.md
    - claudine/docs/research/providers/sandboxing/providers/antigravity.md
    - claudine/docs/research/providers/sandboxing/providers/kimi.md
    - claudine/docs/research/providers/sandboxing/providers/pi.md
    - claudine/docs/research/providers/signals/_fleet.md
    - claudine/docs/research/providers/signals/_research.md
    - claudine/docs/research/providers/signals/opencode.md
    - claudine/docs/research/providers/skills/_fleet.md
    - claudine/docs/research/providers/skills/_research.md
    - claudine/docs/research/providers/slash-commands/_fleet.md
    - claudine/docs/research/providers/slash-commands/_research.md
    - claudine/docs/research/providers/steering/_fleet.md
    - claudine/docs/research/providers/steering/_research.md
    - claudine/docs/research/providers/steering/antigravity.md
    - claudine/docs/research/providers/steering/pi.md
    - claudine/docs/research/providers/subagents/_fleet.md
    - claudine/docs/research/providers/subagents/_research.md
    - claudine/docs/research/providers/subagents/kilo.md
    - claudine/docs/research/providers/subagents/opencode.md
    - claudine/docs/research/providers/system-prompt/_fleet.md
    - claudine/docs/research/providers/system-prompt/_research.md
    - claudine/docs/research/providers/usage/_fleet.md
    - claudine/docs/research/providers/usage/_research.md
    - claudine/docs/research/summary/acp.md
    - claudine/docs/research/summary/agent-cli.md
    - claudine/docs/research/summary/agent-logging.md
    - claudine/docs/research/summary/agent-models.md
    - claudine/docs/research/summary/agent-permissions.md
    - claudine/docs/research/summary/agent-plugins.md
    - claudine/docs/research/summary/agent-skills.md
    - claudine/docs/research/summary/local-runners.md
    - claudine/docs/research/summary/mcp.md
    - claudine/docs/research/summary/model-config.md
    - claudine/docs/research/summary/non-interactive-sessions.md
    - claudine/docs/research/summary/plugins.md
    - claudine/docs/research/summary/session-resumption.md
    - claudine/docs/research/summary/slash-commands.md
    - claudine/docs/research/summary/steering.md
    - claudine/docs/research/summary/subagents.md
    - claudine/docs/research/summary/system-prompt.md
    - claudine/docs/shared-resources/agent-skills/skills-properties-extended.md
    - claudine/docs/topics/codex-app-server.md
    - claudine/docs/topics/how-to-create-a-new-provider.md
    - claudine/docs/topics/pi-rpc.md
    - claudine/docs/topics/provider-metadata.md
    - claudine/docs/topics/steering-activation.md
    - claudine/docs/topics/steering-routing.md
    - claudine/docs/topics/stream-parsing.md
    - claudine/rendezvous/README.md
    - darkmatter/README.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - docs/topics/agentic-research-as-a-typed-knowledge-pipeline.md
    - darkmatter/docs/errors/message-standard.md
    - .claude/skills/claudine/opencode-event-sources.md
    - .claude/skills/claudine/research-contracts.md
    - .claude/skills/claudine/summaries/subagents.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/local-llm-runners/SKILL.md
    - .claude/skills/local-llm-runners/llamacpp.md
    - .claude/skills/local-llm-runners/lmstudio.md
    - .claude/skills/local-llm-runners/ollama.md
    - .claude/skills/local-llm-runners/omlx.md
    - .claude/skills/local-llm-runners/vllm.md
    - .claude/skills/model-config/SKILL.md
    - .claude/skills/model-config/providers.md
completed-phase: 8
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
    - simplified-schema
    - claudine-gen
    - claudine-catalog-types
decisions-for-review:
    - |-
      The passive check is built but NOT yet `--dry-run`. Switching the dispatch made 285 existing L1 tests fail, 208 of them
      for real reasons: the old preview runs the library preflight (dynamic and file-referenced sequence sources, list
      classification, groups, task files, catalogs, preflight errors), and this phase's walker reports those as not checked,
      so a dry run would have said "fine" where a real run fails. `main.rs` routes a document dry run to
      `commands/document_check` only when `document_check::enabled()`, today the `test-fixtures` seam
      `CLAUDINE_TEST_PASSIVE_DRY_RUN` (`1` human, `json` JSON). `--dry-run` and `--dry-run-shell` behave as before.
      Alternatives: ship the switch and migrate about 40 test files now, or keep the old preview as a fallback for what the
      walker cannot reach. Redo: once the walker reuses `Loader::walk_plan`/preflight (plan Rule 9), delete `enabled()`,
      route every document dry run there, add `--json`, refuse `--dry-run-shell`, and migrate the old preview's L1
      suites (`sequence_sources_cli`, `sequence_errors_cli`, `entry_point_parity`, `argv_normalization`,
      `compose_prompt_tiers`, `wrap_sequence_composition`, `level1_dry_run_pty`, `wrap_compose_preflight`, …).
    - |-
      `--json` is not declared. Declaring it on `SharedComposeArgs` (spec) took a provider's own `--json` out of the caller
      tail after the file (`provider_tail_launch::a_resume_carries_the_tail_exactly_once` failed). Shipping the spec's flag
      is a behavior change for callers who forward `--json` to a provider; it needs either acceptance of that, or a different
      name. Redo: add the flag with the switch and update that test.
    - |-
      The sequence walker reads the root's authored `sequence` list directly (string and mapping items, executables,
      `with`, `agent`, `model`, `prompt`) instead of `normalize.rs`/the preflight loader. It does not walk nested groups,
      task files, nested or referenced sequences, or command-backed lists (each is an `info` not-checked row). Redo:
      Rule 9's shared walker; keep the finding codes and messages.
    - |-
      The provider chain is written out in `document_check/selection.rs` (flag, `agent=` setter, `with.agent`, prompt
      frontmatter `agent`, root `agent`) rather than recorded inside `wrap/sequence/providers.rs::select_target` and
      `wrap/composition/target.rs` (Rule 10). List-valued `agent`, `preferred_agent`, and the review rules are not
      modeled. Not installed = error; unresolved = error on a non-terminal stderr, warning on a terminal. Redo: record
      attempts at the selector's decision points and render them.
    - |-
      The model requirement is a presence check over `-m`, the provider's model variables, `MODEL`, `with.model`, the
      prompt's `model`, and the profile's configured default, instead of reusing `resolve_model_and_validate`'s pure
      precedence. Redo with Rule 10.
    - |-
      The dry-run guard sits in Darkmatter's `prepare_resolved` and `prepare_site` (after the built-in blacklist, before
      approval) and again in `execute_prepared_outcome`. It refuses with `ShellExpansionError::SkippedInDryRun`, so a
      preview depending on any command is `not checked` as a whole. Rule 6's deferred-value propagation (skip only the
      dependent parts) and the remote/ask/read-approval passive policy are not built. Remote reads in a dry run follow
      `allow_remote_transclusion` plus the `network` permission, as a real compose does.
    - |-
      The preview composes `Markdown::compose_with` directly (`document_check::preview::compose_passively`, added to the
      `compose_with` allowlist) with `with_dry_run()` and `CacheAccessMode::Off`. Caller setters, `--set`, and a task's
      `with:` are inserted into the document's frontmatter. The canonical `prepare_*` path was not used because its staged
      initialize and approval are effects. Alternative: a `dry_run` field on `PrepareOptions` applied in
      `canonical_compose_options`. Redo if the canonical preparer gains a passive mode.
    - |-
      The three new Darkmatter codes live in `darkmatter::findings::FINDING_CODES`, not in `COMPOSE_DIAGNOSTIC_CODES` (the
      `md --deny` catalog), because `md compose` does not emit them yet. Claudine's dry-run codes (`composition.*`,
      `internal.bug`) are in a test-only `CHECK_CODES` list, not in `diagnostics/registry.rs`, which holds error codes with
      lifecycle facets. Redo when Rule 13 wires `md compose`, and if these become lifecycle errors.
    - |-
      `Diagnostic` gained `hint`, `notes` (used for the provider chain lines), and `trail`. `ReferenceDetails` gained `base`,
      `resolved`, `searched`, and `suggestions`. All are omitted when empty, so existing JSON is byte-identical. The legacy
      `iteration_path`/`included_via` are not yet serialized from `trail` (Rule 2). `RelatedLocation` reuses the existing
      `DiagnosticRelated`. The reference renderer of `md validate refs` was not extracted (Rule 4); `FindingReport` has its
      own renderer.
    - |-
      `missing_document`'s hint names the path relative to the launch directory (`DocumentConstruct::launch_dir`). For a
      sequence step the host overrides `base` with the sequence file, as the spec's example shows.
    - |-
      Phase 2: `removed(<replacement>)` is block-form only (a property's whole value), stored apart from `properties` in
      `SchemaShape::key_declarations` (`KeyDeclarations`, boxed with the opt-in to stay under clippy's enum-size limit), and
      lowered to a `false` property plus the owner's `x-darkmatter-removed` annotation. It is refused on a pattern key, a
      `$` key, a `types` entry, and inside an inline `{ … }`. A removed key's problem points at the owner (`path`) with the
      key as `offending_property`, so positions land on the key token; the old `/fail_fast`-style path is gone.
    - |-
      Phase 2: `$advise-unknown-keys` is an object-level block key whose list names exact keys never advised on; it is
      read from the object's own declaration and not inherited through `$extends`/spreads. Advice needs a unique best
      candidate; the `<string>` catch-all never silences it, an intentional pattern key does.
    - |-
      Phase 2: the shared ranker lives at `simplified_schema::validation::suggest` (moved verbatim from `md clean`; its
      message text is unchanged). DMLS shows the hint by appending it to the message (`"{message}; {hint}"`) and in
      `data.hint`, since LSP has no hint field; `md schema validate` writes `hint` only when present.
    - |-
      Phase 2: no related declaration location is attached to a removed or near-miss finding. The prepared JSON Schema
      carries no declaration positions, so nothing proves one; `related` stays empty and the parity fixture asserts no
      related position. Adding it means threading the schema source map into `annotate_key_problems`.
    - |-
      Phase 2: root `fail_fast: null` is now a schema error (previously valid to the schema and refused only by the
      parser), as Rule 14's null-presence rule requires. Group legs are now the closed `leg` (a leg's undeclared key such as
      `owner:` is a schema error, as the parser already refused it), while a sequence step stays open.
    - |-
      Phase 2: the parser's removal table (`composition/sequence/removed.rs`) classifies each annotated object of the
      prepared `sequence-document.yaml` payload by what it declares: the root, `tasks` → group, `side_effect` → task. It
      panics if a key the parser refuses is not declared removed for that owner, so the schema and the parser cannot drift.
      Group and task `execution` share the spec's replacement text; `execution: serial` still appends the parser's
      value-specific example.
    - |-
      Phase 2: new `kind: yaml-schema` members `task-file.yaml` (a closed `leg`), `group-file.yaml` (a closed `group`),
      and `group-catalog-file.yaml` (open root, `groups:` of groups). The catalog root stays open because the parser reads
      only `kind` and `groups`. No tracked file uses these kinds yet.
    - |-
      Phase 2: near-miss advice is a compose warning too (`ComposeWarning::schema_key_advice`), so `md compose` and
      Claudine's passive check show it; `md schema validate` reports only problems (advice is not in its record), which a
      later phase may add if wanted.
    - |-
      Phase 2: the passive check judges only the sequence root (Markdown frontmatter or a YAML file by kind) and reports
      only key findings (removed, unknown, near-miss). Typed values are left to the parser and each prompt's composition,
      because a templated value is not final in a dry run. Task, group, and sequence files loaded by reference are not
      judged: the hand-written walker does not load them (Phase 3 moves this check onto the shared walker).
    - |-
      Phase 2: two Phase 1 lint failures were fixed in passing because the Darkmatter gate needs them: a clippy
      `type_complexity` in `darkmatter/lib/tests/l1/findings.rs` (a `DryRunCase` alias), and `ContractVerdict::Rows` in
      `call_check.rs` now boxes its `PropertyDef` (the shape grew by one pointer).
    - |-
      Phase 3: completion flags. The pipeline prompt treats Phase 3 as the final phase and asks for `implemented: true`,
      but the plan has `total-phases: 8` and Phases 4–8 are unstarted. Set: `completed-phase: 3`, the phase-3 file lists,
      and the cumulative `source-code` / `documentation` lists on the plan and this log; the spec keeps `implemented-by:
      "claude/opus"` and is NOT marked `implemented: true`. Set it when Phase 8 closes.
    - |-
      Phase 3: a check-mode root task's property is its authored key, `sequence[i]`; a real run's stays `tasks[i]`, and
      `TaskIdentity` is `tasks[i]` in both. Changing the real-run label would change every preflight message (Phase 8's
      Rule 16 sweep is the place to decide it). Likewise a referenced data file's child property is `sequence[i]` even for
      a bare list or an offset selection, as the real run labels it; the CLI then locates the finding at the file only.
    - |-
      Phase 3: missing-input grading assumes `prompt_for_missing: true` (with the observed stdin/stderr terminals) instead
      of reading the user's configuration, because the passive check reads no configuration until Phase 5's passive
      projection. With the setting off, a non-interactive verdict is an error either way; only an interactive run with the
      setting off is graded too leniently (warning).
    - |-
      Phase 3: recovering input discovery (`InputDiscoveryOptions::recovering`) skips an item, leg, or owner it cannot
      read; the walk reports that failure at its task, so its inputs are simply absent from the inventory. A root
      `sequence:` that is a file reference or `{{ }}` expression is still planned fail-fast
      (`resolve_sequence_plan_with`): one bad row there leaves the whole root list unread with one root failure. Nested
      references recover row by row (`plan_referenced_sequence_recovering`); giving the root reference the same treatment
      means a recovering `resolve_sequence_plan_with`.
    - |-
      Phase 3: a referenced document that fails to parse is reported with its loader's message, which carries the resolved
      path and the line and column as text; the finding has no structured source location in that file. Giving loader
      errors a `DiagnosticSource` is an error-site change (Phase 8 **Complete Sequence Sites**).
    - |-
      Phase 3: `compose`/`inline-compose` checks now parse the document's lifecycle and judge its literals
      (`document_check::check_single`), two of the refusals `prepare.rs` makes before composition. The others there
      (removed validation keys, removed loop and sequence reads, the inline baseline rehearsal) are still not run by the
      check. Redo: Phase 4 **Mark Previews** composes through the canonical preparer's passive mode, which makes all of
      them, and then deletes this stand-in.
    - |-
      Phase 3: a task's preview is left unchecked only for its own missing inputs; an owner's missing value passed down
      through `with:` (the frozen-complete reproduction) still previews the nested prompt and adds its schema errors.
      Phase 4's placeholder marking settles this.
    - |-
      Phase 4: deferral is carried by authored text, not by a new value type. A deferred frontmatter value keeps its
      authored text and the request's `PassiveSession` maps that text to its `DeferralReason`; a read of it raises
      `ExpressionError::Unavailable`, which propagates like any evaluation error (lookups, conditions, collections,
      arguments, paths, `with:`) and is never recovered by `try`/`||`. Alternative: a `Value::Deferred` variant in the
      evaluator, which is exact per site but touches every value consumer and serializer. Trade-off: two values with
      identical authored text in one request share deferral, which is harmless because identical text evaluates
      identically. Redo if a case needs per-site identity: replace the text map with a site-keyed one in
      `passive.rs::check_read`.
    - |-
      Phase 4: in a dry run the body shell stages (`ShellExpansion`, `ShellBlocks`) report as disabled
      (`ComposeOptions::is_enabled`), and `pipeline/mod.rs` records each `::shell` / `::shell-block` site as a deferral
      before skipping, instead of running the stage in a "skip" mode. Alternative: thread the session through the stage.
      Trade-off: the stage's own approval and "did not run" internals are never reached, which is the point. Redo if a
      stage gains effect-free work a dry run should still do.
    - |-
      Phase 4: the plan's network `ask` does not exist: `NetworkPermission` is `allow`/`deny` (plus invalid), so a dry
      run fetches an allowed remote read with no persistent store and keeps a denied one's typed refusal; nothing asks.
      The plan's `info` finding for a read needing approval is a `SchemaTemplate` deferral (the only read that asks is a
      schema slot's), surfaced by Claudine as a `not checked` row. Redo if a network `ask` is added: map it to
      `DeferralReason::ReadNeedsApproval` in `build_remote_fetch_runtime`.
    - |-
      Phase 4: provider-query functions (`pr`, `pr_list`, `cicd`, `cicd_list`) are deferred, like shell and ping probes,
      rather than queried under the network policy. Alternative: treat them as allowed remote reads. Trade-off: a dry
      run never reaches a provider's API, so it cannot preview a body that reads one. Redo in
      `functions/mod.rs::passive_refusal` if previews should query providers.
    - |-
      Phase 4: `dm.compose.empty_body` is emitted by Claudine's preview (with the cause from
      `ComposeReport.excluded_blocks`) and by the canonical preparer's `ComposedBodyEmpty { cause }`; `md compose` does
      not yet emit it, which is Phase 6 "Combine Document Checks". Only top-level excluded blocks are recorded
      (children's are not merged). At Phase 4, the classifier treated any recorded exclusion as the cause of the whole
      empty result, even when another block ran and produced no text. See the review 22 and 23 corrections. `composition.no_executable`
      suppresses the empty-body finding structurally: the no-executable error path returns before any preview. Redo in
      Phase 6 if `md` needs the finding.
    - |-
      Phase 4: an `Interpolation` deferral carries no line (the rewrite pass sees span text, not file positions);
      `ShellDirective`, `ShellBlock`, and `BlockCondition` carry their file line, and a `FrontmatterValue` from a
      command carries its line when the shell candidate knows it. Redo if Phase 6's shared report needs located spans:
      thread `located()` through `interpolation/rewrite.rs`.
    - |-
      Phase 4: a dry run's schema-slot session is `SessionMode::ReferenceCheck` (resolves what it can without asking);
      an unresolved template records a `SchemaTemplate` deferral whose `authored` is the slot error's text, since the
      template has no single authored span. Redo if the report should show the slot reference itself.
    - |-
      Phase 4 (preview decision, settled): the canonical preparer has a passive mode (`PrepareOptions.passive`) and the
      preview composes through `prepare_direct` / `prepare_inline`; the `fm_insert` of setters and `with:` and the
      `compose_with` call in `preview.rs` are gone (its `composition_seams` allowlist entry removed), as is
      `check_single`'s lifecycle stand-in, since the preparer makes those refusals plus the inline baseline rehearsal.
      The inline guardrails are read without being created (`load_guardrails_passively`). The input check
      (`prompt_inputs`) prepares passively too, so a command value no longer skips it. Alternative kept open by the
      plan: a separate passive composer, rejected because it duplicates composition (R1). Redo only if the preparer
      gains an effect a dry run cannot skip.
    - |-
      Phase 4: a nested prompt task's `with:` now reaches its preview as the real walk evaluates it:
      `Loader::record_prompt_reference` notes the evaluated values and late keys on the open `CheckedTask`
      (`with_evaluated`, `with_late`), and the preview passes them as data beneath the caller's setters (the task-turn
      precedence). At Phase 4, a task with late `with:` keys skipped the input check and preview, and the dry run
      classified a body task's `with:` by whether it held `{{`. Body preparation now uses the document and caller
      inputs, as the live body step does. A prompt whose owner misses an input (`inventory.prompts` with a `missing` owner)
      is held: `inputs` and `preview` are not checked, instead of repeating the owner's missing input. Alternative:
      evaluate `with:` again in the CLI, which would be a second evaluator. Redo if body tasks' `with:` should be
      evaluated by the walk too.
    - |-
      Phase 4: the human preview marks each deferred construct by appending `[not evaluated in a dry run]` after a
      deferred `{{ … }}` span and at the end of a deferred directive line (`::shell`, `::shell-block`, `::block`); the
      JSON envelope carries no preview, so the rows are the machine-readable form. Rows sharing a reason are grouped by
      the shared renderer (`not checked: \`::block\` condition, interpolation (…)`). Alternative: styled (dim) text,
      which would be lost when stdout is piped. Redo in Phase 5/6 if the preview format is settled differently.
    - |-
      Phase 5: the dry run reads configuration from the launch repository (as a real run's `ensure_config_exists`
      would), through the passive projection `load_claudine_config_passive`. A missing configuration reads as defaults
      with a note; an invalid one is a root error and the check continues on defaults, so the rest of the document is
      still checked. Alternative: stop at an invalid configuration, as a real run does. Redo in `document_check::run` if
      a dry run should refuse to go on.
    - |-
      Phase 5: `--json` is Claudine's on `compose`, `inline-compose`, and `sequence` (the plan's default ruling, not
      overruled): before the first `--` it is the report flag and requires `--dry-run`; a provider's own `--json` is
      forwarded after `--` (`provider_tail_launch::a_resume_carries_the_tail_exactly_once`).
    - |-
      Phase 5: an explicit provider (`--goose`, `--provider`, a document `agent:`) is now checked for installation:
      `composition.provider_not_installed` (environment origin, error) when its binary is not on `PATH`, since the real
      run fails at launch. Tests that dry-run with an explicit provider install a stub. Alternative: a warning. Redo in
      `document_check/selection.rs::installed` if an absent provider should not fail the check.
    - |-
      Phase 5: the provider prediction the check shows does not apply the graph-wide `defer_runtime_written` move
      (a hint that a lifecycle `set` may rewrite is still predicted, not deferred to the launch). The selection trace
      labels a direct composition's link "{file} agent". Redo in `document_check/selection.rs` if the check should mark
      such a hint as decided at launch.
    - |-
      Phase 5: a required input that the root's `initialize` writes with a literal `set` is reported `not checked`
      ("the root's `initialize` writes it when it runs") instead of `composition.missing_properties`, matching the
      spec's passivity table and the real run, which reads those writes before collecting inputs. The keys are found
      with the real walk's over-collecting `collect_written_keys` (now public). An `initialize` that writes through a
      shell or a template still leaves the input missing. Alternative: report it missing (the old test's expectation).
    - |-
      Phase 5: `push_error` never reports Darkmatter's catch-all `dm.compose.failure`: an error Claudine types
      takes its own code, and an error neither crate types is `internal.bug` (as the plan's Route Dry Runs asks).
      `internal.bug` has no fixture, because no document should reach it.
    - |-
      Phase 5: deleted tests (each logged with its reason under Phase 5 → Migrate Preview Suites): two
      `--dry-run-shell` tests, three header-table tests, the dry-run approval-prompt PTY test, the dry-run perf report
      test, and the 8-test L2 metadata-capture file. `--perf` is accepted and does nothing under `--dry-run`.
    - |-
      Phase 5: a directly invoked YAML sequence with a document-level `prompt:` broke on its second real-run step
      when inline completion wrote Markdown frontmatter into the `.yaml` file. Three `sequence_sources_cli` tests
      used task prompts to avoid the write-back defect. The first review's repair restored YAML write-back and added
      two-step cases. The 2026-11-28 review 7 correction records the verification.
    - |-
      Phase 6: Claudine and the `md compose` and `md render` document envelopes publish every non-empty
      `trail` in order, including trails with only inclusion or iteration frames. The legacy projection
      suppresses `trail` unless it holds a host frame, preserving the reference JSON baselines for
      `md validate refs` and `md graph --validate`. Both projections retain the existing `included_via`
      and `iteration_path` rules.
    - |-
      Phase 6: `Diagnostic::with_trail` now puts the host's frames outside the frames a record already has instead of
      replacing them, so a Claudine projection of a Darkmatter error keeps its iteration and inclusion context (and
      Claudine JSON now shows those frames in `trail`). Alternative: keep replace semantics and have Claudine merge.
      Redo in `with_trail` and the Claudine callers that build trails.
    - |-
      Phase 6: the reference presentation (`findings::ReferencePresentation`) renders the `ReferenceValidationReport`
      directly; it is not built by converting the report into a `FindingReport`, because the output needs facts a
      `Diagnostic` does not hold (syntax kind behind the construct token, scanned count, listing, root title). The
      generic `FindingReport::presentation()` shares the glyph, path, and layout helpers. Alternative: carry those facts
      on `Diagnostic` and render one model; that risks the byte-identical baselines.
    - |-
      Phase 6: suggestions are capped at three for reference findings and kept at five for operation-file recovery
      (`recover_operation_file`), so real-run output is unchanged; the cap is a parameter of the shared search.
      Alternative: three everywhere (update `recovery_enriches_explicit_no_match_without_selecting_suggestion`).
    - |-
      Phase 6: Claudine passes an always-admit permission callback to the shared document resolver, because
      Darkmatter's only file permission (`file-read`) governs schema-slot reads, not root or task documents. A refusal
      is still typed end to end. Redo if document reads gain a permission: pass the policy's callback in
      `source.rs::reference_finding` and `document_check::load_root`.
    - |-
      Phase 6: `preflight::Loader::load_prompt` and `source.rs::resolve_sequence_reference` (named by Rule 5) are not
      yet wired to the shared reference builder; Phase 8's Complete Sequence Sites splits resolution/read/parse in
      `source.rs`/`data.rs` and routes reference resolution to the builder there. The check walk's no-match finding
      already goes through it.
    - |-
      Phase 6: after a reference stop, `md compose` prints the combined findings report only when the call, schema,
      or empty-body check contributes a finding or a not-checked row; otherwise it prints the existing reference report
      unchanged. Inside the combined report a reference row is worded as a finding (``file not found in `::file` `` with
      a hint) rather than the reference table row. An empty-body finding is not raised when the emptiness depends on the
      broken reference itself. Alternative: always print the combined form after a reference stop, which changes every
      existing broken-reference output. Redo in `darkmatter/cli/src/commands/compose/combined.rs`.
    - |-
      Phase 6: case-only suggestions are hidden only when the name opens the same file as the wanted path (file
      identity), so on a case-sensitive volume `Notes.md` is now suggested beside a missing `notes.md` (previously
      always hidden). On macOS/Windows the same-file branch has run only in CI. Alternative: keep hiding every
      case-only name.
    - |-
      Phase 6: a body that composes to nothing now warns `dm.compose.empty_body` on an ordinary `md compose` run
      (deniable with `--deny dm.compose.empty_body`), as Rule 13 grades it. One existing test now sees the extra
      record. Alternative: emit it only in the combined report after a reference stop.
    - |-
      Phase 6: the slow L1 test `sequence_errors_cli::a_malformed_task_with_is_the_with_family_error_at_the_task`
      (5.6 s in the package run, 3.8 s alone; four spawns in a loop) was split into four macro-generated tests
      (about 1 s each). No assertion changed.
    - |-
      Phase 6: canonical prompt preparation in a dry run does not expand shell aliases:
      `ComposeOptions::with_passive_session` installs a passive alias record that starts no login shell and reads
      every name as not an alias, so the built-in blacklist judges the authored commands on that route. At the Phase 6
      checkpoint, sequence source expressions and templates used a separate lookup that could still start a shell.
      The current passive check covers those routes too. Found on Windows, where alias lookup started PowerShell during a
      `claudine --dry-run` and wrote its profile cache into the fixture home (`dry_run_check::a_dry_run_writes_nothing_anywhere`,
      `a_preview_leaves_what_needs_an_effect_as_written_and_marks_it`). The dry-run docs already promised no login-shell
      probe. Alternative: resolve aliases from a static profile read, which would keep blacklist parity for aliased
      commands but still reads user shell configuration.
    - |-
      Phase 7: a real run's preflight stop is wrapped in `CompositionError::CheckFailed` only when the passive check
      finds an error or warning; otherwise the old error block prints unchanged (a missing root document, for example).
      The report keeps errors and warnings and drops info and not-checked rows, which describe what a passive check
      could not do, not why this run stopped. Its last line, `The run stopped at: <cause>`, names the failure the
      lifecycle read, because the first row is not always it (the "first row differs" baseline). Alternative: always
      wrap and show every row.
    - |-
      Phase 7: the advisory pass before task one runs the passive check with `Purpose::Advisory`. It walks the task graph,
      checks schema keys and reports step-data warnings. Provider selection, input checks and previews are skipped, so
      the advisories are independent of collected answers and need no recheck after collection. The first attempt prints
      them when `--silent` is absent.
      Alternative: rerun the full check after input collection, which repeats work the real preflight just did and can
      disagree with it.
    - |-
      Phase 7 changed dry-run output: a root body task whose root still lacks an input (not written by `initialize`) is
      now one `not checked` preview row, like a held prompt task, instead of a second "is a required property" error for
      the same missing input. Found while pinning the inputs boundary; the input row itself is unchanged.
    - |-
      Phase 7: the scope allowlist tags every `Sequence…` entry `sequence-error-standard` (the Phase 8 burn-down) and
      every other `outside-scope`, rather than `phase-8`, so `docs/` can name the tag without naming a feature phase. 64
      of the 118 catch-all entries are non-sequence variants, listed so a new variant of any kind cannot silently reach
      the generic block. Alternative: guard only `Sequence…` variants.
    - |-
      Phase 7 was verified in a scratch clone (`/home/build/.cache/rb-p7/repo`, `git clone --shared`, not a worktree or
      branch) because another session's half-finished move of `claudine/docs/research/` breaks `include_str!` paths and
      no claudine test compiles in this worktree. Every edit was made in the worktree and copied into the clone; the
      clone's results stand for this worktree's tree minus that move.
    - |-
      Phase 7: the report's closing `The run stopped at:` line is left out when a row's message already is the failure,
      or its text after a wrapper's `…: ` prefix (a reference cycle printed its chain twice; a transclusion failure its
      file twice). It stays whenever no row says it, as in the "first row differs" baseline. Alternative: always print
      it, or print it only when the failure belongs to a different task than the first row.
    - |-
      Phase 7: report rows now carry what the replaced block said. A missing input's row adds its schema description (``
      `topic` (string — what is reviewed) ``), in dry runs too, and a typed selection failure's row takes the block's
      remedy, now `SequenceTaskProviderProblem::remedy()`. 27 existing tests that read the old block's text were
      rewritten to the report's rows; none lost its subject. Still open: a document `agent: []` shows two rows, the
      selection failure and the passive check's schema verdict (`/agent: [] is not valid …`) for the same value, in a
      dry run and in the real-run report alike. Deduplicating them belongs with the schema-check integration (Phase 2's
      unticked "Integrate Schema Checks").
    - |-
      Phase 7 ticked Phase 1's "Prove Passive Reports" and "Enforce Phase Scope" on the evidence of Phases 4–7 (fleet
      fixtures and snapshots, the code catalog and its snapshots, the effect and no-write tests, Darkmatter's allow/deny
      loopback counts, the real-preflight baselines, and the scope and mapping guards). Two sub-items have no dedicated
      test that I found: an `ask` remote-read request count and an `md` equivalent of the fleet fixtures; Darkmatter's
      finding fixtures live in `darkmatter/cli/tests/fixtures/findings/`, not the `lib/` path the plan names.
    - |-
      Phase 7 split the three `with_file_provenance::*_on_every_route` tests (each 5–6.4 s before this phase, since they
      ran three routes in turn) into one test per route; the names gained `::direct`, `::named_by_a_root`, and
      `::nested_as_a_task`.
    - |-
      Phase 8: sequence errors carry a new `SequenceSite` (optional file, property, task) rather than the boxed
      `TaskSite` the plan named. `TaskSite` needs a graph identity and enclosing frames that only the passive check
      computes, so a real run's loader and a root-file error could not supply one. Alternative: make `TaskSite`'s
      identity optional and use it everywhere, which ties the error type to the preflight graph. Redo: replace
      `SequenceSite` in `lib/src/composition/error/site.rs` and its constructors.
    - |-
      Phase 8: a site is filled on the way up: a loader raises an unlocated site and the first caller that knows the
      file calls `CompositionError::locate_sequence` (the innermost location wins), instead of passing a site down
      into every loader. Runtime variants keep their existing `task`/`task_path` fields beside `site`, so some data
      is held twice. Alternative: thread the site through every loader signature and drop the old fields, which
      touches far more call sites and the lifecycle `err.detail` shape.
    - |-
      Phase 8: the reshaped sequence errors keep their old facets: code `composition.failed`, the same category,
      disposition and origin, and a `detail` without the new site. Only `err.msg` wording changed (one-based step
      numbers, construct nouns, causes). Alternative: give each variant its own code and put file/property in
      `detail`, which helps `when:` handlers but changes what existing handlers match. The sequence hints are
      capitalized sentences while the dry run's own hints are lowercase.
    - |-
      Phase 8 originally reported an unknown key in a `kind: task` file twice. The dry run now reports one
      located schema row per unknown key. The schema supplies its suggestion, and the report omits the parser's
      separate row for the same occurrence.
    - |-
      Phase 8: the dry-run preview now reports the preparation's warnings (a `::file` target that does not parse or
      cannot be read, which the real run tolerates with a `_Could not transclude_` notice and a printed warning).
      Like every warning, it makes a dry run exit 2. Alternative: report them as `info`, which keeps the exit status
      0 but hides a problem the real run warns about.
    - |-
      Phase 8: `DiagnosticSource::file` now serializes with `/` separators on native Windows (`C:/work/doc.md`), as
      the spec asks for JSON `file` values; on Unix it is written unchanged so a `\` in a file name survives. This
      changes Windows JSON output of `md --output json` and Claudine's dry-run envelope. Alternative: keep the
      native spelling and exempt `source.file` in the spec. Redo: remove `serialize_portable_file` in
      `darkmatter/lib/src/markdown/compose/expression/diagnostics.rs` and revert the four test files and
      `data-contracts.md`.
    - |-
      Phase 8 (Darkmatter): a missing transclusion target's record and status block were reworded and given a hint
      and resolved path, but the plain reference tables of `md validate refs`, `md graph`, and `md compose`'s
      reference stop are unchanged (their JSON gained `hint`, `base`, `resolved`, `searched`, `suggestions`), and
      the reference-check record keeps its old message (`Missing local target: …`). The hint's path is relative to
      the directory the reference resolved against, because the library does not know the launch directory.
      Alternative: add a hint row to the plain tables, which changes every plain baseline.
    - |-
      Phase 8: this phase repaired the committed research move (`b74da8c2a`), which another session started: 158
      files of `docs/research/<topic>` path literals, 60 relative references inside moved files, the sandboxing
      schema's `load_data` path, and an `EnvelopeRejected` exception for the draft
      `claudine/schemas/provider-research.yaml`. Without it nothing compiled. Alternative: verify in a scratch clone
      as Phase 7 did and leave the repair to that session. Redo: if that session finishes the draft schema, its
      exception in `shipped_schema_corpus.rs` fails as stale and must be removed.
source_files_during_phase_6:
    - darkmatter/lib/src/markdown/compose/shell_expansion/alias.rs
    - darkmatter/lib/src/markdown/compose/shell_blocks/mod.rs
    - Cargo.lock
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/tests.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/completion/operation_file.rs
    - claudine/cli/src/completion/operation_file/recovery_tests.rs
    - claudine/cli/src/completion/walker.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/lib/src/composition/resolve.rs
    - claudine/lib/src/composition/sequence/source.rs
    - darkmatter/cli/schemas/output/clean.yaml
    - darkmatter/cli/schemas/output/code-block.yaml
    - darkmatter/cli/schemas/output/compose.yaml
    - darkmatter/cli/schemas/output/delta.yaml
    - darkmatter/cli/schemas/output/edit.yaml
    - darkmatter/cli/schemas/output/get.yaml
    - darkmatter/cli/schemas/output/graph.yaml
    - darkmatter/cli/schemas/output/hash.yaml
    - darkmatter/cli/schemas/output/init.yaml
    - darkmatter/cli/schemas/output/list-themes.yaml
    - darkmatter/cli/schemas/output/render.yaml
    - darkmatter/cli/schemas/output/rm.yaml
    - darkmatter/cli/schemas/output/schema-about.yaml
    - darkmatter/cli/schemas/output/schema-detect.yaml
    - darkmatter/cli/schemas/output/schema-triggers.yaml
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/schemas/output/set.yaml
    - darkmatter/cli/schemas/output/toc.yaml
    - darkmatter/cli/schemas/output/validate-refs.yaml
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_clean_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_clean_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_clean_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_empty_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_empty_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/output_commands.rs
    - darkmatter/cli/tests/l1/reference_report_baselines.rs
    - darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
    - darkmatter/lib/Cargo.toml
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/generic.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/presentation/reference.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/findings/reference/basename.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/findings/trail.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/reference/report.rs
    - darkmatter/lib/tests/l1/collection_blocks/budget.rs
    - darkmatter/lib/tests/l1/collection_blocks/provenance.rs
    - darkmatter/lib/tests/l1/collection_discovery.rs
    - darkmatter/lib/tests/l1/collection_execution.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/directive_authored_lines.rs
    - darkmatter/lib/tests/l1/expression_recovery.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/glob_implementation_guard.rs
    - darkmatter/lib/tests/l1/load_data_diagnostics.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/passive_compose.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/reference_suggestions.rs
    - darkmatter/lib/tests/l1/report_diagnostics.rs
    - darkmatter/lib/tests/l1/shared_diagnostics.rs
    - darkmatter/cli/tests/fixtures/findings/notes.md
docs_updated_during_phase_6:
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/dependencies.md
    - darkmatter/docs/errors/composition-problems.md
    - docs/dependencies.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
source_files_during_phase_7:
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/error_guards.rs
    - claudine/cli/tests/l1/error_guards/sequence_scope.rs
    - claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
    - claudine/lib/src/composition/error/render/selection.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/tests/l1/compose_removed_grammar.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
docs_updated_during_phase_7:
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/pre-flight-checks.md
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_8:
    - claudine/catalog-types/src/acp_server_mode.rs
    - claudine/catalog-types/src/cli_switch.rs
    - claudine/catalog-types/src/signal_table.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/signals.rs
    - claudine/cli/src/commands/wrap/exec/wiring/tests.rs
    - claudine/cli/src/commands/wrap/profile/codex.rs
    - claudine/cli/src/commands/wrap/profile/pi.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/providers.rs
    - claudine/cli/src/commands/wrap/sequence/review/tests.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
    - claudine/cli/tests/l1/error_guards/sequence_scope.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/research_sequence_artifacts.rs
    - claudine/cli/tests/l1/sequence_error_blocks.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_empty.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_exclusive_executable.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_external_wrong_type.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_invalid.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_null_item.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_reference_not_found.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_reference_not_found_unlocated.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_source_parse_unknown_field_noun.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_source_parse_yaml.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_source_read.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_step_name_missing.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_unknown_task_field_near_miss.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_unknown_task_field_no_near_miss.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_empty.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_exclusive_executable.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_external_wrong_type.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_invalid.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_null_item.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_reference_not_found.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_reference_not_found_unlocated.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_source_parse_unknown_field_noun.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_source_parse_yaml.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_source_read.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_step_name_missing.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_unknown_task_field_near_miss.snap
    - claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_unknown_task_field_no_near_miss.snap
    - claudine/cli/tests/level2/level2_initialize_generated_transclusion.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/docs/providers/catalog.json
    - claudine/docs/providers/facts/antigravity.yaml
    - claudine/docs/providers/facts/claude.yaml
    - claudine/docs/providers/facts/pi.yaml
    - claudine/docs/providers/steering-activation.yaml
    - claudine/docs/research/providers/agent-cli/_schema.yaml
    - claudine/docs/research/providers/agent-cli/_types.yaml
    - claudine/docs/research/providers/reasoning-level/_schema.yaml
    - claudine/docs/research/providers/sandboxing/providers/_schema.yaml
    - claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml
    - claudine/docs/research/providers/signals/_schema.yaml
    - claudine/gen/src/agent_errors_check.rs
    - claudine/gen/src/agent_errors_check/review6_tests.rs
    - claudine/gen/src/inputs.rs
    - claudine/gen/src/main.rs
    - claudine/gen/src/signals.rs
    - claudine/gen/src/signals/emit.rs
    - claudine/gen/src/steering_catalog.rs
    - claudine/gen/src/steering_check.rs
    - claudine/gen/src/vocabulary.rs
    - claudine/gen/src/vocabulary/tests.rs
    - claudine/gen/tests/fixtures/generated-artifact-baseline.json
    - claudine/gen/tests/l1/agent_errors_check.rs
    - claudine/gen/tests/l1/cli_switches.rs
    - claudine/gen/tests/l1/fixtures_provenance.rs
    - claudine/gen/tests/l1/generate_ux.rs
    - claudine/gen/tests/l1/model_config_research.rs
    - claudine/gen/tests/l1/pipeline.rs
    - claudine/gen/tests/l1/signals_sidecar_mirror.rs
    - claudine/gen/tests/l1/signals_validation.rs
    - claudine/gen/tests/l1/steering_activation.rs
    - claudine/gen/tests/l1/steering_check.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/render/selection.rs
    - claudine/lib/src/composition/error/render/sequence.rs
    - claudine/lib/src/composition/error/render/sequence_loop.rs
    - claudine/lib/src/composition/error/site.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/resolve.rs
    - claudine/lib/src/composition/sequence/data.rs
    - claudine/lib/src/composition/sequence/declarations.rs
    - claudine/lib/src/composition/sequence/declarations/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/normalize.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/reapproval.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/mcp/inject.rs
    - claudine/lib/src/mcp/inject/tests.rs
    - claudine/lib/src/opencode_config.rs
    - claudine/lib/src/provider/antigravity/data.rs
    - claudine/lib/src/provider/pi/data.rs
    - claudine/lib/src/signals/bespoke.rs
    - claudine/lib/src/signals/bespoke/tests.rs
    - claudine/lib/src/signals/generated.rs
    - claudine/lib/src/signals/harvest.rs
    - claudine/lib/src/signals/hub.rs
    - claudine/lib/src/signals/mod.rs
    - claudine/lib/src/signals/projection_equivalence_tests.rs
    - claudine/lib/src/signals/semantics_tests.rs
    - claudine/lib/src/steering/generated.rs
    - claudine/lib/src/steering/native/claude_registry.rs
    - claudine/lib/src/stream/logs/opencode/bridge/tests/signal_projection.rs
    - claudine/lib/src/stream/protocol/kimi/tests.rs
    - claudine/lib/src/stream/protocol/pi/rpc.rs
    - claudine/lib/src/stream/protocol/qwen.rs
    - claudine/lib/src/stream/providers/kimi/tests.rs
    - claudine/lib/src/stream/providers/qwen.rs
    - claudine/lib/src/stream/providers/vocabulary.rs
    - claudine/lib/tests/l1/agent_errors_fleet.rs
    - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
    - claudine/lib/tests/l1/sequence_schema.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/config_notices.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slot_template_types.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slots.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/transclusion/resolver.rs
    - darkmatter/lib/src/markdown/compose/transclusion/types.rs
    - darkmatter/lib/src/markdown/reference/mod.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/missing_inclusion_findings.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/schema_enhancements_matrix/envelope.rs
    - darkmatter/lib/tests/l1/shipped_corpus_invocation.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - simplified-schema/lib/tests/l1/shipped_corpus.rs
docs_updated_during_phase_8:
    - claudine/README.md
    - claudine/cli/README.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/getting-started/index.md
    - claudine/docs/pipeline.md
    - claudine/docs/rendezvous/current-state.md
    - claudine/docs/research/README.md
    - claudine/docs/research/local-ai/local_runners/_fleet.md
    - claudine/docs/research/local-ai/local_runners/_research.md
    - claudine/docs/research/providers/acp/_fleet.md
    - claudine/docs/research/providers/acp/_research.md
    - claudine/docs/research/providers/acp/qwen.md
    - claudine/docs/research/providers/agent-cli/_fleet.md
    - claudine/docs/research/providers/agent-cli/_research.md
    - claudine/docs/research/providers/agent-errors/_fleet.md
    - claudine/docs/research/providers/agent-errors/_pilot-codex.md
    - claudine/docs/research/providers/agent-errors/_research.md
    - claudine/docs/research/providers/agent-logging/_fleet.md
    - claudine/docs/research/providers/agent-logging/_research.md
    - claudine/docs/research/providers/agent-logging/codex.md
    - claudine/docs/research/providers/agent-models/_fleet.md
    - claudine/docs/research/providers/agent-models/_research.md
    - claudine/docs/research/providers/agent-permissions/_fleet.md
    - claudine/docs/research/providers/agent-permissions/_research.md
    - claudine/docs/research/providers/mcp/_fleet.md
    - claudine/docs/research/providers/mcp/_research.md
    - claudine/docs/research/providers/memory/_fleet.md
    - claudine/docs/research/providers/memory/_research.md
    - claudine/docs/research/providers/model-config/_fleet.md
    - claudine/docs/research/providers/model-config/_research.md
    - claudine/docs/research/providers/model-config/antigravity.md
    - claudine/docs/research/providers/non-interactive-sessions/_fleet.md
    - claudine/docs/research/providers/non-interactive-sessions/_research.md
    - claudine/docs/research/providers/plugins/_fleet.md
    - claudine/docs/research/providers/plugins/_research.md
    - claudine/docs/research/providers/reasoning-level/_fleet.md
    - claudine/docs/research/providers/reasoning-level/_research.md
    - claudine/docs/research/providers/reasoning-level/kilo.md
    - claudine/docs/research/providers/reasoning-level/qwen.md
    - claudine/docs/research/providers/resume/_fleet.md
    - claudine/docs/research/providers/resume/_research.md
    - claudine/docs/research/providers/sandboxing/providers/_fleet.md
    - claudine/docs/research/providers/sandboxing/providers/antigravity.md
    - claudine/docs/research/providers/sandboxing/providers/kimi.md
    - claudine/docs/research/providers/sandboxing/providers/pi.md
    - claudine/docs/research/providers/signals/_fleet.md
    - claudine/docs/research/providers/signals/_research.md
    - claudine/docs/research/providers/signals/opencode.md
    - claudine/docs/research/providers/skills/_fleet.md
    - claudine/docs/research/providers/skills/_research.md
    - claudine/docs/research/providers/slash-commands/_fleet.md
    - claudine/docs/research/providers/slash-commands/_research.md
    - claudine/docs/research/providers/steering/_fleet.md
    - claudine/docs/research/providers/steering/_research.md
    - claudine/docs/research/providers/steering/antigravity.md
    - claudine/docs/research/providers/steering/pi.md
    - claudine/docs/research/providers/subagents/_fleet.md
    - claudine/docs/research/providers/subagents/_research.md
    - claudine/docs/research/providers/subagents/kilo.md
    - claudine/docs/research/providers/subagents/opencode.md
    - claudine/docs/research/providers/system-prompt/_fleet.md
    - claudine/docs/research/providers/system-prompt/_research.md
    - claudine/docs/research/providers/usage/_fleet.md
    - claudine/docs/research/providers/usage/_research.md
    - claudine/docs/research/summary/acp.md
    - claudine/docs/research/summary/agent-cli.md
    - claudine/docs/research/summary/agent-logging.md
    - claudine/docs/research/summary/agent-models.md
    - claudine/docs/research/summary/agent-permissions.md
    - claudine/docs/research/summary/agent-plugins.md
    - claudine/docs/research/summary/agent-skills.md
    - claudine/docs/research/summary/local-runners.md
    - claudine/docs/research/summary/mcp.md
    - claudine/docs/research/summary/model-config.md
    - claudine/docs/research/summary/non-interactive-sessions.md
    - claudine/docs/research/summary/plugins.md
    - claudine/docs/research/summary/session-resumption.md
    - claudine/docs/research/summary/slash-commands.md
    - claudine/docs/research/summary/steering.md
    - claudine/docs/research/summary/subagents.md
    - claudine/docs/research/summary/system-prompt.md
    - claudine/docs/shared-resources/agent-skills/skills-properties-extended.md
    - claudine/docs/topics/codex-app-server.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/execution-flow.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/how-to-create-a-new-provider.md
    - claudine/docs/topics/output.md
    - claudine/docs/topics/pi-rpc.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/provider-metadata.md
    - claudine/docs/topics/steering-activation.md
    - claudine/docs/topics/steering-routing.md
    - claudine/docs/topics/stream-parsing.md
    - claudine/rendezvous/README.md
    - darkmatter/README.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - docs/topics/agentic-research-as-a-typed-knowledge-pipeline.md
docs_created_during_phase_8:
    - darkmatter/docs/errors/message-standard.md
skills_files_updated_during_phase_8:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/claudine/opencode-event-sources.md
    - .claude/skills/claudine/research-contracts.md
    - .claude/skills/claudine/summaries/subagents.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/local-llm-runners/SKILL.md
    - .claude/skills/local-llm-runners/llamacpp.md
    - .claude/skills/local-llm-runners/lmstudio.md
    - .claude/skills/local-llm-runners/ollama.md
    - .claude/skills/local-llm-runners/omlx.md
    - .claude/skills/local-llm-runners/vllm.md
    - .claude/skills/model-config/SKILL.md
    - .claude/skills/model-config/providers.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-darkmatter/library.md
implemented: true
---

# Implementation Log for 2026-11-22-better-errors-and-dry-run (3 phases)

## Phase 1

- 2026-11-26: started Phase 1. Read the spec and plan; surveyed the
  Darkmatter `Diagnostic` record, Claudine's compose/sequence argument
  model, and the dry-run path.
- 2026-11-26: **Build Findings (partial).** Added `darkmatter::findings`
  (`findings/{mod,trail,sink,report,reference}.rs`): tagged `Trail`/
  `TrailFrame`, `FindingSink` with opaque `SubjectId`/`FindingId`,
  equivalence dedup and `not_checked`, `FindingReport` with counts and a
  biscuit-terminal human renderer, `EmptyBodyCause`, and the
  `missing_document` builder over biscuit-file's `DetailedResolution` with a
  shared `ListingMemo` and up to three suggestions. `Diagnostic` keeps its
  public path and gains `hint`, `notes`, `trail`, `actionable`/`projected`
  constructors and setters; `ReferenceDetails` gains `base`, `resolved`,
  `searched`, `suggestions`. New fields are omitted when empty, so existing
  JSON is unchanged.
- 2026-11-26: **Guard Composition (partial).** `ComposeOptions::with_dry_run()`
  (part of the options identity). Darkmatter refuses every document command
  under it with `ShellExpansionError::SkippedInDryRun`, after the built-in
  blacklist and before approval (`prepare_resolved`, `prepare_site`), and
  again before the cache and spawn (`execute_prepared_outcome`).
- 2026-11-26: **Integrate Claudine Checks (partial).** New
  `claudine/cli/src/commands/document_check/` (mod, outcome, selection,
  preview, tests). Added `ExecutableField::noun`. Dispatched from
  `main.rs::dispatch` before tracing, the Darkmatter config load, the wrapper,
  and `ensure_config_exists`, but only under `document_check::enabled()`.
- 2026-11-26: switched `--dry-run` to the check first; the full CLI suite
  then failed 285 tests (208 still failing with provider findings
  downgraded). These are real coverage gaps of the walker, so I held the
  switch back. I restored `--dry-run-shell`, the task-runner hook, the old
  `sequence_dry_run.rs`, and the Claudine docs and skills I had rewritten.
  The new tests moved to `cli/tests/l1/dry_run_check.rs` behind the seam.
  See `decisions-for-review`.
- 2026-11-26: **Isolate Startup (not done).** `--json` is not declared (it
  shadowed a provider's `--json` in the caller tail). The passive config
  projection (Rule 11) was not built; the check reads configuration only
  through `InvocationContext` without `with_darkmatter_config`, and
  `dry_run_check::a_dry_run_creates_no_configuration` proves nothing is
  created.
- 2026-11-26: **Prove Passive Reports (partial).** Fixtures
  `cli/tests/fixtures/check/fleet-run1/` and `fleet-run2/`; insta snapshots
  of the human report and the JSON envelope reproduce the spec's Run 1 and
  Run 2 (2 errors, 2 warnings, 3 info; previewed 1 of 2). Also covered:
  continuation past a failed task, an unknown provider, commands and side
  effects never run, no configuration created, provider not on PATH,
  OpenCode's model requirement, the inline file left intact, a missing root
  as a finding, and `--dry-run-shell` refused by the check. Darkmatter
  `lib/tests/l1/findings.rs` (16 tests) covers the record, trail, sink,
  renderer, reference builder, and the guard with and without pre-approval.
- 2026-11-26: guards updated with reasons: `compose_with` allowlist,
  context-construction allowance for the seam's `var_os`, the ownership-site
  list, and the error-collapse allowlist. The module was split to stay under
  the 800-line placement limit.
- 2026-11-26: gates. Claudine `just test`: 13089 passed, 16 skipped
  (the CLI suite alone: 5403 passed). `just lint` is clean. Dependents,
  serially: darkmatter lib, full, 12903 passed; darkmatter-cli, scoped to
  output/json/diagnostic/validate/graph/compose, 1507 passed;
  darkmatter-lsp, scoped to diagnostics, 187 passed. biscuit-file was not
  changed. Cross-OS: no Windows run. The new code uses `/`-normalized display
  paths and `EXE_SUFFIX` fakes, and the switch is not live.
- 2026-11-26: `just check-tier-coverage`: Stranded (0). A first attempt
  failed with "listing failed" for 49 cells because the disk was full (0 B
  free). `just sweep` freed 71 GiB of incremental caches, and the retry
  passed. `just publish-skills` (darkmatter) failed the same way and then
  succeeded.
- 2026-11-26: docs: `claudine/docs/cli/sequence.md` gains a "Passive check
  (planned)" section. Darkmatter `docs/cli/data-contracts.md` documents the
  new record fields and finding codes, and `docs/inline/preflight-checks.md`
  documents dry runs. The `use-darkmatter` caller skill (`library.md`) gains
  `with_dry_run`, and the repo `claudine` skill describes the held-back check.

## Phase 2

### Simplified Schema: `removed(...)`, `$advise-unknown-keys`, shared ranker

- `removed(<replacement>)` is read in the block-form shape parser (`simplified/mod.rs::removed_declaration`) into the new
  `SchemaShape::removed` map, never into `properties`, so completion, suggestion pools and defaults never see a removed key.
  Refused (grammar error at the key) with an empty replacement, on a pattern key or `$`-key, and as a `types` table entry.
  The inline `{ … }` form is not a placement for it (the whole value must be the declaration).
- Composition (`resolve/composition.rs::assemble`) carries removals: a removal and a literal of the same key replace each
  other in entry order; the receiver's own removals apply last. Resolution keeps both new fields
  (`resolve.rs::expand_shape`/`expand_assembled`).
- Lowering (`convert.rs::object_body_from_shape`): each removed key is a `false` property schema, joins the
  pattern-property literal exclusion (so an overlapping pattern never reports it again), and the owner carries
  `x-darkmatter-removed: { key: replacement }`; the opt-in lowers to `x-darkmatter-advise-unknown-keys: [excluded…]`.
  Layer/baseline merging (`resolve.rs::merge_layer`) moves a copied removal's advice with its `false` property, and both
  annotations are admitted by `validate_simple_object_root`.
- `ValidationProblem` gained `hint`; `ValidationProblemCode` gained `RemovedKey` (`dm.schema.removed_key`) and
  `NearMissKey` (`dm.schema.near_miss_key`). `prepared::describe_problems` now first runs
  `validate::annotate_key_problems`: a `false`-schema failure whose owner annotation names the key becomes one
  `RemovedKey` problem at the owner (offending key = the key, so positions land on the key token), and an
  `UnknownKey` gains a `did you mean` hint from the effective object schemas the location reaches (references and
  value-selected union arms; arms that hold no object add nothing).
- Advice: `validate::key_advice` walks the value only when the lowered schema mentions the opt-in; it is returned on
  `ValidationSuccess::key_advice`, `Prepared::key_advice` and `SimplifiedSchema::key_advice`, never among a failure's
  problems. A key is skipped when declared (removed included), excluded, or matched by an intentional
  `patternProperties` pattern; the `<string>` catch-all (`additionalProperties`) is admission and never silences it.
  Only a unique best candidate is advised (`suggest::unique_nearest`).
- Ranker: `validation/suggest.rs` (`near_key_match`, `edit_distance`, `nearest`, `unique_nearest`, `did_you_mean`),
  moved verbatim from Darkmatter's `md clean`.
- Export round-trips both declarations (`schema/export.rs::write_shape`); the inline-expression writer refuses them as
  lossy. Source projection skips them (`simplified/source.rs::is_key_metadata`).
- Tests: `simplified-schema/lib/tests/l1/key_declarations.rs` (16 cells: absence, null and every non-null value
  presence, key-token position, free-text replacement, empty replacement, pattern/table placement, pattern overlap
  reported once, nested + union-reached owner, composition + later-member-wins, export round trip, lowering, closed
  unknown-key hint and no-match, opt-in advice with exclusions/intentional pattern/catch-all, ambiguous tie, absent
  opt-in, opt-in value shapes null/scalar/mapping/mixed/all-invalid/empty-string and `[]`), plus
  `validation::suggest` unit tests. `just test` in `simplified-schema`: 2221 passed.

### Darkmatter and DMLS: projecting key findings

- `ValidationReport` gained `key_advice`, computed by `validate::key_advice` and located with the same position map as
  problems; it never affects `valid`. `awaits_rendering` treats `RemovedKey` like `UnknownKey`.
- `md clean`'s suggestion (`schemas/clean.rs::nearest_declared_key`) now ranks with `simplified_schema::validation::suggest`
  and excludes `false` (removed) schemas; its local ranker was deleted and its message text is unchanged.
- Compose: a schema problem's record carries `hint` (`report_diagnostics.rs`), and near-miss advice is reported as a
  warning (`ComposeWarning::schema_key_advice`, identity `WarningSubject::SchemaKey { document, path, key }`, record
  from `report_diagnostics::key_advice_diagnostic`), emitted beside schema advisories in `compose/schema_validation.rs`.
- `md schema validate`: the JSON problem carries `hint` only when present; human output adds a `hint:` row.
- DMLS: `dm.schema.deprecated_key` (never emitted) was removed from the catalog; `dm.schema.removed_key` (error) and
  `dm.schema.near_miss_key` (warning) were added. `diagnostics/frontmatter.rs` chains `key_advice` after `problems` (the
  YAML-document adapter shares the same function), ranges a removed key and advice on the key token, appends the hint
  to the message (`problem_message`: `"{message}; {hint}"`), and puts it in `data.hint`; `observed.rs` matches.
  Unknown keys keep their existing grade (a warning in non-strict frontmatter).
- Tests: `darkmatter/lib/tests/l1/schema_key_findings.rs` (report location and hint, unknown-key hint, advice beside a
  valid report, `md clean` text kept and no removed suggestion), `darkmatter/cli/tests/l1/schema_key_hints.rs`
  (validate JSON and human hint, compose JSON code and hint, compose advice as a warning on a successful run),
  `darkmatter/dmls/tests/l1/schema_key_diagnostics.rs` (removed key at the key token for UTF-8/UTF-16 × LF/CRLF with a
  non-ASCII key before it, near-miss warning, excluded key silent, completion never offers a removed key).
  `schema_phase_validation.rs`'s passive corpus walk now skips object-level entries (`$extends`,
  `$advise-unknown-keys`, `removed(…)`), as it already skipped `$constraints`.

### Claudine: authored roles and the parser's removal table

- `registration/sequence.yaml`: the task fields moved to `task-fields`, with `setup`, `teardown`, `execution`, and
  `fail_fast` declared `removed(…)` (the spec's texts). `task` (a sequence step) is `task-fields` plus the open
  catch-all and `$advise-unknown-keys: [agent, model]`; the new closed `leg` (`task-fields` plus a task file's
  `kind`) types a group's `tasks:`; `group` declares `execution` removed. `sequence-document.yaml` and
  `formal-sequence-file.yaml` declare the root `fail_fast` removed.
- New kinds: `task-file.yaml` (`kind: task`, a closed `leg`), `group-file.yaml` (`kind: group`, a closed `group`),
  and `group-catalog-file.yaml` (`kind: group-catalog`, an open root whose `groups:` entries are groups). The parser
  reads a catalog root's `kind` and `groups` only, so its other keys stay legal.
- `composition/sequence/removed.rs` replaces the hand-written dispatch (`grammar.rs::removed_task_key`, deleted): it
  reads every removal annotation of the prepared `sequence-document.yaml` payload into an owner table (root; an
  object declaring `tasks` is a group; one declaring `side_effect` is a task) and keeps the parser's typed
  `RemovedGrammar` at the old boundaries: `mod.rs::resolve_sequence_plan_with`, `formal.rs`, `source.rs`,
  `grammar.rs::validate_task_grammar`, and `preflight::Loader::build_group`. `execution: serial` keeps its
  value-specific example sentence. The lifecycle guard's ParserTwin allowance moved to `removed.rs::removed_key`.
- `just shipped-schemas` regenerated `claudine/lib/generated/shipped.json` only (the Simplified Schema and Darkmatter
  artifacts were already current).
- Tests updated to the intended messages: `sequence_schema.rs` (group `execution` is "key `execution` has been
  removed"; root `fail_fast` points at the root; root `fail_fast: null` is now invalid), `claudine_schemas_embedded.rs`,
  `registration_inventory.rs` (root `fail_fast` problem path is the root), and `sequence_groups.rs` (the two root
  `fail_fast` runs assert the spec's replacement instead of the old "failure" wording). New:
  `registration_inventory.rs::{a_task_file_is_judged_as_a_closed_task, a_group_file_is_judged_as_a_closed_group,
  a_group_catalog_file_types_each_entry_as_a_group}` through the registered host, and `removed.rs` unit tests.

### Checkpoint: Integrate Schema Checks

- The passive check (`document_check::check_schema_keys`) judges the sequence root as authored (Markdown frontmatter,
  or a YAML file by its kind) with Claudine's registered schemas and reports removed and unknown keys as errors and
  near-miss advice as warnings, each once per owner and key, with the schema's hint. This runs before the step walk,
  so a removal is reported even where the parser would abort first. Tests:
  `dry_run_check.rs::{removed_unknown_and_near_miss_keys_are_findings_with_their_hints,
  a_formal_sequence_files_removed_root_key_is_a_finding}`.
- Editor/runtime parity: one fixture, `claudine/lib/tests/fixtures/schema_keys/{sequence.md, expected.json}`, covers
  root (`null`), group, leg, and step removals, a closed group's misspelled key, near-miss advice, unrelated step data,
  the never-advised `agent`, and a legal `group.fail_fast`, with non-ASCII text before two keys.
  `claudine/lib/tests/l1/schema_key_parity.rs` proves Claudine's embedded bundle reports exactly `expected.json` for LF
  and CRLF; `darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs` proves DMLS's registered host publishes the same
  code, message, hint, and instance path, with the range at the same authored key under UTF-8 and UTF-16, LF and CRLF.
- The real parser's typed failure at the old boundary: `sequence_groups::document_fail_fast_{true,false}_is_refused_before_anything_runs`
  (`RemovedGrammar`, nothing runs) and the grammar tests in `sequence_schema.rs`.

### Lint follow-up: `KeyDeclarations`

- `just lint` in `simplified-schema` failed on `large_enum_variant`: the two new inline `SchemaShape` fields grew every
  enum holding a shape past the 200-byte difference limit. Both now live in one boxed
  `SchemaShape::key_declarations: Option<Box<KeyDeclarations>>` (re-exported), read through `shape.removed()` and
  `shape.advise_unknown_keys()`; the earlier notes in this phase that name `SchemaShape::removed` and
  `SchemaShape::advise_unknown_keys` mean these accessors. Darkmatter's `call_check.rs::ContractVerdict::Rows` boxes
  its `PropertyDef` for the same reason, and a Phase 1 `type_complexity` lint in `darkmatter/lib/tests/l1/findings.rs`
  was fixed so the Darkmatter lint gate passes.
- Darkmatter tests that pinned the old identities were updated: `shipped_schema_corpus.rs` (the three new kinds are
  `YamlSchemaDefinition`s, a `removed(…)` value is not parsed as a property, and `sequence-document.yaml` no longer
  declares `null`), `cli/tests/l1/claudine_schema_bundle.rs` and `dmls/tests/l1/claudine_schema_discovery.rs` (a removed
  key is reported at its owner with the replacement), and DMLS's `position_parity_tests.rs` (the published message is
  `problem_message`, the message plus hint).

### Gates

- `simplified-schema`: `just lint` clean; `just test` 2221 passed (plus 2645 in the lint recipe's test pass).
- `darkmatter` (darkmatter, darkmatter-cli, darkmatter-lsp, zed-dmls-cli): `just lint` clean; `just test` 18378
  passed, 10 skipped, none at or above 5 s.
- `claudine`: `just lint` clean; `just test` 13097 passed, 16 skipped, none at or above 5 s.
  `just check-tier-coverage claudine`: Stranded (0).
- Root `just shipped-schemas`: only `claudine/lib/generated/shipped.json` changes.
- Cross-OS: no `just cross-check`. The change adds no path, process, or `cfg` code; fixtures are LF on every
  checkout (`.gitattributes` `eol=lf`), and the CRLF cases are built in the tests.
- `just publish-skills` run in `claudine` and `darkmatter`.
- Phase 2 incomplete: **Integrate Schema Checks** stays unticked (see `message-to-agent`).

## Phase 3

Started 2026-11-26. Read Phase 2's gate result first: everything but the checkpoint **Integrate Schema Checks**
landed; its open items (1) and (2) (judge every task, group, and sequence site, including referenced files, and
check typed fields passively) are owned by this phase's walker.

Note on phase numbering: the pipeline prompt calls this "Phase 3 of 3", but the plan's frontmatter says
`total-phases: 8` and Phases 4–8 are unstarted. This run implements Phase 3 only (see the end of this section for
how the completion flags were set).

### Capture Run Baselines

`cli/tests/l1/sequence_preflight_baselines.rs` (gated `test-fixtures`, the compiled `claudine-fake-goose` as a
launch marker) runs the real `claudine sequence` before any library change and pins exit status, the root
`finalize`'s `err.code err.category err.disposition err.origin` (written to `events.log`), and that nothing launched,
for a graph refusal (empty group `tasks`), a missing `prompt:` reference, an unknown `with.agent` provider, a missing
root input (Phase 1c), and a case where the dry run's task-by-task order differs from the real failure order (task 2's
missing file wins over task 1's missing input). Phase 7 compares against these.

Recorded values (all exit 1, nothing launched): the graph, reference, and provider cases all reach `finalize` as
`composition.failed composition correctable author` today, so each case also pins the text naming its typed cause
(`` `tasks` must declare at least one task``, `` failed to load external sequence file: `./missing.md` ``,
`references an invalid Agent provider 'nosuch'`); the Phase 1c case is `composition.missing_properties composition
correctable author`. The catch-all `composition.failed` on these preflight refusals is pre-existing (Phase 8's
Rule 16 sweep owns it); the baselines pin it so that change is visible, not accidental.

### Recover Graph

The recovering walk is the real preflight `Loader` in a check mode, not a second parser:
`sequence/preflight/check.rs::check_sequence_tree` builds the root plan the way `resolve_sequence_plan_with` does,
runs input discovery, then `Loader::walk_plan` with `Loader::check = Some(CheckState)`. The live walk leaves
`check` unset. At this phase the 1,001 library cases and five live baselines passed with their existing failure
order. Review 12 found a change in the order of competing parallel write-back conflicts after the later mode repair.
Its repair restored the earlier group's priority for valid prompt registrations. Before the review 13 repair,
input discovery could also give that priority to a target named only inside a rejected graph node.

- `normalize.rs`: `normalize_plan_at` is split into per-item `parse_item` and `assemble_plan`;
  `normalize_plan_recovering_at` returns a `RecoveredPlan { plan, ordinals, failures }` in which an unreadable item
  keeps its authored index. Recovery reads an item shallowly (`grammar::validate_task_grammar_shallow`), so a bad
  child of an inline group or nested list fails that child, not its parent.
- `formal.rs::normalize_formal_plan_recovering` applies the template (a template failure still fails the whole
  list) and validates `$state` per row (`declarations::validate_step`); `prepare_state_schema` is shared with the
  fail-fast path.
- `source.rs::plan_referenced_sequence_recovering` shares `plan_referenced` with the fail-fast
  `plan_referenced_sequence`, so a referenced YAML, JSON5, JSONL, or Markdown sequence recovers item by item exactly
  as an inline one does (found by the coverage tests: before this, one bad row of a referenced file failed its
  whole referencing task).
- `Loader::check_task` wraps every root step, sequence child, and group leg: it records the task before its
  children (authored order, container first), pushes the enclosing frame, and turns a failure into a record at that
  task. `recover_root` / `recover_in_task` keep root- and container-level failures (removed keys, lifecycle parse,
  container events) from ending the walk.
- `resolve_reference` takes the `ExecutableField` it resolves for; in check mode a no-match is also turned into a
  `darkmatter::findings::reference::missing_document` finding (`source.rs::reference_finding`, construct `prompt:`,
  `task:`, `group:`, or `sequence:`, base = the referencing file). Every loaded data file is recorded once
  (`note_loaded_file`) for the schema check; the loader's per-invocation source cache is shared as before.
- `inputs.rs::InputDiscoveryOptions::recovering()` makes discovery skip a list item, leg, or owner it cannot read
  instead of failing, so one bad task does not hide every other task's inputs.
- The library's public site type is `TaskSite`; the CLI provider selector's private type is renamed `SelectionSite`.

### Rehost Document Check

`commands/document_check/tasks.rs` replaces the hand-written reading of the root list (`check_sequence`,
`check_step`, `load_prompt`, and the root-only `check_schema_keys` are gone from `mod.rs`). It calls
`check_sequence_tree` and registers one subject per `CheckedTask` in authored order, with a `group`/`sequence` host
frame per enclosing task in its trail and a label that names the enclosing tasks (`first → inner`), so each
occurrence of a file referenced twice reads apart. Finding codes and messages were unchanged at the rehost (the
fleet snapshots passed unchanged). A reference finding uses the proven location of the value that supplied the
reference, including a field inside a `kind: task` file. Its trail retains the task occurrence that reached that
field. See the review 21 correction.

- The schema-key pass uses the observed files in `SequenceCheck::files`, including successfully resolved
  whole-document root list references. It judges registered YAML kinds, Markdown sequence documents, and formal
  JSON and JSON5 sources. Markdown frontmatter reached as a standalone task, group, or catalog uses its shipped
  role schema. A catalog reference publishes the findings for the selected group and its reached legs. The passive
  value preparation below checks typed values (item 2).
- Inputs: `prompt_inputs` prepares each prompt task's document values (`prepare_sequence_document_values`) under the
  setters and the task's `with:`; a value from a frontmatter `$( … )` or a `with:` `{{ … }}` leaves inputs not
  checked. Owner inputs (root, root reference, nested owners) come from the walk's inventory. Each missing value is
  one `composition.missing_properties` row under its task, graded once the whole cohort is known
  (`missing_input_severity`: warning only when the run could prompt and every missing shape is promptable). A task
  with a missing input now previews its available content and marks reads of the missing value.
- The report describes a command-backed list (root `$( … )`) and a value known only at launch as unchecked.
  An unreadable prompt has linked provider and input rows, including through a `task:` file. An unreadable
  container has a linked task-list row. Direct and referenced `shell:` and `side_effect:` tasks have a
  skipped-work row. See the review 21 correction.

### Measure Coverage

Behavior → test map (L1 unless noted):

| Behavior | Test |
| --- | --- |
| A failed second of three tasks leaves the third read | `check_tree_tests::a_failed_second_of_three_tasks_leaves_the_third_read`, `dry_run_check::a_failed_task_does_not_stop_the_tasks_after_it` |
| Nested groups: bad leg at its own identity, frames outermost first | `check_tree_tests::nested_groups_record_a_bad_leg_at_its_own_identity` |
| Catalog identity: authored index and name kept; an undefined entry fails only its task; `groups` not a list | `check_tree_tests::a_catalog_entry_keeps_its_authored_place`, `…::a_catalog_without_a_groups_list_fails_its_task` |
| Cycles fail only the closing task | `check_tree_tests::a_cycle_fails_only_the_task_that_closes_it` |
| Repeated references: one graph record and one finding per occurrence. CLI previews use the prompt handed off by the graph. Review 3 observed two opens before its repair. The graph now captures and parses the prompt from one open | `check_tree_tests::a_repeated_reference_is_checked_at_each_occurrence`, `dry_run_check::nested_occurrences_and_missing_inputs_are_reported_under_their_task`, and the dated read trace below |
| Dynamic (command-backed) root list left unread | `check_tree_tests::a_command_backed_root_list_is_left_unread` |
| Root shape: wrong whole type, authored null, empty list, absent key | `check_tree_tests::the_root_list_shape_decides_what_is_read` |
| Item validators: null, number, list, nameless, two executables (incl. `sequence`), empty and null references, empty and wrong-type names; all-invalid list | `check_tree_tests::invalid_root_items_keep_their_positions`, `…::an_all_invalid_root_list_reports_every_item` |
| Task and group fields: `with: {}`, wrong-type `with`/`when`, mixed and all-invalid inline legs, `tasks` not a list | `check_tree_tests::task_and_group_fields_fail_at_their_property` |
| A control and one invalid child per entry point: referenced group, external task, catalog entry, referenced sequence | `check_tree_tests::every_entry_point_reports_its_bad_child_beside_its_control` |
| Lenient rows: bare name, number, boolean, nameless ordinal; null refused alone | `check_tree_tests::lenient_rows_keep_their_projection_and_refuse_only_null` |
| Loaders: YAML duplicate / trailing garbage / two documents, `.json` duplicate, JSON5 garbage, JSONL duplicate after a blank line (line 3 kept), NDJSON garbage, Markdown duplicate frontmatter, `.yml`; unreadable vs. failed-to-parse | `check_tree_tests::a_document_that_fails_to_parse_fails_only_its_referencing_task` |
| JSON5 comments and trailing commas; explicit YAML null at a referenced root | `check_tree_tests::loader_controls_read_their_admitted_syntax` |
| Spawned CLI per loader family: located cause, control still previewed, no command run | `dry_run_check::a_document_that_fails_to_parse_fails_only_its_task` |
| Root refusals before the list is read (library coverage for a command-backed list; CLI coverage for a readable list). The CLI now uses the same authored-root checks before judging an invalid list. | `check_tree_tests::root_refusals_are_made_before_the_list_is_read`, `dry_run_check::a_setter_naming_a_declaration_is_a_finding`, and the dated review 9 correction below |
| Referenced prompt lifecycle literals refused at the task; `compose` root lifecycle and literals | `check_tree_tests::a_prompts_nested_lifecycle_literal_is_refused_at_its_task`, `dry_run_check::a_nested_lifecycle_literal_is_a_finding`, `dry_run_check::compose_reports_a_renamed_lifecycle_event` |
| Missing input cohort grading; property paths | `document_check::tests::a_missing_input_warns_only_when_the_whole_cohort_can_be_collected`, `…::property_segments_follow_keys_and_indexes` (unit) |
| Real runs keep failing fast with the same facets | `sequence_preflight_baselines::*` |

The library cases call `check_sequence_tree` in process (`preflight/tests/check_tree.rs`, 17 tests, about 1.5 s
each including fixture setup); only the loader, occurrence, literal, and setter cases spawn the CLI.

### Exit gate

Run 1: the Claudine CLI L1 suite with the seam forced on for the whole run (a temporary edit making
`document_check::enabled()` return the human report whenever the variable is not `json`, because the fixture scrubs
inherited `CLAUDINE_*` variables; reverted afterwards, verified by `grep`): 5414 run, 231 failed (the Phase 1 switch
attempt recorded 285). Classifying them found three kind (d) gaps, all fixed in this phase:

1. A root refusal made before any list is read (`commands/sequence.rs`: a setter naming a declaration, root
   grammar, lifecycle, removed `seq.*` reads in frontmatter, body, and lifecycle) was reported only when the list
   was read; with a `$( … )` root list the check said nothing (`sequence_errors_cli::a_rename_error_precedes_dynamic_sequence_source_effects`,
   `sequence_sources_cli::a_setter_cannot_write_a_sequence_declaration`). `check.rs::check_root` now makes them
   first, and the walk no longer repeats them in check mode.
2. A referenced prompt's single-pass lifecycle literal (`PreflightGraph::validate_prompt_lifecycle_literals`, run
   after the graph) was not checked (`wrap_compose_validation::sequence_referencing_the_incident_in_step_two_starts_no_step`).
   The per-document `validate_lifecycle_literals` is now shared and recorded at each task composing the prompt.
3. A referenced sequence file's bad row failed its whole referencing task instead of only that row (found by the
   coverage tests, not the suite): `plan_referenced_sequence_recovering`.

The same pass also fixed the `compose` root's lifecycle parse and literals
(`lifecycle_renamed_events::compose_dry_run_refuses_a_composed_key_naming_start`,
`wrap_compose_validation::compose_rejects_the_pre_fix_incident_before_any_provider_starts`; not the walker, but a
refusal the check missed) and the `not checked` reason after a task failure, which said "the prompt file could not be
read" for any failure (it now says "the task could not be read" unless a reference failed).

Run 2, after the fixes (same forced seam, reverted afterwards): 5417 run, 230 failed, zero of kind (d):

- **(b) provider, model, flag, or startup — 157.** Almost all are a dry run with no provider on `PATH` or no
  provider chosen, which the old preview allowed ("decided at launch") and the check reports as "no provider for
  this task/document; a non-interactive run fails here" (exit 2); plus provider tails, `--perf`, argv handling, the
  launch model notice, and the provider list. By file: `entry_point_parity` 54, `sequence_sources_cli` 31,
  `compose_prompt_tiers` 17, `sequence_errors_cli` 13, `authored_text_rendering` 6, `argv_normalization` 5,
  `wrap_sequence_composition` 4, `ctx_launch_anchor` 4, `provider_tail_launch` 4, `completion_resolution_round_trip`
  3, and 1–2 each in 15 more files.
- **(a) the old preview's text, format, or effects — 59.** Rendered `shell:`/`side_effect:` tasks, `Sequence: N
  step(s)` and other status lines, the stdout/stderr layout, shell approval prompts and gates (including the two
  PTY approval tests), `--dry-run-shell` (now refused), shell `timeout:` values (parsed when the task runs, not in
  preflight), and refusals the check reports in its own words (removed `seq.*` grammar, two executables, a
  dynamic `with:` key, the nested-span incident).
- **(c) deferred values or preview marking, Phase 4 — 14.** A preview that depends on a command or a launch value
  (`ctx_per_run` ×6, the shell-expanded root list, launch-directory and repository transclusion, task `with:` values
  known at launch); the frozen-complete reproduction, where the root's missing `spec` is reported but the nested
  preview still composes with it absent; and `inline_compose_indented_frontmatter::an_indented_baseline_is_refused_by_a_dry_run_too`:
  the inline baseline rehearsal (`prepare.rs`, before composition) is not run by the preview, which Phase 4's
  **Mark Previews** decision (compose through the canonical preparer's passive mode) settles.

Without the seam, `just test` and `just lint` in `claudine` were run after these changes (results below). The fleet
snapshots are unchanged: the inputs check added no row to either fleet fixture, since neither has a missing input.

Gate results, without the seam (2026-11-26):

- `just test` in `claudine`: 13126 tests run, 13126 passed, 16 skipped; "none at or above 5.0s". The first run
  failed one guard, `lifecycle_one_implementation_guard`, whose ParserTwin allowlist named `validate_task_grammar`;
  the `RemovedGrammar` site now sits in `validate_task_grammar_at`, so the entry was renamed. A second run had six
  `completion_delayed` failures caused by running `just lint` beside it (its `lint-transport` step rebuilt
  `target/debug/claudine` without `test-fixtures` mid-run); the third run, alone, is the one recorded here.
- `just lint` in `claudine`: passes (clippy `-D warnings` on `claudine-catalog-types`, `claudine`,
  `claudine-contract`, `claudine-cli`; transport and lifecycle-doc-facet guards). Four clippy findings in new code
  were fixed first (`clone_on_copy`, `type_complexity` via a `RecoveredItems` alias, `obfuscated_if_else`, and a
  `result_large_err` closure in `check_single`).
- `just check-tier-coverage claudine`: no stranded or stubbed tier.
- Dependents: `claudine` has two in-workspace dependents, `claudine-cli` and `claudine-contract`, both inside
  `just test` here; no other package needed a run. No cross-OS run: the change is path-neutral (no new
  `#[cfg]`, path comparison, or process code; reference bases reuse the existing `to_forward_slash_string`).
- `affected_scope.py` over the working tree: `claudine`, `claudine-cli`, plus `darkmatter`, `darkmatter-cli`,
  `darkmatter-lsp`, `simplified-schema`, and `test-toolkit` from the uncommitted Phase 1 and 2 changes in the same
  tree (Phase 3 changed only Claudine files).
- Fleet snapshots (`dry_run_check` fleet-run1/run2) unchanged.

Phase 3 closed: all four tasks ticked. The Phase 2 checkpoint **Integrate Schema Checks** stays unticked (see
`message-to-agent`).

Completion flags: `completed-phase: 3` and the cumulative `source-code`/`documentation` lists are set on the plan and
this log; the spec gains `implemented-by: "claude/opus"` but not `implemented: true`, because the plan has eight
phases and Phases 4–8 are unstarted (recorded in `decisions-for-review`).

## Phase 4

Started 2026-11-26. Phase 3's exit gate is met (log above: zero kind (d) failures); Phase 4 starts from its 14
kind (c) failures.

### Defer Unavailable Values

- New `darkmatter::markdown::compose::passive` (`PassiveSession`, `Deferral`, `DeferredConstruct`,
  `DeferralReason`). `ComposeOptions::with_dry_run()` now installs a session (shared by every
  clone) and forces `CacheAccessMode::Off`; `dry_run: bool` is gone. A deferred value keeps its
  authored text; a read of it raises `ExpressionError::Unavailable`, enforced at the shared variable
  read (`expression/mod.rs`, the interpolation fast path) and at function dispatch for every
  `SlotClass::Rejected` function except `as_markdown` (`functions/mod.rs::passive_refusal`).
- Surfaces keep their text: `{{ }}` spans (`interpolation/rewrite.rs`), whole `::block` regions
  (`page_blocks/engine.rs`), frontmatter values, which are deferred in turn
  (`frontmatter_interpolation.rs`, `frontmatter_shell_expansion.rs`). Body `::shell` /
  `::shell-block` stages report disabled in a dry run and their sites are recorded
  (`inline/shell_expansion.rs::record_deferred_command_sites`).
- Read policy: schema slots resolve in `SessionMode::ReferenceCheck` and an unresolved template is a
  `SchemaTemplate` deferral; the remote runtime gets no persistent store; `deny` keeps its refusal.
  No network `ask` exists (decision recorded).
- Tests: `darkmatter/lib/tests/l1/passive_compose.rs` (11 tests: the exit-gate document with one
  `$( … )` value, body shell, effectful vs pure functions, callback and fallback, a transcluded
  child, blacklist, unapproved command, a rejected call, and wiremock `allow`/`deny`/remote include
  with request counts and cache-folder control), `dynamic_schema_slot_positions.rs`
  (`a_dry_run_leaves_an_unapproved_slot_read_unchecked_without_asking`), and the `passive.rs`
  unit tests. The old `SkippedInDryRun` dry-run tests in `findings.rs` were removed.

### Prove Empty Bodies

- `EmptyBodyCause::ExcludedBlocks { blocks }` with `ExcludedBlock { line, condition }`, recorded
  from page-block evaluation into `ComposeReport.excluded_blocks` (top-level, proven false only);
  `EmptyBodyCause::classify_composed`. Claudine's `ComposedBodyEmpty` carries `cause` from both
  `prepare.rs` sites. `render/provider.rs` explains the selected cause. At Phase 4 the selected cause could still
  overstate the evidence when some content was excluded and other content rendered empty. The review 22 repair
  requires evidence that the excluded blocks account for the whole body and checks for other section contributions.
- Tests: `claudine/lib/src/composition/error/tests.rs`
  (`composed_body_empty_names_each_excluded_block_and_claims_nothing_else`),
  `prepare/tests.rs` (whitespace and excluded-block causes), and the CLI
  `dry_run_check::an_empty_body_names_the_blocks_that_were_left_out`.

### Mark Previews

- `document_check/preview.rs` prepares through `composition::prepare_direct` /
  `prepare_inline` with `PrepareOptions.passive`; the `fm_insert` of setters and `with:`, the
  `compose_with` call (and its `composition_seams` allowlist entry), `skipped_command`, and
  `check_single`'s lifecycle stand-in are deleted. Each deferral is a `not checked` row; the human
  preview appends `[not evaluated in a dry run]` to each deferred span or directive line;
  `ComposedBodyEmpty` becomes `dm.compose.empty_body`.
- `prompt_inputs` prepares passively too, so a command value no longer skips the input check.
- A prompt task's `with:` reaches the preview as the walk evaluated it
  (`CheckedTask::{with_evaluated, with_late}`, recorded by `Loader::note_prepared_with`), as data
  beneath the setters. A prompt whose owner misses an input is held (inputs and preview not
  checked).
- Tests: `dry_run_check::{commands_and_side_effects_never_run (updated),
  a_preview_leaves_what_needs_an_effect_as_written_and_marks_it,
  a_nested_task_previews_with_values_known_at_launch_and_waits_for_a_missing_input,
  an_inline_preview_refuses_a_baseline_the_run_could_not_edit}` and the `preview.rs` unit test
  `each_construct_left_as_written_is_marked_and_nothing_else_is`.
- Seam forced on (temporary `enabled()` edit, reverted): 220 → 218 CLI L1 failures, none new. Of
  Phase 3's kind (c) items, `frozen_complete_reproduction` setter-before/after now pass; the
  `ctx_per_run`, repository-context, launch-directory, and inline-baseline tests now preview
  correctly and fail only on old-preview expectations (`--perf` notes, exit status 2 for a
  cycle, no provider requirement, the old refusal wording); a `$( … )` root list is not checked by
  design. Those suites move in Phase 5 "Migrate Preview Suites".

### Prove Passivity

- Darkmatter fixtures cover each effect (frontmatter shell, body shell, effectful function,
  approval-needing slot read, remote include/data reads under `allow`/`deny` with a counting
  loopback responder, a transcluded child, a callback, and a refused call). Claudine's
  `a_preview_leaves_what_needs_an_effect_as_written_and_marks_it` asserts both marker files absent
  and the fixture home unchanged.
- Cross-OS: no `just cross-check`; the change adds no path comparison or OS-specific code (the
  preview marker splits lines on `\n` and trims, so CRLF reads the same).

### Exit gate

- The exit-gate document is `passive_compose::one_command_value_defers_only_what_reads_it` and,
  through Claudine, `a_preview_leaves_what_needs_an_effect_as_written_and_marks_it`.
- `darkmatter`: `just test` 18390 passed, none at or above 5 s; `just lint` clean.
- `claudine`: `just test` 13132 passed, none at or above 5 s; `just lint` clean;
  `just check-tier-coverage claudine` clean.
- `affected_scope.py` over the working tree: packages `claudine`, `claudine-cli`, `darkmatter`,
  `darkmatter-cli`, `test-toolkit`; `cargo check --all-targets` of the 11 reverse dependencies is
  clean. `just test test-toolkit` failed once on a pre-existing archive-path violation in
  `claudine/lib/src/doctor/registration_tests.rs:1123` (committed in `cf255aa5d`, not this phase):
  fixed to `biscuit_test_harness::manifest_dir!()`, then 591 passed.
- Docs: `darkmatter/docs/inline/preflight-checks.md` ("Dry runs": what is left as written, how
  deferral spreads, what is still refused), `darkmatter/docs/topics/caching.md`,
  `claudine/docs/cli/sequence.md` (planned passive check: preview marking); skills:
  `use-darkmatter` `library.md` (published with `just publish-skills`), `.claude/skills/claudine`.

## Phase 5

Started 2026-11-26. The Phase 4 exit gate is recorded as met (log above), so no earlier gate is open.

### Route Dry Runs (switch)

- `main.rs::dispatch` routes every `compose`/`inline-compose`/`sequence` `--dry-run` to
  `commands/document_check::run`; `document_check::enabled()` and the `test-fixtures` seam
  `CLAUDINE_TEST_PASSIVE_DRY_RUN` are deleted. `--json` is declared on `SharedComposeArgs` with
  `requires = "dry_run"`; `--dry-run-shell` is hidden and refusal-only (no `requires`), refused in
  `dispatch` right after the `--output` refusal, with or without `--dry-run`.
- The retired previews are deleted: `wrap/composition/dry_run.rs` (and its tests), the sequence
  preview path through `task_run.rs`/`iterate.rs`/`report.rs`, and the dry-run branches of the
  wrapper launch pipeline (`pipeline.rs`, `runner.rs`, `preflight.rs`). Wrapper-command dry runs
  (`claudine claude --dry-run …`) are unchanged.
- The human report goes to stderr once, previews to stdout after it; `--json` prints one envelope
  on stdout and no preview. Exit is 0 or 2 from severities, never 1.
- The check's codes are declared once in Claudine's catalog (`lib/src/diagnostics/registry.rs`:
  `selection_key_as_data`, `no_executable`, `multiple_executables`, `sequence_shape`,
  `provider_unresolved`, `provider_unknown`, `model_required`, `provider_not_installed`,
  `invalid_arguments`); the test-only `CHECK_CODES` became a test-local list asserting each is
  cataloged, unique, and disjoint from Darkmatter's codes.
- `deferred_lifecycle_keys` (the old preview's record of lifecycle keys it skipped) is removed from
  `PreparedComposition` and every initializer; nothing read it after the switch.
- The pipeline's lifecycle context requirements are `ContextRequirements::for_frontmatter` only:
  scanning the prompt text too (`for_content`) captured git state for a fenced `ctx` example in a
  partial, which `ctx_per_run::a_fenced_example_in_a_partial_observes_no_git_state` forbids.

### Record Selection

- `wrap/sequence/providers.rs::select_traced` records every link it consults in a
  `SelectionTrace`, including `not set` links and each enclosing sequence document consulted
  (`SelectionSite.consulted`), labelled `agent= setter`, `with.agent`, `{prompt} frontmatter agent`,
  and each enclosing document. `wrap/composition/target.rs::decide_target` returns a
  `TargetDecision` for direct and inline composition. The check renders the chain from that record
  (`TraceLink.note`, `annotate`); the chain written out in `document_check/selection.rs` is gone.
- `resolve_live_target_with_tty` is test-only now (`#[cfg(test)]`); the live path goes through
  `decide_target`.
- The dry-run exception that masked an invalid explicit provider hint is removed, and an explicit
  provider is now checked for installation: `composition.provider_not_installed` (environment
  origin) when its binary is not on `PATH`.
- `CheckedTask.sequence_document: Option<(PathBuf, Map)>` replaces `sequence_frontmatter`, so a
  nested sequence document's `agent` is consulted by path.
- `TaskHints::Task` boxes its prediction (clippy `large_enum_variant`).

### Isolate Startup

- The three document dry runs dispatch before telemetry, configuration migration, host-registration
  refresh, and `ensure_config_exists`, and read configuration through the passive projection
  (`load_claudine_config_passive`). A missing configuration reads as defaults with a note; an
  invalid one is a root error and the check continues on defaults. `prompt_for_missing` now comes
  from that projection instead of being assumed (closes the Phase 3 note).
- `main.rs` tests: help lists `--json` and not `--dry-run-shell`; `--json` without `--dry-run` is
  `MissingRequiredArgument`; `--dry-run --json` parses.

### Parity fixes found while migrating

The migration compared each dry run with a real run of the same document. Where they disagreed,
the check was fixed:

- A step's preview now reads `seq.*`: the walk records each sequence step's `seq` binding on
  `CheckedTask.seq` (built with `build_step_overlay`, outputs empty) and the preview passes it as
  `PrepareOptions.sequence_binding`. Before, `{{ seq.name }}` previewed as empty.
- A sequence step whose document has a string `prompt:` composes that prompt inline (as
  `wrap/sequence/mod.rs` decides): the preview calls `prepare_inline`, and a YAML sequence with a
  document-level `prompt:` is no longer reported `composition.no_executable` ("a YAML file has no
  body"). The info row says it composes the document's `prompt`.
- An input the root's `initialize` writes (by a literal `set`, collected with the real walk's
  `collect_written_keys`, now public) is `not checked`, not `composition.missing_properties`: a
  real run discovers inputs after `initialize` and reads its writes as setters. The spec's
  passivity table says such values are `not checked` where a later check needs them.
- An inline container's `$schema` gets a `not checked` row; before it was silently skipped.
- The preview resolved a prompt's own references from the launch context:
  `CallerInputLayers::apply_to` overwrites `PrepareOptions.file_resolution_context`, so the
  preview reinstalls the prompt's source context afterwards (as `compose/prep.rs` does), keeping
  the setters' launch-anchored records. This fixed a false "could not resolve `$schema`
  reference" for a prompt in another repository, and a missed tree escape (`::file
  ../../outside.md` from a `~/notes/…` prompt), both pinned by `entry_point_parity`.
- `push_error` asked Darkmatter's `error_diagnostics` first, whose fallback is always the catch-all
  `dm.compose.failure`, so Claudine's codes and `internal.bug` were never reached. Now Darkmatter's
  catch-all is never reported: an error Claudine types takes its code (with the `failure` class of a
  file-reference failure), and an error neither crate types is `internal.bug`
  (`document_check::tests::{an_unclassified_error_takes_claudines_code_and_its_failure_class,
  an_error_no_crate_types_is_an_internal_bug}`).
- Darkmatter: a schema problem on a `file` value now carries `reference` and `failure`
  (`report_diagnostics.rs::schema_file_reference_details`, from `ValidationProblem.file_reference`);
  it had `reference_details: None`. Test: `report_diagnostics::a_file_value_schema_problem_carries_its_failure_class`.
- `docs/topics/flow-control/sequences.md` (passive table and the `initialize` example) and
  `docs/topics/output.md` (`internal.bug`) say so.
- Regression tests: `dry_run_check::{a_step_preview_reads_its_seq_binding,
  a_yaml_sequence_with_a_prompt_composes_it_inline, an_inline_containers_schema_is_not_checked}`,
  `sequence_referenced_state::a_dry_run_leaves_an_input_only_initialize_writes_not_checked`.

### Migrate Preview Suites

Every L1 and L2 test that failed under the switch was migrated or deleted; none is ignored or
skipped. Migrated tests assert the new report (human or `--json`), or became real runs against a
stub or `claudine-fake-goose` where they tested what a run composes or launches.

Deleted, with the reason:

- `sequence_dry_run::dry_run_shell_runs_the_shell_task_and_stages` and
  `dry_run_shell_still_renders_side_effect_tasks`: `--dry-run-shell` is removed; its refusal is
  `dry_run_check::dry_run_shell_is_refused_by_the_passive_check`.
- `header_description_renders_exactly_as_authored`,
  `header_description_keeps_every_character_at_a_narrow_width`,
  `header_agent_breakdown_keeps_one_row_per_bullet` (authored-text rendering): asserted the retired
  dry-run header table.
- `level1_dry_run_pty::approval_prompt_matches_normal_mode`: a dry run asks for no approval; the
  absence is asserted by L2 `level2_dry_run_asks_no_shell_approval_in_tmux`.
- `wrap_perf::compose_dry_run_perf_renders_report_without_agent_execution`: a dry run runs no
  agent, so there is no perf report; `--perf` is accepted and does nothing under `--dry-run`.
- L2 `level2_dry_run_metadata_capture` (8 tests, whole file): asserted the retired metadata table,
  `Frontmatter (resolved):` heading, rule, and YAML highlighting.

Notable migrations:

- `sequence_sources_cli::a_setter_cannot_write_a_sequence_declaration` (5.9 s, four runs) is
  split into one test per spelling.
- `sequence_sources_cli` (48 tests) now runs real sequences on `claudine-fake-goose` and reads the
  prompts it records; three tests that relied on a directly invoked YAML with a document-level
  `prompt:` were restructured to task prompts because of the real-run defect below. Three
  per-route tests were split to stay under 5 s.
- L2 `level2_perf_capture` and `level2_explicit_operation_file_miss` use real runs against a stub;
  `level2_dry_run_approval_capture` first proves a real run prompts, then that the dry run never
  does.
- `provider_tail_launch::a_resume_carries_the_tail_exactly_once` forwards the provider's `--json`
  after `--` (the plan's `--json` ruling).
- `ctx_launch_anchor`'s dry runs install a `claude` stub, since an explicit provider is now checked
  for installation.

New "Prove Passive Reports" cases in `dry_run_check.rs`: usage errors (and help winning), `--json`
ownership before and after `--`, 0 and 2 outcomes (a warning alone exits 2), stream separation
for clean / problems / missing root / unreadable root / invalid configuration, no `StatusBlock`
gutter in any dry-run failure, an invalid configuration reported while the check goes on, a task
that fails to compose keeping the output after it, and a no-write comparison of the fixture home,
workdir, registration and cache directories. Each code Phase 5 can emit has a `finding` and a
`control` fixture under `cli/tests/fixtures/check/codes/<code>/` and a generated test
(`dry_run_check::codes`), with a guard that every fixture directory has its test. `internal.bug`
has no fixture: no input reaches it on purpose.

### Publish Dry Run

- Docs: `claudine/docs/cli/sequence.md` (planned marker removed, Flags row, removed spelling),
  `docs/topics/flow-control/sequences.md` (passive table replaces the "Composition shell work still
  runs" callout), `docs/topics/composition.md`, `docs/topics/output.md` ("A dry run's report"),
  `docs/topics/frontmatter-properties.md`, `docs/cli/index.md`, `docs/topics/execution-flow.md`,
  `docs/topics/flow-control/flow-control.md`, `docs/topics/flow-control/flow-control-reference.md`,
  `cli/README.md`.
- Skills: `use-claudine` (`SKILL.md`, `cli.md`, `composition.md`, `sequences.md`), published with
  `just publish-skills`; repo `claudine` skill (`SKILL.md`, `architecture.md`, `cli-commands.md`,
  `cli-reference.md`).

### Found, not fixed here

- At Phase 5, inline completion wrote Markdown frontmatter into a directly invoked `.yaml` sequence
  with a document-level `prompt:`. The second step failed to parse the file. The first review's
  repair restored YAML write-back. The 2026-11-28 review 7 correction records the verification.
- `push_error` gives Claudine's code only to an error whose outermost type Claudine knows; a
  `CompositionError::WithFrontmatter` wrapper gets the code but no `failure` class.
- The real-run model warning loses underscores in a model name (pre-existing rendering, not the
  check).

### Phase 5 gates

- `just test` (claudine): 13126 run, 13126 passed, 16 skipped; none at or above 5 s. Two failures
  found on the way were this phase's own drift and are fixed: `agent_message`'s NoAgent test (new
  wording) and `registry::catalog_covers_the_ratified_count` (51 → 60 with the nine check codes);
  `path_lookup_guard` gained the `load_claudine_config_passive` same-file comparison, the twin of
  `load_claudine_config_with_notices`'s.
- `just lint` (claudine): clean. `just check-tier-coverage claudine`: no stranded tier.
- Dependents: `just test research` 607 passed; `just test darkmatter` 18391 passed (its
  `report_diagnostics.rs` changed); none slow.
- L2: every migrated L2 test passes in tmux; `level2_perf_tree_renders_styled_in_wezterm` skipped
  by `require_level!` (no WezTerm on this host).
- Windows cross-check: not run (optional).
- Exit gate: no `enabled()` or seam remains; `--dry-run-shell` is a usage error on all three
  commands; the fleet snapshots pass through the real flag.

## Phase 6

### Capture Report Baselines

- Added `darkmatter/cli/tests/l1/reference_report_baselines.rs` (14 tests, one per run, generated by a macro) and
  the committed baselines under `darkmatter/cli/tests/fixtures/reference_baselines/`, captured before any Phase 6
  change. Each baseline is exit status, stdout, and stderr of one spawned `md` on a plain 80-column terminal
  (`NO_COLOR=1`), with the fixture workspace written `<WS>` and a reference id's path hash `<HASH>`.
- Runs covered: `md validate refs` broken (plain, Markdown, JSON), `--show-all` listing (plain, JSON), clean
  (plain, JSON), empty document (plain, JSON), missing input (JSON; the plain error block wraps with the
  temporary path's length, so it is not byte-stable across hosts); `md graph --validate` broken (plain,
  Markdown, JSON) and clean (plain).
- `BLESS_REFERENCE_BASELINES=1` rewrites a baseline after a reviewed change; the Phase 6 exit gate requires
  that none is rewritten.

### Unify Records

- `Diagnostic` stores iteration and inclusion context only in `trail`. A hand-written `Serialize` (private
  `DiagnosticWire`/`ReferenceWire`) writes `iteration_path` and `included_via` from the trail at their old
  positions with the old omit rules; `ReferenceDetails::reports_inclusion` (not serialized) carries whether a
  record reports an inclusion path (`[]` versus omitted). Accessors `iteration_path()`, `included_via()`,
  `set_/with_iteration_path()`; `TrailFrame::Included.file` is the typed `ComposeSource`.
- Claudine and the `md compose` and `md render` envelopes publish a non-empty `trail` in full. The legacy
  projection preserves the reference JSON baselines for `md validate refs` and `md graph --validate`.
- `with_trail` now puts the host's frames outside the record's existing frames instead of replacing them, so a
  projected error keeps its iteration context.
- `notes` documented as an addition beside `related` in `darkmatter/docs/cli/data-contracts.md` (new "Trail"
  section).
- `dm.compose.empty_body` and `dm.check.not_checked` moved into `COMPOSE_DIAGNOSTIC_CODES`; `FINDING_CODES` holds
  only the host-only `dm.reference.missing_document`.
- All 19 `darkmatter/cli/schemas/output/*.yaml` declare one `diagnostic` type (plus `trail-frame`); the guard
  `output_commands::every_schema_file_shares_one_diagnostic_type` now compares 10 shared types across every file.
- Tests added: `diagnostic_projection::trail_projections::*` (6). Scoped runs: darkmatter l1 619, darkmatter-cli
  l1 621, dmls 38, darkmatter lib 290, claudine-cli 149 passed; `just lint` (darkmatter) clean.

### Extract Renderer

- New `darkmatter/lib/src/findings/presentation/{mod,reference,generic}.rs`. The reference report's render tree and
  layout helpers (link styles, path display, rows table, indent, markup/dim, glyphs) moved there unchanged as
  `ReferencePresentation`; `ReferenceReportVisibility` moved too and is re-exported at its old path.
  `ValidationReportView` is a thin adapter (same API, same `ValidationReportData`) delegating all rendering.
- `FindingReport::presentation()` gives a generic node-built presentation (subject headings, glyph rows, details,
  `hint:`, grouped not-checked rows; authored text as literal nodes). `render_human` keeps its bytes and shares the
  grouping, detail, glyph, and not-checked helpers with it.
- Byte identity: `reference_report_baselines` (14) pass unedited; Claudine dry-run snapshots unchanged.
- Tests added: `reference_report::the_view_delegates_to_the_findings_reference_presentation`,
  `findings::the_generic_presentation_groups_a_subjects_findings_and_escapes_authored_text`.

### Finish References

- Darkmatter owns the one suggestion implementation: `findings/reference.rs` gains `resolve_document` /
  `check_document` (through `resolve_detailed_admitted` with the caller's permission callback; typed `Found`,
  `NoMatch`/`Missing`, `Refused`, `Failed`), and the bounded repository basename search moved from Claudine to
  `findings/reference/basename.rs` (20,000-entry budget, gitignore-aware, no directory-symlink following, sorted;
  the host's subtree filter is an input, Claudine passes `walker::name_passes_filters`). `ignore = "0.4"` added
  to `darkmatter/lib` (already in the graph through Sniff); `glob_implementation_guard` allows it there.
- `ListingMemo` is keyed by `PathIdentity`; a refused directory is never listed. Case-only suggestions are hidden
  only when the name opens the same file as the wanted path (Sniff `FileIdentity`); on a case-sensitive volume
  `Notes.md` is now suggested beside a missing `notes.md` (the old `findings.rs` assertion was reversed).
- A recursive `%` miss now lists its walked directories as `searched` and suggests from them.
- Claudine: `operation_file.rs` calls the shared search (its recovery keeps the cap of 5, so real-run output is
  unchanged); `gather_candidates` documented as passive enumeration separate from the chooser;
  `resolve_composition_source_in_context`, `commands/sequence.rs`, `source.rs::reference_finding`, and
  `document_check::load_root` use the shared builder. Real-run `FileReferenceNoMatch` and its block unchanged;
  `md` reference baselines and Claudine dry-run snapshots unchanged.
- Tests: `darkmatter/lib/tests/l1/reference_suggestions.rs` (17, two Unix-only), two unit tests in
  `findings/reference.rs`; five Claudine tests of the deleted private walk removed (cases moved to Darkmatter).
  Scoped runs: darkmatter 41+2, claudine-cli bin 382, claudine-cli l1 63, claudine 469, baselines 14; both lints
  clean.

### Combine Document Checks

- New `darkmatter/cli/src/commands/compose/combined.rs`. When a reference stop happens in `md compose` (the
  reference check refuses, the pre-flight walk stops at a missing inclusion, or the check fails on a call or schema
  problem; on the lifecycle route after `initialize`), the call, schema, and prospective empty-body checks run
  passively (no expression effect, shell, fetch, or write; the call/schema re-check uses the new
  `ComposeOptions::without_call_check()`). If any of them contributes a finding or a not-checked row, one report
  is rendered through `FindingReport`'s generic presentation (new `with_summary`, `CommandOutput` impl) closing
  with `Checked notes.md: 1 error, 1 warning`; JSON carries every record in `diagnostics`. Otherwise the existing
  reference report prints exactly as before.
- A body that composes to nothing now warns `dm.compose.empty_body` on an ordinary run (deniable).
- Library fix: in a passive run the schema no longer judges a value the run deferred
  (`markdown/compose/schema_validation.rs`); `draft: $(echo false)` gave a false schema error.
- The unterminated-block excerpt already numbered lines in the file's frame (`at_authored_lines`, earlier commit);
  added the regression test `directive_authored_lines::an_unterminated_block_excerpt_numbers_file_lines`.
- Fixture `darkmatter/cli/tests/fixtures/findings/notes.md` with `notes_plain.txt` / `notes_json.json`; tests
  `darkmatter/cli/tests/l1/compose_combined_report.rs` (13), 5 unit tests in `combined.rs`,
  `passive_compose::a_deferred_value_is_never_judged_by_its_schema`.
- Existing tests changed: `compose_data_output.rs::report_of` accepts the `hint` key;
  `compose_report_diagnostics::warnings_and_a_typeless_failure_name_the_document` expects the new empty-body record.
- Docs: `darkmatter/docs/cli/{data-contracts,compose,validate}.md`, `darkmatter/docs/errors/composition-problems.md`,
  `darkmatter/docs/use-skills/use-darkmatter/cli.md` (`just publish-skills` run), `.claude/skills/darkmatter/SKILL.md`.

### Gates and cross-OS

- Affected-scope calculator (after all edits): `packages` = claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, test-toolkit, sniff (non-empty), so every gate ran.
- `just test` darkmatter: 18452 passed, none ≥ 5 s. biscuit-file: 1344 passed, none ≥ 5 s. claudine: 13121
  passed, 1 slow: `sequence_errors_cli::a_malformed_task_with_is_the_with_family_error_at_the_task` 5.64 s in the
  package run (load average 17 on 16 cores), 3.8 s alone. It looped over four spawns, so it was split into four
  macro-generated tests (about 1 s each, re-run green). `just lint` darkmatter and claudine: clean (claudine re-run
  after the split: clean). `just check-tier-coverage claudine`: exit 0.
- Dependent packages (biscuit-icon-cli, biscuit-speaks-cli, messenger(-cli), playa-cli, biscuit-terminal-cli,
  research, sniff-detection-cli): none uses a changed symbol; `cargo check --tests` on all of them is clean.
- Windows (`just cross-check … --os windows`, build-win):
  - darkmatter: 13328 passed, 2 failed (`shell_blocks::tests::source_file_in_error`,
    `every_block_error_names_the_source_file`), both pre-existing (a rootless `/tmp/test.md` resolves to
    `C:/tmp/test.md`). Fixed with a drive-qualified `TEST_SOURCE`; re-run on Windows: 2 passed.
  - claudine (lib): 7284 passed.
  - claudine-cli (filtered to the changed areas: operation_file, completion, document_check, dry_run_check,
    sequence_errors_cli, autocomplete): 741 passed, 2 failed (`dry_run_check::a_dry_run_writes_nothing_anywhere`,
    `a_preview_leaves_what_needs_an_effect_as_written_and_marks_it`): a dry run's alias lookup started PowerShell,
    which wrote `AppData/Local/Microsoft/PowerShell/StartupProfileData-NonInteractive` in the fixture home. These
    tests came in Phase 5 and had not run on Windows. Fix: `ComposeOptions::with_passive_session` installs
    `AliasResolutions::passive()` (no shell, every name not an alias); unit test
    `alias::tests::a_dry_run_starts_no_shell_for_an_alias`; darkmatter `--lib` 6463 passed, lib clippy clean.
  - **Evidence gap:** re-running those two tests on Windows failed to compile: while this phase was closing,
    another session in this worktree (`claudine claude --yolo`, started 16:03) deleted 439 files under
    `claudine/docs/research/` and added new folders there, and L1 tests `include_str!` the deleted files. The same
    change keeps the darkmatter, darkmatter-cli, and claudine-cli L1 binaries from compiling locally, so the two
    late fixes (alias record, `TEST_SOURCE`) were verified only by darkmatter lib tests. Those tree changes are not
    this phase's and were left untouched. `os-failing: windows` is set on the spec until the Windows re-run passes.

### Requirement-to-test mapping

| Requirement | Tests |
| --- | --- |
| `md validate refs` / `md graph` byte-identical | `darkmatter-cli` `reference_report_baselines::*` (14, unedited after capture) |
| legacy fields as projections of `trail`, null/omit contracts | `diagnostic_projection::trail_projections::*` (6) |
| one `diagnostic` type in every output schema | `output_commands::every_schema_file_shares_one_diagnostic_type` |
| renderer extracted; view delegates | `reference_report::the_view_delegates_to_the_findings_reference_presentation`, `findings::the_generic_presentation_groups_a_subjects_findings_and_escapes_authored_text` |
| no-match vs refused/ambiguous/I/O, order, glob hint, permission filtering, reused reads, case-only | `darkmatter` l1 `reference_suggestions::*` (17), `findings/reference.rs` unit tests (2) |
| `md compose` combined report, recovery/stdin/warning policy unchanged, lifecycle route | `darkmatter-cli` `compose_combined_report::*` (13), `combined.rs` unit tests (5) |
| passive schema never judges a deferred value | `passive_compose::a_deferred_value_is_never_judged_by_its_schema` |
| unterminated-block excerpt in the file's frame | `directive_authored_lines::an_unterminated_block_excerpt_numbers_file_lines` |
| canonical passive prompt preparation skips shell alias lookup | `alias::tests::a_dry_run_starts_no_shell_for_an_alias` |

## Phase 7

Started 2026-11-26. Phase 6's gate was met (log above); its message asked for the two Phase 1 ticks (Guard
Composition, Recover Graph), which are confirmed and ticked.

### Where this phase was verified

Two other agent sessions (`claudine claude --yolo`, started in this worktree before this phase) moved
`claudine/docs/research/{acp,agent-cli,…}` to `claudine/docs/research/providers/…` and have not updated the
`include_str!` paths that read them (29 in `claudine` lib unit tests alone, plus the lib and CLI L1 binaries and
darkmatter tests). Nothing in `claudine` compiles for test in this worktree while that move is half done. That work is
theirs and was left untouched. Every test below therefore ran in a scratch clone,
`/home/build/.cache/rb-p7/repo` (`git clone --shared` of this worktree at `5008c0dcc`, research files intact), into
which `sync.sh` copies every changed file of this worktree except the research move. All edits were made here; the
clone only compiles and runs them. (A first clone under `/tmp` was abandoned: `/tmp` is RAM-backed and its build
directory was OOM-killed.)

### Report Real Preflight

- `CompositionError::CheckFailed { report: Box<FindingReport>, cause: Box<CompositionError> }` (lib
  `composition/error/mod.rs`), built by `check_failed` (a cause that already carries a report keeps it), with
  `check_report`/`checked_cause`. It is `Semantic`; `code`, `category`, `disposition`, `origin`, `severity`, `detail`,
  `Display`, and `diagnostic_source` all come from `render::checked_diagnostic(cause)`, the diagnostic the selector
  picks for the cause alone. So a cause behind a transparent wrapper reports what it always did, and the cause never
  appears again as its own `err.cause`. `from_composition_error` reads `checked_cause()`, so `err.variant` is the
  cause's too. `status_block` is the cause's.
- The CLI wraps at exactly one place, `wrap/sequence/mod.rs::execute_sequence`: an `Err` from
  `execute_sequence_inner` while `!root.started` (every preflight stop, first attempt or retry), after the typed error
  is settled and before the lifecycle reads it. `with_preflight_report` downcasts to `CompositionError` and asks
  `document_check::preflight_failure_report` for the passive check (`Purpose::Failure`) of the root, in the state the
  run stopped in (`preflight_values`: the caller's values, or those collected for it, then every runtime write, the
  root's `initialize` included). Only errors and warnings are kept (`retain_severities`). No finding means no wrapper.
  Input collection, provider review, approval, and their order are untouched; nothing moves forward from task time.
- `output/error_walker.rs::try_render_block_report` finds a `CheckFailed` in the chain and prints
  `document_check::render_preflight_report` once, in place of the block: a heading with counts, the grouped
  findings, and `The run stopped at: <cause>`.
- On the first attempt whose preflight passes, `preflight_advisories` walks the graph and prints its schema-key and
  step-data warnings before task one when `--silent` is absent. Provider selection, input checking and preview return
  early, so these advisories are independent of any answer the run collected.
- Found while pinning the inputs case: the passive check reported a root's missing input twice, once as the input and
  once from previewing the root's own body task without it (`"topic" is a required property`). The first repair
  keeps one missing-input finding, checks selection, and previews available content with missing reads marked.
  The root initializer runs only in the live command.

### Verification against the Phase 3 baselines

`cli/tests/l1/sequence_preflight_baselines.rs` keeps every Phase 3 facet unchanged and now also pins `err.msg` (a
second `finalize` line), the report's rows in order, one report heading, and no error-block gutter. Its Phase 3 cause
strings were block prose; two of them (provider, inputs) are not `err.msg`, so those cases now pin the message the
lifecycle actually reads (`step 1 (`ask`) cannot select a provider from `tasks[0].with.agent` …`, `sequence schema
validation failed for 1 step(s) or document(s); missing required properties`). The facets themselves did not change
for any case.

| Case | `err.*` facets (unchanged) | Report rows |
| --- | --- | --- |
| graph (empty group) | `composition.failed composition correctable author` | task fan: group is invalid |
| prompt load | same | task find: the prompt file does not exist, at `seq.md:5:13` |
| sequence resolution (new) | same | task nested: the sequence file does not exist, at `seq.md:5:15` |
| transclusion (new) | same | task ask: `File not found: ./absent.md`, at `ask.md:3:1` |
| provider | same | task ask: `nosuch` (with.agent) is not a known provider, with its selection chain |
| inputs (Phase 1c) | `composition.missing_properties …` | seq.md: `topic` is required and has no value (once) |
| first row ≠ failure | `composition.failed …` (task two's missing file) | task one's missing input, then task two's missing file |
| retry stops at preflight | `child`, `blocked` once, then the reread's YAML failure | task nested: YAML parse error |
| `initialize` writes the input | `composition.failed …` | no `topic` row |
| earlier task writes a later prompt's file | run succeeds, exit 0 | no report, both tasks run |
| advisory | run succeeds | one warning (`agent: claude` is step data) before `[1/2] starting ask` |

`retry` under `blocked` is refused by the lifecycle ("not wired for this event"), so the retry case reaches preflight
again through `failure: retry` after a task fails: an earlier task appends broken YAML to the referenced
`child.yaml`, and the retry's reread, under the first attempt's closed approvals, stops there.

### Enforce Phase Scope

- Site, noun, and catch-all guards: `cli/tests/l1/error_guards/sequence_scope.rs`, declared from `error_guards.rs`,
  with `error_guards/sequence-scope-allow.toml` (`guard`, `variant`, `tag`, `reason`). Each compares what a `syn`
  parse finds with its entries in both directions (unlisted fails, stale fails). Tags: `sequence-error-standard` for
  every `Sequence…` variant (the Phase 8 burn-down) and `outside-scope` for any other; an entry test enforces the tag
  rule, a reason, and no duplicates. A sample test proves each scan sees its subject. Today's lists: 52 `Sequence…`
  variants without a site, 2 with a hard-coded noun (`SequenceExternalLoad`, `SequenceExternalWrongType`), and 118
  variants (64 of them non-sequence variants) rendering through the generic block.
- Catalog snapshot guard: `dry_run_check::assert_code_fixture` pins each check code's finding report as
  `code_<code>_human` and `code_<code>_json` (18 new snapshots, paths made portable), and
  `codes::every_code_has_its_snapshots_and_every_snapshot_its_code` ties the snapshot set to `CODES` both ways.
- Mapping guard: `sequence_preflight_baselines::boundaries` holds one explicit case per preflight boundary
  (`graph`, `inputs`, `prompt_load`, `provider`, `sequence_resolution`, `transclusion`), each asserting the typed
  facets, `err.msg`, `finalize` routing, and the report's rows; `every_preflight_boundary_has_its_case` keeps
  `BOUNDARIES` equal to the cases. A missing root document is no preflight stop and keeps its old error, unwrapped
  (`a_missing_root_document_is_reported_as_before`).
- Library: `composition/error/tests.rs::check_failed` (three causes of different selector shapes: the snapshot,
  `from_composition_error`, and `from_error_or_action` equal the cause's; no added cause-chain entry; first report
  wins).

### Existing suites the report changed

The first full `just test` (fail-fast off) failed 27 existing `claudine-cli` tests, all for one reason: they read the
replaced error block's title or body (`task provider selection failed`, `sequence missing properties`, `Agent Not
Installed`, the per-step `Step 1`/`Step 2` table). They now assert the report's row for the same failure and, where
the typed aggregate matters, the closing `The run stopped at:` line (`sequence_schema` still proves the per-step
aggregate through `… failed for 2 step(s) …`). Three gaps the comparison exposed were fixed in the code, not the
tests:

- A missing input's row lacked the schema description the block printed; `push_missing_rows` now writes
  `` `topic` (string — what is reviewed) `` (dry run included).
- A typed selection failure other than "unresolvable" became a row without the block's remedy (the circular `model`
  case lost "pass --model"). The remedy moved to `SequenceTaskProviderProblem::remedy()`; the block renders it after
  "No task has started.", the finding uses it as its hint.
- The closing line repeated a row whose message already is the failure (a reference cycle printed its chain twice;
  a transclusion failure its file twice). It is now omitted when some row's message equals the failure's, or is its
  suffix after a wrapper's `…: ` prefix. `a_later_graph_refusal_wins_over_an_earlier_missing_input` asserts the line
  still appears when no row says it.

`wrap_sequence_composition::sequence_dry_run_reports_a_composition_error_for_every_task` (added by Phase 5's
migration) pinned the duplicate root-input findings the `root_waits` hold removes; it is now
`sequence_dry_run_reports_a_missing_document_input_once` (spec: "one finding per input, under its task").

The three `with_file_provenance::*_on_every_route` tests were slow before this phase (5.8–6.4 s recorded at
`75f63f4f8`) because each ran three routes in turn; each is now a module with one test per route (1.6–2.0 s).
`doctor::a_changed_bundle_darkmatter_refuses_…` and `claudine_schemas::shared_payload_properties_have_identical_types`
reach 5.0–5.2 s only under the full suite's load (3.5 s and 3.8 s alone), under the 10 s loaded limit, and are not
this phase's code.

### Gates

All in the verification clone, sequentially, after the last code change (the final clippy fix, `push('\n')`, was
linted after the test run; it changes no behavior):

- Claudine `just test`: 13148 passed, 16 skipped, none at or above 5 s. `just lint`: clean.
  `just check-tier-coverage claudine`: Stranded (0).
- Darkmatter `just test`: 18453 passed, 10 skipped, none at or above 5 s. `just lint`: clean. No Darkmatter source
  changed in this phase; no package outside the claudine area depends on `claudine`.
- Skip-gate check (`affected_scope.py` over the changed files): exit 0, selecting claudine, darkmatter,
  simplified-schema, and tools. The last two come from the research move and `codebook.toml`, not this phase.
- Windows: not run. `just cross-check` ships the local tree, which carries the research move's broken
  `include_str!` paths; run from the clone it would treat the clone as the `main` checkout, whose prune step
  retires this host's clones for every worktree it does not know. `os-failing: windows` stays on the spec.

While this phase ran, the author's tooling committed the worktree: this phase's changes are in `f7581ba2c` and the
research move in `b74da8c2a`. At `HEAD`, 140 `include_str!` paths in claudine, darkmatter, and simplified-schema
tests still point into the old `claudine/docs/research/` layout, so no test binary of those areas compiles from this
worktree until the move is finished.

## Phase 8

Started 2026-11-26.

### Unblocking the build: research paths

- The committed research move (`b74da8c2a`) left `include_str!` and path literals pointing into the old
  `claudine/docs/research/<topic>/` layout, so claudine, claudine-gen, darkmatter and simplified-schema tests did not
  compile in this worktree. Every moved topic moved one level down (`providers/`, `local-ai/local_runners`,
  `external-crates/rendezvous`, `models/system-one`), so the repair is one mechanical rewrite of
  `docs/research/<topic>` to its new parent in 158 tracked files (62 Markdown, the rest Rust, YAML, JSON, Python,
  text), skipping `features/`/`fixes/` (snapshots in time) and Darkmatter's `tests/fixtures/dynamic_slots/` tree,
  whose directory mirrors the old layout on purpose and is read through `dynamic_slots_fixtures/mod.rs`.
  After the rewrite `cargo nextest list` compiles all six packages. Phase 8 therefore verifies in this worktree, not a
  scratch clone.
- Relative references inside the moved research files were also one level too shallow. A second pass computed each
  relative path (`./`, `../`, including `Name@../_types.yaml` imports) from the file's old location, mapped the target
  through the rename list, and rewrote it from the new location only where the old target exists and the written path
  no longer resolves: 60 references in 10 files (`../_types.yaml` → `../../_types.yaml` in the agent-cli and
  reasoning-level contracts, the research README's fleet links, code links in three provider notes, the content-policy
  schema import). The sandboxing schema's `load_data("../../../os.yaml")` was fixed by hand to `../../../../os.yaml`,
  with `shipped_schema_corpus::the_shipped_sandboxing_schema_is_admitted_as_a_template_without_resolving`.
- The move also added `claudine/schemas/provider-research.yaml`, a draft whose `$provider` header the `kind: schema`
  envelope refuses; three Darkmatter shipped-corpus tests failed on it. It is classified `EnvelopeRejected` in
  `darkmatter/lib/tests/l1/shipped_schema_corpus.rs::EXCEPTIONS` with that reason, so finishing the draft (or deleting
  it) makes the exception stale and the test says so.
- The author's tooling committed during this phase (`b00a4c9f3`, `5f752048a`, `6c12ba21d`): part of this phase's work
  is in those commits, the rest is uncommitted.

### Work split

Four subagents ran in parallel (Claudine sequence sites; Darkmatter document sites; caller docs; portable-path tests),
then the orchestrator integrated, fixed what they flagged, and ran the gates alone.

### Complete Sequence Sites (Claudine)

- `site: Box<SequenceSite>` (`lib/src/composition/error/site.rs`: optional `file`, `property`, `task`) on every
  `Sequence…` variant without `source_path` + `property`. A layer that does not know its file raises an unlocated
  site; the first caller that knows it calls `CompositionError::locate_sequence` (innermost wins), and
  `referenced_as` names the construct when the reading layer did not know it.
- `SequenceExternalLoad` → `SequenceReferenceResolution` / `SequenceSourceRead` / `SequenceSourceParse` (parse stage:
  frontmatter, YAML, YAML conversion, JSON5, duplicate key, JSON line). `SequenceInvalid { message, site }`;
  `SequenceExternalWrongType`, `SequenceReservedTemplateKey`, `SequenceUnknownOperator`, `SequenceInteractiveRejected`
  became named structs; new `SequenceUnknownTaskField` with a near-miss hint from the shared ranker; deleted
  `SequenceSelectionFailed`/`SequenceSelectionFailure`. `SequenceExclusiveExecutable` lists `EXECUTABLE_KEYS`
  (including `sequence`). Prose step numbers are one-based; property paths stay zero-based.
- Every `Sequence…` variant has its own arm in `render/sequence.rs`. The scope allowlist has no
  `sequence-error-standard` entries left (64 `outside-scope` catch-all entries remain), the guard refuses any
  `Sequence…` or `render/` entry, and a new guard (`every_routed_sequence_variant_has_its_own_arm`) fails on a routed
  variant with no arm or a stale arm.
- Identity: code stays `composition.failed` with the same category, disposition, origin and detail; only `err.msg`
  wording changed (`sequence_error_blocks.rs::reshaped_sequence_variants_keep_their_identity`).
- Leftover from Phase 2's checkpoint: a document `agent: []` is now one row (the selection failure), in a dry run and in
  the real-run report (`dry_run_check::an_empty_agent_list_is_reported_once`, with a `with.agent` case and a control).
- Tests: `cli/tests/l1/sequence_error_blocks.rs` (13 cases × plain block + JSON projection snapshots, site control,
  identity), `dry_run_check::{a_missing_prompt_file_is_named_by_its_noun_and_cause,
  a_task_file_yaml_error_names_the_file_and_the_parse_stage, an_exclusive_executable_names_the_one_based_step_and_the_choices,
  an_unknown_task_field_offers_its_near_miss}` with controls, lib `locate_sequence_fills_only_what_the_site_does_not_know`,
  `referenced_as_names_an_unknown_construct_only`, `a_load_failure_names_the_operation_that_failed`.
- The four dry-run cases spawned the binary five times each; two measured 5.8 s and 6.3 s in the package run. Each
  control is now its own test that runs only the JSON pass (`a_present_prompt_file_is_not_reported`,
  `a_valid_task_file_is_not_reported`, `a_single_executable_is_not_reported`,
  `an_unknown_task_field_near_nothing_lists_the_fields`); the module then ran 55 tests with none slow.

### Complete Document Sites (Darkmatter)

- A missing `::file`/`prologue`/`epilogue` target is built by the new `findings::reference::missing_target`: message
  ``file not found in `::file` ``, construct, reference, base, resolved path, suggestions, and the hint
  `create <path>, or correct the reference`; the status block's header is `file not found in ::file` with a
  `Resolved:` row. Code `dm.reference.missing_transclusion` and the `failure` class are unchanged. A permission failure
  keeps `I/O failure` and the permissions hint (`dm.input.read_failure`).
- Reference-check records (`md compose` reference stop, `md validate refs`, `md graph` JSON) gained `hint`, `base`,
  `resolved`, `searched`, `suggestions`; codes, messages and plain tables are unchanged. `ReferenceIssue` gained a public
  `resolution` field (Darkmatter sites updated; Claudine builds none).
- Already compliant, pinned with a new case: `UnterminatedBlock` excerpts (file frame, CRLF case added) and the schema
  unknown-key near-miss hint.
- Tests: `darkmatter/lib/tests/l1/missing_inclusion_findings.rs` (9), `darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs`
  (5, end to end through `md compose`); three reference baselines re-blessed.
- Claudine tests that pinned the old wording were updated: `sequence_initialize_include_preflight::a_dry_run_reports_the_same_preflight_failure_without_side_effects`
  (now asserts the message and `reference`), and the L2 expectations in `level2_typed_error_render_capture.rs`,
  `level2_lifecycle_control.rs` (identity header) and `level2_initialize_generated_transclusion.rs` (comment).
- Found by the Darkmatter audit and fixed in Claudine: a dry run printed "0 errors and 0 warnings" for a document whose
  `::file` target did not parse or could not be read, because the preview dropped the preparation's warnings (the real
  run prints them and composes the `_Could not transclude_` notice). When its first preparation succeeds,
  `document_check/preview.rs` reports the applicable warnings as rows with the task's
  trail, located in the including document. Test: `dry_run_check::a_tolerated_transclusion_failure_is_a_warning_row`
  (control, human, JSON). The earlier untyped and unlocated projection was replaced by a typed
  `dm.transclusion.failure` at the directive. Both successful preparation paths now project the warnings.

### Verify Portable Paths

- `DiagnosticSource::file` now serializes with `/` separators on Windows (`serialize_portable_file`, through
  `biscuit_file::to_forward_slash_string`); elsewhere it is written as is, so a `\` in a Unix file name survives. The
  spec requires portable JSON `file` values; before this, Windows wrote `C:\…` in `source.file` while every other path
  of the record used `/`. Darkmatter tests that compared `source.file` with a native string now compare with the
  forward-slash form (`config_notices.rs`, `dynamic_schema_slots.rs`, `dynamic_schema_slot_template_types.rs`,
  `load_data.rs`); `data-contracts.md` says so.
- New tests: `claudine/cli/tests/l1/dry_run_portable_paths.rs` (human report relative `/` paths; JSON paths with no
  `\`, `@` search roots in resolver order, CRLF = LF positions), `darkmatter/lib/tests/l1/findings_portable_paths.rs`
  (in-process: nested miss, `@` roots order, CRLF; `windows::*` drive absolute, authored `.\sub\x.md`, UNC base, native
  Windows only), `darkmatter/cli/tests/l1/compose_portable_paths.rs` (`md compose` human and CRLF JSON). The
  `source.file` exemption the tests first carried was removed with the serializer change.
- `biscuit_file::to_portable_string`, named by the spec, does not exist; the helper is `to_forward_slash_string`.
- macOS case-insensitive volumes: covered by the existing
  `reference_suggestions::a_case_only_name_is_suggested_only_when_it_is_a_different_file`, which detects the volume's
  case sensitivity at run time.

### Update Caller Docs

- Claudine: `docs/cli/sequence.md` (real-run stop report, advisories, two-stage diagram, fleet example, exit/output
  table), `docs/topics/flow-control/sequences.md`, `composition.md`, `output.md`, `error-architecture.md` (findings
  section, the corrected example report, and a new "Sequence errors: a site and a block of their own" section; its
  links to feature directories were replaced with the code locations), `pre-flight-checks.md`, `README.md`, and stale
  effectful-preview text in `docs/getting-started/index.md`, `docs/pipeline.md`, `docs/topics/execution-flow.md`;
  caller skill `docs/use-skills/use-claudine/sequences.md`.
- Darkmatter: new `docs/errors/message-standard.md` (linked from `README.md` and `docs/errors/README.md`),
  `docs/cli/data-contracts.md` (`source.file`), caller skill `use-darkmatter/{cli,library}.md`, repo skill
  `.claude/skills/darkmatter/errors.md`. `compose`/`validate`/`composition-problems.md` and Simplified Schema's docs
  already documented the shared records, empty-body causes, `removed(...)` and `$advise-unknown-keys`.
- No planned markers belonged to this feature (earlier phases removed them).

### Further fallout of the research move, found by the gates

- Format-string paths (`docs/research/{TOPIC}/…`) in `claudine/gen` escaped the literal rewrite; they now read
  `docs/research/providers/{…}` (every generator topic is a provider topic). The generated-artifact byte baseline
  (`gen/tests/fixtures/generated-artifact-baseline.json`) was re-pinned for the six artifacts whose embedded research
  paths changed (catalog, signals, vocabulary, steering, antigravity and pi data); the regeneration drift tests pass, so
  the bytes are what the generator writes.
- Three tests walked only the first level of `docs/research/` for topics and now also walk each subject area:
  `claudine_schema_shipped_corpus::every_shipped_document_has_one_test`,
  `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles` (stages each fleet at its own
  path) and the artifact-coverage loop in the same file, which had silently checked nothing after the move and now
  asserts it found at least one artifact.
- Darkmatter fixtures that stage research files mirror the new depth: `shipped_corpus_invocation.rs`,
  `schema_validate_shipped_artifacts.rs`.
- `compose_initialize_staged_boot::a_dry_run_never_runs_initialize_and_still_reports_the_missing_include` pinned the old
  `File not found` row text; it now reads ``file not found in `::file` ``.
- `dry_run_check::an_empty_agent_list_is_reported_once` measured 5.5 s in the package run (five spawns); it is four tests
  now (dry run, real run, `with:` form, control).

### Gates

- `claudine`: `just test` 13170 passed, 16 skipped, none at or above 5 s; `just lint` clean;
  `just check-tier-coverage claudine`: Stranded (0). After the last test split, `dry_run_check::` (60 tests) and
  `just lint` were rerun green.
- `darkmatter` (darkmatter, darkmatter-cli, darkmatter-lsp, zed-dmls-cli): `just test` 18471 passed, 10 skipped, none at
  or above 5 s; `just lint` clean.
- `simplified-schema`: `just test` 2221 + 2645 passed (its `shipped_corpus.rs` paths changed this phase).
- Root `just shipped-schemas`: "every shipped artifact is current", no generated file changed.
- Dependents of Darkmatter outside the two areas: no test pins the changed messages or builds `ReferenceIssue`;
  `cargo check --tests` of `research`, `messenger`, `messenger-cli` is clean.
- `just publish-skills` in `claudine` and `darkmatter`: `use-claudine`, `use-darkmatter`, `use-dmls` published; the
  composed `use-claudine/sequences.md` and `use-darkmatter/{cli,library}.md` carry the new sections and only intended
  literal `{{ }}` examples. Simplified Schema has no caller publication.
- `git diff --check`: clean.
- Scope calculator not used to skip gates (packages changed).

### Cross-OS evidence (`just cross-check --os windows`, build-win)

- `darkmatter-cli` (`config_notices`, `dynamic_schema_slot`, `load_data`, `compose_portable_paths`,
  `compose_inclusion_failure_findings`): 85 passed. This covers the portable `source.file` change on native Windows.
- `darkmatter` (`findings_portable_paths` incl. the three `windows::*` cases, `missing_inclusion_findings`,
  `shipped_schema_corpus`, `shipped_corpus_invocation`): 43 passed.
- `claudine-cli` (`dry_run_check`, `dry_run_portable_paths`, `sequence_error_blocks`,
  `sequence_initialize_include_preflight`, `research_sequence_artifacts`): nextest recorded 70 passing assertion
  results, including the two tests Phase 6 left failing on Windows (`a_dry_run_writes_nothing_anywhere`,
  `a_preview_leaves_what_needs_an_effect_as_written_and_marks_it`). The Level 1 speed gate failed.
- Windows timings: four tests recorded durations above 5 s (`a_dry_run_writes_nothing_anywhere` 6.1 s, a pre-existing test;
  `a_missing_prompt_file_is_named_by_its_noun_and_cause` 5.9 s and `a_task_file_yaml_error_names_the_file_and_the_parse_stage`
  5.3 s, whose real-run pass is now its own test; `shipped_fleet_graphs_resolve_per_row_prompt_lifecycles` 11.0 s, which
  prepares 22 fleet graphs in one test, as before the move). The last is a Windows-only slow test left for a per-fleet
  split; on Linux all four are under 5 s.
- Pending, from CI: macOS and WSL2 (no assertion added here is macOS-specific; the case-insensitive branch is the existing
  `reference_suggestions` test), and the rest of each package's suite on Windows.

### Requirement-to-test map

| Requirement | Tests |
|---|---|
| Every `Sequence…` variant has a site and its own block; no catch-all | `error_guards::sequence_scope::*` (site, noun, catch-all, own arm, stale entries) |
| Messages: construct noun, proven cause, one-based prose, hint | `sequence_error_blocks::every_sequence_case_renders_its_block_and_projection` (13 cases, plain + JSON) |
| Old facets preserved | `sequence_error_blocks::reshaped_sequence_variants_keep_their_identity`, `sequence_preflight_baselines::boundaries::*` |
| Passive rows carry the detail (CLI wiring) | `dry_run_check::{a_missing_prompt_file_is_named_by_its_noun_and_cause, a_task_file_yaml_error_names_the_file_and_the_parse_stage, an_exclusive_executable_names_the_one_based_step_and_the_choices, an_unknown_task_field_offers_its_near_miss}` + controls + real-run tests |
| `agent: []` one row | `dry_run_check::an_empty_agent_list_is_reported_once_{in_a_dry_run,when_a_real_run_stops}`, `…_from_with_…`, control |
| Missing transclusion record/block | `missing_inclusion_findings::*`, `compose_inclusion_failure_findings::*` |
| Tolerated transclusion failure in a dry run | `dry_run_check::a_tolerated_transclusion_failure_is_a_warning_row` |
| Portable paths, CRLF, `@` order, Windows lexical cases | `dry_run_portable_paths::*`, `findings_portable_paths::*`, `compose_portable_paths::*` |
| Research-move repairs | `shipped_schema_corpus::*`, `claudine_schema_shipped_corpus::*`, `research_sequence_artifacts::*`, claudine-gen `drift::*` |

Phase 8 is implementation complete; every plan checkbox is ticked.


### 2026-11-26 review corrections

- The Phase 6 decision and evidence table described shell passivity for the whole dry run. The alias guard covers
  canonical prompt preparation. The shipping CLI started a shell when a root sequence expression, a source
  `::template` operator, or a formal template used `has_alias('ll')`. A disposable `SHELL` stub recorded those
  launches. The same call in a prompt body recorded a deferral and never reached the stub.
- The final Windows paragraph counted passing assertions without stating the Level 1 gate result. Its recorded
  11.0 s fleet-graph test exceeds even the loaded-host limit, so the test gate failed. The assertion count and the
  timings above remain the original observations.

### 2026-11-27 review corrections

- Review 2 observed per-preview prompt rereads and repeated requests to one allowed URL. After its repair, the CLI
  reuses the graph's parsed prompt across occurrences. A Linux read-open trace in review 3 observed two opens of
  `ask.md` for either one or two occurrences before the repair. The graph then opened it separately to capture bytes and parse Markdown.
  The Level 1 loopback tests now show one request per permitted URL in the shared-observation cases.
- The missing-input notes described the pre-repair preview. The Linux Level 1 missing-input fixtures now verify available
  text is composed and the missing read is marked.
- Review 2 found that a successful recovery preview dropped the tolerant child's warning when an independent
  inclusion was missing. The same projection now serves both preparation paths. Review 3 reran the direct, inline,
  and sequence Level 1 recovery fixtures, which report both the independent failure and the tolerant child's warning.
- Review 2's tmux capture failed because it expected the retired block header. Review 3 reran the repaired capture
  with `just test-l2 level2_sequence_preflight_note`. It passed and verified the note before the consolidated
  report, the finding at `target.md:7:1`, the real exit code, and no launch. Direct and proxy typed-block controls passed.

### 2026-11-27 review 4 correction

The repeated-reference behavior table and the previous correction described two prompt opens as current.
That was the pre-repair observation. The graph now shares one open across capture, parse and the CLI
handoff. Review 4 reran `a_prompt_two_tasks_compose_is_read_once_and_handed_to_the_check` and
`one_or_two_prompt_tasks_open_each_source_once` through `just test` in Claudine. Both assert one
open for one and two prompt occurrences. The library test also checks that the source-read counter
agrees with the open count.

### 2026-11-27 review 5 correction

The Phase 6 entries described the legacy host-frame rule as applying to every `md` command. A Linux CLI
probe composed a root that included a child with a broken hyperlink. `md compose root.md --output json`
reported the hyperlink with both an inclusion-only `trail` and `included_via`.
`md validate refs root.md --output json` reported it with `included_via` alone. The Darkmatter Level 1
reference baseline tests passed. The entries now distinguish the document envelopes and the legacy projection.

### 2026-11-28 review 7 correction

Two Phase 5 entries described YAML inline write-back corruption in the present tense. That was the
Phase 5 behavior. A directly invoked YAML sequence with an inline `prompt:` now preserves one YAML
document through both steps. The Claudine Level 1 run passed
`a_yaml_body_step_edit_is_kept_and_the_source_stays_yaml` and
`a_yaml_body_step_rereads_the_edited_source_for_the_next_step`. The first test parses the written YAML and
checks the second edit and completion metadata. The second confirms two provider launches and exit 0.
[CLI tests](claudine/cli/tests/l1/sequence_inline_source_format.rs#L107)

### 2026-11-28 review 8 correction

The Phase 3 coverage table implied that the CLI applies the root checks before judging the list in every case. The shared library checked the root first. Before the review 8 repair, the CLI returned before calling that check when the authored `sequence:` was a null, scalar of the wrong type, or mapping. Paired runs of the Linux CLI on Markdown and YAML roots with `sequence: null` and `start: 5` gave only the list-shape error and a task deferral in dry run. The live run refused the lifecycle item before reading the task list. Replacing the null with a one-task list restored the lifecycle finding in dry run.

### 2026-11-28 review 9 correction

The Phase 3 coverage table and the review 8 correction described the CLI's wrong-shape shortcut as current.
The CLI now retains the root's independent authored lifecycle and placement checks beside a wrong-type list.
The Claudine Level 1 cases `malformed_root_list_keeps_root_lifecycle_and_links_task_deferral`,
`yaml_bare_null_list`, and the Markdown and YAML wrong-type cases passed in
`dry_run_root_independent`. They verify the authored positions and the link from the task deferral to the list
refusal. Before the review 9 repair, direct JSON probes showed that the separate root inclusion walk
required a readable list. The repair removed that prerequisite for the invocation document.

### 2026-11-28 review 10 correction

The review 9 note used present tense for the readable-list prerequisite. The invocation’s reference
walk now reports a missing local inclusion beside an unavailable list. Review 10 ran the built
Claudine CLI with a Markdown root, `sequence: null`, and a local `::file` or `prologue:` reference.
Each missing target added one located reference error alongside the list-shape error. Creating the
target cleared only the reference error. The existing CLI fixture pairs also passed for the other
authored inclusion forms, YAML sections, and absent, invalid, command-backed and deferred lists.

### 2026-11-28 review 11 correction

The Phase 4 decision described the dry run's old classification of body-task `with:` values as
current behavior. The dry run now prepares the body with the same document values and caller
setters as the live run. The Level 1 cases for a root body step from a referenced list and a
nested body step both passed. Each sets a different `topic` in the row's `with:` and verifies
that the dry preview and the fake provider both receive the document's `topic`.
[Paired body source tests](claudine/cli/tests/l1/dry_run_body_source.rs#L278)

### 2026-11-28 review 12 correction

The Phase 3 graph entry described every live fail-fast boundary's error order as unchanged. Its original
baselines still passed. Before the review 12 repair, the mode change could delay a group's conflict until the
walk registered a matching prompt. In a two-group fixture, the review 12 build and the pre-feature CLI both
exited 1 with zero provider launches. A root `finalize` action recorded the first target in the pre-feature CLI
and the second target in the review 12 build. Moving the explicit registration before the first group restored
the first target in that build. Its passive JSON report showed both conflicts in authored order.

### 2026-11-28 review 13 corrections

- The Phase 8 decision still described duplicate unknown-key rows as current. Direct
  `claudine sequence --dry-run --json` runs on a referenced `kind: task` file gave one
  `dm.schema.unknown_key` row at line 3 for `whem` and one for `zzzzzz`. The first
  suggested `when`. Using `when` produced no unknown-key row.
- The review 12 correction now dates the old ordering observation to the pre-repair
  implementation. In review 13, live `finalize` recorded `child.md` and zero provider
  launches with the valid registration before, between, or after the two groups. All
  three dry JSON runs showed both rows in authored order. The review records the separate
  failure in which a rejected node was the only apparent registration.

### 2026-11-28 review 14 correction

The Phase 3 graph entry described the rejected-registration behavior as current. In the rebuilt
Claudine CLI, the first group has two implicit body writers for `child.md`, followed by a group with
the only explicit `child.md` registration, then a group with a separate conflict for `second.md`.
With `max_parallel: 0` on the middle group, dry-run JSON reported the capacity refusal and only
the `second.md` collision. The live `finalize` recorded the capacity refusal and zero provider launches.
Changing the cap to `1` established both collisions in the report and selected `child.md` live.
The public preflight graph tests confirmed the same eligibility rule.

### 2026-11-28 review 15 correction

Two Phase 7 entries described the successful-preflight advisory pass as checking schema keys only. It also
reports step-data advisories. A Linux CLI run of a sequence with a valid referenced prompt task and
`agent: goose` and `model: local-model` on the referencing step printed both advisories and exited 0
after one fake-provider launch. The Level 1 advisory baseline passed and verifies the warning appears before
the first task. [Advisory baseline](claudine/cli/tests/l1/sequence_preflight_baselines.rs#L303)

### 2026-11-28 review 16 correction

The Rehost Document Check entry said each walked file was judged against its kind. Before the review 16
repair, the schema-key pass covered YAML and Markdown that the walk registered. A successful whole-document
root list reference could skip registration, and the key pass had no formal JSON or JSON5 path. Review 16 ran
the Linux CLI on the same prompt step with `wth: {}` inline, in a YAML file referenced by the invocation's `sequence:`,
and in that file referenced by a nested task. The inline and nested cases warned and exited 2.
The root reference previewed the task and exited 0. A nested JSON or JSON5 copy also exited 0.
[Review 16 reproduction](./review-16.md#r16-f1--sequence-key-findings-change-with-the-source-route)

### 2026-11-29 review 17 correction

The Rehost Document Check entry still described the missing successful root observation and missing JSON-family
key checks as current. The rebuilt Linux CLI now reports the same authored `wth:` warning for an inline sequence,
a whole YAML or JSON5 list referenced by the root, and a formal JSON or JSON5 list reached by a nested task.
These dry runs exited 2. The independent `-> rows` control selected a clean list and exited 0. At review 17,
referenced Markdown task, group, and catalog documents still missed the shared closed-key verdict. A block-style
Markdown task with `whem:` and `wth:` reported only the first key, while the equivalent YAML reported both in one
schema finding. The corrected Markdown task ran successfully through a local fake provider. A referenced Markdown
group with only `max_paralel: 2` exited 0 in dry run. Its YAML equivalent gave the shared unknown-key finding and exited 2.
[Review 17 reproduction](./review-17.md#r17-f1--referenced-markdown-task-and-group-documents-lose-shared-key-findings)

### 2026-11-29 review 18 correction

Rehost Document Check still said referenced Markdown tasks, groups, and catalogs used the parser fallback for
closed-key diagnostics. The shipped CLI now reports both task typos in one schema finding and reports a Markdown
group's capacity typo alongside the removed `execution:` key. A Markdown catalog check reports those findings for
the selected group and its legs. The independent `claudine sequence root.md --goose --dry-run --json` probes verified
the authored key positions and the unselected-entry control. The DMLS client tests passed for the same three
Markdown roles and their YAML equivalents. [Review 18 verification](./review-18.md#previous-finding-verification)

### 2026-11-29 review 20 corrections

- The Phase 6 note used present tense for the separate sequence expression lookup that could start a shell. The
  current CLI defers the effectful call. I reran the Level 1 source-effect cases for the root expression, the
  selected row's name template, and formal step templates. Each asserts that its fake shell was never started.
  [Source-effect cases](claudine/cli/tests/l1/dry_run_source_effects.rs)
- At the time of review 20, Rehost Document Check described unreadable prompts and skipped shell or side-effect
  tasks without distinguishing their routes. A missing prompt written directly on the step added two linked
  unchecked rows. Moving it to a `kind: task` file kept the located error and dropped both rows. Moving a shell
  or side-effect step to that file also dropped its skipped-work row. The live missing-prompt case still stopped
  before any launch. [Review 20 reproduction](./review-20.md#r20-f1--sequence-reports-omit-work-that-could-not-run)

### 2026-11-29 review 21 correction

Rehost Document Check still said that some task-file and unreadable-container routes omit skipped-work status.
The current CLI reports that status. A dry run of a `task:` file that references a group with a missing prompt
emitted linked provider and input rows at the failed child and previewed all three healthy occurrences.
Changing the missing reference to the existing prompt cleared the error and both linked rows. The Level 1
unreadable-container and referenced shell and side-effect cases check their own status rows and launch markers.
The same section also tied the reference position to the task's own file. A selected JSON group whose leg uses a
standalone task file now points to that file's `prompt` value at `work.yaml:2:9`. The JSON trail also keeps the
outer selected row and its `task:` field. Editing the standalone prompt reference cleared the finding.
[Review 21 verification](./review-21.md#previous-finding-verification)

### 2026-11-29 review 22 correction

The Phase 4 record said the empty-body cause made only claims established by composition. At review 22,
an empty result with one false block and one true block containing an empty interpolation said every
block was excluded. I ran the same content through Claudine's chained and inline commands, a live
group inside a referenced sequence, and `md compose` on both its ordinary and reference-stop paths.
Removing the false block returned the generic rendered-empty cause. Giving the true block visible
text removed the empty-body finding even with the other block still excluded. The complete
exclusion explanation remained correct when the false block was the entire body.
[Review 22 reproduction](./review-22.md#r22-f1--empty-prompt-diagnostics-attribute-mixed-content-to-excluded-blocks)

### 2026-11-29 review 23 correction

The Phase 4 summary and review 22 correction described the mixed-content diagnosis in the present tense.
In the current Linux binaries, the false block plus an enabled blank interpolation reports rendered empty
in Claudine's chained composition, inline composition and a group leg, and in Darkmatter's ordinary,
lifecycle and prospective reports. Keeping only the false block recovers the precise condition and its
authored position. Giving the enabled block visible text clears the finding. Review 23 records a separate
problem with the suggested edit when a section supplies the only authored prompt content.
[Review 23 verification](./review-23.md#previous-finding-verification)

### 2026-11-29 structural fix: post-initialize state

Checks after `initialize` now read one post-initialize state, formed once, on every route.

- **Darkmatter `md compose`.** `cli/src/commands/compose/initialized.rs` adds `Initialized`. The lifecycle host builds it once with `Initialized::after_initialize`, at the start of preparation, from the stack's `set` values installed as request data. The direct route builds it with `Initialized::without_initialize`. `check_references` and the three combined-report entry points (`after_refusal`, `after_inclusion_stop`, `after_check_failure`) take `&Initialized`, so none of them can be handed the bootstrap request. The host keeps the bootstrap request under its own name (`bootstrap`), and only the events before preparation read it. `cli/tests/l1/initialized_state_guard.rs` fails if `try_prepare` reads `self.bootstrap`, if the host uses `without_initialize`, or if another file installs `with_data_overrides`.
- **Removed.** The data overrides used to be installed in the middle of `try_prepare`, after the reference check and the combined report had already read the request. That is the cause of R24-F4.1–.3. That code is gone.
- **Claudine dry run.** `cli/src/commands/document_check/initialized.rs` adds `RootInitialize`, built in one place. It holds the keys the root's `set` writes and the root's rewrites of itself. It replaces four separate derivations from the authored root: `probe_written`, the `owner_inputs` and `root_absent` key sets, and the templated-destination key set in `declare_initialized_files`. It also replaces the `root_rewrites` field. In a sequence, `Check::session()` (`after_root_initialize`) declares every assigned key known only at launch for every pass. The pre-flight reference walk of the invocation document used to judge `::file {{ target }}` on the authored value even though the live pre-flight reads it after `initialize`. The new route × mutation table found this. `cli/tests/l1/document_check_initialize_guard.rs` keeps every other file of the check from reading the stack.
- **Claudine real sequence run.** `run_for` (the preflight failure report and its advisories) uses `RootInitialize::ran()`, because the stack has already run. A key it assigned is among the report's values, so nothing is deferred on its account. An input that a `set` in an untaken branch would have written is now reported missing. Before, it was silently dropped as `not checked`.
- **Composition is unchanged.** Composition still uses the document as loaded. A document's own `set_frontmatter` changes only what later lifecycle actions read in `md`, and the checks judge that same as-loaded document.
- **Departure (overlap with the duplicates class).** Once the graph sees a section that `initialize` assigned, the graph row and the composition warning no longer matched on an authored offset, and R24-F3.4 printed two rows. `reconcile_recovered_inclusions` now pairs occurrences that have no authored position on both sides, keyed by file, reference and enclosing sites. The one remaining row is the graph's, which carries the hint.
- **Tests.**
  - `darkmatter/cli/tests/l1/compose_after_initialize.rs`: 6 mutations × 4 constructs × 2 file states × 2 allowances, which is 96 lifecycle runs, plus the R24-F4.3 section and block cases.
  - `claudine/cli/tests/l1/initialize_state_matrix.rs`: 45 tests over 3 routes × 6 mutations × {`::file`, `prologue:`, tolerated `::file`} × 2 file states. Each dry run is paired with the real run as its oracle. One more case covers the real preflight report.
- **Docs.** Updated the following pages:
  - `darkmatter/docs/cli/compose.md`: what runs after `initialize` reads.
  - `claudine/docs/topics/flow-control/sequences.md`: the root `initialize` keys in the pre-flight inclusion check.
  - `claudine/docs/topics/pre-flight-checks.md`: the real report's inputs.

### 2026-11-29 structural fix: value origin and section-shape identity

A finding about a `prologue:`/`epilogue:` value now cites the supplier that won the key, recorded where the winner is chosen, on every route.

- **Enforcement point.** `prepare_frontmatter_for_compose` (`darkmatter/lib/src/markdown/compose/util.rs`) and the setter plan (`setters.rs::apply_setter_plan`) record each supplied key's `Supplier { noun, at }` (`value_origin.rs`) on the prepared `Markdown` (`value_winners`). Suppliers: `--set`, a data override (named by its host through `ComposeOptions::with_value_suppliers`), a `key=value` setter, `--state` filling an absent or `null` key, and an inherited directive `set`. Darkmatter's lifecycle host names the `initialize` stack's `set` action (`Initialized::after_initialize`). Claudine names the task's `with.{key}`, the `proxy` action's `with.{key}`, a lifecycle `set`, and the command-line setter, through `LayeredOverrides` (`runtime_state.rs`, carried by `PrepareOptions`/`CallerInputLayers::value_suppliers`) and the dry run's `passive_prepare_options`.
- **One accessor.** `compose/transclusion/section_site.rs` owns `section_origin` and `InclusionSite::of_section_value`, which ask who supplied the value before locating it; the text locator `frontmatter_value_range` is private there. Composition (`engine.rs`), the pre-flight walk (`collect.rs`), the reference graph (`graph.rs`), and the local query (`reference/mod.rs`) read it. `InclusionSite` carries the supplier, its equality includes it, and a supplied site is the supplier's proven position or the document's file alone. `lib/tests/l1/section_site_guard.rs` pins every caller.
- **Supplier in findings.** The JSON shape is unchanged: the message ends `(the value came from …)` (`with_missing_target`, `TransclusionError` display), `ReferenceIssue::supplier` (not serialized) carries it to `md validate refs` rows and Claudine's preview, and the live status block adds a `Value from:` row.
- **Section shape.** New `TransclusionError::SectionShape { key, ctx, line, supplier }`: code `dm.directive.parse_failure`, the section's own hint (`SECTION_SHAPE_HINT`, R24-F5), the key's line in the container file (an inline prompt's frontmatter origin is used when the generated document has no loaded source), no line for a supplied value. Claudine's inline translator matches only `ParseDirective`, so it passes through with its code and source (R24-F6).
- **Removed.** The text-equality heuristic (`declared == pending.authored`) in `collect.rs`; `InclusionSite::of_frontmatter_value` and the public `frontmatter_value_range` export; the `parse_frontmatter_refs_observing` read of raw frontmatter (it now reads the prepared document).
- **R24-F7.** `darkmatter/docs/cli/validate.md` no longer claims composition reports `prologue: 3`; it states the raw-shape check and the default schema's coercion.
- **Tests.** `darkmatter/lib/tests/l1/section_value_origin.rs`: 8 winners × 3 constructs × 4 routes for a missing target (each with the fixed-value and supplier-removed controls, 96 cells plus controls), and 4 winners × 2 constructs × 4 routes for a `null` shape, under 1 s. `claudine/cli/tests/l1/section_value_origin.rs`: a task `with:` section and a caller setter (dry run file-only naming the supplier, real run refused, the supplier-removed control at line 3), and an inline prompt's blank `prologue:` (`dm.directive.parse_failure` at line 3 of the container file, dry run and live).
- **Departures.**
  - The winners live on the prepared `Markdown`, not in `FrontmatterProvenance`: every reader already holds the prepared copy, and provenance stays template-versus-data.
  - No host proves a supplier's position yet (task `with:` positions are not proven), so supplied findings are file-only in practice. Reference validation keeps its issues keyed to the document, so a proven position elsewhere is named, not cited, there.
  - `directive_error`'s `cause: Some(original)` safeguard was not added; `SectionShape` never reaches it.
  - Claudine's `task_error_source`/`task_field_path` remap of task fields was kept: the accessor covers section values only.
  - `attribute_frontmatter_failure` (interpolation errors) still derives the supplier from `set_overrides`.
  - The local inclusion query maps `SectionShape` to `ReferenceError::ParseDirective`, keeping its message and code.
  - The Claudine cases are three representative routes, not a full supplier × construct × route matrix; the library matrix carries the cross product.
- **Docs.** `darkmatter/docs/cli/validate.md`, `darkmatter/docs/errors/composition-problems.md`, `claudine/docs/topics/flow-control/sequences.md` (task inputs).

### 2026-11-29 structural fix: finding identity

A problem is reported once per occurrence. Two stages meeting one occurrence share a typed identity, and two occurrences that render alike keep different ones.

- **Identity.** `darkmatter/lib/src/findings/identity.rs` defines the `FindingKey`. It is made of two parts.
  - The occurrence:
    - the document;
    - the `Slot`: an `Authored` or `Inserted` offset, `Section(SectionKey)` for an unplaced `prologue`/`epilogue`, `Line`, or `Unplaced`;
    - the enclosing inclusion slots;
    - an ordinal.
  - A typed `Cause`.
- **Where it is set.**
  - The key lives on `Diagnostic::identity`. It is not serialized and not part of equality.
  - It is assigned at the traversal. The graph's `ReferenceTrailStep` gained `section`. Composition's `RecoveredInclusion` gained `section`, and its enclosing steps now include a supplied section's step.
  - `number_occurrences` numbers the ordinal per batch, so the k-th occurrence from the check pairs with the k-th from composition.
  - `FindingKey::of_reference` covers a located host record: `error_diagnostics` and `Diagnostic::identified_by_reference`.
- **Sink.** `FindingSink::push` merges by key when both findings carry one, and otherwise by rendered equality. A merge fills a missing source line, span, hint, notes, related entries or reference details, and never replaces what the held finding has.
- **Routes through the sink.**
  - md: `ReportSink` now holds a `FindingSink`, which covers the JSON envelope, the failure merge and the footer. `compose.rs::drop_held_by_references` covers the success, failure and lifecycle routes, and the combined report uses `push_all`.
  - Claudine: preview warnings (`WalkedReferences::holds`), `push_reference_occurrences`, the root probe and `FindingReport::retaining_severities`.
- **Removed.**
  - `reconcile_recovered_inclusions`: the method, the free function, `InclusionOccurrence` and its keys.
  - `blocked_diagnostics_after_references`, `refused_by_walk`, and the `==` filter in `ReportSink::failure`.
  - The `retain_severities` bypass and `FindingSink::push_occurrence`.
  - The rendered-row matcher in `push_reference_occurrences`.
- **Schema and grammar.** `tasks.rs` now classifies causes instead of matching findings:
  - `schema_shape(problem) -> Option<ChildShapeKind>`, in the grammar's own vocabulary;
  - `schema_cause`, a typed `SchemaCause` that backs `same_authored_problem`.
  - `grammar_rows` stores the grammar row's `ChildShapeKind` in place of a loop-cap flag. `child_equivalent` compares classified causes. The R9-F2, R10-F3 and R18-F3 tests pass unchanged.
- **Departure.** A tolerated inclusion whose opener no site places (an inline prompt's generated body) now carries its missing target in `RecoveredInclusion::missing_reference` (`phases.rs`), so its identity matches the walk's row. Before, `refused_by_walk` matched this case by rendering.
- **R24-F1.** Each instance gives one row per occurrence. The remaining live duplicate was a child included through a supplied section that held a missing `::file` (an error row plus a warning row). It now gives one row, and two for a two-entry list.
- **`--set prologue` and an included file.** These are two genuine occurrences, not one occurrence reported twice. With a parent that includes `child.md` twice, the parent's own prologue and the child's inherited prologue at each inclusion are separate attempts. A present `clip.md` even includes itself, a cycle. The rows are told apart by `included_via` and the trail. The rule for passing state from parent to child is unchanged.
- **Output.** The JSON and plain shapes are unchanged, and the `md validate refs` snapshots pass unchanged.
- **Tests.**
  - `darkmatter/lib/tests/l1/findings.rs` adds four sink tests:
    - the same key pushed in either order gives one finding (grade kept, hint filled);
    - a held hint or location is never replaced;
    - the same rendering under different keys gives two findings, both for both keys and for list entries;
    - `retaining_severities`.
  - `inclusion_target_sites.rs`: 8 constructs.
    - Check rows plus recovered warnings through the sink give n findings with pairwise distinct keys, and each recovery is its own check row.
    - Each refused failure's `dm.reference.*` records carry an identity.
  - `darkmatter/cli/tests/l1/finding_identity_matrix.rs`: 8 constructs × 4 routes (JSON, lifecycle, human, `validate refs`) × 2 policies, each with the remove-one and fix controls. That is up to 192 runs (`validate refs` skips the `--state` cells), under 2 s per construct.
  - `claudine/cli/tests/l1/dry_run_occurrence_matrix.rs`: 4 constructs × 2 routes (compose, inline-prompt task) × 2 policies × 3 variants.
- **Docs.** `darkmatter/docs/cli/compose.md`, plus the darkmatter and claudine repo skills.
- **Open.** The guard is a test, not a runtime assertion. Hosts build `dm.reference.missing_document` records directly, so the sink falls back to rendered equality for an unidentified record instead of panicking.

### 2026-11-29 structural fix: construct-keyed remedies

- **Construct identity.** `darkmatter::findings::AuthoredConstruct` (`Reference(ReferenceSyntax) | Body | Host(HostConstruct)`) replaces the `Option<&'static str>` construct strings on `InclusionSite`, `TargetNotFound`, `missing_target*` and `DocumentConstruct` (now `{ host, launch_dir }`). Claudine supplies hosts from `ExecutableField::construct()`, which also covers `shell:` and `side_effect:` (they were `"reference"` before). `InclusionSite::written_by(kind)` lets a body directive's site name its directive.
- **One remedy table per family.** `TransclusionError`, `PageBlockError`, `ConditionError`, `TocLinkingError` and `FileLinksError` each have `remedy()`, and `MarkdownError::remedy()` delegates to them. It also covers frontmatter parse, fence mismatch, file load, URL fetch and interpolation (`blocks::interpolation_remedy`). Each family's `status_block` takes its hint from `remedy_hint(&self.remedy())`. `leaf_diagnostic` sets `hint: error.remedy()`. The removed items are `SECTION_SHAPE_HINT`, `PENDING_SECTION_TARGET_HINT`, `capitalized` and every per-arm `.hint(...)` in those blocks. Error text that used to sit in hints (`Error: …`, operator lists, `Callback:`) now goes in the body.
- **Failure-backed warnings.** `ComposeWarning::from_failure(stage, code, message, &MarkdownError)` is the only producer used for a tolerated failure. It is used by `tolerated_failure_warning`, by tolerated `::file-links` failures, and by the two lenient frontmatter assignments. The failure's record is held privately (`failure`). `warning_diagnostic` overlays that record's hint, notes and reference evidence while keeping the warning's code, location and identity. It debug-asserts that the hint is non-empty. `terminal_markup` prints the record, hint included. The allowed, denied, prospective, lifecycle and dry-run routes all go through `warning_diagnostic`.
- **Empty body.** `EmptyBodyCause::hint(construct)` gives "add text after the frontmatter" for an md document and "… of the prompt file" for a Claudine prompt (`claudine::composition::prompt_body()`).
- **Claudine.** `InlinePromptDirectiveFailed` carries `remedy`, which the translator fills from the inner error's remedy. Its block shows it as the hint. `CompositionError::remedy()` covers the sequence hint, the inline directive, `RemovedGrammar` and any wrapped Darkmatter failure. The catch-all block, `push_error`, the retired-grammar row, the task-grammar row and the slot refusal row all use it.
- **Identity.** `missing_document` / `check_document` return `UnidentifiedReference`, which can reach the sink only through `identified_by_reference()` / `identified_by(key)`. `FindingSink::push` debug-asserts that every `dm.reference.*` record has an identity. This closes the open item of the finding-identity fix.
- **R24-F3.** Tolerated misses, unsupported targets and unparseable children now keep their hints on every route (`remedy_guard.rs`, `compose_missing_target_recovery.rs`). **R24-F5.** The section-shape hint comes from the one table: it names `` `prologue: []` `` and never `::file` (`section_value_origin.rs`).
- **Reference report.** The `md validate refs` / `md compose` reference table prints each issue's `hint:` row (`reference_issue_diagnostic`'s hint; a literal glob keeps the resolver's glob hint). A detail that restates the hint is shown once. The reference baselines were re-blessed: the only change is the added hint rows.
- **Tests.**
  - `darkmatter/lib/tests/l1/remedy_guard.rs`: 8 defects across `::file`, `::code`, `prologue:`, `epilogue:` and a child that does not parse. In each, the record hint, the block hint and the tolerated-warning hint are equal and non-empty. The hint names its own construct and no other, and a one-edit fix clears the finding.
  - `darkmatter/cli/tests/l1/compose_remedy_matrix.rs`: 9 construct × defect cases (missing, unsupported, null section, empty body) × the JSON, human, lifecycle and `--allow missing-transclusions` routes, 31 cells in all. JSON rows carry `hint` and human output carries its hint. Each hint names its own token and no other's, and the one-edit control clears the finding.
  - `claudine/cli/tests/l1/dry_run_check.rs::codes::every_pinned_error_and_warning_row_has_a_hint` checks the key set of every pinned dry-run JSON report.
  - Existing expectations were updated to the construct-specific wording.
- **Departure.** The library guard lives in its own module, not in `report_diagnostics.rs`, because that module is compiled only with `effects-instrumentation`.
- **In-flight.** Feature specs and earlier reviews still quote the old "or correct the reference" wording. They were left as written.
