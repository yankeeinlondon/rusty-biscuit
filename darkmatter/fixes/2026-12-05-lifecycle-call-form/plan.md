---
kind: plan
total-phases: 5
created: 2026-12-06
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: 'true'
source_files_during_phase_1:
    - darkmatter/lib/src/lifecycle/actions.rs
    - darkmatter/lib/src/lifecycle/actions/tests.rs
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/tests.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/lifecycle/tests/action_shape_control.rs
    - claudine/lib/src/composition/lifecycle/tests/grammar.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - darkmatter
    - claudine
    - claudine-cli
    - darkmatter-lsp
    - darkmatter-cli
source_files_during_phase_2:
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/lifecycle/binding_checks.rs
    - claudine/lib/src/composition/lifecycle/bindings/rename.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_checks.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_containers.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
    - claudine/lib/src/composition/lifecycle/tests/mod.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/container_calls.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_sites.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/registration/lifecycle-events.yaml
    - claudine/registration/sequence.yaml
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/recursive_schema_editor.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/source_map.rs
    - darkmatter/lib/src/lifecycle/tests.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form_checks.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/schemas/bound_operands.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/registration_baseline/verdicts.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/lifecycle_call_form_schema.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/type_scope_ownership_guard.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/lifecycle/invalid-value/call-shape/event.md
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/invalid-value/set-destination/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume-setting/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell-call/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
docs_updated_during_phase_2:
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/schemas/definition.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_3:
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/created_files.rs
    - darkmatter/lib/tests/l1/lifecycle_created_files.rs
    - darkmatter/lib/src/lifecycle/preflight.rs
    - darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
    - darkmatter/lib/src/lifecycle/preflight/candidates.rs
    - darkmatter/lib/src/lifecycle/preflight/tests.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - claudine/lib/src/composition/lifecycle/prewarm/collect.rs
    - claudine/lib/src/composition/lifecycle/prewarm/collect/tests.rs
    - claudine/lib/src/composition/error/lifecycle_preflight.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/composition/preflight/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/prepare/tests/lifecycle_call_form_shell.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_shell.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/task/tests/lifecycle_call_form_stamps.rs
    - claudine/cli/src/commands/document_check/initialized.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/l1/dry_run_initialized_files.rs
    - claudine/cli/tests/l1/initialize_state_matrix.rs
    - claudine/cli/tests/l1/lifecycle_shell_templates.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/action_calls.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/action_call.rs
    - darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs
    - darkmatter/dmls/src/providers/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/user_event_migration.rs
    - claudine/cli/src/commands/context/effects.rs
    - claudine/cli/src/commands/context/format.rs
    - claudine/cli/src/commands/context/tests.rs
    - claudine/cli/src/commands/context/tests/lifecycle_call_form.rs
    - claudine/cli/tests/l1/context_command.rs
docs_updated_during_phase_4:
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/state-management/side-effects.md
    - darkmatter/README.md
    - darkmatter/dmls/docs/autocomplete.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/hover.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/index.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/lifecycle.md
    - .claude/skills/darkmatter/user-events.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source_files_during_phase_5:
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
docs_updated_during_phase_5:
    - claudine/docs/topics/flow-control/lifecycle.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/claudine/SKILL.md
source-code:
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/context/effects.rs
    - claudine/cli/src/commands/context/format.rs
    - claudine/cli/src/commands/context/tests.rs
    - claudine/cli/src/commands/context/tests/lifecycle_call_form.rs
    - claudine/cli/src/commands/document_check/initialized.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/l1/context_command.rs
    - claudine/cli/tests/l1/dry_run_initialized_files.rs
    - claudine/cli/tests/l1/initialize_state_matrix.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
    - claudine/cli/tests/l1/lifecycle_shell_templates.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/error/lifecycle_preflight.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/lifecycle/binding_checks.rs
    - claudine/lib/src/composition/lifecycle/bindings/rename.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prewarm/collect.rs
    - claudine/lib/src/composition/lifecycle/prewarm/collect/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/action_shape_control.rs
    - claudine/lib/src/composition/lifecycle/tests/grammar.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_checks.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_containers.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
    - claudine/lib/src/composition/lifecycle/tests/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/composition/preflight/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/prepare/tests/lifecycle_call_form_shell.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/container_calls.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_shell.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_sites.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/task/tests/lifecycle_call_form_stamps.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/registration/lifecycle-events.yaml
    - claudine/registration/sequence.yaml
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/action_calls.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/action_call.rs
    - darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs
    - darkmatter/dmls/src/providers/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/recursive_schema_editor.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/user_event_migration.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/actions.rs
    - darkmatter/lib/src/lifecycle/actions/tests.rs
    - darkmatter/lib/src/lifecycle/created_files.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/preflight.rs
    - darkmatter/lib/src/lifecycle/preflight/candidates.rs
    - darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
    - darkmatter/lib/src/lifecycle/preflight/tests.rs
    - darkmatter/lib/src/lifecycle/source_map.rs
    - darkmatter/lib/src/lifecycle/tests.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form_checks.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/schemas/bound_operands.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/registration_baseline/verdicts.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/lifecycle_call_form_schema.rs
    - darkmatter/lib/tests/l1/lifecycle_created_files.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/type_scope_ownership_guard.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/lifecycle/invalid-value/call-shape/event.md
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/invalid-value/set-destination/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume-setting/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell-call/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
documentation:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/lifecycle.md
    - .claude/skills/darkmatter/user-events.md
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/state-management/side-effects.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/README.md
    - darkmatter/dmls/docs/autocomplete.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/hover.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/index.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
completed-phase: 5
implemented: true
---

# Accept the call form for lifecycle actions

## Summary and Definition of Done

Implement [the lifecycle call form](./spec.md) in the shared Darkmatter lifecycle engine and expose it through `md`, Claudine, and DMLS. An author can use `set_frontmatter(spec, 'open-rulings', [])` wherever a lifecycle stack root or list item admits a call. The existing mapping forms remain available for named operands and flags. Calls preserve typed values, current state, the writing document's file context, each host's action policies, and the existing error routes.

- The motivating initializer writes an actual empty array to a temporary document. Tests show mapping parity for an overloaded effect, nested and variadic expression functions, communication, a returning directive, and state writes. Inline and referenced sequence and group fixtures exercise the same rules, including child-state isolation.
- `set` shares the existing state commit and snapshot semantics. `shell` runs the exact bytes retained from approval, including across a Claudine sequence preflight and later preparation. Passive checks discover initializer writes, validate both branches, and launch no effects.
- Both hosts and DMLS expose the same classified facts and authored locations. DMLS offers outer verbs and inner expression completion on incomplete calls. The registered schemas, capability examples, event templates and gallery, guides, and skills describe the same behavior. Focused L1 tests, the passive shipped-artifact corpus, and the affected package gates pass.

### Refreshed on 2026-12-08 against the finished event-templates fix

`2026-12-05-event-templates-own-their-messages`, which this fix depends on,
finished after this plan was written and its spec is `implemented: true`.
A check of the files, symbols, template fields, recipes, and "today"
statements this plan cites found nothing stale; the dependency rule is
unchanged.

| Change in the tree | Effect on this plan |
| --- | --- |
| A source guard, `located_diagnostic_guard` (engine in `darkmatter/cli/tests/common/located_diagnostic_guard.rs`, one table per package in Darkmatter, DMLS, and Claudine), fails when production code gives a diagnostic an authored line without retaining its captured site or being listed as a named exception. | The source and delivery rule points the located call-failure payload at the guard. |

## Phase 1 — Model and parse lifecycle calls

### Necessary Rules

- **Dependency and scope.** Build on the classified producer contract from `2026-12-05-event-templates-own-their-messages`. The current worktree already has the fact-based `lifecycle/invalid-value` template and `lifecycle_facts` producers. Preserve that work and extend it in Phase 2. The four author rulings in the spec settle placement, positional binding, `set`, and `shell`. No remaining product ruling or runtime measurement is needed. This changes a grammar inside already decoded YAML values. The input robustness matrix for file loaders does not apply to the expression grammar. The schema task tests the changed stack-field shapes through public validation and preparation.
- **Parser ownership and precedence.** Add `parse_call` to `StackParser` in `darkmatter/lib/src/lifecycle/parse.rs`. In `parse_stack`, send every string to it. In `parse_item`, keep `parse_bare_verb` for empty text and one bare identifier using the expression lexer's identifier token rules, and send other strings to `parse_call`. Use `parse_spanned` over the original decoded scalar, including its whitespace. Its EOF check distinguishes trailing invalid text (`expression/malformed`) from a complete non-call expression (`lifecycle/invalid-value/call-shape`). Require an unwrapped outer call. Operators, property access, and `(info('x'))` are non-call shapes. A top-level callback argument is outside the value-operand form and receives `call-shape` at that argument. Nested callback functions remain ordinary expressions. `signatures.rs::is_known_expression_function_verb` already excludes callback-only registrations as lifecycle verbs.
- **Placement and host policy.** Calls use their scalar path, such as `initialize` or `composed[0].then[1]`, as the action path. `parse_loop_concerns` already delegates `loop.gate` to `parse_stack`. `parse_body` continues to admit only nonempty lists and dictionaries. Keep `parse_list::ends_event`, `check_placement`, `check_effect`, `runs_a_shell`, and the host restrictions used for mappings. After recognizing the outer name and shape, apply `UnknownVerbPolicy` before binding or inspecting operands. Claudine rejects unknown names. `md` retains `IgnoredAction` and warns only upon reaching it. Canonical verb spelling stays exact as in `is_known_lifecycle_verb`. The sequence `side_effect:` entry still goes through `parse_single_action_with`, which expects a one-verb mapping. Loop iteration `action` and `actions` keep their existing meanings.
- **Representation.** Add `LifecycleCall` in `actions.rs`, held as `LifecycleAction.call: Option<Box<LifecycleCall>>`, carrying the verb, decoded scalar, outer/name spans, and ordered `SpannedExpr` operands. Use the existing `LifecycleActionKind` variants and their erased `Expr` operands. A mapping or bare verb has no `call`. `StackExecutor` selects direct expression evaluation explicitly for call operands and the current interpolation evaluator for mapped operands. `evaluate_operand` currently interpolates `Expr::StringLiteral`, so erasing the origin or serializing through YAML would rescan literal data. Keep `LifecycleSourceMap` indexed by authored scalar and use ranges within that scalar for call operands.
- **Signature authority.** Share the parser-owned positional contract in `action_shape.rs` between the mapping builder, call checker, and editor. Use `signatures.rs` and the effect/function registrations for catalog verbs, including optional and variadic positions and each overload's own types. Expose a registration-taking entry to the existing `expression/call_check.rs::classify_call` machinery so lifecycle effects and built-in positions can use the same passive binder as expression functions. Build parser-owned registrations from positional metadata. Use the existing conversions for catalog parameters, communication and text-coercing control operands. Preserve `break`'s text requirement, `retry`'s nonnegative whole number, `prep`'s nonblank string, `edit`'s nonblank scalar file operand, and `shell`'s actual string requirement. These follow `break_reason`, `prep_target`, `edit_file`, `dispatch_edit`, and `eval_opt_u32`. Use the same checks for a statically proven type and a value known only at execution. Evaluate nested calls through the regular expression registry, including its lazy evaluation semantics. Keep lifecycle effects out of that registry.
- **Mapping options and errors.** Derive `mapping_options` from the positional metadata's corresponding long-form keys. The verb-specific mapping-only keys are `proxy` and `prep` `with`, `retry` `backoff`, `delay`, and `with`, `resume` `max_attempts`, `defer` `reason`, `break` `code`, `shell` `on_error`, and `edit` `create_new` and `gui`. `parse_lifecycle_control_long`, `build_action_from_params`, and `parse_bundle` own these names. Omit the field for other verbs. Catalog parameter names already have positions and `no_error` is an action wrapper flag, so neither enters `mapping_options`. Use the binder's supplied count and candidate signatures for missing and surplus operands. An arity gap between overloads reports `too-many` against the nearest shorter candidate, with the full signature list. For a type rejection with several candidates, use an operand caret only when the rejecting candidates identify the same index. Otherwise anchor the call. An empty argument list has no argument span. Use the closing-parenthesis insertion point for missing arguments and fall back to the verb. Keep other binding and dispatch error codes from the mapping paths.
- **Literal destination and writes.** Build `RuntimeSet::from_call(destination, value)` using the same destination validator as `RuntimeSet::new_with_order`. Require the first AST operand to be an authored string literal. `set((key), value)` and concatenated destinations fail before execution. Keep the existing empty and dynamic-key rejections for a literal destination and the existing protected-key and schema checks at commit. Store the second operand as a typed expression in the existing single-entry `RuntimeSet` and run `StackExecutor::dispatch_runtime_set` against its normal pre-write snapshot. `action_writes` then invalidates the same guards. Call-produced shell-looking or interpolation-looking strings stay data, including inside arrays and objects.
- **Source and delivery.** Use one located call-failure payload in Darkmatter and carry it intact through Claudine's lifecycle authoring conversion, preflight errors, schema/editor reporting, and error events. It carries the typed failure, active event name, source file, lifecycle property, and decoded span. Use `locate_frontmatter_span` and its `decode_scalar_node` projection for Markdown. Reuse the same projection over the standalone YAML position map and attach it to `CapturedSite::frontmatter_property` or `CapturedSite::data_property`. The sequence and group loader currently extracts synthetic `event_root` objects, so pass the original base path and source capture into those parses. Require the decoded value to match the parsed value before trusting the range. For an alias or an unproven projection, retain the authored use-site/property anchor. Preserve zero-width insertion points. The existing decoder handles quoting, escaped bytes, block indentation and folding, and CRLF. DMLS already uses `ScalarProjection`; have it share the same projection rule and perform LSP position conversion at the edge. No additional lexer or YAML parser is needed. Each place that gives one of these diagnostics an authored line (a `DiagnosticSource`, `EventLocation`, or `WarningLocation` with a line) must retain that captured site and be counted in its package's `located_diagnostic_guard.rs` table, or that test fails.
- **Schema boundaries.** In `darkmatter/schemas/partials/md-lifecycle.yaml`, add a noncoercing string scalar to `md-stack` and `md-initialize-stack`, and keep the existing broad string arm in list items. In `claudine/registration/lifecycle-events.yaml`, split normal, initialize, and cancelled roots from their branch bodies, keeping existing object and list arms and bare-verb suggestions. Give each root and its item type a noncoercing string arm. The string arm deliberately admits malformed text for the shared lifecycle parser to diagnose. Run that parser's scalar admission and applicable passive checks in `markdown/schemas/bound_operands.rs` on those stack slots, using the lifecycle owner/profile and authored path, so a structural string match never stands for semantic success. `shared.yaml` and both `sequence.yaml` stack consumers already reuse the named roots. Keep `sequence.yaml`'s `side_effect` and the generated per-verb mapping definitions intact. Regenerate via root `just shipped-schemas`. `schema_projection.rs::GeneratedRegion` only emits the existing mapping shapes, so `regen-lifecycle-schema` is unnecessary.
- **Passive analysis.** Extend `validate.rs::walk_stack_scoped` and `lifecycle_call_checks_with_event_types` to check the outer verb by lifecycle signature and each operand by ordinary expression rules. This is the same guarded walk that checks mapping surfaces and invalidates facts through `actions.rs::action_writes`. Check both branches and defer unknown runtime values. Reuse nested-span validation on the retained argument AST and reject authored `{{ … }}` inside expression literals. Do not interpret spans or shell syntax introduced by evaluated data. Feed these surfaces to Claudine's removed-read and event-binding checks in `lifecycle/binding_checks.rs` and Darkmatter's precheck, using the event's binding view.
- **File-write inference.** Keep `created_files.rs::created_files` as the source of passive file-write evidence. Keep a call target's parsed expression in `CreatedFile` for computed targets. Resolve literal paths through the current target resolver and computed paths through the equivalent whole-value passive scope in `claudine/lib/src/composition/initializer_writes.rs` and the `document_check` and sequence checks. Preserve conditional status and property inference, including literal object keys for `merge_frontmatter`. Defer a value the passive scope cannot establish. Replace recursive raw `set` scans in sequence `runtime_written_keys` and `providers::collect_written_keys` with destination collection from parsed lifecycle actions at typed stack sites. Keep `note_target_writes`'s separate one-verb task contract and use its parsed mapping to collect destinations. These are the consumers that otherwise miss the new scalar form.
- **Shell command representation.** Keep `ShellAction`, with parsed call provenance and a dedicated byte-only resolved-command state. Resolve the one operand exactly once with the existing approval lookup and expression services, then collect and judge those bytes through the existing command discovery and permission checks. Use `ShellAction::call_bytes: Option<ResolvedShellCall>` with immutable execution bytes, exact approval keys, and a clone-shared settlement bit initially false, following `LifecycleShellTemplate`'s sharing pattern. `settle_lifecycle_shell_modes` records exact membership and the shared executor checks settlement before dispatch. `MdShellRunner` also checks membership, while Claudine's `DocumentShellRunner::run` delegates directly to the system runner. A call never produces a `LifecycleShellTemplate`. A string from the calculation is the command to audit, with no interpolation or shape parsing. Keep the host's normalization, blacklist, exclusions, initialization ban, and shell permission barrier. An unstamped or unapproved call cannot reach the runner. `LifecycleShellSites::stamp`, `collect_lifecycle_shell_audit`, and `StackExecutor::run_shell_action` already define those boundaries for mappings.
- **Shell approval scope and retention.** Evaluate each authored call in both branches using `ShellAuditBindings` and its document or container's byte-approval scope. Use AST static reads, the existing unavailable-root diagnostics, and `DeferredShellRoots::late_roots_of_expr`, including derived and explicit deferred inputs. A guard can refine a type but cannot supply a missing approval-time value. A deferred, unavailable, or absent approval-time read produces `lifecycle/not-allowed/shell-call` with the existing classified unavailable-read cause. Explicit `null` in available state follows normal expression and result-type rules. Other expression failures keep their codes. For `md` and directly prepared Claudine stacks, keep the stamp on the prepared action. For sequence containers keep it on their prepared `LifecycleConfig`. For Claudine prompt documents that reparse at the task boundary, carry the approved stamp forward per `PromptReference` through the graph and task-specific prepare options. Use `PreflightTask::prewarm_prompt_call` as the index into the reference-specific stamps, and carry a reference index for each approved prompt or compose task that currently records a reference without retaining its index. Within that reference, key each call by source path, lifecycle property, and decoded authored scalar. `resolve_graph_shell_approvals` creates a temporary config for each reference and `prepare.rs` builds a fresh one, so a global set of approved strings cannot recover the original per-reference command. A new or changed call after approval goes through the existing closed-graph refusal with its authored site. Never refresh an existing stamp from runtime state or use another reference's stamp. Include loop gate and delayed sequence cases in this handoff.

- [x] **Capture Call Shape**
  - Add the retained call payload and call parser. Derive name and closing-parenthesis positions with `lex_spanned`. Require the root to begin with an identifier and opening parenthesis whose matching close is the final non-EOF token. `Parser::parse_logical_and` synthesizes a call node for `&&`, so the AST variant alone is insufficient. Cover infix `&&`, a suffixed call, nested parentheses, and a call with trailing whitespace. Reuse Simplified Schema as-is. Keep nested calls inside operands and share the outer parser with preflight and DMLS. Introduce `LifecycleError::Call` with a boxed `LifecycleCallFailure` in this phase so the parser can return typed findings before Phase 2 wires delivery.
  - Update every `LifecycleAction` constructor to carry the form explicitly. Apply existing ignored-action, placement, directive-order, and effect checks. Remove `is_set_call`, `rewrite_to_positional`, and the string-splitting helpers. Replace their test coverage with placement and grammatical controls. Keep bare `set` and `set: [key, value]` on their current diagnostic paths.

- [x] **Share Action Signatures**
  - Add the shared positional metadata, bind and build call actions through the existing kinds, and add `RuntimeSet::from_call`. Separate parser count/destination checks from declaration-based checking and runtime binding. Preserve typed failure facts for Phase 2.
  - Add parser cases to `darkmatter/lib/src/lifecycle/tests` and Claudine's `composition/lifecycle/tests/action_shape_control.rs`. Check roots, list items, nested branches, flags, ignored and strict profiles, zero-argument controls, a returning `prep`, directive order, and the unchanged one-verb `side_effect` boundary.

## Phase 2 — Validate authored calls and publish their contracts

- [x] **Check Scoped Operands**
  - Extend `darkmatter/lib/src/lifecycle/{source_map,validate}.rs` to retain each call scalar once and attach its outer binding check and nested operand findings to that site. Avoid indexing whole calls as interpolated mapping text. Feed both branches to the shared checker under the host event declarations and guard facts. Use `CallCheck` and `CallBindingError` for proven type, arity, and ambiguity failures and preserve ordinary expression diagnostics for nested calls and member access.
  - Wire Darkmatter's `reject_incompatible_calls`, the `md` lifecycle precheck, and Claudine's `prepare.rs` and `lifecycle/binding_checks.rs` to consume these surfaces, including removed-name checks. In `sequence/preflight/mod.rs`, run the same checker on the typed container events with the effective schema and registry scopes. Keep authoring errors before effects can run and dispatch/evaluation errors on the established lifecycle routes. Test nullable operands guarded in each branch, guard invalidation after a `set` call, invalid expressions in unreachable branches, and deferred execution-dependent values.

### Wave 1

- [x] **Register Typed Events**
  - Own `darkmatter/user-events/`, Darkmatter `lifecycle/error.rs` and `user_events/execution.rs`, and Claudine `composition/error/` and `composition/report_diagnostics/failure.rs`. Replace `LifecycleShortFormRemoved` with the located payload. Remove `short_form_removed` from the `lifecycle/removed` template and producers, retaining unrelated removed grammar. That template's `authored` and `suggestion` detail declarations are read only by the `short_form_removed` blocks, and the catalog check refuses a declaration no template reads, so remove those two declarations with the blocks; give every fact a new template declares a read in its body or a `detail-usage` entry. Run `just user-event-catalog --write` and then `--check` from `darkmatter/` after the template changes. Replace the obsolete renderer fixtures and tests in both hosts.
  - Register `lifecycle/invalid-value/call-shape` and `lifecycle/invalid-value/set-destination`, with the parent reasons `call_shape` and `set_destination`. The destination event carries `property`, `event`, `action`, and `certain`. Register `lifecycle/not-allowed/shell-call` as an optional child, add `late_bound_shell_call` to its raisable parent, and carry `property`, `event`, `action`, `certain`, and `name`, plus one unavailable-read cause with no cause of its own. Reuse the existing argument contracts and add optional `event: string` to the malformed and four argument contracts and optional `mapping_options: string[]` to `expression/arguments/too-many`. Use `reason: parse` and `via: frontmatter` for malformed calls, `reason: arity` for missing and surplus operands, and the binding classifier's existing type and ambiguity reasons. Register the codes in `schemas/partials/classification.yaml`, `user_events/catalog.rs`, and `producer_contracts.rs`. Update existing siblings of `lifecycle/not-allowed/shell-call` to retain the expanded parent reason enum. Templates own the explanations and mapping advice. Use `template_value(err.location)`, the `::code` excerpt, and the conditional `mapping_options` block specified in the spec.
  - Generate the event inventory and gallery with `just -f darkmatter/justfile user-event-catalog --write`. Verify registered children retain the parent detail shape and delivery, normal expression calls omit `mapping_options`, and `host_profile.rs::builtin_error_codes` exports the codes and fields for both hosts.

- [x] **Admit Stack Scalars**
  - Own `md-lifecycle.yaml`, `claudine/registration/lifecycle-events.yaml`, and `markdown/schemas/bound_operands.rs`. Add the scalar arms to `md-stack` and `md-initialize-stack`, retaining the existing `md` item string type and keeping nested body types list-or-mapping. Split Claudine `stack`, `initialize-stack`, and `cancelled-stack` from their new `branch-stack`, `initialize-branch-stack`, and `cancelled-branch-stack` body types. Keep each body's existing list and mapping alternatives and include `call-action: string` in each root and item. Retain `loop.gate` as a root and leave the sequence and group imports pointing at those roots. Show that an action written beside `when:` still requires a mapping and the removed `action:` wrapper stays rejected. Update stale root/item schema comments and the `sequence.yaml` field descriptions where those roots are imported.
  - Use the shared call checks for schema diagnostics on lifecycle scalar slots in Markdown and registered whole-YAML documents. Extend the existing binding/scope traversal for nested sequence and group root paths, including authored list indexes. Deduplicate schema and lifecycle findings for the same rejected scalar. Preserve the existing mapping checks, control alternatives, and `md` ignored actions. Add actual-source fixtures through Darkmatter schema validation and Claudine profile preparation for an event root, a loop gate, an inline and a referenced container, branch items, a whole branch scalar, and a separate `side_effect` call refusal. Mutate control fixtures once per shared stack validator to exercise bad whole-field types, mixed and all-invalid lists, empty string, and omission, explicit null, and empty containers. A bad shape produces a located error and runs and publishes nothing. Omitted and null ordinary events mean no actions. `cancelled: []` opts in and `cancelled: null` fails. `gate: []` is an explicit empty gate, while null and `{}` fail. An explicit branch needs a nonempty list or dictionary. Keep loader duplicate-key and invalid-document checks in their existing suites.

### Integration checkpoint

- [x] **Refresh Shipped Contracts**
  - After Wave 1, run root `just shipped-schemas`. Inspect the changes to Darkmatter and Claudine shipped schemas and `claudine/lib/generated/globals.lifecycle.json`. Verify the exported error detail fields and root/branch distinction with the embedded profile and the passive schema corpus. Keep existing per-verb mapping generation untouched. Run `cargo run --color=never -p darkmatter --example lifecycle_schema_generator` and compare the emitted marked regions to `darkmatter/schemas/partials/lifecycle.yaml`. The default generator mode is read-only.

## Phase 3 — Execute calls and preserve approval state

### Wave 2

- [x] **Run Typed Operands**
  - Own `darkmatter/lib/src/lifecycle/executor.rs`. Select direct evaluation for calls at `execute_action_inner`, including `dispatch_side_effect`, `invoke_expression_function`, communication, `dispatch_edit`, `resolve_control`, `run_prep`, and `dispatch_runtime_set`. Evaluate an operand at most once on its normal eager or lazy path. Forward each bound result to the existing dispatch, file resolution, mutation, editor, and commit operation. Pass `proxy` and `prep` through the normal child launch and state propagation.
  - At the action boundary, keep typed binding and expression failures as evaluation errors. Preserve dispatch errors and current handler routing, including `err.code` and typed `err.detail` for failures that reach an error event. Test identical results for calls and mappings with separate source-location assertions. Include a fixed effect, both `ensure_file` overloads, `info(and(true, true, true))`, typing of object/array results, `edit` via its stub service, returning `prep`, and literal text that resembles interpolation or command-reading syntax. Use the existing fake effects and shell runner. Skip call operands in Claudine `lifecycle/prewarm` so speech prewarm cannot resolve their expressions before the event. Phase 3's shell task edits the executor after this wave.

- [x] **Account Passive Writes**
  - Own `darkmatter/lib/src/lifecycle/created_files.rs`, `claudine/lib/src/composition/initializer_writes.rs`, `claudine/cli/src/commands/document_check/`, and the write-accounting symbols in Claudine's `sequence/preflight/{check,providers,mod}.rs`. Use the parsed call operand for passive path evaluation, the existing target resolver for literals, and the existing read deferral for unresolved targets. Keep mutation-boundary enforcement and the current conservative handling of computed keys and object spreads. Test `ensure_file('./generated.md')` in `initialize` before a dependent read and verify dry run makes no file.
  - Collect `RuntimeSet` destinations from the actual document, sequence, and group stacks for provider prediction, including already prepared group and sequence configs. Read raw mappings only through the existing typed one-verb task boundary. Test a literal `set('agent', …)` invalidating passive provider prediction and an unrelated data property named `set` providing no write evidence.

### Shell approval checkpoint

- [x] **Freeze Shell Commands**
  - After Wave 2, extend `darkmatter/lib/src/lifecycle/preflight/{shell_walk,candidates}.rs`, `validate.rs::collect_lifecycle_shell_commands_for`, and `StackExecutor::run_shell_action`. Check approval-time availability on the retained operand tree without running guards or other actions. Resolve one string and stamp it before discovery. Collect only stamped bytes, with the scalar property and source evidence. Carry calls in `LifecycleShellAudit::exact_calls` and expose them as exact command entries through `lifecycle/md_host.rs` to `markdown/compose/preflight/lifecycle.rs` and `darkmatter/cli/src/commands/compose/lifecycle.rs`. Preserve exact-call provenance in Claudine through `Loader::record_resolved_bytes`, graph discovery, and `approve_commands`. Require exact membership for these sites under closed approvals and remove their keys from `shape_only` in open approval. `approve_commands` currently lets a shape candidate account for the same resolved command, so test a mapping and call that resolve to identical text. Preserve the shell runner's existing denial and exit reporting.
  - In Claudine, extend `composition/preflight.rs::{resolve_document_shell_approvals,resolve_graph_shell_approvals,resolve_lifecycle_shell_approvals}`, `prepare.rs`, and `sequence/preflight/containers.rs::prepare_container_events`. Use the shared call resolver for normal and container event stacks, including gates. Extend `ShellAuditBindings` with AST-based approval diagnostics under the same host views. Preserve the existing template path for mappings, including its task and loop checks. The obsolete `setup`/`teardown` task grammar stays removed. Keep their internal stack helpers on the same rules wherever used by the library.
  - Carry the sequence-prompt stamp from `PreflightGraph::prompt_references` to `task_run.rs` and the JIT/closed prepare route using the retained prompt reference index. Pass that index through nested steps and groups with their existing `TaskIdentity`; use the closed preparation path for the same graph occurrence. Bind stdout/exit handling to the normal runner and use the execution bytes stored for that exact occurrence. The ordinary approval set authorizes those bytes but never provides a replacement command. Retain the stamp for retries and loop passes through the same prepared scope. Check missing and changed stamps using the existing closed approval refusal, including a reread of the authored document.
  - With fake approval and shell services, prove operand evaluation occurs once, both branches participate, the runner receives only approved bytes after state changes, and two references to the same document with different entry state use their own stamps. Exercise a late `seq.index` read in an unselected branch, an absent frontmatter read, an approval-time string, a wrong-type object, a shape approval offered only by a mapping, and the ban in `initialize`. Run one no-focus L1 CLI wiring case per host using the existing shell fixture conventions.

## Phase 4 — Expose calls in the editor, report, and guides

### Wave 3

- [x] **Complete Lifecycle Calls**
  - Own `darkmatter/dmls/src/overlay/{event_views,expressions}.rs`, `providers/{frontmatter,dsl}.rs`, and `diagnostics/{frontmatter,yaml_document}.rs`. Recognize eligible stack roots and list items from the current host and schema, including YAML sequence and group scopes. Reuse the shared scalar site and `GuardedStackCalls`. Project diagnostics from the decoded span through `ScalarProjection` without a second classification. An unknown outer name follows the active host's policy. Use the static approval-scope checker for provably late shell reads and retain the shared shell-call diagnostic, including in an unselected branch. Keep quoted, escaped, literal block, and folded block action values on the same path.
  - For incomplete input, use the retained scalar prefix and the shared expression tokens to distinguish the outer identifier from its operand region. Offer only applicable host lifecycle verbs and their positional signatures at the outer name. After the opening parenthesis, use normal variable, namespace, nested function, and signature completions, scoped to the current event and guard. Follow `decode_scalar_node_prefix` for unfinished quoted and multiline values. Do not offer call completion as a whole `then:` or `else:` body, beside `when:`, or at a standalone `side_effect` key.
  - Add L1 editor cases in `registered_host_views.rs`, the frontmatter diagnostics and completion suites, and registered YAML diagnostics. Assert projected name and operand ranges, a missing-argument insertion point, CRLF and UTF-16 column conversion with multibyte text, authored location fallback for aliases, and new error code and detail completion and validation. Use a spy or marker to prove no action ran.

- [x] **Verify Capability Examples**
  - Own `claudine/cli/src/commands/context/effects.rs`. Keep the `Capability` and `Example` columns and their current width behavior. State in the introduction that capability signatures use placeholder names and that the examples show how to write a call. Render the authored `EffectDescriptor::example().invocation` for every descriptor, including both `ensure_file` overloads and `set('ready', true)`. Emit a `- ` YAML list item, using `- |-` and a four-space-indented invocation for examples containing `: ` or ` #`. `context/format.rs::format_effect_example` currently renders only the result. Add a lifecycle `shell(command)` example row through the same report renderer without adding it to the Darkmatter effect engine. Use `shell('echo ' + ctx.current_package_area)` in the example and validate the report examples under the Claudine `start` event.
  - In `claudine/cli/tests/l1/context_command.rs` and the `commands/context/tests.rs` report harness, admit every displayed example through the Claudine profile and shared passive checker in an event that permits it. Assert overload identity for the two `ensure_file` rows and byte-only discovery for the shell example with a supplied package-area context and fake approval. Use descriptors and the renderer's shell row as the test source so adding a row without a concrete example fails. Run no reported effect or command.

- [x] **Update Author Guides**
  - Own the two lifecycle guides, `darkmatter/docs/topics/lifecycle/error-handling.md`, `claudine/docs/topics/flow-control/sequences.md`, `darkmatter/dmls/docs/diagnostics.md`, the affected README overviews, `.claude/skills/darkmatter/{lifecycle,dmls,user-events}.md`, `.claude/skills/claudine/SKILL.md`, and `darkmatter/docs/use-skills/{use-darkmatter,use-dmls}` and `claudine/docs/use-skills/use-claudine`. Replace the Claudine guide's removed `verb(args)` guidance. Explain the three forms together, YAML quoting and multiline scalars, single-pass typed values, both-branch passive checking, accepted roots and branch lists, named mapping options, and the separate sequence task rule. Include the motivating initializer.
  - Show consecutive `set` snapshots and the one-mapping equivalent for a shared snapshot. Show approval-time `shell('echo ' + ctx.current_package_area)` and a shape-approved mapping for `seq.index`. Give one `when: "err.code == '…'"` example for each new code, plus a reachable execution error and a malformed call reported before launch. Explain that a preflight rejection is surfaced by validation or preparation when execution has not entered a handler. Use a Mermaid flow in the lifecycle guide for parsing, approval, and dispatch. Link caller skills to the canonical guides and preserve composed examples with the documented interpolation escaping.

## Phase 5 — Verify cross-host behavior and publish

- [x] **Exercise Invocation Paths**
  - Use the Darkmatter and Claudine `CliProcessFixture` L1 harnesses and temp workspaces. Use in-process lifecycle and sequence suites for parser cases. Reserve process fixtures for the invocation paths below. Run the motivating initializer through Claudine, read back the JSON type and value, and test a matching `md`-provided call with its mapping equivalent. Exercise a reference authored by a `prep` or `proxy` child, a mutation refused outside its root, `isolated` parent state, and equivalent inline and referenced sequence/group stacks. Assert the action after returning `prep` ran.
  - Assert `expression/malformed`, `lifecycle/invalid-value/call-shape`, `lifecycle/unknown`, missing/surplus arguments, type mismatch, overload ambiguity, set destination, and the shell call refusal by exact code and typed facts. Pair passive and live assertions where the same failure can arise from execution-only values. Assert the `proxy` extra argument produces `mapping_options` and a mapping remedy, and that the runtime `err` view and CLI diagnostic retain the same classification, file, and property. Ensure rejected documents launch no effects and leave existing files unchanged.

- [x] **Run Package Gates**
  - Name the focused L1 cases with a `lifecycle_call_form` test prefix or module. Run `just test-slice 'test(lifecycle_call_form)'` independently in `darkmatter/` and `claudine/`. Then run `just test` and `just lint` in each of those two package areas. This includes the `darkmatter-lsp` package, whose binary is `dmls`. Reuse the existing SimplifiedSchema parser and decoder without changing that crate. Use portable fixture paths, byte/line-ending assertions, and stubbed services so the L1 cases also work on macOS, native Windows, and WSL2. No real-terminal, browser, or provider test is required for these behaviors.
  - Run `just -f darkmatter/justfile user-event-catalog --check`, `just -f darkmatter/justfile shipped-schemas --check`, and `just -f claudine/justfile shipped-schemas --check`. Verify the event gallery and registered host profile against the source declarations. Confirm the obsolete call-removal variants and rewrite helper have no live references, while other `lifecycle/removed` cases still pass. Fix failed tests within the phase and rerun their affected gates.

- [x] **Publish Caller Skills**
  - Build the current repository `md` through the existing Darkmatter build recipe. Run `just -f darkmatter/justfile publish-skills` and `just -f claudine/justfile publish-skills`. Inspect the composed `use-darkmatter`, `use-dmls`, and `use-claudine` examples for intact expression text. Use the existing publishing recipes to write the installed copies.
  - Finish with the checked plan and implementation log showing package validation, the generated evidence, and any spec departures for the review that follows implementation. Leave the fix active for that review.