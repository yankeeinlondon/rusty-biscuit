---
kind: plan
total-phases: 6
created: 2026-12-06
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - simplified-schema/lib/src/phase.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/tests/l1/phase_projection.rs
    - simplified-schema/lib/tests/l1/schema_identities.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/nested.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/prompt_completion.rs
    - darkmatter/user-events/output/required-property/event.md
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/prompt_launch_layers.rs
    - darkmatter/lib/tests/l1/prompt_launch_placeholders.rs
    - darkmatter/lib/tests/l1/schema_phase_validation.rs
    - darkmatter/lib/tests/l1/section_site_guard.rs
    - darkmatter/lib/tests/l1/user_event_required_property.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/dmls/tests/l1/claudine_task_guards.rs
    - claudine/registration/inline-composition.yaml
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/inline_prompt.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/classify.rs
    - claudine/lib/src/composition/schema/translate.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/schema/defaults_tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/completion/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
    - claudine/lib/src/composition/looping/engine/tests/seed_state.rs
    - claudine/lib/src/composition/prepare/bootstrap/tests.rs
    - claudine/lib/src/composition/prepare/service/tests.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/prompt_launch_contract.rs
    - claudine/lib/tests/l1/embedded_inventory_preflight.rs
    - claudine/lib/tests/l1/invalid_trigger_findings.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/document_check/inputs.rs
    - claudine/cli/src/commands/document_check/launch.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/schema_interactive/mod.rs
    - claudine/cli/src/commands/schema_interactive/status.rs
    - claudine/cli/src/commands/schema_interactive/tests.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/fixtures/check/codes/missing_properties/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/missing_properties/finding/doc.md
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_presence_parity.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_dropped_optionals.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_launch_values.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/initialize_state_matrix.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/level1_schema_prompt_pty.rs
    - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_overlay_pty.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_task_causes.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
docs_updated_during_phase_1:
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/topics/schemas/definition.md
    - simplified-schema/docs/topics/language/types.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/schema.md
    - claudine/docs/use-skills/use-claudine/composition.md
packages:
    - simplified-schema
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
source_files_during_phase_2:
    - darkmatter/lib/src/lifecycle/prompt_completion.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/markdown/schemas/prompt_arms.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/tests/l1/prompt_completion.rs
    - darkmatter/lib/tests/l1/main.rs
docs_updated_during_phase_2:
    - darkmatter/docs/topics/host-registration.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/darkmatter/lifecycle.md
source_files_during_phase_3:
    - claudine/lib/src/composition/admission.rs
    - claudine/lib/src/composition/admission/tests.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/inline_prompt.rs
    - claudine/lib/src/composition/completion/tests.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/render/schema.rs
    - claudine/lib/src/diagnostics/registry.rs
    - claudine/lib/src/diagnostics/registry/codes.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/completion.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
    - claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
    - claudine/lib/src/composition/sequence/preflight/tests/required_property.rs
    - claudine/lib/tests/l1/list_sequence_routes.rs
    - claudine/lib/tests/l1/sequence_list_parity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/document_check/keys.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/l1/required_property_sequence.rs
    - claudine/cli/tests/l1/level1_schema_prompt_pty.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/error_guards.rs
    - darkmatter/lib/src/lifecycle/prompt_completion.rs
    - darkmatter/lib/src/markdown/schemas/prompt_arms.rs
    - darkmatter/lib/src/user_events/migration.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - claudine/cli/src/commands/document_check/inputs.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/required_property_dry_run.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/completion.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
    - claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
    - claudine/lib/tests/l1/list_sequence_routes.rs
    - claudine/lib/tests/l1/sequence_list_parity.rs
    - darkmatter/cli/src/args/target.rs
    - darkmatter/cli/src/commands/mod.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/tests/l1/located_diagnostic_guard.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/required_property_schema_validate.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/mod.rs
    - darkmatter/dmls/src/diagnostics/required_property.rs
    - darkmatter/dmls/src/overlay/hosts.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/src/lifecycle/prompt_completion.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/prompt_validation.rs
    - darkmatter/lib/tests/l1/prompt_completion.rs
    - darkmatter/user-events/parameters/invalid-value/event.md
docs_updated_during_phase_4:
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/dmls.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source_files_during_phase_5:
    - prompts/_add/add-context-variables.md
    - prompts/_add/add-expressions.md
    - prompts/_implement/implement-suggestions.md
    - prompts/_pr/diagnose.md
    - prompts/_pr/dirty.md
    - prompts/_pr/fix.md
    - prompts/_pr/open.md
    - prompts/_pr/push.md
    - prompts/_pr/triage.md
    - prompts/_reviews/human-rulings.md
    - prompts/clarify.md
    - prompts/finalize-spec.md
    - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/dirty.md
    - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/push.md
    - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/commit.md
    - claudine/cli/tests/l1/pr_dirty_frozen.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/prompts/pr_flow_rehearsal.rs
    - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/tests/l1/required_property_schema_validate.rs
docs_updated_during_phase_5:
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/cli/sequence.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/topics/schemas/schema-validation.md
    - darkmatter/dmls/docs/diagnostics.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/cli.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/schema.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
source_files_during_phase_6:
    - darkmatter/user-events/output/required-property/event.md
    - claudine/cli/tests/l1/required_property_dry_run.rs
docs_updated_during_phase_6:
    - claudine/docs/topics/composition.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6: []
source-code:
    - simplified-schema/lib/src/phase.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/tests/l1/phase_projection.rs
    - simplified-schema/lib/tests/l1/schema_identities.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/nested.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/prompt_completion.rs
    - darkmatter/user-events/output/required-property/event.md
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/prompt_launch_layers.rs
    - darkmatter/lib/tests/l1/prompt_launch_placeholders.rs
    - darkmatter/lib/tests/l1/schema_phase_validation.rs
    - darkmatter/lib/tests/l1/section_site_guard.rs
    - darkmatter/lib/tests/l1/user_event_required_property.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/dmls/tests/l1/claudine_task_guards.rs
    - claudine/registration/inline-composition.yaml
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/inline_prompt.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/classify.rs
    - claudine/lib/src/composition/schema/translate.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/schema/defaults_tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/completion/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
    - claudine/lib/src/composition/looping/engine/tests/seed_state.rs
    - claudine/lib/src/composition/prepare/bootstrap/tests.rs
    - claudine/lib/src/composition/prepare/service/tests.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/prompt_launch_contract.rs
    - claudine/lib/tests/l1/embedded_inventory_preflight.rs
    - claudine/lib/tests/l1/invalid_trigger_findings.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/document_check/inputs.rs
    - claudine/cli/src/commands/document_check/launch.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/schema_interactive/mod.rs
    - claudine/cli/src/commands/schema_interactive/status.rs
    - claudine/cli/src/commands/schema_interactive/tests.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/phase1c.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/fixtures/check/codes/missing_properties/control/doc.md
    - claudine/cli/tests/fixtures/check/codes/missing_properties/finding/doc.md
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_presence_parity.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_dropped_optionals.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_launch_values.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/initialize_state_matrix.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/level1_schema_prompt_pty.rs
    - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_overlay_pty.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_task_causes.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
    - darkmatter/lib/src/lifecycle/prompt_completion.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/markdown/schemas/prompt_arms.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/tests/l1/prompt_completion.rs
    - claudine/lib/src/composition/admission.rs
    - claudine/lib/src/composition/admission/tests.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/render/schema.rs
    - claudine/lib/src/diagnostics/registry.rs
    - claudine/lib/src/diagnostics/registry/codes.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/completion.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
    - claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
    - claudine/lib/src/composition/sequence/preflight/tests/required_property.rs
    - claudine/lib/tests/l1/list_sequence_routes.rs
    - claudine/lib/tests/l1/sequence_list_parity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/document_check/keys.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/l1/required_property_sequence.rs
    - claudine/cli/tests/l1/error_guards.rs
    - darkmatter/lib/src/user_events/migration.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/tests/l1/required_property_dry_run.rs
    - darkmatter/cli/src/args/target.rs
    - darkmatter/cli/src/commands/mod.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/tests/l1/located_diagnostic_guard.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/required_property_schema_validate.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/mod.rs
    - darkmatter/dmls/src/diagnostics/required_property.rs
    - darkmatter/dmls/src/overlay/hosts.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/src/markdown/schemas/prompt_validation.rs
    - darkmatter/user-events/parameters/invalid-value/event.md
    - prompts/_add/add-context-variables.md
    - prompts/_add/add-expressions.md
    - prompts/_implement/implement-suggestions.md
    - prompts/_pr/diagnose.md
    - prompts/_pr/dirty.md
    - prompts/_pr/fix.md
    - prompts/_pr/open.md
    - prompts/_pr/push.md
    - prompts/_pr/triage.md
    - prompts/_reviews/human-rulings.md
    - prompts/clarify.md
    - prompts/finalize-spec.md
    - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/dirty.md
    - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/push.md
    - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/commit.md
    - claudine/cli/tests/l1/pr_dirty_frozen.rs
    - claudine/cli/tests/prompts/pr_flow_rehearsal.rs
    - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
    - darkmatter/cli/schemas/output/schema-validate.yaml
documentation:
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/topics/schemas/definition.md
    - simplified-schema/docs/topics/language/types.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/schema.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - darkmatter/docs/topics/host-registration.md
    - .claude/skills/darkmatter/lifecycle.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - .claude/skills/darkmatter/dmls.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - claudine/README.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/cli/sequence.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/schemas/schema-validation.md
    - darkmatter/dmls/docs/diagnostics.md
    - .claude/skills/darkmatter/cli.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
completed-phase: 6
implemented: true
---

# Implement required eager inputs for Claudine prompts

## Summary and Definition of Done

Both Claudine prompt modes validate supplied inputs and collect only missing top-level properties
that are both required and eager. A required non-eager property can arrive before the existing
provider completion verdict. Sequence and group containers still require the inputs they use to
prepare children. The same prompt launch contract applies to direct commands, sequence prompt and
body steps, and targets launched by `proxy` and `prep`.

- Stabilized `compose` refuses a proven missing deferred property before spawning the provider and
  reports `output/required-property` through the owning lifecycle handler. An uncertain completion
  emits an advisory and can still fail with `output/invalid-value` before `success`. Inline launch
  is advisory for deferred properties and honors exact mentions in the authored `prompt`.
- The default `md schema validate`, DMLS, and Claudine dry run share the passive analysis.
  Diagnostics carry the registered classification, typed detail, and declaration position. The first
  two surfaces grade with no invocation. Claudine dry run grades with the facts of the proposed
  invocation and retains exit codes 0, 1, and 2. `md schema validate --composed` checks the
  recognized prompt's stored completion state.
- The compatible prompt migrations ship together with the timing change. Hermetic regressions
  exercise the public routes and verify actual spawn, write, handoff, and recovery boundaries. The
  docs and published caller guidance explain the contract and provide lifecycle handling examples.

[Functional specification](./spec.md)

### Refreshed on 2026-12-08

Checked against the tree after `2026-12-05-event-templates-own-their-messages` finished.

| Change in the tree | Effect on this plan |
| --- | --- |
| The root sequence's owner read is `wrap/sequence/mod.rs::root_event_values`. `root_loop_frame` prepares no values. | Rule 2 names `root_event_values` as the `Container` read. |
| `schema/classify.rs` has `categorize_problems`. No `categorize_validation_problems` exists. | Rule 4 cites `categorize_problems`. |
| The sequence prompt runner in `wrap/sequence/task_run.rs` is `WrapperPromptRunner`. No `HarnessPromptRunner` exists. | Rule 11 cites `WrapperPromptRunner`. |
| A user-event template's headline is its `title` frontmatter key. | Rule 15 names the key. |
| Each of `darkmatter/{lib,cli,dmls}` and `claudine/{lib,cli}` now has `tests/l1/located_diagnostic_guard.rs`, a source guard that fails on an unlisted construction of an authored line. | Rule 15 requires each new located construction to retain its site or be listed there. |
| `prompts/_fix/handler.md` and `prompts/_implement/summarize.md` were added, with `eager` already on their one required input. `prompts/implement.yaml`, `prompts/fix.yaml`, and `prompts/_fix/cycle.yaml` are sequence containers. | None. Rule 16's migration list is unchanged. |

## Phase 1 — Establish the launch contract

Use the current worktree as the source baseline. Keep implementation waves in order. Each wave's
tasks own disjoint files or modules, and checks run after its tasks are integrated. All phases run
unattended. Use the run log for implementation evidence and departures, with review after Phase 6.

### Necessary Rules

1. **Choose timing by use.** Define `SchemaUse::{Prompt, Container}` in Claudine's composition
   schema module, with `phase()` returning `Some(SchemaPhase::Launch)` for `Prompt` and `None` for
   `Container`. Replace `launch_phase_for_mode` and its re-export in `composition/mod.rs`. Retain
   `CompositionMode` for prompt text, closure, and mode-specific controls. Thread use explicitly
   through stored pre-validation, passive and full preparation, classification and both translators
   in `schema/translate.rs`, and the `LaunchSchema` retained by `prepare.rs`. `prepare_direct*`,
   `prepare_inline*`, `prepare_loop_seed`, `prepare_loop_iteration`, `prepare_sequence_probe`, and
   the sequence JIT prompt path operate on prompts. Pass the selected use to
   `canonical_compose_options`, `bootstrap_compose_options`, `read_selection_hints`, and
   `prepare_values_on` instead of duplicating a mode match. The evidence is
   `schema/mod.rs::{PrepareMode, pre_validate_verdict, post_shell_validate}`, `prepare.rs`'s
   separate schema-phase branches, and the spec's container ruling.
2. **Split frontmatter-only callers.** Keep `sequence/document.rs::prepare_sequence_document_values`
   for container reads, and expose `prepare_prompt_values_with_schema` for body-free prompt
   inspection. Route `document_check/inputs.rs::prompt_inputs` and the root-body probe in
   `document_check/tasks.rs` to the prompt function. Keep owner reads in
   `preflight/inputs.rs::{push_owner, check_stored_owner}`,
   `preflight/mod.rs::prepare_whole_document` and its referenced owner preparation,
   `task/sequence.rs`'s entered owner reads, and `wrap/sequence/mod.rs::root_event_values` on
   `Container`. Keep bootstrap reads verdict-free through `prepare_bootstrap` and the existing
   `defer_schema_verdict` flag. A later pass that currently owes no launch schema verdict owes no
   new one. `document_for_mode` and `inline_prompt_text` still own the executable inline `prompt`
   shape and its caller override. Mark the two branch-specific required controls `prompt` and
   `sections` eager in `claudine/registration/inline-composition.yaml` so projecting the registered
   union preserves its launch shape. The `sections` branch still describes the registered document
   form, while live inline execution keeps its existing string-prompt requirement. A `::file`
   fragment uses Darkmatter's existing rendering policy. These functions distinguish document
   ownership from reading or sending a prompt body.
3. **Share the phase projection across schema layers.** In
   `darkmatter/lib/src/markdown/schemas/mod.rs`, retain compact phase inputs from `BaselineSchema`,
   the already pruned `TriggerLayer` entries, and the resolved document when `effective_for`
   assembles `EffectiveSchema`. Keep the shared JSON, SimplifiedSchema root and definitions, and
   role identity for each layer. Distinguish a raw custom baseline from a SimplifiedSchema baseline
   in `BaselineDeclarations`. The raw declarations projection is for inspection. For each phase
   lower each SimplifiedSchema layer with `simplified_schema::phase::lower`, overlay it on that
   layer's resolved JSON using `phase::merge_with_effective`, and reassemble with the existing merge
   order and root-union pairing from `merged_trigger_schema` and `merge_around_union`. Preserve raw
   layers' authored constraints. Keep the eager file format in the canonical launch validation
   candidate so eager files are checked for existence before normalization, and use
   `phase::make_passive` for the analysis and completion candidates. Reuse `schema_validation.rs`'s
   caller-file projection and failure attribution for supplied references.
   `EffectiveSchema::normalize_frontmatter` only rewrites values, so it cannot enforce file
   existence. Keep the compiled validator identity distinct for candidates with and without
   filesystem validation. Use the current derived-schema and compiler caches, include projected
   layers in identity, and bump `PROJECTION_REVISION`. Change `Lowering::lists_required` in
   `simplified-schema/lib/src/simplified/convert.rs` so generated properties remain exempt at Launch
   even with `eager` and return at Completion. The current `phase_json_schema` only overlays the
   authored document, and `resolve::merge_layer` carries the lower layer's unprojected `required`
   entries. This affects inherited presence and nested definition bodies in both phases. Preserve
   invariants for closed objects, default provenance, registered-trigger pruning, and union
   cross-products on the existing merge path.
4. **Use the authoritative launch report for collection.** Derive missing-name eligibility and
   invalid supplied-value handling from the same projected effective validation, including baseline
   and trigger declarations, union arms, required non-eager supplied values, and optional eager
   values. A top-level missing eager requirement is collectable through the existing
   `MissingProperties` and TTY policy in `commands/schema_interactive/mod.rs`. A missing nested
   eager field remains a problem of the supplied value. Preserve required type errors before
   collection and the existing optional drop/retry rules for ordinary optional values. Rebase
   `status_report_from_validation`, `build_schema_status_report_for_mode`, and
   `authored_launch_verdict` on the same timing and effective metadata.
   `classify.rs::categorize_problems` already separates root missing from nested errors,
   and `schema/mod.rs::InteractiveSchemaOptions::allowed` defines environmental collection
   eligibility. Raw JSON Schema retains its existing route-specific launch validation and
   missing-input reporting.
5. **Make placeholders a prompt launch projection of values.** Introduce
   `EffectiveSchema::prompt_launch_instance` in Darkmatter, taking the instance and the set of
   top-level keys known to be document-authored. Return the validation candidate plus the
   placeholder keys. Apply the existing default plan first and classify only remaining nulls. Select
   the effective schema before removing any placeholder key so normalization cannot activate a
   different trigger. Require a winning top-level SimplifiedSchema declaration that is required and
   rejects null in every still-applicable arm. Admit a null whenever an applicable arm can accept
   it, including `unknown(required)`. Keep caller, inherited, state, default, and `with` origins as
   supplied values. Use `Markdown::value_supplier` and the existing `ValueWinners` recorded by
   `prepare_frontmatter_for_compose` and the setter plan. In `pre_validate_verdict` and
   `authored_launch_verdict`, use the same winning-layer logic over the authored document plus the
   already folded override keys and their suppliers. In passive CLI validation, record assignment
   winners before replacing authored values. Keep an unevaluated expression pending and classify a
   document-authored expression's resolved null at the existing stabilized compose validation seam.
   Judge the normalized view in `compose/schema_validation.rs::run_with_registry` and
   `schema/mod.rs::post_shell_validate` under an explicit prompt launch policy threaded through
   `ComposeOptions` to the root request and reset on child requests. Include the policy in the
   options cache identity and use it for the launch coercion candidate as well as the verdict.
   Preserve the original working values and winner information for consumers and the real completion
   check. `EffectiveSchema::applied_defaults`, `validate_stored` and `validate_completed` already
   distinguish defaults, typed values, and authored lifecycle flags. The launch-only value policy
   leaves generic SimplifiedSchema, containers, raw schemas, and `md compose` unchanged.
6. **Keep union reasoning explicit.** Work over the effective root alternatives from the same merged
   and projected schema, reusing `wrapped_root_arms`, literal discriminants, and structured per-arm
   validation. A known non-pending discriminator can prune incompatible arms. A pending field, an
   unknown input, or a candidate placeholder cannot eliminate an arm on its own. For a completion
   finding, every viable arm must demand that property and support the same missing or invalid
   finding. A viable arm that discharges the requirement, no viable arms, and disagreement on the
   problem all leave the ordinary launch verdict in charge. Use types and pointers, including named
   and nested types, with no message matching. `EffectiveSchema::property_shape` is a flattened
   editor view and its `origins` may name the highest declaration across arms, so use the arm
   declaration as the diagnostic authority and select the first supporting declaration in effective
   declaration order for a single shared finding.
7. **Share one passive analysis.** Add `darkmatter::lifecycle::prompt_completion` with
   `analyze_completion(CompletionInputs<'_>) -> Vec<RequiredPropertyFinding>`,
   `PromptMode::{Compose, Inline}`, and `InvocationKnowledge::{PassiveDocument, Run}`. The input
   borrows the effective schema and working values, parsed effective lifecycle, the authored
   `prompt` text, known pending keys, prior writes or caller input uncertainty, known mutation
   target facts, and recovery availability. The finding has typed `Missing`/`Invalid` and
   `Certain`/`Possible` enums, a stable declaration path and origin, and grade. Use actual inputs
   for live attempts and current known inputs for dry run. In the passive document view, a missing
   launch input a caller can supply and a deferred completion concern both get warning grade. A
   certainly missing deferred property is an error only for an invocation that reaches direct
   completion with no possible repair or successful bypass. An invalid value produced after launch
   is advisory at this seam, even when certain. A supplied invalid value still uses the launch
   validator. This follows the spec's proof table, whose refusal row is absence, and the existing
   provider verdict in `composition/completion.rs::evaluate_completion`.
8. **Summarize effects in execution order.** Per property and viable arm, carry possible `Missing`,
   `Valid`, and `Invalid` outcomes and retain a concrete value only while all joining branches
   agree. Traverse `LifecycleNode` once per analysis, join outcomes at branches, and keep
   continuation, bypass, and recovery exits distinct. Fold static boolean guards and previously
   known branch facts only. Use parsed literal `WithValue`/`Expr` data and `RuntimeSet` destination
   paths, including nested path overlap, then validate resulting values against their effective arm
   using the passive projection. An unresolved value or guard widens the affected facts. Reuse the
   verb, path, and property inventory in `lifecycle/created_files.rs` and the mutation semantics in
   `lifecycle/executor.rs::mirror_frontmatter_mutation` for set, merge, delete, append, prepend,
   increment, and decrement. Model tolerated failures as paths retaining the old value. Use only
   target identities and literal placement facts the caller already has. A destination that cannot
   be proved to name the active file or a disjoint file is a possible write. Carry that uncertainty
   forward for unresolved merge keys and targets. The executor mirrors writes only to the active
   document and uses canonical filesystem identity. The analyzer never calls target resolution or
   canonicalization to obtain extra evidence, evaluates expressions, reads files, runs shell, or
   follows a handoff. When the adapters already have admitted target and write facts, they pass
   those facts in.
9. **Follow route-specific observation and recovery.** Start from the stabilized read after
   `initialize` and input folding. A passive read with a pending initializer write carries that
   uncertainty forward. Fold `start` only where the provider run owns that hook, including changes
   that invalidate an initially valid value. In `LifecycleControlAction`, `Stop` ends the event and
   continues the run. Reachable `Skip`, `Proxy`, an admitted `Break`, or a terminal error can
   prevent this document's completion, so proof cannot force its blocked path ahead of them. `Prep`
   returns to the caller, whose memory receives none of the target's private writes. Carry possible
   disk effects only at a later read that observes them, including a sequence owner reread or
   recovery. Analyze the `failure` stack and any recovery-capable `finalize` it reaches for a path
   to the next observable read or replacement. A permitted `Retry` or `Resume` can reread disk that
   the agent or a failure action changed, a permitted retry overlay can supply a key, and a
   permitted `Proxy` can replace the document. Use the runner's remaining budgets and known route
   restrictions from `coordinator/active.rs::ControlBudget` and harness control dispatch. A spent or
   impossible transition supplies no repair. `success` and `finalize` supply no values for the
   current verdict. A `blocked` write can affect a later retry or handoff.
   `flow-control-reference.md` and `loop_control.rs::prepare_attempt_phase` establish that
   retry/resume re-read and do not repeat `initialize`.
10. **Keep inline completion authoritative.** Downgrade deferred completion findings to warnings for
    inline prompts, or omit them when the authored string `prompt` contains an exact, case-sensitive
    token. Split the authored text on characters other than alphanumeric, `_`, and `-`. Caller
    replacements and rendered previews supply no mention. `provide`, `release-id`, and `group_id` do not
    mention `id`. A missing or non-string authored `prompt` supplies no mention, and structural
    prompt validation still runs. Inject the guaranteed closure stamps `hash` and `last_updated` as
    late producers on successful inline closure, using the shared ownership constants in
    `composition/closure.rs`. The existing `prompt` ownership entry restores the authored value.
    Exempt generated keys with no known producer from early reporting. Keep
    `complete_active_document`'s Inline delta reconciliation and Direct live-state verdict as the
    only completion authority.
11. **Place live checks at owned admission points.** Use
    `wrap/harness_orch/loop_control.rs::prepare_attempt_phase` after stabilization, recovery
    preparation, and publication of the live prompt state, before `start` and provider execution.
    This covers initial seeded and unseeded attempts, adopted handoffs, and retry/resume. Route its
    refusal through `control_dispatch.rs::drive_terminal_recovery` with `LifecycleSignal::Blocked`,
    the classified error, the materialized live context, and no session ID. Convert `NextAttempt`
    and `Proxy` to existing loop transitions. On `Completed`, return the original error. The
    setup-only `emit_blocked_finalize_with_err` does not dispatch control. Follow the recovery
    handling in `classify_attempt_phase` and preserve its successful-provider completion and
    `failure` ordering. Reuse the check from the standard
    and looping sequence prompt runner after guard selection, via
    `WrapperPromptRunner::{validate,run,run_looping_document}` in `wrap/sequence/task_run.rs`,
    judging with JIT's stabilized values. The pre-unit shell-admission barrier is passive and must
    not refuse with stale pre-`initialize` facts. Emit one live finding per property and attempt.
    `commands/compose/prep.rs::prepare_and_run_active_document`,
    `staged_boot::{route_staged_initialize,reread_and_audit}`, and the harness's adopted-target
    preparation already route and stabilize independently launched targets. Check `proxy` and `prep`
    targets through those entry points after adoption or independent launch.
12. **Keep the sequence-wide barrier before the first task.** Attach typed completion findings to
    the checked prompt occurrence in
    `sequence/preflight/check.rs::{CheckedTask,check_sequence_tree}`. Feed facts from
    `SequenceInputInventory`, the existing `PromptCallInputs` and initializer/earlier-write
    projections, task guard, lexical enclosing hooks and placement. Grade the whole graph only after
    the root `initialize` settles and root caller collection completes, in
    `wrap/sequence/mod.rs::execute_sequence_inner` after `phase1c::prepare_root_plan`. A pre-task
    error requires a guaranteed reachable prompt visit and no possible earlier writer, enclosing
    handoff, skip, guard, or recovery that could avert that failure. Treat a pending selector or
    earlier publisher as uncertainty. Analyze parallel siblings from the common pre-group state.
    Changes from one leg do not establish another's state. At a later join, carry the existing group
    publication semantics, including isolation and rollback. Reuse task `mask_body_events` at both
    check sites for root body steps, and keep caller overrides, inherited values, and `isolated`
    rules on existing `CallerInputLayers`. Root preflight refusal routes through root `blocked`. A
    guard-selected task refusal follows that task's existing failure routing through `run_admitted`
    and its enclosing container. `wrap/sequence/mod.rs` already distinguishes prep from started
    failures and `sequence/task/mod.rs` admits guarded tasks before their prompt runner.
13. **Select passive host behavior from registration.** Implement
    `registered_prompt_mode(&Selected)` in Darkmatter's registration selection module and expose it
    from the shared analysis module. Require selected host `claudine` and the matched
    `RegisteredTrigger::bundle_path` `schemas/inline-composition.yaml` or
    `schemas/composition.yaml`. Decline sequence, task, group, group-catalog, and list owners based
    on the selected owner's existing trigger matches and authored sequence classification. Inline
    matches use `Inline`, composition matches use `Compose`. Use
    `RegisteredHostProfile::parse_options` with authored flags and the selected effective schema. On
    a parse error, continue the existing lifecycle diagnostics and carry incomplete proof as
    uncertain. `config/registration/selection.rs::Selected::matched_triggers` and Claudine's
    registration matchers give this signal. Retain the mode derived from `Selected` in
    `overlay/hosts.rs::HostView::select` before it discards the matched indices. Reuse the CLI
    `registered_selection_for` result for the instance being validated. Schema-only ordinary
    Markdown, YAML, another host, ambiguous selection, and unrecognized containers retain their
    current validation path. Explicit `claudine compose` arguments already establish intent, so
    Claudine live and dry-run use their actual route even for a plain Markdown filename.
14. **Expose two Markdown validation views.** Default `md schema validate` for a recognized prompt
    uses a phased passive launch verdict with the existing `PendingPolicy::Defer` behavior, then the
    shared analysis with `PassiveDocument`. Grade a missing eager caller input as a warning with the
    existing `parameters/missing` classification. Keep `output/required-property` for deferred
    completion findings. Missing deferred presence generates no generic finding even when the
    analyzer returns none. Add `--composed` to `args/target.rs::SchemaTarget::Validate`,
    `commands/mod.rs`, and `commands/schema/validate.rs::{ValidateOptions,validate_one}`. For a
    recognized prompt use a stored-value `SchemaPhase::Completion` verdict with normal schema
    default and literal-token rules, no launch placeholder normalization, no caller upgrade to
    warnings, and no deferred-completion analysis. The flag checks stored values without running
    document interpolation, shell, lifecycle, or a provider. Reject `key=value` assignments with
    `--composed` for prompts recognized from stored frontmatter before assignment, using the
    registered `parameters/invalid-value` classification and existing schema CLI error envelope.
    Assignments cannot make an unfinished artifact pass. Retain existing behavior for other inputs,
    including mixed Markdown/YAML file invocations and YAML assignment restrictions. `validate_one`
    currently resolves after applying assignments and uses `validate_summarized` for a
    one-preparation verdict and layer summary. Add a prompt-specific summarized entry point that
    reuses that preparation and positions. Keep `md compose` on its existing API.
15. **Register one finding across surfaces.** Use `output/required-property` and closed required
    detail fields `property`, `problem: enum(missing, invalid)`, and `certainty: enum(certain,
    possible)`. Add the event template at
    `darkmatter/user-events/output/required-property/event.md`, inventory it in
    `user_events/{catalog,embedded_templates,producer_contracts}.rs`, and use the registered
    template to supply all message text with structured severity. `embedded_templates.rs` is
    generated: write it with `just user-event-catalog --write` from `darkmatter/`, then confirm
    with `--check`. Define the serialized detail and
    problem/certainty enums in `user_events/prompt_completion.rs` in Wave 1. Set the template
    headline (its `title`) to `Required Prompt Property`. Use the typed problem and certainty to say whether the
    property is, or may be, missing or invalid at completion. In Wave 4, build the shared conversion
    from `RequiredPropertyFinding` to a `Finding` using the registered code and a finished
    occurrence. For that code, produce facts directly so `user_events::document::attach` does not
    inject its generic boolean `certain` into this closed enum-based detail. Render live warnings
    through the classified report path, true refusals through a typed
    `CompositionError::RequiredProperty` carrying the finding in
    `composition/error/{mod,user_events}.rs`, and register it in the execution lifecycle inventory
    used by `lifecycle_artifact_with_errors`. No changes to `output/invalid-value`. Use schema
    origin and property paths through `document_check/positions.rs`, `schemas::positions`, and DMLS
    AST/source-map ranges. Reuse captured source buffers. For referenced declarations attach a
    related declaration location and keep the owning document or task context. The registered event
    template owns the headline and message for terminal, JSON, and DMLS. Severity is error for a
    live refusal and a proven missing direct case in dry run, warning for all other completion
    findings. Every new construction that gives a diagnostic an authored line
    (`DiagnosticSource::at`, or a `DiagnosticSource`, `EventLocation`, or `WarningLocation` written
    with a `line`) retains its captured site or is listed with its reason in the owning package's
    `tests/l1/located_diagnostic_guard.rs`. A construction added to an item that table already
    lists changes that item's count.
16. **Migrate only values that need launch collection or have a dead requirement.** Apply the spec's
    exact eager list and retain the listed types. `pr.md::initialize` creates and fills `report`
    before its `start` proxies. `open`, `diagnose`, `fix`, and `triage` use existing file reports,
    while `dirty` and `push` use strings. The push stage publishes `branch` before `open`.
    `_pr/_facts.md` reads `base` supplied by the enclosing stage. `clarify.md`'s initialize reads
    the chosen input file, so its `design` file arm needs `eager` beside the already eager `spec`.
    `feature.md` accepts a name for an absent target and already rejects a missing selector in
    `initialize`. Keep its `feat` and `feature` declarations without `eager`. `_docs.md`,
    `commit.md`, `plan.md` and the three `_implement` phase/iteration paths retain the spec's listed
    declarations because their values come from authored literals, expressions, defaults, or future
    output paths. The rescan found that `finalize-spec.md` needs one additional migration. Make
    `unstaged` an optional boolean. Its only references are the schema line and introductory prose.
    The branches use the authored `reviewed`, `untracked`, `staged`, and `dirty` values, and no
    caller supplies `unstaged`. Update that prompt's introductory description to match its branches.
    Record this migration-list addition in the implementation log. `_prompt.md` and writing
    fragments retain their defaults or are included with caller context, and the scan found no
    additional caller-collection migrations under `claudine/prompts/` or `darkmatter/prompts/`.
17. **Use regressions for proof and skip a spike.** The current merge, preparation, control-flow,
    reporting, and prompt sources settle the choices above. The specification calls for bounded
    analysis, with no measurement target or host-specific cost. Prove bounded branch joins
    in-process by counting visited nodes or transfers on nested branches. No timing experiment or
    broad benchmark. This work changes the timing of validation of existing Markdown frontmatter and
    adds a CLI flag. It introduces no file or configuration reader, deserializer, or grammar change,
    so the input robustness matrix is out of scope. The targeted null, missing, wrong-type, and
    scope cases below prove the changed policy.

### Wave 1

- [x] **Project schema layers**
  - Implement Rule 3 in SimplifiedSchema and Darkmatter's effective schema assembly and phase
    projection. Cover raw layers, authored/trigger/baseline precedence, generated eager rules,
    nested definition requirements, and the registered-host/document union product.
  - Add L1 tests through `EffectiveSchema`'s public validation result for baseline-only and
    trigger-only requirements in both phases, higher-layer overrides, eager files, defaults, root
    unions, and a raw-schema control. Keep shipped phase cache identities distinct.

- [x] **Register completion finding**
  - Implement the catalog, typed detail and reusable finding projection from Rule 15. Own
    Darkmatter's event and finding files. Test the embedded template, invalid enum and extra-field
    rejection, and warning-grade projection with the same template used for errors.
  - Reserve Claudine error and lifecycle wiring for Phase 3. The schema-layer task has no event
    catalog dependency.

### Wave 2

- [x] **Normalize launch placeholders**
  - Implement Rule 5 on top of the phased validators from Wave 1. Own the Darkmatter helper and
    composed validation seam. Expose the stored-value entry point for use in the Claudine adapter in
    Wave 3. Keep pending expression policy and eager file normalization intact. Use the prompt
    boundary's explicit validation policy and reset it on transclusion.
  - Add in-process cases for literal and expression-produced null, winning setter/parent/`with` null
    against the same authored placeholder, nullable union alternatives with an unknown
    discriminator, excluded arms with a known discriminator, defaults before normalization, and
    nested null remaining a type failure. Assert the original values and suppliers survive analysis.

### Wave 3

- [x] **Unify Claudine preparation**
  - Implement Rules 1, 2, and 4 and the Claudine adapter from Rule 5. Own the inline registration
    YAML. Run root `just shipped-schemas` before the wave checkpoint so tests use the updated inline
    trigger. Update stored and canonical validation, translators, interactive status, direct/harness
    bootstrap, passive preview, sequence owner and prompt reads, and the JIT preparation caller.
    Preserve parameter token ownership and prompt-mode selection.
  - Verify both modes collect eager input and defer non-eager absence, reject an invalid supplied
    required value, apply defaults, preserve raw validation, and use launch phase for nested
    requirements. Prove inline and referenced container contract parity with container input omitted
    and supplied. Verify a fragment retains its read-time contract.
  - Name the new launch regressions with the `prompt_launch` prefix. Before Phase 2, run `just
    test-slice 'test(/prompt_launch/)'` in Claudine and Darkmatter. Run SimplifiedSchema's `just
    test` for the projection change.

## Phase 2 — Implement passive completion analysis

### Wave 4

- [x] **Analyze completion paths**
  - Implement Rules 6–10 in `darkmatter/lib/src/lifecycle/prompt_completion.rs`. Expose the shared
    passive launch validator there for both report consumers, taking the retained effective schema,
    stored frontmatter, document-authored winner keys, positions and parsed lifecycle and returning
    the generic launch report alongside registered findings. Keep the entry point input-only and use
    parsed nodes, already known write facts, and existing passive value validators. Model writes in
    order, with conservative transfer for unsupported or unresolved operations.
  - Use table-driven L1 tests for guaranteed initial values and literal writers, both arms writing
    valid values, a conditional writer, a late invalid replacement, delete, nested overwrite
    overlap, each mirrored frontmatter operation, an unrelated file, unresolved keys and targets,
    `stop`, pre-completion handoff, recovery with a later reread, spent recovery, and private `prep`
    state. Include generated and stamped properties, exact authored mention, missing prompt text,
    union agreement, and nested branch visit counts. Assert result grade, problem and certainty, and
    inert analysis.

- [x] **Select prompt hosts**
  - Implement Rule 13 in `darkmatter/lib/src/config/registration/selection.rs` for the selected
    registration and expose it through the completion module after integration. Own host selection
    and its tests. Use matched bundle membership with existing owner exclusions.
  - Use the existing `darkmatter/lib/tests/host_fixtures` registration helpers to prove compose,
    inline, sequence/group, ordinary Markdown, other host, and ambiguous selection. No manifest or
    profile format change.
  - Use `prompt_completion` in the new shared analyzer and host-selection test names. Run `just
    test-slice 'test(/prompt_completion/)'` in `darkmatter/` after Wave 4.

## Phase 3 — Integrate Claudine runtime

### Wave 5

- [x] **Route prompt admission**
  - Implement Rules 9–11 and the Claudine side of Rule 15. Add the typed error projection and
    inventory, pass the active attempt's remaining recoveries, and use setup error routing with live
    lifecycle state. Route direct, inline, post-initialize, adopted, repeated loop, retry, and
    resume attempts through the common check. Ensure a handoff or skip before admission runs on its
    existing route.
  - Wire the JIT runner's non-looping materialized path to the same per-attempt decision. After a
    task guard selects it, obtain facts at the existing admission/materialization boundary and reuse
    context through the run. Keep warnings out of success/failure verdicts and avoid a duplicate on
    an already checked attempt.
  - Regenerate the registered lifecycle artifact with root `just shipped-schemas`. Verify the new
    registered error and exact detail members are available to downstream tools. Keep generated
    diffs scoped to the implementation and preserve unrelated worktree edits.

- [x] **Prove sequence readiness**
  - Implement Rule 12 in the library checked graph and the CLI's root plan admission, with analysis
    scoped to read order and `CallerInputLayers`. Reuse the same checked occurrences for live
    preflight and dry run. Own `sequence/preflight`, `wrap/sequence/{mod,phase1c,container}.rs` and
    their tests. The prompt admission task owns `task_run.rs`, JIT, and harness files.
  - Test a later prompt that reads an earlier publication, a guard that skips a missing prompt, a
    deterministic first or later refusal before any task runs, a runtime-selected refusal after
    earlier tasks ran, root-body masked hooks, an enclosing handoff, and parallel sibling
    independence. Assert actual task admission and blocked/failure ownership.

### Wave 6

- [x] **Exercise provider sessions**
  - Extend the consolidated Claudine CLI L1 suite using `tests/common::CliProcessFixture` and the
    built `claudine-fake-goose` fixture. Use `FAKE_DIR` to capture the rendered fallback and launch
    count, and its inline replacement facility for an accepted edit. Supply one eager value
    explicitly in each mode and test unattended absence. Prove the interactive collector for both
    modes by extending `tests/l1/level1_schema_prompt_pty.rs`. Spawn the CLI through its hermetic
    PTY fixture without opening a desktop terminal.
  - Check `start` supplying a required value after the body or inline prompt was composed, a
    conditional writer leaving it unset and routing `output/invalid-value` before `success`, and a
    certain missing direct refusal with typed `blocked` detail and zero provider launches. Cover
    runtime delete and overwrite, unresolved destination, initialize skip, start proxy, an
    independently launched prep target, and `failure` writing a property before admitted retry. Show
    direct completion sees live state and sees a provider disk edit only after reread, while inline
    completion uses accepted edits and stamps. Use harmless file/provider markers and assert event
    order and counts.
  - Name the new runtime and sequence tests with the `required_property` prefix. Run `just
    test-slice 'test(/required_property|level1_pty_.*schema_prompt_collects/)'` in `claudine/` after
    Wave 6.

## Phase 4 — Publish passive diagnostics

### Wave 7

- [x] **Report dry runs**
  - In `claudine/cli/src/commands/document_check/{inputs,mod,preview,tasks,positions}.rs`, consume
    the shared prompt verdict from passive preparation and checked task occurrences. Analyze the
    known invocation once per prompt occurrence using its actual mode, supplied values, `with_late`,
    prior writes, pending initializer reads, and guard evidence. Keep checks running after a
    finding, including shell/selector demands and any unrelated task. Preserve dry-run report
    ordering, source trails, and 0/1/2 behavior.
  - Prove a certain refusal, an advisory, a clean early-writer case, a caller-supplied value, and an
    inline exact mention. Assert registered message, typed detail and source position in the human
    and JSON report, one completion finding at most, and no generic missing-input duplicate or
    launched effect.

- [x] **Validate stored prompts**
  - Implement Rule 14 in `md`, add the registered completion finding to the existing
    `FileOutcome`/rendered and structured result, and keep default-validation warnings from changing
    successful exit status. Implement the summarized entry point over the shared passive validator
    from Phase 2. Keep authored declaration locations in passive reports and preserve passive
    pending/assigned-value provenance. Own Darkmatter CLI argument, command, and test files.
  - Add representative L1 process cases for run-view warning and success exit, a valid supplied
    assignment without a duplicate finding, `--composed` missing/invalid failure and valid artifact
    success, assignment usage error in a recognized prompt, ordinary Markdown and YAML controls, and
    another registered host. Reuse the installed-host fixture and check CLI help via the argument
    model.

- [x] **Project editor diagnostics**
  - In `darkmatter/dmls/src/diagnostics/frontmatter.rs`, branch on the registered prompt mode from
    `overlay/hosts.rs::HostView`. Reuse the existing schema bundle and
    `event_views.rs::LifecycleHost::parse_lifecycle`. Use the shared passive verdict in the Markdown
    frontmatter pass and keep normal typed expression diagnostics. Publish positioned findings
    through `diagnostics/document_events.rs` with registered code and typed detail. Build no
    diagnostics against stale source ranges. Retain other hosts, regular Markdown, containers, and
    YAML behavior.
  - Extend `tests/l1/claudine_schema_discovery.rs` and `registered_error_codes.rs` with
    selected-host, quiet satisfied, advisory absent, inline token, and no-duplicate cases. Prove
    `output/required-property` completion and that `err.detail.property`, `problem`, and `certainty`
    are suggested and validated under its guard. Assert unrecognized detail and source ranges,
    including related linked declarations.
  - Name new report regressions with the `required_property` prefix and run `just test-slice
    'test(/required_property/)'` in `darkmatter/` and `claudine/` after Wave 7.

## Phase 5 — Migrate prompts and guidance

### Wave 8

- [x] **Migrate shipped prompts**
  - Apply Rule 16. Add `eager` to `requirements` in both `_add` documents, `uncommitted`, `base`,
    and `report` in `_pr/dirty.md`, `base`, `branch`, and `report` in `_pr/open.md`, and `base` and
    `report` in `_pr/{push,diagnose,fix,triage}.md`. Add it to both `_reviews/human-rulings.md`
    inputs, `_implement/implement-suggestions.md`'s `spec`, and only the `design` arm in
    `clarify.md`. Make `finalize-spec.md`'s dead input optional and reconcile its introductory
    prose.
  - Preserve `_pr/_facts.md`, `_docs.md`, `commit.md`, `plan.md`, `feature.md`, and the
    phase/iteration declarations identified in Rule 16. Check report existence at each file-typed
    stage and confirm the include sees stage `base`. Run the opt-in PR rehearsal in
    `claudine/cli/tests/prompts/pr_flow_rehearsal.rs` with `just test-prompts pr_flow_rehearsal::`
    in `claudine/`.
  - Add a frozen `_pr/dirty.md` derivative under `claudine/cli/tests/fixtures/frozen_prompts/` with
    equivalent schema, guard ordering, and handoff, substituting a harmless staging recorder for
    `git add .` and a local fake commit target. Prove `commit` records staging then hands off once,
    `abort` follows the abort branch with zero staging and launches, and an unattended invocation
    lacking an answer returns the missing `uncommitted` error with zero attempted actions or
    provider launches. Keep live prompt reads in the opt-in suite.

- [x] **Document input timing**
  - Update `claudine/README.md`, `claudine/docs/topics/composition.md` (Interactive Mode, Completion
    Verdict, Dry Run), `claudine/docs/topics/flow-control/sequences.md`,
    `claudine/docs/cli/sequence.md`, and `.claude/skills/claudine/SKILL.md`. Add start fallback,
    nullable launch placeholder, sequence container versus body step, and initialization/recovery
    examples. Show `blocked` handling `err.code == 'output/required-property'` and
    `err.detail.property`, and `failure` handling `output/invalid-value`. Show the exact-token
    inline warning behavior and dry-run grades.
  - Update `darkmatter/docs/cli/data-contracts.md`,
    `darkmatter/docs/topics/schemas/{schema-validation,dmls-schema-support}.md`,
    `darkmatter/docs/topics/dmls.md`, the error catalog reference, and the relevant Darkmatter and
    SimplifiedSchema repo skill sections. Explain host recognition, advisory no-invocation
    validation, and `md schema validate --composed` on a finished artifact. Update
    `claudine/docs/use-skills/use-claudine/{composition,sequences,cli}.md`,
    `darkmatter/docs/use-skills/use-darkmatter/cli.md` and
    `darkmatter/docs/use-skills/use-dmls/schemas.md`, using canonical doc transclusion where it
    avoids duplication. Keep unrelated docs intact and read the edited code's doc comments for
    timing drift.

## Phase 6 — Verify integration

### Wave 9

- [x] **Run integrated checks**
  - After merging the waves, run `just test --no-fail-fast` and `just lint` in `simplified-schema/`,
    `darkmatter/`, and `claudine/`, one area at a time. Use `just test-slice` with anchored filters
    while correcting failures, then rerun the affected area gate. Existing tests that expect direct
    collection of a non-eager required field must declare `eager` when their subject is launch
    collection, or assert the deferred verdict when their subject is property timing.
  - Confirm shipped schema and lifecycle artifact freshness with the existing shipment tests. Remove
    unrelated generated changes from regeneration while preserving worktree edits that predate this
    implementation. Confirm output templates match their event inventory and DMLS
    completion/validation behavior. Keep fixtures local and L1, with compiled fakes, non-interactive
    process configuration, no real provider, and no focus changes. Report tested environments and
    command results in `implementation-log.md`.

### Wave 10

- [x] **Publish verified guidance**
  - Publish Claudine caller guidance with `just publish-skills` in `claudine/`. Publish the changed
    Darkmatter and DMLS caller guidance with the same recipe in `darkmatter/`. Inspect the generated
    skill text for preserved literal examples and traceable links.
  - Review the final diff against the Definition of Done, verify `git diff --check`, and record the
    `finalize-spec.md` migration addition and any other implementation departures in
    `implementation-log.md`. Leave the implementation ready for review in this worktree.