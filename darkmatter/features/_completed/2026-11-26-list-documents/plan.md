---
kind: plan
total-phases: 6
created: 2026-11-30
status: implemented
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- darkmatter/cli/src/commands/compose/lifecycle.rs
- darkmatter/cli/tests/l1/claudine_schema_bundle.rs
- darkmatter/dmls/tests/l1/claudine_host.rs
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/dmls/tests/l1/current_members.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/config/registration.rs
- darkmatter/lib/src/config/registration/bundle.rs
- darkmatter/lib/src/config/registration/manifest.rs
- darkmatter/lib/src/config/registration/selection.rs
- darkmatter/lib/src/lifecycle/md_host.rs
- darkmatter/lib/src/markdown/compose/policy.rs
- darkmatter/lib/src/markdown/lists/error.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/mod.rs
- darkmatter/lib/tests/host_fixtures/mod.rs
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/host_registration_snapshot.rs
- darkmatter/lib/tests/l1/list_error_catalog.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/registered_list_kinds.rs
- darkmatter/lib/tests/l1/shipped_schema_corpus.rs
- darkmatter/schemas/darkmatter-host.yaml
- simplified-schema/lib/src/envelope.rs
- simplified-schema/lib/src/lib.rs
- simplified-schema/lib/src/member_envelope.rs
- simplified-schema/lib/src/simplified/mod.rs
- simplified-schema/lib/src/simplified/standalone.rs
- simplified-schema/lib/tests/l1/list_rendering_envelope.rs
- simplified-schema/lib/tests/l1/main.rs
- claudine/lib/generated/shipped.json
- claudine/lib/tests/l1/host_publication.rs
docs_updated_during_phase_1:
- darkmatter/docs/topics/host-registration.md
- darkmatter/docs/topics/loading-data.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/darkmatter/lifecycle.md
- .claude/skills/simplified-schema/schema-documents.md
source_files_during_phase_2:
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/sequence/normalize.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
- darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
- darkmatter/lib/src/markdown/lists/error.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/schemas/embedded.rs
- darkmatter/lib/src/markdown/schemas/shipped.rs
- darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
- darkmatter/lib/src/markdown/schemas/slots/session.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/shipped_schema_corpus.rs
- darkmatter/lib/tests/l1/yaml_kind_registry.rs
- simplified-schema/lib/src/resolve/buffers.rs
- simplified-schema/lib/src/resolve/select.rs
- simplified-schema/lib/src/yaml_documents/mod.rs
- simplified-schema/lib/src/yaml_documents/registry.rs
- simplified-schema/lib/tests/l1/schema_file_selection.rs
- darkmatter/lib/src/markdown/lists/authority.rs
- darkmatter/lib/src/markdown/lists/declaration.rs
- darkmatter/lib/src/markdown/lists/ids.rs
- darkmatter/lib/src/markdown/lists/policy.rs
- darkmatter/lib/src/markdown/lists/render.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/tests/l1/list_rendering.rs
- darkmatter/schemas/list.yaml
docs_updated_during_phase_2:
- darkmatter/docs/topics/schemas/schema-discovery.md
- darkmatter/docs/topics/schemas/authoring-schemas.md
- darkmatter/docs/topics/schemas/definition.md
- simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/simplified-schema/schema-documents.md
packages:
- darkmatter
- darkmatter-cli
- darkmatter-lsp
- simplified-schema
- claudine
- claudine-cli
- biscuit-tui
- biscuit-terminal
source_files_during_phase_3:
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/expression/data/error.rs
- darkmatter/lib/src/markdown/compose/expression/data/load.rs
- darkmatter/lib/src/markdown/compose/expression/data/locate.rs
- darkmatter/lib/src/markdown/compose/expression/error.rs
- darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/expression/trace.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/lists/authority.rs
- darkmatter/lib/src/markdown/lists/error.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/lists/render.rs
- darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
- darkmatter/lib/tests/l1/list_data.rs
- darkmatter/lib/tests/l1/list_yaml_validation.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/yaml_kind_registry.rs
- darkmatter/cli/src/commands/schema/validate.rs
- darkmatter/cli/schemas/output/schema-validate.yaml
- darkmatter/cli/tests/l1/list_data.rs
- darkmatter/cli/tests/l1/main.rs
- darkmatter/cli/tests/l1/schema_validate_yaml.rs
- darkmatter/dmls/src/diagnostics/yaml_document.rs
- darkmatter/dmls/tests/l1/yaml_document_editor.rs
- schemas/kind.yaml
docs_updated_during_phase_3:
- darkmatter/docs/topics/loading-data.md
- darkmatter/docs/cli/data-contracts.md
- darkmatter/docs/topics/schemas/definition.md
- darkmatter/docs/topics/schemas/dmls-schema-support.md
- docs/kind-documents.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/darkmatter/SKILL.md
source_files_during_phase_4:
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/tests/schema.rs
- darkmatter/lib/src/markdown/lists/render.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
- darkmatter/lib/tests/l1/list_yaml_validation.rs
- claudine/cli/src/commands/registrations.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_source_effects.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/registrations_command.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/coordinator/tests.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/registration.rs
- claudine/lib/src/composition/registration/formats.rs
- claudine/lib/src/composition/registration/published.rs
- claudine/lib/src/composition/registration/repair.rs
- claudine/lib/src/composition/registration/repair_tests.rs
- claudine/lib/src/composition/schema/bundle.rs
- claudine/lib/src/composition/schema/mod.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/expr.rs
- claudine/lib/src/composition/sequence/formal.rs
- claudine/lib/src/composition/sequence/formal/tests.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/config/setup.rs
- claudine/lib/src/diagnostics/snapshot.rs
- claudine/lib/src/doctor/registration.rs
- claudine/lib/src/doctor/registration_tests.rs
- claudine/lib/src/test_support.rs
- claudine/lib/tests/l1/claudine_trigger_selection_parity.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/registration_formats.rs
- claudine/lib/tests/l1/sequence_list_parity.rs
- claudine/registration/composition.yaml
- claudine/registration/inline-composition.yaml
- claudine/registration/sequence-document.yaml
docs_updated_during_phase_4:
- claudine/README.md
- claudine/docs/cli/doctor.md
- claudine/docs/cli/registrations.md
- claudine/docs/cli/setup.md
- claudine/docs/topics/configuration.md
- claudine/docs/topics/schemas.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/library.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/docs/topics/host-registration.md
- darkmatter/docs/topics/loading-data.md
- biscuit-tui/docs/style-guide/style-guide.yaml
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/architecture.md
- .claude/skills/claudine/module-map.md
- .claude/skills/darkmatter/SKILL.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/library.md
- claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_5:
- darkmatter/lib/src/markdown/lists/shape.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/compose/expression/scope/iterable.rs
- darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
- darkmatter/lib/src/markdown/compose/expression/call_check.rs
- darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/expression/data/load.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/call_precheck.rs
- darkmatter/lib/src/markdown/schemas/slots/session.rs
- darkmatter/lib/src/markdown/schemas/slots/observe.rs
- darkmatter/lib/src/markdown/schemas/slots/observe_tests.rs
- darkmatter/lib/tests/l1/list_row_shapes.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/dmls/src/slot_jobs.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/frontmatter.rs
- darkmatter/dmls/src/diagnostics/call_check.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/overlay/error_codes.rs
- darkmatter/dmls/src/overlay/event_views.rs
- darkmatter/dmls/tests/l1/typed_list_editor.rs
- darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/dmls/tests/l1/main.rs
- darkmatter/dmls/tests/l1/yaml_document_editor.rs
docs_updated_during_phase_5:
- darkmatter/docs/topics/loading-data.md
- darkmatter/docs/topics/lifecycle/host-artifact.md
- darkmatter/dmls/docs/diagnostics.md
- darkmatter/docs/lsp/features.md
- darkmatter/docs/use-skills/use-dmls/features.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/darkmatter/dmls.md
- darkmatter/docs/use-skills/use-dmls/features.md
source_files_during_phase_6:
- biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md
- claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/mod.rs
- claudine/lib/tests/l1/conemu_roster.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/registration_formats.rs
- claudine/registration/action.yaml
- claudine/registration/lifecycle-events.yaml
- darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
- darkmatter/lib/src/markdown/compose/expression/functions/strings.rs
- darkmatter/lib/src/markdown/lists/authority.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/function_binding_registry.rs
- darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
- darkmatter/lib/tests/l1/registered_list_kinds.rs
- darkmatter/schemas/partials/functions.yaml
- darkmatter/schemas/partials/lifecycle.yaml
- darkmatter/schemas/partials/md-lifecycle.yaml
docs_updated_during_phase_6:
- claudine/README.md
- claudine/docs/cli/registrations.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/README.md
- darkmatter/docs/cli/compose.md
- darkmatter/docs/cli/data-contracts.md
- darkmatter/docs/cli/schema.md
- darkmatter/docs/functions/load-data.md
- darkmatter/docs/topics/darkmatter-expressions.md
- darkmatter/docs/topics/dmls.md
- darkmatter/docs/topics/frontmatter-recursion.md
- darkmatter/docs/topics/host-registration.md
- darkmatter/docs/topics/lifecycle/error-handling.md
- darkmatter/docs/topics/loading-data.md
- darkmatter/docs/topics/schemas/definition.md
- darkmatter/docs/topics/schemas/dmls-schema-support.md
- darkmatter/docs/use-skills/use-darkmatter/SKILL.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
- darkmatter/docs/use-skills/use-darkmatter/cli.md
- darkmatter/docs/use-skills/use-dmls/SKILL.md
- darkmatter/docs/use-skills/use-dmls/features.md
- darkmatter/docs/use-skills/use-dmls/schemas.md
- simplified-schema/docs/topics/language/types.md
docs_created_during_phase_6:
- darkmatter/docs/topics/list-documents.md
skills_files_updated_during_phase_6:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/simplified-schema/SKILL.md
source-code:
- biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md
- claudine/cli/src/commands/registrations.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_source_effects.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/registrations_command.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/coordinator/tests.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/registration.rs
- claudine/lib/src/composition/registration/formats.rs
- claudine/lib/src/composition/registration/published.rs
- claudine/lib/src/composition/registration/repair.rs
- claudine/lib/src/composition/registration/repair_tests.rs
- claudine/lib/src/composition/schema/bundle.rs
- claudine/lib/src/composition/schema/mod.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/expr.rs
- claudine/lib/src/composition/sequence/formal.rs
- claudine/lib/src/composition/sequence/formal/tests.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/config/setup.rs
- claudine/lib/src/diagnostics/snapshot.rs
- claudine/lib/src/doctor/registration.rs
- claudine/lib/src/doctor/registration_tests.rs
- claudine/lib/src/test_support.rs
- claudine/lib/tests/l1/claudine_trigger_selection_parity.rs
- claudine/lib/tests/l1/conemu_roster.rs
- claudine/lib/tests/l1/host_publication.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/registration_formats.rs
- claudine/lib/tests/l1/sequence_list_parity.rs
- claudine/registration/action.yaml
- claudine/registration/composition.yaml
- claudine/registration/inline-composition.yaml
- claudine/registration/lifecycle-events.yaml
- claudine/registration/sequence-document.yaml
- darkmatter/cli/schemas/output/schema-validate.yaml
- darkmatter/cli/src/commands/compose/lifecycle.rs
- darkmatter/cli/src/commands/schema/validate.rs
- darkmatter/cli/tests/l1/claudine_schema_bundle.rs
- darkmatter/cli/tests/l1/list_data.rs
- darkmatter/cli/tests/l1/main.rs
- darkmatter/cli/tests/l1/schema_validate_yaml.rs
- darkmatter/dmls/src/diagnostics/call_check.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/yaml_document.rs
- darkmatter/dmls/src/overlay/error_codes.rs
- darkmatter/dmls/src/overlay/event_views.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/frontmatter.rs
- darkmatter/dmls/src/slot_jobs.rs
- darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
- darkmatter/dmls/tests/l1/claudine_host.rs
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/dmls/tests/l1/current_members.rs
- darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
- darkmatter/dmls/tests/l1/main.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/dmls/tests/l1/typed_list_editor.rs
- darkmatter/dmls/tests/l1/yaml_document_editor.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/config/registration.rs
- darkmatter/lib/src/config/registration/bundle.rs
- darkmatter/lib/src/config/registration/manifest.rs
- darkmatter/lib/src/config/registration/selection.rs
- darkmatter/lib/src/lifecycle/md_host.rs
- darkmatter/lib/src/markdown/compose/call_precheck.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/call_check.rs
- darkmatter/lib/src/markdown/compose/expression/data/error.rs
- darkmatter/lib/src/markdown/compose/expression/data/load.rs
- darkmatter/lib/src/markdown/compose/expression/data/locate.rs
- darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
- darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
- darkmatter/lib/src/markdown/compose/expression/error.rs
- darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
- darkmatter/lib/src/markdown/compose/expression/functions/strings.rs
- darkmatter/lib/src/markdown/compose/expression/mod.rs
- darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
- darkmatter/lib/src/markdown/compose/expression/scope/iterable.rs
- darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
- darkmatter/lib/src/markdown/compose/expression/trace.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/policy.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
- darkmatter/lib/src/markdown/compose/tests/schema.rs
- darkmatter/lib/src/markdown/lists/authority.rs
- darkmatter/lib/src/markdown/lists/declaration.rs
- darkmatter/lib/src/markdown/lists/error.rs
- darkmatter/lib/src/markdown/lists/ids.rs
- darkmatter/lib/src/markdown/lists/mod.rs
- darkmatter/lib/src/markdown/lists/policy.rs
- darkmatter/lib/src/markdown/lists/render.rs
- darkmatter/lib/src/markdown/lists/shape.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/src/markdown/mod.rs
- darkmatter/lib/src/markdown/schemas/embedded.rs
- darkmatter/lib/src/markdown/schemas/shipped.rs
- darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
- darkmatter/lib/src/markdown/schemas/slots/observe.rs
- darkmatter/lib/src/markdown/schemas/slots/observe_tests.rs
- darkmatter/lib/src/markdown/schemas/slots/session.rs
- darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/host_fixtures/mod.rs
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/function_binding_registry.rs
- darkmatter/lib/tests/l1/host_registration_snapshot.rs
- darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
- darkmatter/lib/tests/l1/list_data.rs
- darkmatter/lib/tests/l1/list_error_catalog.rs
- darkmatter/lib/tests/l1/list_rendering.rs
- darkmatter/lib/tests/l1/list_row_shapes.rs
- darkmatter/lib/tests/l1/list_yaml_validation.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/registered_list_kinds.rs
- darkmatter/lib/tests/l1/shipped_schema_corpus.rs
- darkmatter/lib/tests/l1/yaml_kind_registry.rs
- darkmatter/schemas/darkmatter-host.yaml
- darkmatter/schemas/list.yaml
- darkmatter/schemas/partials/functions.yaml
- darkmatter/schemas/partials/lifecycle.yaml
- darkmatter/schemas/partials/md-lifecycle.yaml
- schemas/kind.yaml
- simplified-schema/lib/src/envelope.rs
- simplified-schema/lib/src/lib.rs
- simplified-schema/lib/src/member_envelope.rs
- simplified-schema/lib/src/resolve/buffers.rs
- simplified-schema/lib/src/resolve/select.rs
- simplified-schema/lib/src/simplified/mod.rs
- simplified-schema/lib/src/simplified/standalone.rs
- simplified-schema/lib/src/yaml_documents/mod.rs
- simplified-schema/lib/src/yaml_documents/registry.rs
- simplified-schema/lib/tests/l1/list_rendering_envelope.rs
- simplified-schema/lib/tests/l1/main.rs
- simplified-schema/lib/tests/l1/schema_file_selection.rs
documentation:
- biscuit-tui/docs/style-guide/style-guide.yaml
- claudine/README.md
- claudine/docs/cli/doctor.md
- claudine/docs/cli/registrations.md
- claudine/docs/cli/setup.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/configuration.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/library.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/README.md
- darkmatter/dmls/docs/diagnostics.md
- darkmatter/docs/cli/compose.md
- darkmatter/docs/cli/data-contracts.md
- darkmatter/docs/cli/schema.md
- darkmatter/docs/functions/load-data.md
- darkmatter/docs/lsp/features.md
- darkmatter/docs/topics/darkmatter-expressions.md
- darkmatter/docs/topics/dmls.md
- darkmatter/docs/topics/frontmatter-recursion.md
- darkmatter/docs/topics/host-registration.md
- darkmatter/docs/topics/lifecycle/error-handling.md
- darkmatter/docs/topics/lifecycle/host-artifact.md
- darkmatter/docs/topics/list-documents.md
- darkmatter/docs/topics/loading-data.md
- darkmatter/docs/topics/schemas/authoring-schemas.md
- darkmatter/docs/topics/schemas/definition.md
- darkmatter/docs/topics/schemas/dmls-schema-support.md
- darkmatter/docs/topics/schemas/schema-discovery.md
- darkmatter/docs/use-skills/use-darkmatter/SKILL.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
- darkmatter/docs/use-skills/use-darkmatter/cli.md
- darkmatter/docs/use-skills/use-dmls/SKILL.md
- darkmatter/docs/use-skills/use-dmls/features.md
- darkmatter/docs/use-skills/use-dmls/schemas.md
- docs/kind-documents.md
- simplified-schema/docs/topics/language/schema-documents.md
- simplified-schema/docs/topics/language/types.md
completed-phase: 6
implemented: true
---

# Implement list documents

## Summary and Definition of Done

Darkmatter owns the pure rendering of authored list rows, the built-in YAML kind, and
the opt-in path from local YAML reads. Claudine uses the same renderer for formal lists
and owns sequence grammar, recovery, run state, and task dispatch. DMLS validates
authored structure and can type a literal list read from an approved, current
declaration observation.

- A valid built-in list renders through the public Rust API, `load_data`, and a Claudine
  Markdown reference. A registered YAML sequence also renders through `load_data`. Given
  equivalent declarations, effective values, and read grants, these routes produce equal
  complete rows before Claudine adds invocation state.
- Structural validation, execution, and lifecycle error handling retain the author's
  source, property pointer, and typed reason. Nested reads obey the request's grants,
  terminate at a defined limit, and are recorded even when rendering fails.
- Format 3 registrations still load. Format 4 supplies verified list metadata to the new
  readers. The new Claudine binary uses its embedded format 4 bundle and supports
  explicit publication to a temporary or installed home.
- The ConEmu document composes with a rendered roster. The terminal fleet driver is not
  edited; its dry-run result before and after is recorded, not asserted. Public documentation, shipped schema artifacts, and canonical and
  published caller skills reflect the verified behavior.
- All phases run in the starting worktree without interactive input. Each wave's tasks
  can run in parallel in non-interactive subagents. Finish a wave before starting the
  next numbered wave or any following ungrouped task. Run the verification checkpoints
  and record commands, outcomes, and any implementation departure in
  `./implementation-log.md`. End at implementation complete, ready for review.

**Order of work.** This plan starts after `2026-11-18-ergonomic-sequences` Phases 1
and 2 are implemented: they own the `isolated` schema constraint (“Lower Isolation”,
“Resolve Isolated Keys”, “Annotate Host Schemas”, “Filter Child Inheritance”). That
plan holds before its Phase 4, so its first phases run first.
`2026-11-26-markdown-sequence-states` follows this plan and owns every Markdown
state-only check (row actions, prompt sources, `composition.list_not_runnable`) and
their editor support.

## Phase 1 — Shared contracts

### Necessary Rules

1. **Identify authored lists by exact kind.** Only a parsed local mapping read as YAML
   whose authored `kind` is the string `list` or a verified registered candidate can
   activate rendering in `load_data`. A format override to YAML qualifies regardless of
   extension. Missing, null, non-string, unknown, and shadowed kinds follow ordinary
   data binding. A malformed YAML document still uses the original data parse route.
   There is no raw switch. Evidence comes from the specification's loading and reading
   decisions, `expression/data/load.rs::plan_read`, and
   `simplified-schema/lib/src/yaml_documents/select.rs::select_with_registered`.
2. **Own one raw shape checker.** Put list handling in
   `darkmatter/lib/src/markdown/lists/`, exported as `darkmatter::markdown::lists`. Use
   `ListDeclaration`, `ListSource`, `PreparedList`, `RenderedList`, and `ListError` at
   the host boundary. `ListSource` carries the declaring source and RFC 6901 pointers
   for the rows and declaration keys. `ListDeclaration::from_document` checks the
   built-in closed root and selects declarations from verified registered roots.
   `ListDeclaration::from_parts` accepts an already selected formal sequence owner and
   rows from Claudine. Both call the same raw checks. The built-in root admits exactly
   `kind`, `list`, `template`, `$state`, `$schema`, `title`, `description`, `tags`, and
   `metadata`. Descriptive keys are opaque metadata. `template` is a mapping, `$state`
   admits a mapping, a nonblank reference, or a nonempty root union of mappings and
   references. Built-in `$schema` admits a mapping or a nonblank reference to an object
   schema. Require a resolved object for this declaration, including a reference to it.
   Resolve a schema position relative to the file containing that declaration. Use the
   existing empty-map semantics of the schema resolver. Evidence comes from the
   specification's closed root and object requirement, and
   `claudine/lib/src/composition/sequence/declarations.rs::schema_shape` and
   `PreparedSequenceSchema::prepare`.
3. **Separate authored shape from the runtime verdict.** Put the shipped definition at
   `darkmatter/schemas/list.yaml`, add it to `markdown/schemas/embedded.rs`, and use it
   for completion and the closed envelope. Add typed findings to `YamlValidation` and
   project them through `commands/schema/validate.rs` and DMLS
   `overlay/yaml_contract.rs` and `diagnostics/yaml_document.rs`. Built-in list checking
   uses original values for shape, presence, and reserved fields. Suppress duplicate
   generic schema problems at those same pointers. Passive validation checks authored
   row name types and blank names and checks a missing name only when no template can
   supply one. Parse declaration grammar and statically known schema syntax even for an
   empty list. Leave requirements, after-template state, slot expressions, and the
   contents of external declarations to contextual resolution. Evidence comes from
   `YamlContract::validate`, which currently projects `ValidationReport` from a soft
   validation copy, and the specification's passive-check boundary.
4. **Reuse the prerequisite's isolation rule.** Do not add an isolation constraint,
   keyword, or child-inheritance filter here; `2026-11-18-ergonomic-sequences` Phases 1
   and 2 provide `Constraint::Isolated`, `EffectiveSchema::isolated_keys()`, and the
   filtered transclusion and nested-composition boundaries. Apply that same isolated key
   set once at the list caller adapter (Rule 5) when a list template or `$schema` reads
   inherited caller values. Lifecycle `proxy`/`prep` and sequence child callers stay
   with their owning features. Evidence: the ergonomic plan's Waves 1 and 2, the
   repository's single inheritance rule in `CLAUDE.md`, and the absence of any
   `isolated` constraint in `simplified-schema/lib/src` today.
5. **Bind expressions to the reached caller.** Keep the ordinary
   `FunctionBinding::context` handler ABI. In `expression/mod.rs::evaluate_function`,
   give canonical `load_data` and its alias a dedicated internal dispatcher borrowing
   the active `EvaluationLookup`, existing budget, and caller-file occurrence. Share the
   existing joined registration and bind/check-return path in `functions/mod.rs`. Add a
   borrowed caller adapter for document-field and provenance lookup. Resolve fields
   lazily for a template, and materialize the inheritable map to check caller
   requirements. An original row key shadows the whole same-named caller field for bare
   paths, `fm` member and index reads, and a materialized `fm`. Ordinary caller lexical
   bindings and reserved namespaces retain their existing precedence and availability.
   Clear the active first-argument origin for the outer load when entering the list,
   retaining other visible caller file records for the nested lookups. Use the same
   adapter for Claudine prepared values. Standalone context-only function calls supply
   an empty document value view and retain their context's explicit authority. Evidence
   comes from `evaluate_function` and `owned_call_context`,
   `ResolutionContext::caller_file_provenance`, and
   `claudine/lib/src/composition/sequence/expr.rs::SourceExpressionLookup` and
   `document_object`.
6. **Preserve list source and grants.** Derive a child source context through the
   request's existing source-admission and file-context APIs. Keep the same data and
   remote runtimes, editor checks, slot gate, captured observations, and budget. Written
   list references resolve from the declaring source, caller-bound values from their
   suppliers, and schema imports from the declaration's source. Refuse unknown-effect
   host handlers during list evaluation and use the evaluation dispatcher's existing
   function classifications to exclude effectful built-ins, including `as_markdown`,
   before arguments or callbacks run. Apply the schema-slot allowlist and binding
   restrictions transitively, with original row fields as local inputs. Use the same
   trimmed leading `$(` test as Darkmatter's frontmatter shell expansion, including a
   leading opener with malformed syntax. Preserve escaped, embedded, and nested literal
   strings. Inspect every authored template key before any row, including keys
   overridden by all rows. Evidence comes from `ResolutionContext`,
   `functions/mod.rs::SlotClass`, `schemas/slots/evaluator.rs`,
   `compose/value_origin.rs::authored_shell_candidate`, and the specification's shell
   and grant rules.
7. **Authorize before candidate probes and cache access.** Use the existing ordered
   `FileReference::resolve_detailed_with_presence` path from
   `editor_reads.rs::resolve_local` for guarded reads. Extract its lexical and full gate
   checks for slot-only reads and schema import probes, preserving editor pending and
   active slot refusal types. Use the loader's buffers for open files. Apply the gate to
   actual probe, file, and listing operations of every permitted nested reader before
   I/O, and admit resolved content before the raw or parse memo even on a hit. Refuse
   recursive search under a slot or editor gate before enumeration. Extend the existing
   Simplified Schema buffer/read guard to the candidate probe in `resolve/select.rs`;
   preserve the first refusal, and publish only admitted probes. Reuse the existing
   schema-resolution and slot machinery for list declarations, with the enclosing gate
   retained as an additional restriction on any nested slot. Keep actual opened-text and
   search observations on success and failure using `observed::collect`,
   `buffers::recording`, and the `DataRuntime` observation conversion used by
   `prepare_contract`. Evidence comes from the current editor probe path,
   `resolve_ctx.rs::gate_schema_reads`, `slots/session.rs::resolve_contract_slots`
   (which otherwise drops the surrounding buffer guard for nested slots), and the
   specification's pre-probe rule.
8. **Prepare before rendering and share row mechanics.** Use `PreparedList::prepare`
   once per reached render to resolve `$state` and caller requirements using
   `schemas/resolve.rs::resolve_authored_schema_with_roots` and the existing slot
   resolution. Prepare schema rules independently of Markdown trigger selection.
   Validate on a copy with Simplified Schema's soft validator, preserving defaults and
   raw return data. Normalize string shorthand, fill each omitted field in authored
   template order against the row plus the defaults already filled, then validate the name and allocate metadata, then check the state.
   Reject null and non-string row types and blank names; accept an object with no name
   when its template supplies one. Use `RowKeyPolicy` for generated, reserved,
   state-excluded and execution-only names. Move the exact Unicode slug and ID
   allocation in `normalize.rs::generate_ids` and `dasherize` into Darkmatter and share
   it with Claudine's foreign normalization. Generate the five fields once with the
   authored row order. Preserve current passive recovery's compact numbering of
   structurally valid rows before pruning state failures, and retain the original
   ordinal with each recovered row. Evidence comes from
   `formal.rs::normalize_formal_plan_prepared` and `normalize_formal_plan_recovering`,
   `normalize.rs::assemble_plan`, and
   `declarations.rs::PreparedSequenceSchema::validate_step`.
9. **Keep runner-only values on the execution side.** Pass Claudine's prepared values,
   after admission of caller inputs and the owner's setters and `initialize` writes, to
   the renderer. Claudine allocates the invocation ID, supplies `sequence_id` as a
   validation-only overlay, then constructs `SequencePlan` from the rendered rows and
   parses executable/options for dispatch. Preserve `StepState::to_value` and the
   current `seq` overlay. A data read supplies no execution overlay. Allocate invocation
   state with the existing `normalize.rs::allocate_sequence_id` path. A `$state`
   contract that fails for a required execution-only name reports `dm.list.state` with
   reason `execution_only`. For registered sequence data reads validate the shared
   structural list, template, and state view; sequence root inputs, document `$schema`,
   lifecycle, and action interpretation belong to Claudine. Retain execution keys in the
   returned row, including nested `sequence` as an ordinary value. Evidence comes from
   `sequence/document.rs::prepare_sequence_document_values`,
   `normalize.rs::assemble_plan`, `model.rs::StepState::to_value`, and the
   specification's execution boundary.
10. **Version registration at the verified definition.** Format 4 uses the same manifest
    fields, hashes, companion rules, and verification pipeline as 3. Allow an optional
    `list-rendering` mapping on a format 4 `yaml-schema` member with required
    `rows-property`, `execution-keys`, `reserved-keys`, and `execution-only-keys`. The
    rows property is a nonblank literal key declared by that definition with an array
    arm. Also require `reserved-template-keys` for additional keys forbidden in
    templates. Each key array contains unique nonblank strings and accepts `[]`.
    Execution-only keys are a subset of reserved keys. Execution keys and reserved keys
    are disjoint. A key can be both an execution key and a reserved template key:
    `$state`, `$schema`, and `template` can appear beside an authored nested sequence,
    and cannot be injected by a default. Use separate `RowKeyPolicy` predicates for rows
    and templates. Built-in generated keys are intrinsically reserved. A
    metadata-bearing member claims exactly one kind. Reject the metadata in verified
    format 3 and on other member kinds. Keep the version in `VerifiedSnapshot` and use
    the admitted format when calculating its revision. Store verified policy by
    `RegisteredSource` alongside the existing `RegisteredDefinition` index in
    `RegisteredHosts`. A precomputed candidate-name set avoids schema-root lookup on
    ordinary loads. Use the same kind selection order and duplicate-definition
    diagnostic as whole-YAML validation. Use the request's captured registry or lazily
    initialize it once for a candidate in each encountered source scope. Registry
    discovery that the request has not already performed must honor its existing reads
    and search authority. Preserve admitted registry reads and candidates in the
    observation set. A built-in `list` always uses its shipped definition; a selected
    schema-root claim shadows the registered policy, and duplicate claims at the
    selected registered tier report all competing definitions. Evidence comes from
    `config/registration/{manifest,bundle}.rs`, `registration.rs::prepare_members`,
    `simplified-schema/lib/src/member_envelope.rs`, and `select_with_registered`.
11. **Make format 4 publication explicit.** Generate metadata for
    `claudine/registration/formal-sequence-file.yaml` while encoding the format 4
    inventory from `sequence/reserved.rs`. Compute execution keys from `EXECUTABLE_KEYS`
    and `TASK_OPTION_KEYS` except `name`. Reserve the generated and overlay names and
    retired task keys from `removed.rs::removed_keys_of`. Use
    `SEQUENCE_DECLARATION_KEYS` plus `$schema` for the additional template exclusions.
    Compute execution-only keys as the generated keys minus the five shared fields. The
    included legacy YAML member is the format 3 source, with no hand-maintained list
    metadata. Use the format 4 inventory in `schema/bundle.rs::claudine_hosts`.
    `claudine registrations publish` explicitly publishes format 4 via the existing
    locked publisher. Under the existing publication lock, `setup` and `doctor --fix`
    retain the format of an admitted installed manifest, including during a member
    repair. They choose format 3 for a fresh install, a cleanup-only legacy bundle, or a
    repairable manifest with no admitted version. Preserve the existing refusal of
    unsupported future manifests. Listing and printing via `claudine registrations`
    describe the inventory that its explicit publish installs. Preserve format 2 cleanup-only
    admission. Test the whole rollout in isolated homes. Evidence comes from
    `registration/published.rs::RegistrationInventory` and `manifest_text`,
    `cli/src/commands/registrations.rs::run`, `config/setup.rs`, and
    `doctor/registration.rs`; the spec explicitly preserves a usable format 3 bundle
    until republishing.
12. **Render outside the bind memo.** After admission, decoding, and parsing, select the
    recognized list from the memoized parsed YAML. Preserve the loaded YAML
    representation needed for kind selection and locations without reparsing. Render per
    reached call before returning and apply the same `PreparedContract` conversion used
    by `bind_source` to the array. Bypass bound-result reuse for lists. Track active
    identities on the evaluation path, never on the shared memo, with a limit of **eight
    active lists**. The ninth distinct identity yields `dm.list.depth`; a repeated
    identity yields `dm.list.cycle` before the depth check. Carry the complete trail
    including the attempted source. Reserve one existing `IterationBudget` visit per
    list and per reached row, including on a cache hit. Keep the budget's existing typed
    limit code. Evidence comes from `data/load.rs::load_data_fn`,
    `data/runtime.rs::DataMemo`, `data/runtime.rs::DataSourceIdentity`, and
    `expression/iteration.rs::IterationBudget`.
13. **Project errors from one typed source.** Define the eleven specified `dm.list.*`
    codes in one Darkmatter catalog. Every detail record carries `source: file` and
    `property: string` (RFC 6901 pointer). Declare `row: number` and `id: string` for
    row-related records, `key: string` and `reason: string` for field and shape errors,
    `document: file` for caller context, and `trail: file[]` and `limit: number` for the
    applicable recursion records. Schema and expression failures retain typed causes.
    Use a named property for a missing-key error while placing its source at the row or
    declaration that could supply it. The obsolete registered `kind: sequence` with only
    `list:` points at `/list` and advises `sequence:` for execution or `kind: list` for
    a valid data list. Classify failed row shape, name, row-authored reserved key, and
    finished state as recoverable by `try`; reserved template keys and all declaration,
    root, requirement, template, recursion, policy, and budget failures propagate.
    Return slot/editor/passive pending outcomes through the existing channels. Evidence
    comes from `ExpressionError::is_recoverable_read_failure`,
    `report_diagnostics.rs::data_records`, and the specification's diagnostic table.
14. **Keep both locations through conversion.** Store authored row/field,
    template-field, and generated-row origins in `RenderedList`. Extend
    `trace.rs::LoadOrigin` with the list origin map. Translate returned-array paths for
    explicit `as` through the existing `dm.data.contract_mismatch` projection, and for
    destination validation through `report_diagnostics.rs::ExpressionProjector` and
    `data_locations`. Report the call as primary and original YAML as `data_location`.
    Use the authored row's index in the pointer and its one-based ordinal in detail.
    Descend through authored and literal-default subtrees where the source proves a
    token. Use the template declaration's value for expression-produced subtrees, and
    the row for generated values. A missing raw field uses the row; a failure in a
    referenced declaration uses that declaration's file. Evidence comes from the
    existing direct-load trace, `value_origin.rs::ExpressionOrigin`, and
    `data/locate.rs::SourceLocator`.
15. **Classify Claudine list routes before rendering.** A whole local YAML `kind: list`
    referenced from a Markdown sequence is a data source rendered by the shared
    renderer. A whole `kind: sequence` or unkinded `sequence:` wrapper used from
    Markdown stays on the existing runnable compatibility route. An offset or operator
    stays on the existing foreign-data route for all kinds. The shared authored renderer
    also serves direct YAML, whole formal references, and inline nested containers on
    the executable path. Preserve Claudine's retired-key diagnostic and remedy on
    executable routes, independently of the renderer's reserved-field code. Exclude
    `kind: list` from the three composition/sequence trigger negative match groups. The
    Markdown state-only checks and `composition.list_not_runnable` belong to
    `2026-11-26-markdown-sequence-states`; this plan adds no Claudine `composition.*`
    codes. Evidence comes from
    `sequence/source.rs::{is_formal_sequence,select_items,plan_referenced}`,
    `sequence/mod.rs::resolve_sequence_plan_with`, the three registration triggers, and
    the compatibility decision in `2026-11-26-markdown-sequence-states`.
16. **Type declarations rather than results in background work.** Extend
    `dmls/src/slot_jobs.rs` and `schemas/slots/observe.rs` with a declaration-only
    branch for literal local `load_data` with omitted or literal-null `as`, including
    its alias and a literal YAML format override. Read through the existing authorized
    source and parse memo. Do not evaluate recognized-list templates or check runtime
    requirements in the editor observation. Share the worker, limits, grant checks,
    watch reads, and installation freshness keys. A dynamic or remote list call remains
    provisional and never derives a list shape from raw values. Missing, denied,
    loading, and stale facts yield no list-specific warning. Preserve normal observation
    for ordinary data, including headerless behavior. Expose list facts through
    `DeclaredTypes` and the passive call checker as supplied data. Key facts by current
    document and call site, resolved file/buffer generation, and selected registration
    revision. For a root union keep alternatives; offer a known field across them and
    diagnose undeclared members only when every possible shape is closed and excludes
    the name. Evidence comes from `PropertyView::calls`,
    `slot_jobs.rs::observed_call_shapes`, `DeclaredTypes::with_observed_calls`,
    `call_precheck.rs::check_document`, and `providers/dsl.rs`.
17. **Describe raw row types conservatively.** Known generated fields and `name` have
    fixed non-null types. Treat each template key and host execution key as a completion
    candidate with unknown type unless another declaration proves a raw type for every
    allowed override. Keep schema-default fields optional in the returned shape; include
    each provable pre-conversion input type, and use unknown when coercion makes the
    written type indeterminate. Use the same lowering and conversion facts that the
    validator uses. A wholly external `$state` or an unresolved root arm leaves closure
    open and retains independently provable built-in and template keys. Do not resolve
    external state/imports for declaration inference. An unresolved imported member in
    an inline mapping remains a known key of unknown type. Explicit `as` always owns
    return typing. Evidence comes from `expression/scope/{projection,raw,shape}.rs`,
    `PreparedSequenceSchema::validate_step`, and the spec's type guarantees.
18. **Keep the two roster routes.** Leave `biscuit-terminal/docs/terminal-apps.yaml` as
    `kind: sequence` and leave its contents unchanged: ordered defaults make its
    `file: "{{slug}}.md"` render as intended. Change only the roster-facing type in ConEmu's `apps`
    declaration to a list of objects with required string `name`, optional `url`, and
    the roster's required OS enum array. Preserve `description` and `apps-supporting` as
    requirements and the existing `load_data` call. Do not edit
    `biscuit-terminal/docs/research/terminals/_fleet.md`: it already fails before this
    work (`Unknown function: dasherize` on `claudine sequence --dry-run`), and fixing
    the fleets is separate work. Replace the unbound map projection
    `"i => t.template"` with `::map apps`, which already binds `i`, and use `seq.name`
    in the two guards to match the current generated step overlay. Render optional URLs
    conditionally in the map so a missing roster URL is valid. Evidence comes from the
    actual three documents, `sequence/model.rs::StepState::to_value`, and
    `darkmatter/docs/inline/map.md`. The fleet reads `seq.intro`, `seq.name`, and
    `seq.file` and retains its whole-sequence reference.
19. **Use behavioral work counters and fixtures.** The specification calls for memo
    reuse and a nesting bound, with no timing threshold or platform-specific
    measurement. Use existing data runtime stats and iteration limits for deterministic
    assertions. Schedule no spike and no wider benchmark.

### Input Robustness Matrix

For each new validator, invalid shapes produce a located typed error, run no template or
action beyond the failure boundary, and publish no successful list, registration, or
editor fact. A passive pending result keeps its existing deferral. Use one edit per row
from a valid real-format fixture. Exercise the public API, with one accepted and up to
two refused invocations per CLI loader route for wiring.

- **List kind and rows:** the valid controls are a built-in list and a format 4 host
  sequence. The kind selector's absent, explicit null, wrong type, empty string, and
  unknown string return literal data in `load_data`. On a recognized kind, rows are
  required. Test absent, null, wrong type, a bad element among good ones, all bad
  elements, and an empty array. Empty array succeeds after declaration and caller
  checks. String shorthand and objects are accepted, including a field-level null in an
  otherwise valid row. Test name absence with and without a default, null, wrong type,
  and whitespace. Include an unknown root key and a present reserved key with a null
  value.
- **Declarations:** cover absent, null, wrong type, and empty inputs for `template` and
  the shared schema carrier. Absence omits the step. Empty mappings are accepted. Test
  blank references, a missing reference, bad union arms (mixed and all wrong), and an
  empty union. Built-in `$schema` adds the object-only rule. Test empty rows paired with
  bad declarations and unfulfilled requirements through the public renderer. Descriptive
  keys are opaque data.
- **Manifest and metadata:** vary the existing version validator with absent, null,
  non-integer (including `4.0`), 2, 3, 4, and a future integer. Format 2 remains
  cleanup-only; 3 and 4 admit their own bundles; the rest fail with the existing typed
  version or shape error. The optional `list-rendering` block is absent on a functioning
  ordinary kind. Null, wrong type, and an empty map fail. Exercise absent, null, wrong
  type, and blank `rows-property`, an undeclared row key, a non-array property
  declaration, and a multiple-kind claim. Exercise absent, null, wrong type, mixed and
  all-wrong elements, blank elements, duplicate elements, and empty arrays once for the
  shared key-list validator, with a valid and one bad case per other field. Test
  cross-field restrictions and version 3 with metadata. Validate through
  `VerifiedSnapshot` plus registration preparation for embedded and installed bytes.
- **YAML loader:** the source, manifest, and registration definer share the admitted
  YAML parse path for plain values. Pin duplicate-key, trailing/invalid content, a
  second document, and YAML's implicit-null spelling against the shared loader. Compare
  a valid parsed list with a local YAML data source using explicit `format`, and
  exercise unsupported tags on the existing data-loader route. Keep any separate
  Claudine sequence loader's existing parse-result tests and test its new whole-list
  route through its public entry point. Use identical duplicate- and second-document
  fixtures where the existing distinct loaders need coverage. Reuse existing tests for
  base options and ordinary formats.
- **Audit:** check load-bearing reads for `#[serde(default)]`, `Option<T>` that erases
  null, `filter_map(...as_str())`, `unwrap_or_default()`, and `.ok()`. Keep the authored
  shape through validation. For each matrix defect found in review, record the row and
  column outcomes in the implementation log.

### Wave 1

- [x] Version registrations
  - Admit and retain formats 3 and 4 through `manifest::read`, `bundle::attempt`,
    `admit_manifest`, `admit_installed_manifest`, and `VerifiedSnapshot::from_embedded`.
    Keep v2 cleanup separate. Extend the shipped manifest schema and the Simplified
    Schema YAML member envelope and build admission. Parse, validate, and index the
    format 4 metadata using Rule 10.
  - Exercise the manifest/metadata matrix and kind precedence with verified fixtures.
    Use realistic directories, matching digests, and the existing registration/companion
    test helpers. Keep this task out of `embedded.rs` and artifact generation.
- [x] Register list codes
  - Add the canonical code/detail declarations and `ListError` in
    `markdown/lists/error.rs`. Export the module once in `markdown/mod.rs`. Project a
    shared lifecycle `DiagnosticSnapshot` through `lifecycle/md_host.rs::MdDiagnostics`
    and have `cli/src/commands/compose/lifecycle.rs` retain the typed error at the
    failure event. Register the codes for composition reporting and denial in
    `compose/policy.rs`.
  - Add Claudine's adapter in Phase 4 and DMLS's editor consumer in Phase 5 using this
    catalog. Assert every public code's detail names and types, and ensure absent
    optional values project as null in the lifecycle envelope.

### Foundation checkpoint

- [x] Verify foundations
  - Regenerate shipped schemas from the root with `just shipped-schemas` after the wave
    joins. Run focused L1 filters for YAML kinds, member envelopes, and registration. Verify supported versions and typed fields through the public
    contracts before renderer work starts.

## Phase 2 — Render authored rows

### Wave 2

- [x] Define list declarations
  - Implement the source/owner types, policies, and shared structural checker. Add the
    shipped kind and embed it. Keep the built-in scope independent of host selection.
    For structural validation, collect all independently provable findings in source
    order. For live rendering, report the first failure in the order root, declarations,
    caller requirements, and authored row order. Build `PreparedList` with
    `schemas/resolve.rs` and existing slot substitution. Keep declaration structural
    checks callable without a resolver.
  - Export the shared raw and prepared types from the new module. Tests cover an empty
    list with a malformed declaration, a requirement that fails on an empty list, a
    reserved template key, and a valid empty template and state object.
- [x] Preserve read authority
  - Implement source-derived expression context, shared ordered guarded resolution, and
    schema import observations from Rules 5–7. Wire the existing `RegisteredHosts` and
    captured kind registry to the list resolution context builders in
    `compose/context/options.rs`, `schemas/slots/session.rs`, and
    `schemas/slots/evaluator.rs`. Keep registrations available independently of Markdown
    host selection, with installed and embedded views supplied at their normal request
    entry points.
  - Add grant tests proving a denied candidate is neither probed nor opened, including a
    missing candidate ahead of a winner, a denied schema import, and a memo hit
    available to an earlier caller. Keep one slot evaluation's budget and restricted
    scope through every callback. This task owns evaluator plumbing and the guard. It
    does not add the `load_data` list branch.

### Row rendering

- [x] Render formal rows
  - With both wave tasks complete, implement `PreparedList::render` in
    `markdown/lists/render.rs`. Accept a source-bound caller scope, row policy, and
    optional validation-only fields. Return ordered row maps with original ordinals and
    origins. Offer a recovery entry returning successful rows and authored row failures
    for Claudine's passive check. Enforce a strict atomic result in the ordinary entry.
    Prepare/evaluate each reached template string through
    `expression/prepared.rs::{prepare_value,evaluate_prepared}`, retaining typed values
    and original reasons. Apply the existing authored shell rule before any defaults.
    Use immutable original row overlays, including inside callbacks, and preserve
    escaped and nested literal values.
  - Move the existing ID algorithm and add a public reusable row-metadata allocator.
    Reserve iteration visits before the list and each row. Pass the shared budget into
    each template evaluation, keep the same active-source path through recursive reads,
    and restore it on every return.
  - L1 renderer tests compare full arrays for collisions `[a, a-2, a]`, punctuation
    fallback, multilingual input, generated types, overwritten defaults, null, native
    arrays/numbers, mixed text, ordered defaults (earlier, authored override, later
    reads unset), open and closed state,
    coercion/defaults on a copy, and source provenance for inline and moved
    declarations. Verify both successful and failed checks leave the caller map intact.

## Phase 3 — Use rendered lists in Darkmatter

### Wave 3

- [x] Wire data loading
  - Add the list branch in `expression/data/load.rs::load_data_fn` after the existing
    parse observation, and retain the existing bind memo for the ordinary path. Use raw
    YAML provenance from `data/parse.rs`. Keep request, policy, and `as` preparation
    order. Enforce cycle/depth on the active resolved source, including through a
    declaration slot, and keep the read observations accumulated before any late
    failure.
  - Implement `ExpressionError::List`, the recovery policy, and shared compose
    projection. Extend `expression/trace.rs::LoadOrigin`, `expression/data/locate.rs`,
    and `report_diagnostics.rs::ExpressionProjector` to resolve result indices and
    necessary ancestor paths back to authored source. Use the same origin path for an
    `as` conversion failure and a destination schema failure.
  - Add public compose tests in `darkmatter/lib/tests/l1/list_data.rs` and one CLI
    module in `darkmatter/cli/tests/l1/list_data.rs`. Cover one parse for a held source
    rendered under two outer contexts, typed failures with pointers, explicit `as`
    conversion, `try` fallback eligibility, effective format overrides, ordinary remote
    YAML with a recognized kind, pure template work and forbidden effects including a
    callback, guarded reads, read sets after failure, and deferral without fallback.
    Assert a two-file cycle, an eight-file success, a nine-file refusal, and shared
    visit exhaustion.
- [x] Wire YAML validation
  - Call the shared structural checker in
    `markdown/schemas/yaml_documents/mod.rs::YamlContract::validate` for the built-in
    list and selected registered list definitions. Keep the registered kind schema's
    genuine whole-document verdict on the validation route. Add CLI and LSP projection
    of typed findings with identical codes and locations from the raw source. Do not
    request editor facts in this task.
  - Add public library controls and structural matrix tests in
    `darkmatter/lib/tests/l1/list_yaml_validation.rs`, CLI wiring in the existing schema
    validate suite, and DMLS YAML-kind cases. Add `list` to the repository kind schema
    and its catalog.

### Darkmatter checkpoint

- [x] Verify Darkmatter
  - Join the wave, register the test modules in each existing `tests/l1/main.rs`,
    regenerate `just shipped-schemas`, and run focused L1 for both new routes, all
    `load_data_*` library suites, schema-slot grants, YAML validation, and DMLS YAML
    kinds. Check that ordinary data validation and its diagnostics are unchanged.

## Phase 4 — Use rendered lists in Claudine

### Wave 4

- [x] Encode Claudine metadata
  - Implement both inventories in `composition/registration/published.rs` and select
    them in `composition/schema/bundle.rs`, `cli/src/commands/registrations.rs`,
    `config/setup.rs`, and `doctor/registration.rs`. Build rows property `sequence` and
    key classifications from the existing reserved catalog and retired-key schema. Keep
    generated-field reservation and option partitioning consistent with
    `normalize.rs::parse_object_step` and `declarations.rs::template_shape`.
  - Use compiled inventory, digest checking, and locked writer as the source of
    verification. Test setup from a fresh home, a retained format 3 installation,
    explicit publication, setup and doctor after format 4, and the previous reader's
    manifest-version refusal. Preserve unrelated published files.
- [x] Classify list routes
  - Implement Rule 15 at `sequence/source.rs` and direct `resolve_sequence_plan_with`.
    For an authored whole list reference run the shared shape checks against the
    referenced file before templating. Keep the whole executable sequence and unkinded
    wrapper sources on their existing route and the offset/operator grammar unchanged.
    Add `kind: list` exclusions to
    `registration/{composition,inline-composition,sequence-document}.yaml` and use the
    same kind classification for DMLS sequence dispatch.
  - Project Darkmatter list errors in `composition/error/mod.rs`, its renderers, and
    `diagnostics/snapshot.rs::ClaudineDiagnostics`. Reuse the shared code/detail catalog
    at the snapshot selection point so a list cause takes precedence over a generic
    Claudine wrapper. Keep passive graph findings and run failures traceable to the same
    authored list source. This task owns routing and list diagnostics, leaving row
    assembly to the following task.

### Sequence assembly and verification

- [x] Assemble sequence plans
  - Replace the duplicate formal rendering in `sequence/formal.rs` and
    `declarations.rs::PreparedSequenceSchema` with shared preparation and rendering.
    Keep Claudine's inline-container `$schema` check timing. Feed the renderer's raw
    completed row back to the existing grammar and partitioner, with generated metadata
    handled as generated. Build the plan from shared IDs, positions, and authored
    ordinals. For the compatibility and executable routes preserve task option
    assessment and nested dispatch.
  - Update every formal caller: `sequence/mod.rs::resolve_sequence_plan_with`,
    `source.rs::plan_referenced`, `preflight/mod.rs` strict and recovering
    inline-container paths, `preflight/check.rs` root checking, and
    `preflight/inputs.rs::fill_template_default`'s consumer. Use the shared
    single-default evaluator for demand discovery and leave unavailable inputs deferred.
    Reuse prepared contracts only in the already-bounded unchanged-owner preflight cache
    with its dependency checks.
  - Thread prepared values and caller file records through
    `sequence/document.rs::{owner_values,prepared_owner_values}`, `CallerInputLayers`,
    and runtime prepare and launch in
    `cli/src/commands/wrap/sequence/{mod,iterate,container,jit}.rs`. Apply the
    prerequisite's isolated key set at the list caller adapter only (Rule 4). Freeze
    rows at launch preflight after `initialize`, reuse them on
    iterations and retries, and preserve passive structural recovery with authored
    locations.
- [x] Verify sequence parity
  - Add Claudine library and CLI L1 tests asserting full row equality across inline,
    moved whole built-in, and registered sequence data reads with matching inputs. Cover
    prepared setters and `initialize` writes, moved path origins, reserved/action keys
    before templates, explicit null, legacy `sequence_id`, nested task dispatch, named
    whole-file compatibility, foreign rows and passive recovery. Use the fixture
    provider and side-effect recorders without launching a real provider.
  - Regenerate shipped schemas after trigger and inventory changes. Run Claudine's L1
    tests for formal source/reference, sequence preflight, dry-run recovery,
    registration, task dispatch, and lifecycle. Exercise the typed requirement in a
    reachable `failure` handler and assert the original code and detail.

## Phase 5 — Observe declarations in DMLS

### Wave 5

- [x] Infer row shapes
  - Add a pure declaration-to-shape projection in `markdown/lists/` for the generated
    fields, templates, inline state declarations, union alternatives, and raw accepted
    types from Rules 16–17. Reuse `expression/scope` shapes and existing member
    exclusion semantics. Add an immutable supplied-facts field to the compose/call-check
    surface and thread it through `call_precheck.rs::check_document` and
    `DeclaredTypes`. Keep the explicit declared `as` type ahead of any list facts.
  - Test open, closed, union, nonlocal and imported declarations, raw coercible fields,
    and optional schema defaults. Use missing source paths in passive API controls to
    prove it neither probes nor evaluates them. Verify already-supplied facts type
    `slug` in a callback and enable the closed-shape misspelling finding.
- [x] Type lifecycle errors
  - Consume the shared code/detail declarations in
    `dmls/src/providers/{dsl,frontmatter}.rs` and `diagnostics/call_check.rs` for
    completion and validation of `err.code` and `err.detail`. Scope detail fields to the
    code narrowed by existing expression guard/refinement logic. With no single narrowed
    code, offer the union of known shared detail fields and avoid a false exclusivity
    diagnostic. Use the shared detail definitions in both hosts; Claudine's own
    state-only codes get their editor support in `2026-11-26-markdown-sequence-states`. For a directly tested equality on `err.code` in a
    lifecycle guard, narrow the associated branch's detail schema by that literal.
    Unknown `dm.list.*` literals and impossible fields under the narrowed guard use the
    existing expression-member diagnostic family.
  - Test completion of a list code, narrowed detail names and types, and an unknown
    shared code/detail under a known guard in an actual lifecycle expression. Test YAML
    list diagnostics without sequence-action completions for an invalid list carrying
    `sequence:`.

### Background publication

- [x] Publish editor facts
  - Extend the existing `SlotJob`/`SlotSnapshots` observation path rather than creating
    another worker. Collect literal call sites from current parsed expressions,
    including callback sites and uses outside whole-value frontmatter, with existing
    cancellation and source-buffer handling. Use the shared load plan and authorized
    parser to observe declarations only. Keep successful declaration facts even when
    runtime-only inputs would prevent rendering. Suppress the old observed-value shape
    substitution for those recognized list calls and their direct result properties.
    Treat untyped or unsupported list observations as provisional.
  - For open, changed, or missing files and resolution candidates, use
    `slot_jobs.rs::slot_reads` and the existing watch inputs. Invalidate on buffer, disk
    revision, permission, or registration change. Use current document generation,
    source version, and registered kind identity on install, so an older completion job
    cannot reintroduce stale shapes.
  - Add headless L1 coverage in `darkmatter/dmls/tests/l1/typed_list_editor.rs`, using
    `typed_load_data_editor.rs` and the slot-worker fixtures. Cover open and closed
    maps, typed and omitted `as`, alias, empty roster, missing, denied, edited and stale
    sources, buffer replacement, missed candidate created, and registration replacement.
    Assert no template handler was entered and that explicit run validation still
    reports the expected failure. Run focused DMLS and Darkmatter expression L1 tests
    after the wave joins.

## Phase 6 — Verify the rollout and document use

### Wave 6

- [x] Prove roster composition
  - Make the roster and ConEmu edits in Rule 18. Use the format 4 inventory and existing
    isolated-home fixtures to verify the live list read without using real providers or
    network. Supply `description="ConEmu OSC 9 subcommands"` and `apps-supporting=[]` as
    fixture inputs. Exercise the ConEmu `apps` inline prompt branch under the sequence
    overlay and assert roster rows include Wezterm and ConEmu, with the expected URLs
    and OS values. Dry-run the terminal fleet before and after and record both results
    in the implementation log without asserting either.
  - Keep a regression that proves an installed format 3 bundle can validate an ordinary
    `kind: sequence` while a format 4 installed bundle additionally renders it in
    `load_data`. Exercise a schema-root shadow and two competing registered definitions.
- [x] Document list behavior
  - Add `darkmatter/docs/topics/list-documents.md` with a minimal list, a Mermaid
    rendering flow, examples of template isolation and inherited read policy, typed
    lifecycle failure handling, and source locations. Update
    `docs/topics/{loading-data,host-registration,dmls,frontmatter-recursion}.md`,
    `docs/cli/{schema,data-contracts,compose}.md`, and the Darkmatter README. Add the
    `isolated` annotation to Simplified Schema's constraint documentation and its repo
    skill.
  - Update `claudine/docs/topics/{schemas,composition,flow-control/sequences}.md` and
    the Claudine README. Explain inline state lists, whole list references, whole
    sequence compatibility, and installed bundle upgrade order. Update the Darkmatter
    and Claudine repo skills and `darkmatter/docs/use-skills/{use-darkmatter,use-dmls}`
    and `claudine/docs/use-skills/use-claudine` from their canonical sources. Cover
    behavior in topics and point README overviews to them.
  - Document the operator sequence to upgrade Darkmatter and DMLS first and then run
    `claudine registrations publish`. Keep implementation and verification autonomous
    using the in-tree readers and fixture homes. Include both version paths and the
    exact requirement handler fields from the catalog.

### Rollout checkpoint

- [x] Verify and publish
  - Run root `just shipped-schemas` and check the generated outputs for all three
    schema-owning areas. Run `just test` and `just lint` from Simplified Schema,
    Darkmatter, and Claudine. Use the repository Test Toolkit and nextest. All added
    editor and provider coverage is headless L1. Use normal repo CI environment rules
    for the OS evidence, with portable paths and fixtures and no foreground windows.
    Preserve any root worktree changes that preceded this plan.
  - Run `just publish-skills` from Darkmatter and Claudine using the repository-built
    `md`. Check the published examples, including literal interpolation examples and
    loaded topic excerpts. Keep live registration publication out of the implementation
    session; the fixture verification covers it.
  - Compare every Definition of Done item to public-path evidence. Record rollout
    behavior, fixture results, and any implementation deviation in
    `./implementation-log.md` for the review after the phase. Check off the tasks, set
    the plan's `status` to `implemented`, and leave `phase` at 6. Leave the feature in
    its active directory.