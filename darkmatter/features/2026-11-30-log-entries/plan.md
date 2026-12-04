---
kind: plan
total-phases: 8
created: 2026-12-01
status: planned
phase: 8
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1: []
docs_updated_during_phase_1:
- darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_1:
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
skills_files_updated_during_phase_1: []
packages:
- biscuit-terminal
- claudine
- claudine-cli
- darkmatter
- darkmatter-cli
- darkmatter-lsp
source_files_during_phase_2:
- claudine/cli/tests/l1/error_renderer_corpus.rs
- claudine/lib/generated/shipped.json
- darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
- darkmatter/features/2026-11-30-one-error-renderer/corpus/13-inline-undeclared-property/doc.md
- darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.py
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/lib.rs
- darkmatter/lib/src/markdown/schemas/embedded.rs
- darkmatter/lib/src/user_events/classification.rs
- darkmatter/lib/src/user_events/classification_table.rs
- darkmatter/lib/src/user_events/mod.rs
- darkmatter/lib/src/user_events/record.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/user_event_records.rs
- darkmatter/schemas/partials/classification.yaml
- darkmatter/schemas/partials/user-event.yaml
docs_updated_during_phase_2:
- darkmatter/docs/use-skills/use-darkmatter/library.md
- darkmatter/README.md
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
- darkmatter/features/2026-11-30-log-entries/plan.md
- darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.md
docs_created_during_phase_2:
- darkmatter/docs/errors/user-events.md
skills_files_updated_during_phase_2:
- darkmatter/docs/use-skills/use-darkmatter/library.md
- .claude/skills/darkmatter/SKILL.md
source_files_during_phase_3:
- claudine/lib/generated/shipped.json
- darkmatter/cli/src/commands/schema/validate.rs
- darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/overlay/schema.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/frontmatter.rs
- darkmatter/dmls/src/providers/mod.rs
- darkmatter/dmls/tests/l1/main.rs
- darkmatter/dmls/tests/l1/user_event_templates.rs
- darkmatter/justfile
- darkmatter/lib/build.rs
- darkmatter/lib/examples/user_event_catalog.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/frontmatter.rs
- darkmatter/lib/src/markdown/mod.rs
- darkmatter/lib/src/markdown/schemas/embedded.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/lib/src/user_events/authoring.rs
- darkmatter/lib/src/user_events/catalog.rs
- darkmatter/lib/src/user_events/embedded_templates.rs
- darkmatter/lib/src/user_events/inventory_check.rs
- darkmatter/lib/src/user_events/mod.rs
- darkmatter/lib/src/user_events/record.rs
- darkmatter/lib/src/user_events/template/expressions.rs
- darkmatter/lib/src/user_events/template/mod.rs
- darkmatter/lib/src/user_events/template/schema.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/user_event_authoring.rs
- darkmatter/lib/tests/l1/user_event_catalog.rs
- darkmatter/lib/tests/l1/user_event_templates.rs
- darkmatter/lib/tools/user_event_inventory.py
- darkmatter/schemas/partials/user-event-template.yaml
- darkmatter/schemas/user-event-template.trigger.yaml
- darkmatter/user-events/agent/plan-capped/event.md
- darkmatter/user-events/condition/undefined-untyped/event.md
- darkmatter/user-events/internal/bug/event.md
- darkmatter/user-events/interpolate/not-allowed/event.md
- darkmatter/user-events/interpolate/undefined-untyped/event.md
- darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
- darkmatter/lib/tests/l1/shipped_schema_corpus.rs
- darkmatter/dmls/tests/l1/type_scope_ownership_guard.rs
docs_updated_during_phase_3:
- darkmatter/README.md
- darkmatter/docs/errors/user-events.md
- darkmatter/features/2026-11-30-log-entries/plan.md
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/darkmatter/SKILL.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
- .claude/skills/darkmatter/testing.md
source_files_during_phase_4:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/user_event_occurrences.rs
- claudine/lib/src/composition/lifecycle/context/tests.rs
- claudine/lib/src/composition/lifecycle/executor/tests/binding_contract.rs
- claudine/lib/src/composition/lifecycle/executor/tests/conditions_control.rs
- claudine/lib/src/composition/lifecycle/executor/tests/event_time_interpolation.rs
- claudine/lib/src/composition/lifecycle/executor/tests/recovery.rs
- claudine/lib/src/composition/report_diagnostics/warning.rs
- claudine/lib/src/diagnostics/snapshot/tests.rs
- darkmatter/cli/src/output/mod.rs
- darkmatter/cli/tests/l1/main.rs
- darkmatter/cli/tests/l1/user_event_occurrences.rs
- darkmatter/dmls/src/diagnostics/call_check.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/mod.rs
- darkmatter/dmls/src/diagnostics/user_events.rs
- darkmatter/dmls/src/overlay/analysis.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/providers/collections.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/tests/fixtures/mapping_only_corpus/baseline.json
- darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
- darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
- darkmatter/dmls/tests/l1/file_interpolate_option.rs
- darkmatter/dmls/tests/l1/frontmatter_response_contracts.rs
- darkmatter/dmls/tests/l1/lsp_session.rs
- darkmatter/dmls/tests/l1/main.rs
- darkmatter/dmls/tests/l1/mapping_only_corpus.rs
- darkmatter/dmls/tests/l1/undeclared_member.rs
- darkmatter/dmls/tests/l1/user_event_occurrences.rs
- darkmatter/lib/src/findings/sink.rs
- darkmatter/lib/src/lifecycle/context.rs
- darkmatter/lib/src/lifecycle/preflight/tests.rs
- darkmatter/lib/src/markdown/compose/call_precheck.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/expression/member_check.rs
- darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
- darkmatter/lib/src/markdown/compose/member_sites.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
- darkmatter/lib/src/user_events/catalog.rs
- darkmatter/lib/src/user_events/interpolation.rs
- darkmatter/lib/src/user_events/mod.rs
- darkmatter/lib/tests/l1/diagnostic_projection.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/report_diagnostics.rs
- darkmatter/lib/tests/l1/shared_diagnostics.rs
- darkmatter/lib/tests/l1/user_event_occurrences.rs
- darkmatter/lib/tests/l1/user_event_templates.rs
- darkmatter/user-events/condition/undefined-untyped/event.md
- darkmatter/user-events/interpolate/undefined-untyped/event.md
docs_updated_during_phase_4:
- claudine/docs/topics/error-architecture.md
- darkmatter/README.md
- darkmatter/docs/errors/user-events.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
- darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/darkmatter/SKILL.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
source_files_during_phase_5:
- biscuit-terminal/lib/src/components/status_block.rs
- biscuit-terminal/lib/tests/l1/status_block_parity.rs
- darkmatter/cli/src/commands/compose.rs
- darkmatter/cli/src/output/mod.rs
- darkmatter/cli/src/output/report.rs
- darkmatter/cli/tests/l1/context_construction_guard.rs
- darkmatter/cli/tests/l1/main.rs
- darkmatter/cli/tests/l1/user_event_timestamps.rs
- darkmatter/dmls/src/capabilities.rs
- darkmatter/dmls/src/providers/code_actions.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/semantic_tokens.rs
- darkmatter/lib/examples/user_event_gallery.rs
- darkmatter/lib/src/findings/presentation/entry.rs
- darkmatter/lib/src/user_events/mod.rs
- darkmatter/lib/src/user_events/presentation.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/user_event_gallery.rs
- darkmatter/lib/tests/l1/user_event_presentation.rs
docs_updated_during_phase_5:
- biscuit-terminal/docs/components/status.md
- darkmatter/README.md
- darkmatter/docs/errors/user-events.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
- darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_5:
- darkmatter/features/2026-11-30-log-entries/gallery.md
skills_files_updated_during_phase_5:
- .claude/skills/biscuit-terminal/components.md
- .claude/skills/darkmatter/SKILL.md
- darkmatter/docs/use-skills/use-darkmatter/library.md
source_files_during_phase_6:
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/runtime_state/tests.rs
- claudine/lib/src/composition/types.rs
- darkmatter/cli/src/commands/compose/combined.rs
- darkmatter/cli/src/render_style.rs
- darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
- darkmatter/dmls/src/diagnostics/call_check.rs
- darkmatter/dmls/src/diagnostics/codes.rs
- darkmatter/dmls/src/diagnostics/document_events.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/mod.rs
- darkmatter/dmls/src/diagnostics/named_types.rs
- darkmatter/dmls/src/diagnostics/nested_span.rs
- darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs
- darkmatter/dmls/src/diagnostics/observed.rs
- darkmatter/dmls/src/diagnostics/slots.rs
- darkmatter/dmls/src/diagnostics/yaml_document.rs
- darkmatter/dmls/src/overlay/collections.rs
- darkmatter/dmls/src/overlay/expressions.rs
- darkmatter/dmls/src/providers/collections.rs
- darkmatter/dmls/src/providers/diagnostics.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
- darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
- darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
- darkmatter/dmls/tests/l1/current_member_diagnostics.rs
- darkmatter/dmls/tests/l1/document_user_events.rs
- darkmatter/dmls/tests/l1/incremental_graph_equivalence.rs
- darkmatter/dmls/tests/l1/main.rs
- darkmatter/dmls/tests/l1/recursive_schema_editor.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/dmls/tests/l1/repository_contexts.rs
- darkmatter/dmls/tests/l1/typed_load_data_editor.rs
- darkmatter/dmls/tests/l1/user_event_occurrences.rs
- darkmatter/dmls/tests/l1/yaml_document_session.rs
- darkmatter/lib/examples/user_event_gallery.rs
- darkmatter/lib/src/findings/sink.rs
- darkmatter/lib/src/markdown/compose/expression/call_check.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
- darkmatter/lib/src/markdown/compose/mod.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/value_origin.rs
- darkmatter/lib/src/markdown/lists/error.rs
- darkmatter/lib/src/markdown/reference/errors.rs
- darkmatter/lib/src/markdown/reference/mod.rs
- darkmatter/lib/src/markdown/reference/validate.rs
- darkmatter/lib/src/markdown/types.rs
- darkmatter/lib/src/user_events/catalog.rs
- darkmatter/lib/src/user_events/document.rs
- darkmatter/lib/src/user_events/document_reference.rs
- darkmatter/lib/src/user_events/document_schema.rs
- darkmatter/lib/src/user_events/embedded_templates.rs
- darkmatter/lib/src/user_events/mod.rs
- darkmatter/lib/tests/l1/document_data_events.rs
- darkmatter/lib/tests/l1/document_reference_events.rs
- darkmatter/lib/tests/l1/document_schema_events.rs
- darkmatter/lib/tests/l1/document_user_events.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_positions.rs
- darkmatter/lib/tests/l1/load_data_diagnostics.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/reference_malformed_inclusions.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/lib/tests/l1/section_site_guard.rs
- darkmatter/lib/tests/l1/user_event_catalog.rs
- darkmatter/user-events/body/empty/event.md
- darkmatter/user-events/code-block/unknown/event.md
- darkmatter/user-events/collection/invalid-type/event.md
- darkmatter/user-events/collection/not-iterable/event.md
- darkmatter/user-events/collection/untyped-source/event.md
- darkmatter/user-events/data/ambiguous/event.md
- darkmatter/user-events/data/invalid-option/event.md
- darkmatter/user-events/data/invalid-type/event.md
- darkmatter/user-events/data/malformed/event.md
- darkmatter/user-events/data/not-allowed/event.md
- darkmatter/user-events/data/unsupported/event.md
- darkmatter/user-events/directive/invalid-option/event.md
- darkmatter/user-events/directive/malformed/event.md
- darkmatter/user-events/directive/not-allowed/event.md
- darkmatter/user-events/directive/unclosed/event.md
- darkmatter/user-events/directive/unknown/event.md
- darkmatter/user-events/directive/unopened/event.md
- darkmatter/user-events/expression/arguments/ambiguous/event.md
- darkmatter/user-events/expression/arguments/invalid-type/event.md
- darkmatter/user-events/expression/arguments/invalid-value/event.md
- darkmatter/user-events/expression/arguments/missing/event.md
- darkmatter/user-events/expression/arguments/too-many/event.md
- darkmatter/user-events/expression/invalid-type/event.md
- darkmatter/user-events/expression/malformed/event.md
- darkmatter/user-events/expression/not-allowed/event.md
- darkmatter/user-events/expression/runaway/event.md
- darkmatter/user-events/expression/unknown/event.md
- darkmatter/user-events/frontmatter/malformed/event.md
- darkmatter/user-events/heading/conflict/event.md
- darkmatter/user-events/heading/invalid-value/event.md
- darkmatter/user-events/image/empty/event.md
- darkmatter/user-events/image/malformed-url/event.md
- darkmatter/user-events/image/missing-file/event.md
- darkmatter/user-events/image/unsupported/event.md
- darkmatter/user-events/internal/bug/event.md
- darkmatter/user-events/link/deprecated/event.md
- darkmatter/user-events/link/empty/event.md
- darkmatter/user-events/link/malformed-url/event.md
- darkmatter/user-events/link/malformed/event.md
- darkmatter/user-events/link/missing-anchor/event.md
- darkmatter/user-events/link/missing-file/event.md
- darkmatter/user-events/list/cycle/event.md
- darkmatter/user-events/list/empty/event.md
- darkmatter/user-events/list/invalid-type/event.md
- darkmatter/user-events/list/invalid-value/event.md
- darkmatter/user-events/list/malformed/event.md
- darkmatter/user-events/list/missing/event.md
- darkmatter/user-events/list/not-allowed/event.md
- darkmatter/user-events/list/runaway/event.md
- darkmatter/user-events/list/unknown/event.md
- darkmatter/user-events/parameters/invalid-type/event.md
- darkmatter/user-events/parameters/invalid-value/event.md
- darkmatter/user-events/parameters/malformed-path/event.md
- darkmatter/user-events/parameters/missing-file/event.md
- darkmatter/user-events/parameters/missing/event.md
- darkmatter/user-events/parameters/removed/event.md
- darkmatter/user-events/parameters/unknown/event.md
- darkmatter/user-events/schema/conflict/event.md
- darkmatter/user-events/schema/cycle/event.md
- darkmatter/user-events/schema/empty/event.md
- darkmatter/user-events/schema/invalid-type/event.md
- darkmatter/user-events/schema/malformed-path/event.md
- darkmatter/user-events/schema/malformed/event.md
- darkmatter/user-events/schema/missing-file/event.md
- darkmatter/user-events/schema/not-allowed/event.md
- darkmatter/user-events/schema/not-approved/event.md
- darkmatter/user-events/schema/not-readable/event.md
- darkmatter/user-events/schema/unknown/event.md
- darkmatter/user-events/style/conflict/event.md
- darkmatter/user-events/style/deprecated/event.md
- darkmatter/user-events/style/empty/event.md
- darkmatter/user-events/style/invalid-type/event.md
- darkmatter/user-events/style/invalid-value/event.md
- darkmatter/user-events/style/unknown/event.md
- darkmatter/user-events/system/file/not-readable/event.md
- darkmatter/user-events/system/network/unreachable/event.md
- darkmatter/user-events/transclude/conflict/event.md
- darkmatter/user-events/transclude/cycle/event.md
- darkmatter/user-events/transclude/invalid-option/event.md
- darkmatter/user-events/transclude/malformed-path/event.md
- darkmatter/user-events/transclude/malformed-url/event.md
- darkmatter/user-events/transclude/missing-file/event.md
- darkmatter/user-events/transclude/missing/event.md
- darkmatter/user-events/transclude/not-approved/event.md
- darkmatter/user-events/transclude/not-readable/event.md
- darkmatter/user-events/transclude/not-ready/event.md
docs_updated_during_phase_6:
- claudine/docs/topics/error-architecture.md
- darkmatter/README.md
- darkmatter/docs/errors/user-events.md
- darkmatter/features/2026-11-30-log-entries/gallery.md
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
- darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
source_files_during_phase_7:
- claudine/cli/src/commands/compose/loop_run.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/prep_target.rs
- claudine/cli/src/commands/wrap/exec/spawn/semantic.rs
- claudine/cli/src/commands/wrap/harness_orch/attempt.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/output/error_report.rs
- claudine/cli/src/output/error_report/tests.rs
- claudine/cli/src/output/error_walker/tests.rs
- claudine/cli/tests/l1/dry_run_source_effects.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/docs/providers/dispatch-inventory.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/schema.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/error/user_events.rs
- claudine/lib/src/composition/error/user_events/tests.rs
- claudine/lib/src/composition/lifecycle/context.rs
- claudine/lib/src/composition/lifecycle/context/tests.rs
- claudine/lib/src/composition/lifecycle/executor.rs
- claudine/lib/src/composition/lifecycle/prep.rs
- claudine/lib/src/composition/lifecycle/runtime.rs
- claudine/lib/src/composition/lifecycle/tests/break_prep.rs
- claudine/lib/src/composition/looping/engine.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/preflight/tests.rs
- claudine/lib/src/composition/registration/published.rs
- claudine/lib/src/composition/report_diagnostics/failure.rs
- claudine/lib/src/composition/report_diagnostics/mod.rs
- claudine/lib/src/composition/report_diagnostics/tests.rs
- claudine/lib/src/composition/report_diagnostics/warning.rs
- claudine/lib/src/composition/schema/findings.rs
- claudine/lib/src/composition/schema/mod.rs
- claudine/lib/src/composition/schema/tests.rs
- claudine/lib/src/composition/schema/translate.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/diagnostics/discovery/tests.rs
- claudine/lib/src/diagnostics/mod.rs
- claudine/lib/src/diagnostics/snapshot/tests.rs
- claudine/lib/src/diagnostics/user_events.rs
- claudine/lib/src/diagnostics/user_events/tests.rs
- claudine/lib/src/harness/audit.rs
- claudine/lib/src/harness/error.rs
- claudine/lib/src/harness/shell.rs
- claudine/lib/src/harness/shell/tests.rs
- claudine/lib/src/reporting/mod.rs
- claudine/lib/src/signals/hub.rs
- claudine/lib/src/signals/project.rs
- claudine/lib/src/signals/sink.rs
- claudine/lib/src/stream/reporting/tests.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/invalid_trigger_findings.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/user_event_migration.rs
- darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
- darkmatter/dmls/tests/l1/main.rs
- darkmatter/dmls/tests/l1/user_event_migration.rs
- darkmatter/lib/examples/user_event_gallery.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/config/load.rs
- darkmatter/lib/src/config/load/error.rs
- darkmatter/lib/src/config/load/reference.rs
- darkmatter/lib/src/config/registration.rs
- darkmatter/lib/src/config/registration/bundle.rs
- darkmatter/lib/src/config/registration/manifest.rs
- darkmatter/lib/src/config/registration/selection.rs
- darkmatter/lib/src/lifecycle/context.rs
- darkmatter/lib/src/lifecycle/executor.rs
- darkmatter/lib/src/lifecycle/executor/host.rs
- darkmatter/lib/src/lifecycle/executor/tests.rs
- darkmatter/lib/src/lifecycle/md_host.rs
- darkmatter/lib/src/lifecycle/md_host/tests.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
- darkmatter/lib/src/markdown/compose/link_resolve.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
- darkmatter/lib/src/markdown/compose/setters.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/schemas/slots/session.rs
- darkmatter/lib/src/markdown/types.rs
- darkmatter/lib/src/user_events/catalog.rs
- darkmatter/lib/src/user_events/classification.rs
- darkmatter/lib/src/user_events/classification_table.rs
- darkmatter/lib/src/user_events/document_schema.rs
- darkmatter/lib/src/user_events/embedded_templates.rs
- darkmatter/lib/src/user_events/execution.rs
- darkmatter/lib/src/user_events/migration.rs
- darkmatter/lib/src/user_events/mod.rs
- darkmatter/lib/tests/l1/document_reference_events.rs
- darkmatter/lib/tests/l1/document_schema_events.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_positions.rs
- darkmatter/lib/tests/l1/execution_user_events.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/user_event_catalog.rs
- darkmatter/lib/tests/l1/user_event_gallery.rs
- darkmatter/lib/tests/l1/user_event_migration.rs
- darkmatter/schemas/partials/classification.yaml
- darkmatter/user-events/agent/exited/event.md
- darkmatter/user-events/agent/launch-failed/event.md
- darkmatter/user-events/agent/malformed/event.md
- darkmatter/user-events/agent/missing/event.md
- darkmatter/user-events/agent/not-authorized/event.md
- darkmatter/user-events/agent/not-installed/event.md
- darkmatter/user-events/agent/out-of-credit/event.md
- darkmatter/user-events/agent/plan-capped/event.md
- darkmatter/user-events/agent/plan-capped/weekly/event.md
- darkmatter/user-events/agent/rate-limited/event.md
- darkmatter/user-events/agent/unknown/event.md
- darkmatter/user-events/agent/unsupported/event.md
- darkmatter/user-events/body/empty/event.md
- darkmatter/user-events/changes/missing/event.md
- darkmatter/user-events/changes/unexpected/event.md
- darkmatter/user-events/command/invalid-type/event.md
- darkmatter/user-events/command/invalid-value/event.md
- darkmatter/user-events/command/malformed-url/event.md
- darkmatter/user-events/command/malformed/event.md
- darkmatter/user-events/config/invalid-value/event.md
- darkmatter/user-events/config/malformed-path/event.md
- darkmatter/user-events/config/malformed/event.md
- darkmatter/user-events/config/missing-file/event.md
- darkmatter/user-events/directive/invalid-option/event.md
- darkmatter/user-events/directive/malformed/event.md
- darkmatter/user-events/expression/invalid-type/event.md
- darkmatter/user-events/expression/malformed/event.md
- darkmatter/user-events/expression/not-allowed/event.md
- darkmatter/user-events/frontmatter/malformed/event.md
- darkmatter/user-events/integration/always-true/event.md
- darkmatter/user-events/integration/ambiguous/event.md
- darkmatter/user-events/integration/conflict/event.md
- darkmatter/user-events/integration/malformed/event.md
- darkmatter/user-events/integration/missing-file/event.md
- darkmatter/user-events/integration/not-approved/event.md
- darkmatter/user-events/internal/bug/event.md
- darkmatter/user-events/interpolate/not-allowed/event.md
- darkmatter/user-events/lifecycle/conflict/event.md
- darkmatter/user-events/lifecycle/failed/event.md
- darkmatter/user-events/lifecycle/invalid-type/event.md
- darkmatter/user-events/lifecycle/invalid-value/event.md
- darkmatter/user-events/lifecycle/not-allowed/event.md
- darkmatter/user-events/lifecycle/removed/event.md
- darkmatter/user-events/lifecycle/unknown/event.md
- darkmatter/user-events/loop/never-ends/event.md
- darkmatter/user-events/output/empty/event.md
- darkmatter/user-events/output/invalid-value/event.md
- darkmatter/user-events/output/missing/event.md
- darkmatter/user-events/output/unchanged/event.md
- darkmatter/user-events/parameters/ambiguous/event.md
- darkmatter/user-events/parameters/invalid-type/event.md
- darkmatter/user-events/parameters/invalid-value/event.md
- darkmatter/user-events/parameters/malformed-path/event.md
- darkmatter/user-events/parameters/missing-file/event.md
- darkmatter/user-events/parameters/missing/event.md
- darkmatter/user-events/parameters/removed/event.md
- darkmatter/user-events/schema/invalid-type/event.md
- darkmatter/user-events/schema/malformed-path/event.md
- darkmatter/user-events/schema/malformed/event.md
- darkmatter/user-events/schema/missing-file/event.md
- darkmatter/user-events/schema/not-approved/event.md
- darkmatter/user-events/schema/not-readable/event.md
- darkmatter/user-events/sequence/conflict/event.md
- darkmatter/user-events/sequence/invalid-type/event.md
- darkmatter/user-events/sequence/missing-file/event.md
- darkmatter/user-events/sequence/missing/event.md
- darkmatter/user-events/sequence/not-allowed/event.md
- darkmatter/user-events/session/conflict/event.md
- darkmatter/user-events/session/context/low/event.md
- darkmatter/user-events/session/incomplete/event.md
- darkmatter/user-events/session/interrupted/event.md
- darkmatter/user-events/session/runaway/event.md
- darkmatter/user-events/session/timed-out/event.md
- darkmatter/user-events/shell/allowlist/malformed/event.md
- darkmatter/user-events/shell/allowlist/missing-file/event.md
- darkmatter/user-events/shell/failed/event.md
- darkmatter/user-events/shell/malformed/event.md
- darkmatter/user-events/shell/not-approved/event.md
- darkmatter/user-events/shell/timed-out/event.md
- darkmatter/user-events/system/file/not-allowed/event.md
- darkmatter/user-events/system/file/not-readable/event.md
- darkmatter/user-events/system/file/not-writable/event.md
- darkmatter/user-events/system/network/error-response/event.md
- darkmatter/user-events/system/network/failed/event.md
- darkmatter/user-events/system/network/slow/event.md
- darkmatter/user-events/system/network/unreachable/event.md
- darkmatter/user-events/system/program/launch-failed/event.md
- darkmatter/user-events/transclude/missing-file/event.md
docs_updated_during_phase_7:
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/topics/error-architecture.md
- darkmatter/README.md
- darkmatter/docs/errors/user-events.md
- darkmatter/features/2026-11-30-log-entries/gallery.md
- darkmatter/features/2026-11-30-log-entries/implementation-log.md
- darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
---

# Log entries implementation plan

## Summary and Definition of Done

Give Darkmatter, Claudine, and DMLS one shared classification and one prepared message per user-event occurrence. Establish the legacy renderer first, prove the new record on interpolation, add the multi-target entry, migrate the remaining producers, then switch the public contract in one phase. Each increment leaves an executable gallery and passing focused checks. See [the functional spec](./spec.md).

- Every in-scope typed producer supplies a registered classification and validated facts. A single finished occurrence provides its UTC time, text, evidence, and immediate cause to the machine report, lifecycle, and human presentation. Catalog failures preserve the original facts, verdict, and exit status.
- Terminal and browser entries show the same message and evidence in the rectangle frame. `md --timestamps` enables the local header time. Claudine human entries include it. DMLS preserves ranges, related positions, and protocol severity, and serves Markdown or plain text according to client capabilities.
- Darkmatter and Claudine preserve their output envelopes, ordering, routine records, and execution behavior. Repository examples, selectors, schemas, host metadata, and DMLS checks switch with the public record. Tests prove the successful and denied warning, exact and prefix matching, passive uncertainty, source ownership, and the template fallback.
- The gallery shows the twelve baseline problems, representative events from each migration group, parent-template selection, and the terminal, HTML, data, and lifecycle views. The implementation log records the generated artifacts, validation results, and the rendered samples available for final review.

## Phase 1 — Darkmatter renderer baseline

### Necessary Rules

- **Run slices 0 through 3 in this plan.** Phases 1 and 2 enact the two increments of `2026-11-30-one-error-renderer`. Phases 3 through 7 deliver the internal record, renderer, and migration groups. Phase 8 switches all public readers together. The current checkout has the slice 0 spec and corpus, while `FindingPresentation::finding_blocks`, `md`'s top-level `main`, and Claudine's `try_render_block_report` still use different layouts. The finalized log-entries spec assigns storage and handler execution to separate work and reserves stream and handler entries for slice 4. Keep those systems outside this plan. Carry the future levels in the component's type so those features can reuse it. Each phase proceeds on its technical checkpoint, with human review after Phase 8.
- **Keep the registry in Darkmatter.** Add `darkmatter/lib/src/user_events/classification.rs`. Use a single declarative Rust table that expands to `Classification` and nested enums, canonical spelling, exact parsing, segment access, and the raisable and prefix tables. Use `PlanCapped(Option<PlanWindow>)` with `FiveHour` and `Weekly`, and the same optional-kind shape for the other seven explicitly raisable parents in the draft. Grouping nodes have a prefix type and cannot construct a `Classification`. Provide `Classification::as_schema() -> String`, `Classification::as_str()`, `FromStr` for exact classification parsing, and `ClassificationPrefix::matches(Classification)`. Generate the three lists in bytewise lexical order and verify the draft fixture by set and the committed output byte for byte. Prefix matching compares whole segments. Derive `code`, `type`, `subtype`, and `kind` from the enum and serialize the full code as a string. Draft 3 has 29 types, 161 leaves, eight raisable parents, and 206 prefix nodes. The eight parents are `agent/not-authorized`, `agent/plan-capped`, `integration/not-approved`, `schema/not-approved`, `session/runaway`, `session/timed-out`, `shell/not-approved`, and `transclude/not-approved`. Use the [draft tree](./mappings/alt-mapping.yaml) as the spelling authority and the [stand-in schema](./classification.yaml) as the baseline parity fixture. Track producer reachability separately from registration. Published suggestions are reachable codes for that command or lifecycle host. The complete registry still exports planned nodes.
- **Use typed raising sites as the migration authority.** Use the [draft 2 crosswalk](./mappings/d-author-tree.md) for producer discovery. Translate its paths to draft 3, including `expression/arguments/*`, `collection/*`, `image/unsupported`, `sequence/missing` with `key: name`, and `frontmatter/malformed` for a YAML parse failure in a sequence. Split wrapper codes from the typed cause and operation. Preserve the wrapper as a separate event only where its selected failure says something distinct from its cause. Keep `dm.check.not_checked`, configuration notices and informational defaults, skipped symlink notices, editor context availability, and cancellation report context in their existing contracts. Keep the hash results and slot bookkeeping outside the event registry, as listed in the crosswalk. Apply the same distinction to output-width and comparable delivery notices in `darkmatter/cli/src/output/mod.rs`. Do not use message matching or generic author-facing catch-alls. `internal/bug` is for an actual invariant failure, including an unclassified registered producer reaching an invariant boundary. Require exhaustive typed mappings for producers with finite variants.
- **Use the subtype that matches the observed behavior.** `UnknownRootCandidates::push_first` and `unknown_identifiers::reconcile` in `darkmatter/lib/src/markdown/compose/` keep the first observation per root per document and reconcile against the final effective values, caller input records, and schema. Preserve that winner and deduplication. Classify interpolation observations as `interpolate/undefined-untyped` and predicate observations as `condition/undefined-untyped`. Use the typed site in `member_sites.rs` for the same split on undeclared members. Use `interpolate/not-allowed` for a genuinely unavailable registered host binding, carrying the host and reason. `RegisteredHostProfile::analysis_globals` in `darkmatter/lib/src/config/registration.rs` declares those roots with `Availability::Unavailable` and produces `HOST_RUNTIME_ONLY_CODE`. The declared roots therefore fall outside the undefined-untyped classification. Keep DMLS's lexical proof, quick fixes, and diagnostic range. Set `detail.certain: false` for passive predictions, and use `consequence` for an observed recovery only. Route `dm.expression.unknown_error_code` through `expression/unknown` with `what: error-code`. `darkmatter/dmls/src/diagnostics/codes.rs` defines it for invalid selector literals.
- **Extend the draft with the live list producers.** Add the type `list`. For `ListErrorCode::InvalidRoot`, map `Missing` to `list/missing`, `UnknownKey` and `WrongRowsKey` to `list/unknown`, and the null or wrong-type rows value to `list/invalid-type`. For `InvalidName`, use `list/missing`, `list/empty`, or `list/invalid-type` for missing, blank, or null/wrong-type. Map `InvalidDeclaration` through its typed schema cause to `schema/*`, using `list/malformed` for a malformed list declaration. `InvalidRow` is `list/invalid-type`. `ReservedField` and `TemplateShell` are `list/not-allowed`. `Requirement` and `State` are `list/invalid-value`, with `position` distinguishing requirements from finished state and the underlying problem in structured detail. `TemplateExpression` uses its typed `expression/*` classification. `Cycle` is `list/cycle` and `Depth` is `list/runaway`. Preserve pointer, row, ID, key, reason, limit, referenced declaration, and typed cause wherever present. `ListErrorCode::ALL`, `ListReason`, and `ListError::with_reference` in `darkmatter/lib/src/markdown/lists/error.rs` establish these inputs. They arrived after the inventory and already reach `MdDiagnostics`, policy help, and DMLS `KnownCodes`. Register the nine additional list leaves listed here without renaming source vocabulary unrelated to this feature.
- **Capture occurrence facts once.** Put `EventFacts`, `EventSeverity`, `UserEvent`, `UserEventCause`, `EventLocation`, `EventTrailFrame`, and `EventRelated` under `darkmatter::user_events`. `EventFacts` accepts typed producer detail implementing `Serialize`, an optional severity override, a producer severity for fallback, and an observation time supplied by the producer. Use the typed warning or failure severity already known at the producer when a missing or malformed template prevents reading its default. Keep the validated fact value and display evidence with the occurrence, with a shared memoized `Arc<UserEvent>` from `EventOccurrence::finished()`. Keep the occurrence handle out of legacy diagnostic equality and serialization. Attach the handle to `Diagnostic` and `LifecycleErrorInfo` through existing report and failure boundaries. Build it where the warning or typed failure is first reported, once the original source and selection are available. Clone the handle across delivery paths. Keep serialized events free of cache state, excerpt, byte span, and identity. Keep `FindingKey`, `FindingSink` merge order, and warning identity independent of the new text, code, or timestamp. Enrich display evidence at the existing placement boundary before finishing the occurrence. `ComposeReport`, `FindingSink::push`, and `LifecycleErrorInfo::to_value` currently consume different projections of the same facts.
- **Make the wire shape explicit.** Put `classification.yaml` and `user-event.yaml` in `darkmatter/schemas/partials/` and register them in `markdown/schemas/embedded.rs::SHIPPED_SOURCES`. Define `event_facts`, `user_event_cause`, and `user_event` as closed schemas sharing the same fact fields. Require `code`, `type`, `subtype`, `severity`, `at`, `trail`, `related`, and the closed per-template `detail` object in runtime facts. Require `title` and `message` only on finished records. Template facts and authored examples use the cause's facts schema. Finish that cause with its own template before publishing it inside the parent record. Omit unavailable optional values. Errors and warnings require origin and disposition. Actionable info and debug supply both. Routine info and debug omit both. Store observation and retry values as `chrono::DateTime<Utc>` internally and write RFC 3339 UTC with `SecondsFormat::AutoSi` and `Z` in the shared serialization path. `UserEventCause` has its own classification and detail and no nested cause. Match `DiagnosticSource`'s one-based positions. Preserve the current `TrailFrame::Host` group and sequence nouns as `frame: group` and `frame: sequence`, alongside `task`, `included`, and `iteration`, and preserve the host's property path. Carry the iteration's original zero-based index or key as `label` and its source as `collection`. `site_trail` and `task_field_trail` in `claudine/cli/src/commands/document_check/tasks.rs` already emit those distinct nouns and properties. This extends the draft schema to keep evidence the current reports publish.
- **Keep failure selection and record identity distinct.** Darkmatter's `ComposeHost::fail` reports through `ReportSink::failure` or its early terminal route, while `MdDiagnostics::select` currently recognizes only `ListError`. Extend the selected failure with the existing blocking diagnostic occurrence, including a `warn` promoted by policy, or the leading failure diagnostic for that error. For a multi-problem error choose the first stopping finding in its existing report order. Claudine continues to call `select_effective_diagnostic` and `next_registered_cause` in `claudine/lib/src/diagnostics/discovery.rs`. Classify the selected typed failure and one registered cause, then use the same selected occurrence in the report's failure slot and `err`. A report that previously showed the nested problem puts it under the selected occurrence's `cause` where they describe the same failure. Independent findings still have their own slots in the original order. Use the existing `CheckFailed` collected report with its stopping-failure footer. A preflight prediction and a later observation are separate occurrences, even when classification and comparable facts match.
- **Calculate retry data at observation.** Take the later of a parsed absolute reset and `at + delay`. Reject malformed timestamps and negative or overflowing durations. Omit the field when neither input is usable. `claudine/lib/src/diagnostics/registry/codes.rs` already publishes `reset_at` and `retry_after_ms`. Use the typed provider limit and auth signals as the source of `5-hour`, `weekly`, and specific auth kinds. Use the explicitly raisable parent for an unspecified window or auth reason. Daily is outside draft 3. Preserve the retry executor's wait cap, safety margin, and existing policy. Keep any on-disk or wire `DiagnosticSnapshot` versions separate from new `err` fields. `lifecycle/envelope.rs` documents snapshot version tolerance and `2026-07-10-logging-refactor` owns storage.
- **Ship a checked inventory.** Put author-owned templates at `darkmatter/user-events/<prefix>/event.md`. Generate `darkmatter/lib/src/user_events/embedded_templates.rs` with sorted literal `include_str!` calls, one per template. Add a standard-library-only `darkmatter/lib/build.rs` that reads the ordered inventory keys from that generated file, compares its paths with a deterministic directory traversal and the shared classification prefix table, rejects duplicates, non-kebab-case segments, symlinks and out-of-tree entries, and emits `rerun-if-changed` for the tree, inventory and source files. The check rejects a valid new template missing from the generated file and a deleted file named in it. The build script handles inventory structure using the shared Rust prefix table. Literal includes make template edits visible to the source-input planner described in `docs/cicd/test-inputs.md`. Use `cargo` workspace builds and source distribution, as `markdown/schemas/embedded.rs` already uses area-level `include_str!` and `release-plz.toml` ships binaries with registry publication disabled. Put the semantic verifier and classification schema generator in `darkmatter/lib/examples/user_event_catalog.rs`. Use the Python standard library in `darkmatter/lib/tools/user_event_inventory.py` to regenerate the literal includes directly from `darkmatter/user-events`. `just user-event-catalog --write` runs that script before it builds and runs the Rust example in schema-write mode. `--check` builds and runs the Rust example against the compiled sources and committed schema. Build errors name the write recipe, which works with an outdated inventory because its first step has no Rust build dependency. The root `scripts/shipped_schemas.py` already uses Python for repository-local generation. Use `darkmatter/lib/tests/l1/user_event_catalog.rs` for required semantic checks against embedded sources.
- **Use the trigger path and a passive catalog authoring validator.** Add `darkmatter/schemas/user-event-template.trigger.yaml` and `darkmatter/schemas/partials/user-event-template.yaml`. Bind `match: { $path: '../user-events/**/event.md' }` relative to the trigger's directory, which is the rule in `simplified-schema/lib/src/triggers/matcher.rs`. The trigger applies the closed envelope and accepts the template's `$schema` as declaration data. Use the matched trigger identity in `DarkmatterSchemas::prepare_site_schema` to prevent `authored_document_schema` from layering it as an ordinary document schema. Call the same passive `PreparedTemplate::parse` from the `md schema validate` Markdown route and the DMLS overlay. Admit a single closed inline `detail` declaration, fixed shared facts, and an `example` that selects its own template. Validate `example.detail` with that declaration. Reject schema imports, slots, eager file rules, and defaults that would read, evaluate, or rewrite facts. Prepare the embedded catalog once with `OnceLock` using Darkmatter's shipped schema resolver. Reuse the resolved template schema for authoring validation and runtime facts. Compare inherited field definitions in both directions with `simplified_schema::is_definition_subtype_with_definitions` and check presence independently. For inheritance, require the same normalized type/constraints and presence for each inherited detail field using the resolved SimplifiedSchema definitions, and permit new fields. Prefix completion presents only fields with compatible type and presence across every selected descendant. `KnownCodes`, `StackEvent::error_codes`, and the existing trigger resolver supply the editor integration points.
- **Restrict the parser before evaluation.** Reuse `ExpressionFinder` and the normal expression parser and evaluator with an `EvaluationLookup` that exposes only schema-declared facts. Admit field and constant-index reads, immutable literals, and pure operators, including ternary and short-circuit operators. Refuse calls, mutation, dynamic lookup keys, disallowed roots, and unknown members using the existing expression scope projection in a full AST walk before execution, including unchosen branches, spread operands, and indexes. Permit optional declared facts to be absent. Reuse the compose directive and code-region scanners to reject active directives, executable fence metadata and embedded tree markers. Allow plain fences as literal code examples. Parse title as plain single-line text and the body using `fold_markdown_to_document`. Give each expression a unique inert marker absent from template text. Admit substitutions only inside text and inline code nodes, then replace the markers once by literal values in the parsed tree. Reject slots in link destinations, HTML, fence info, or other structural positions during passive preparation. Serialize the body with Renderable's Markdown lowering and use that same tree for HTML and terminal. Strip control characters and normalize value newlines to spaces before insertion, preserving punctuation and literal backticks. This relies on the shared scanner in `compose/interpolation/rewrite.rs`, `expression::evaluate`, and the Markdown lowering's text and code escaping, and avoids any call into document composition. An unexpected evaluation or preparation failure gives the code as title and the literal Markdown `The message for this event could not be prepared.` Keep all original facts and existing display redaction. Show admissible detail as escaped literal text through the same redactor. Never generate a second user event or lifecycle action for the fallback.
- **Use one entry component and two title sources.** `darkmatter::user_events::LogLevel` has the eleven names in the spec. Adapt the shared frame in `biscuit-terminal/lib/src/components/status_block.rs` with `StatusBlock::rectangle_marker()`, `body_nodes(Vec<RenderNode>)`, and a structured header with a trailing time slot. Keep `StatusState` and its default icon header for existing callers. Map Error, Warn, and Info to its Error, Warning, and Info colors. Use Gray500 for Debug, Green500 for Handler, Gray600 for HumanInTheLoop, Purple700 for ToolCall and McpCall, Violet500 for Thinking, Blue500 for HookEvent, and Green500 for FinalOutput. Render one filled `■` cell and a thick left `┃` bar sharing a color. Use title plus classification as the main header and add severity text ahead of the title in plain output. Wrap the right-aligned time onto a separate right-aligned line when it and the main header exceed a finite width. For unlimited width append it with a single gap. Use `chrono::Local` and `h:mmam` / `h:mmpm` without a leading zero and with lowercase suffix. Darkmatter already depends on `chrono`, and `StatusBlock::to_render_node` supplies the normal styled layout. Use `findings/presentation/mod.rs`'s source link builder with `biscuit_file::PathIdentity` for comparison, normalized display spelling, and destination-specific `OutputOptions`. Links originate in structured evidence. Build `Location`, optional excerpt, and related evidence as nodes. Place the primary source evidence after the template's opening paragraph, before possible causes and remedies. Use a single authored line and proven caret. Never reconstruct excerpts by opening files or treating transformed text as authored. The Phase 1 legacy adapter uses its existing severity and code in the same frame.
- **Keep cutover changes together.** Until Phase 8, expose `UserEvent` in tests, verification, and the gallery. Commands and lifecycle code selectors keep legacy codes, fields and public presentation. At cutover replace classified slots with the finished record, preserving one stdout value and empty stderr for parsed `md` data invocations. Keep Claudine dry-run report/preview streams and JSON envelope. Repeatable `--deny` values select exact raisable codes on the existing command's allowed surface. `--allow` retains named recoveries and host allowances, as `parse_selector` accepts only deny for diagnostic codes. Preserve policy-only selectors for routine notices outside the registry. Expand former split selectors in repository callers to their full replacement set, using an explicit disjunction for lifecycle exact-code guards. Keep named recovery selectors, including `missing-hyperlinks`. Keep `untyped-map-variables` and `untyped-filter-variables` separate by the typed directive site. An exact `collection/untyped-source` denial, even under `--allow all`, covers both and conflicts with each named allowance. A named allowance exempts only its own site under deny-all. `POLICY_REGISTRY` and `ResolvedPolicy::blocking_policy` currently distinguish those recoveries by separate dotted codes, so record recovery identity independently from classification. Update `darkmatter/cli/src/args/policy.rs`, `BlockingPolicy`, `ReportSink`, `output/command.rs`, `darkmatter/cli/schemas/output/`, `LifecycleErrorInfo::to_value`, `darkmatter/schemas/partials/error.yaml`, Claudine's `CodeSpec` and host publication, and DMLS `KnownCodes`. For registered foreign hosts, continue to read their declared external code metadata through the existing host path. The shared `Classification` registry is for Darkmatter and Claudine. `RegisteredHostProfile::error_codes` exists so DMLS can handle a host it does not link. Publish the new built-in host metadata with the existing generated artifacts. Give `handle:` consumers the prefix schema and matching API without adding registration or dispatch.
- **Serve editor hovers from the published occurrence.** Read supported formats from `textDocument.hover.contentFormat` in `dmls/src/capabilities.rs::ClientProfile::from_initialize`, honoring the first supported Markdown or plain-text preference and defaulting the diagnostic hover to plain text. In `router.rs::refresh_diagnostics`, retain prepared user events with the version and range of diagnostics the server actually publishes. Replace the per-document set on refresh and clear it on close. `Router::hover` reads that set at the current version, preferring the narrowest matching range and using publication order for ties. Use the current hover provider when no current event covers the position. Keep the existing plain-text protocol `message`, source range, related information, severity, and code action data. The publisher currently sends the computed diagnostics once and `Router::hover` calls an independent provider, so the retained occurrence lets the hover reuse the same text without reparsing or evaluating the document.
- **Map reference and heading failures from typed evidence.** Assign `::file`, `::code`, prologue, and epilogue to `transclude`, Markdown link to `link`, image to `image`, task target to `sequence`, schema declaration to `schema`, and schema-typed input to `parameters`. A well-formed miss or found-elsewhere result takes its namespace's missing-file code. A malformed reference takes `transclude/malformed-path`, `schema/malformed-path`, `parameters/malformed-path`, `link/malformed`, `image/malformed-url`, or `sequence/invalid-type` for those sites. Use `transclude/malformed-url` for bad transclusion URL syntax. Use `transclude/not-approved/rejected` for remote policy denial and `transclude/not-approved/non-interactive` for disabled remote or missing approval in that run. An established unreadable file takes `transclude/not-readable` or `schema/not-readable` on their respective surfaces and `system/file/not-readable` on the other surfaces. Preserve the typed cause and the written reference. `ReferenceIssue`, `FileRefFailure`, and the draft tree distinguish these cases. `normalize/types.rs::StructureIssueKind::MultipleH1` takes `heading/conflict`. `HierarchyViolation`, `SkippedLevel`, and `LevelOverflow` take `heading/invalid-value`. Preserve the issue list order and source and `NormalizationError::LevelOverflow`'s target, count, title, and prospective level.
- **Split Claudine's schema and execution wrappers at their typed source.** Keep `ValidationProblemCode` on `DroppedOptional` where `composition/schema/mod.rs` and `composition/schema/translate.rs` discard a value, alongside existing source and stage. Map type mismatch to `parameters/invalid-type`, failed constraints to `parameters/invalid-value`, and file-contract failures through the reference rule. Add `consequence: dropped` to all three. A `CheckFailed` selects the existing stopping failure and keeps each report finding. `ComposeFailed` takes the classified Darkmatter cause. `InlinePromptDirectiveFailed` takes its classified cause or `directive/malformed` for a cause-free authored directive failure. Use `system/file/not-writable` for baseline-stamp I/O, `frontmatter/malformed` for authored parse failure, and `internal/bug` for a violated stamping invariant. Use `sequence/missing` with the authored `key` for missing name, executable or root, `lifecycle/conflict` for multiple actions, and `lifecycle/not-allowed` for wrong placement. Use `shell/not-approved/rejected` for explicit denial or blacklist and `shell/not-approved/non-interactive` when no approver is available, including dry run. `claudine/lib/src/composition/error/mod.rs` defines the wrappers, `ShellApprovalFailure`, and `TaskGuardFailure`. Preserve their selection and runtime outcomes.
- **Add precise classifications for generic network and filesystem wrappers.** Use `system/network/slow`, `system/network/error-response`, and `system/network/unreachable` for `ClaudineError::HttpError` timeout, HTTP error response, and connection error in that order. Register `system/network/failed` for a request failure where none is established. Use the construct's malformed-URL code at an owned reference site and register `command/malformed-url` for the generic `ClaudineError::UrlError` arm. Use `system/file/not-readable` or `system/file/not-writable` for `ClaudineError::Io(PermissionDenied)` with a proven operation. Register `system/file/not-allowed` for the generic case with no operation evidence. `claudine/lib/src/error.rs::ClaudineError::code` currently erases these distinctions under `io.network` and `io.permission_denied`. The added leaves use the draft's shared mistake words and preserve the evidence the raising site has.
- **Use deterministic verification with no spike.** No decision depends on elapsed time. Use the existing nextest L1 suites, packaged fake provider, injected timestamp at the occurrence boundary, width-bounded profiles, work counters for effects/reads, and HTML fragment assertions. The slice 0 corpus explicitly requires no real terminal or provider, and the log-entries spec names no performance threshold. Use `just test-slice` during iteration, one slice per host, and the scoped `just build`, `just test`, and `just lint` recipes for checkpoints. The final integration uses the normal per-OS CI cells and repository evidence reuse. Keep new validation inside existing L1 coverage. New integration modules go in each existing `tests/l1/main.rs` because the relevant manifests disable automatic test discovery. Feature-area samples stay gallery inputs. Tests use recognized reads and committed test fixtures to run from nextest archives. Keep work in the starting worktree.

### Wave 1

- [x] Rectangle marker
  - In biscuit-terminal, implement the opt-in `StatusBlock` rectangle marker on the existing terminal tree path. Check plain and color profiles, equal marker/bar color, the inherited body indent, and the original default header in `status_block.rs` tests.
- [x] Authored excerpts
  - In Darkmatter's `expression/diagnostics.rs`, add an in-process display-only excerpt beside `Diagnostic`. Build it in `report_diagnostics.rs` and reference construction from retained source and proven positions. Update placement helpers and `findings/sink.rs` so adopting or overriding a location keeps only matching evidence. Use an existing offset or a shared line index per source. Cover wide characters, tabs, narrow widths, an authored line with no column, and an externally supplied value with a file-only location.

### Wave 2

- [x] Shared finding frame
  - After Wave 1, add `findings/presentation/log_entry.rs` and feed it legacy `Diagnostic` plus captured display context. Integrate `FindingPresentation` and `ReferencePresentation` in `findings/presentation/{generic,reference}.rs`. Use the record's message/hint and the current related, reference, location, task, and skipped-check context. Keep the existing non-terminal presentation active. Use the existing path and `LinkStyle` helpers and literal nodes for author-controlled content.

### Wave 3

- [x] Darkmatter delivery
  - Route `darkmatter/cli/src/main.rs`, `output/report.rs::failure_records`, `commands/compose.rs::{report_compose_diagnostics,render_reference_report,render_reference_warnings}`, `commands/compose/{combined,lifecycle}.rs`, `commands/render.rs`, `commands/trigger_findings.rs`, `commands/schema/validate.rs`, `commands/clean.rs`, and reference findings from `validate refs` and `graph --validate` through the frame. Preserve collection rows, notice handling, early-failure ordering, and current marking for already-delivered findings.
  - Run the first nine slice 0 corpus cases as fixed-width plain CLI snapshots. Compare pre/post status and streams and representative canonical data envelopes. Add focused proof for `md render`, the combined reference/check path, source attribution, and one early lifecycle failure followed by cleanup. Run `cd biscuit-terminal && just test` and `cd darkmatter && just test` from the repository root in separate invocations.

## Phase 2 — Claudine baseline and classification

### Wave 4

- [x] Claudine projection
  - Move record construction for shared typed document errors into `claudine/lib/src/composition/findings.rs` from `claudine/cli/src/commands/document_check/mod.rs` and `preview.rs`. Keep each caller's task/site attribution, filters, preflight checks, and fallback-footer decision at the caller. Reuse Darkmatter `error_diagnostics` and `warning_diagnostics` for their types and the existing dropped-optional finding for Claudine's `DroppedOptional` payload.
  - Use this projector and the common renderer in `main.rs::render_top_level_error`, `output/error_walker.rs`, `commands/compose/loop_run.rs::emit_compose_warnings`, `commands/schema_interactive/mod.rs::emit_dropped_optional_warnings`, and `commands/document_check/mod.rs::{emit,render_preflight_report}`. The existing callers from `wrap/composition/{pipeline,preflight}.rs`, `wrap/harness_orch/loop_control/error_routing.rs`, `wrap/sequence/jit.rs`, and `commands/sequence.rs` continue to own dispatch timing and already-emitted suppression. Use `CompositionError::CheckFailed`'s collected findings once and retain the existing wrapped error for selection.
- [x] Registry and record
  - Implement the shared registry and `EventFacts`/`UserEvent` shapes with a compiled `as_schema()` golden check and shared fact schemas. Keep this work in Darkmatter's new module and schema partials so it can run alongside Claudine projection. Test path syntax, all draft prefix/raise cases, the added list paths, segment boundaries, serde fields and omissions, one-level cause, and time normalization.

### Wave 5

- [x] Baseline gallery
  - Run all twelve corpus cases through the documented routes, using the existing test fixture builders and fake provider. Update the existing slice 0 `corpus/gallery.py` and `corpus/gallery.md` with fixed-width plain entries, data probes, exact exit statuses, and stable path normalization. Cover `inline-compose`, real successful warnings, preflight once-only output, and unchanged lifecycle `err.*` in automated focused cases. Run `cd claudine && just test` and focused Darkmatter registry and frame tests. Record the slice 0 gallery as the comparison baseline for Phase 5.

## Phase 3 — Embedded templates and passive checks

### Wave 6

- [x] Catalog embedding
  - Add the generated inventory, build checks and reproducible generator. Add templates for `interpolate/undefined-untyped`, `interpolate/not-allowed`, `condition/undefined-untyped`, `internal/bug`, and the `agent/plan-capped` gallery example. The parent cap template's own example raises `agent/plan-capped` and its gallery child raises `agent/plan-capped/weekly` using the parent. Leave the five-hour path and the rest of the provider migration to Phase 7. Start with explicit active registrations for interpolation and the condition proof. Enable the catalog coverage check against the active set after every migration group.
- [x] Restricted templates
  - Implement `PreparedTemplate::parse`, longest-match schema selection, and the restricted evaluator in `darkmatter/lib/src/user_events/template/`. Reuse the paths, schema, and evaluation rules above. Prove rejection in dead branches, direct and nested calls, active interpolation, known forbidden roots, unknown reads, URL slots, inline HTML, directives, and imported declarations. Prove triple-brace escapes stay literal. Prove a literal malicious name stays literal across Markdown, terminal, and browser. Prove examples with missing and populated optional facts, closed schemas, inheritance, fallback, and shared memoization.

### Wave 7

- [x] Authoring integration
  - After the catalog and parser interfaces exist, add the trigger and shared passive schema route through `DarkmatterSchemas::prepare_site_schema` and `darkmatter/cli/src/commands/schema/validate.rs`. Integrate syntax, template member checks, and completion in `darkmatter/dmls/src/{overlay/schema.rs,diagnostics/frontmatter.rs,providers/frontmatter.rs}` using the source map for located errors. A template's expressions see the facts schema only. Report an invalid declaration or example as `schema/malformed` with its field path and failure detail, a parse failure as `expression/malformed`, an unknown field as `expression/unknown`, and a forbidden operation as `expression/not-allowed`. Use the legacy diagnostic adapters until cutover. A lifecycle expression continues to see the legacy public `err` catalog through Phase 7. Use an in-process test of `PreparedTemplate::parse` plus one CLI and one DMLS round trip for authoring wiring. Check that parsing, editing, and ordinary schema validation do not execute template expressions or add to a compose read set.

### Wave 8

- [x] Required verifier
  - Add embedded-catalog L1 verification and `just user-event-catalog --check` and `--write` entry points in `darkmatter/justfile`. Check every path, declaration, example, deepest-template selection, child inheritance, and the committed classification schema. Use a located failure listing from the catalog verifier. Run the existing shipped schema generation from the root with `just shipped-schemas` after registering the schema partials. Keep catalog semantics in required L1 without a new CI job.

### Input robustness matrix

For the event-template frontmatter loader and the trigger envelope this feature reads, every invalid shape yields a located error, executes no template or document code, and publishes no event or partially prepared catalog. The runtime fallback preserves the original occurrence and is tested separately. Exercise field validators through the public passive preparation result. Use the real interpolation template as the control and make one edit per case. Cover each field validator once and give each other field using it one control and one invalid value.

- `title` and `severity` are required scalar fields. Test missing, YAML null (`title:`), wrong type, empty and whitespace-only text on the string validator. An unlisted severity is invalid. The evaluated title must also be nonempty and single line. Optional facts are omitted only when absent. Explicit null is invalid for all optional facts and detail fields unless a detail declaration explicitly admits null.
- The `$schema`, `detail` declaration, and `example` are required mappings. Test absent, null, whole-value wrong type, empty declarations, unknown keys, and missing detail closure. A deliberately empty closed `detail` declaration and `{}` detail value are valid for a template with no class-specific facts. A required declared detail property still fails when omitted. The verifier derives `type`, `subtype`, `kind`, and default `severity` and supplies empty `trail` and `related` when omitted from an example. Explicit empty lists are valid. Test wrong element, every element wrong, whole-list wrong type, and explicit null once on the list validator and wire it to both lists with controls. `example.code` must be raisable and select that precise template, and `at` must parse as a timestamp. `cause`, when supplied, has the same field rules and no nested cause. Test additional prototype fields placed in `example`, including `title` and `message`.
- Use `markdown/frontmatter.rs::parse_yaml_map_rejecting_duplicates` for event frontmatter, and the existing trigger loader in `simplified-schema/lib/src/triggers/envelope.rs` for trigger YAML. Cover duplicate keys including inside detail, malformed or trailing frontmatter YAML, a second document, and permitted YAML quoting and comments once per loader. A Markdown body outside the closing frontmatter fence is the message. Verify a missing closing fence and actual trailing content inside frontmatter independently. On the existing trigger envelope use a control path plus null, wrong-type and empty `$path` examples through matched validation, reusing existing loader tests for covered document shapes. The generated Rust inventory is compile input. Test a missing asset, unregistered path, duplicate key and stale inventory at the build checker boundary.
- Spawn `md schema validate` once per control and for a representative malformed template and wrong detail type. Assert file and field location, no evaluation, and no successful event. Run the same passive detail validator against a DMLS in-memory edit. Inspect `serde(default)`, `Option<T>`, `filter_map`, `unwrap_or_default()`, and `.ok()` uses in these loaders for conflated or discarded input. Keep the closed-schema tests independent from the Markdown grammar tests.

## Phase 4 — Prove interpolation end to end

### Wave 9

- [x] Darkmatter occurrence
  - Capture `name`, optional `suggestion`, optional `member` and `declared_type`, authored `site`, and observed `consequence` from the typed warning paths in `unknown_identifiers.rs`, `member_sites.rs`, and `context/report.rs::ComposeWarning`. Use the authored name as `name` and keep the suggestion optional. The runtime root warning currently supplies the name without a suggestion. Put observation and display evidence on the shared occurrence, with `WarningIdentity` and `FindingKey` unchanged. Make policy stops use the very same warning already placed in the report. Exercise `blocked_diagnostics` and `ComposeHost::fail` through a test of the new projection. Keep legacy CLI envelopes and handler views in the live route.

### Wave 10

- [x] Claudine occurrence
  - Use the Darkmatter occurrence from the projector in `composition/findings.rs`, `document_check/preview.rs`, and `compose/loop_run.rs`. Apply the existing dry-run, real-run, silent, and lifecycle selection filters before delivery. Prove real compose, inline-compose, and a sequence task report the same classified facts where those facts are equally established. Use the fake provider and assert it launches on the successful warning, and that the relevant dry-run routes retain their recorded exit outcomes.
- [x] Editor occurrence
  - In `dmls/src/providers/dsl.rs` and `diagnostics/frontmatter.rs`, derive typed facts from the existing `UndeclaredPropertyFinding`, predicate context, and member finding. Preserve the span and code-action adapters, and prepare only from proven passive evidence. Compare the finished record in a focused test and confirm that potential findings carry `certain: false`. Reuse the Phase 3 passive schema helper for template fact completion. Leave the public diagnostic code and hover unchanged until cutover.

### Wave 11

- [x] Shared occurrence proof
  - For the authored `nmae` example, verify successful compose and `--deny all` both keep `severity: warn`. Check equal `at`, code, title, message, detail, and evidence between machine and lifecycle projections of the stopping occurrence. Exercise an earlier warning followed by a distinct failure, a supplied value without an authored line, and a proved source column. Force a prepared-template evaluation error using test-only injected template data and verify one delivery, unchanged run outcome and lifecycle timing, and a literal fallback. Run the catalog verifier and the focused `just test-slice` modules in Darkmatter and Claudine in sequence.

## Phase 5 — Multi-target log entry

### Wave 12

- [x] Structured status frame
  - Extend `StatusBlock` with structured body and header methods. Keep the header and body tree usable by Terminal and Browser rendering. Place the timestamp using visible columns measured with the existing width utility, reserve the marker/bar width, and verify at narrow widths, on a plain profile, on a color profile with OSC 8, and with width unlimited. Keep the old header default and the width of existing callers. Test lists, links, code blocks, excerpts, severity text and all implemented level colors. Use `NO_COLOR` and per-stream capability settings.
- [x] Timestamp plumbing
  - Carry the timestamp setting through the resolved output environment to human diagnostics, with a private test input until cutover. Add global `--timestamps` in `darkmatter/cli/src/args/` at cutover. Reuse the event's UTC `at` when printing the local time. The flag applies only to log entries on their destination stream. Test unchanged data and Markdown stdout, including a parsed data error with zero stderr. Inject a known timezone offset at the render boundary for snapshot tests and keep production on `chrono::Local`.

### Wave 13

- [x] Entry and gallery
  - Put `LogEntry` in `darkmatter/lib/src/user_events/presentation.rs` and reuse the Phase 1 adapter's evidence builder. Lower the body and frame through the common Renderable tree for terminal and HTML. Serialize the existing `UserEvent` for data and offer plain and Markdown views for DMLS. Reuse `dmls/src/capabilities.rs` and `router.rs::hover` to choose the client's hover format at cutover. Provide one test for Markdown and one for plain client preferences, preserving position, related locations, and severity in the protocol objects.
  - Add `darkmatter/lib/examples/user_event_gallery.rs` with a fixed clock, deterministic local offset and width, and terminal, HTML, JSON and `err` views of each example. Generate `./gallery.md` with the warning, the denied warning, the fallback, the capability parent/child cases, and the authored and supplied source cases. Link the slice 0 comparison by its feature directory name. Assert that every entry uses the rectangle marker, that values stay inert, and that a supplied source without an authored position has no excerpt. Run the scoped terminal and Darkmatter L1 tests and review the HTML fragment structure in-process.

## Phase 6 — Migrate document diagnostics

### Wave 14

- [x] Document producer migration
  - Migrate `parameters`, `frontmatter`, `body`, `schema`, `expression`, `condition`, `directive`, `transclude`, `collection`, `data`, `link`, `image`, `heading`, `code-block`, `style`, and `list`. Extend separate typed projectors beneath `darkmatter/lib/src/markdown/compose/report_diagnostics.rs` for the types it already owns. Wire `findings/reference.rs`, `markdown/reference/validate.rs`, `schema_validation/`, `markdown/schemas/`, `markdown/lists/error.rs`, `normalize/types.rs`, and `dmls/src/diagnostics/{frontmatter,observed,slots,codes}.rs`. Keep `FindingSink` ordering, per-document identity, `ReferenceIssue` candidate evidence, supplier attribution, schema problems and pointers, default provenance, related locations, and existing approval details. Verify grouped reports and DMLS code actions still find the same spans.
  - Use each typed schema problem and each normalization issue as one event in existing validation order. Apply the reference and heading rules from Phase 1. Map invalid slot result contracts through `schema/*` and a failed slot's typed evaluation through `expression/*`. Keep richer typed causes where the current wrapper carries only display text. Keep authority with the actual check. Have DMLS consume the passive outcome.
### Wave 15

- [x] Document event templates
  - Write the active templates and their closed detail schemas in the corresponding template directories, using the classification and crosswalk above. For reference templates retain the exact spelling, candidate paths, property, failure discriminator, and proven origin in detail or evidence. Reuse the facts captured in the existing reference check.
  - Use `name`, `property` for authored paths or pointers, `expected_type`, `actual_type`, `file` with role-specific names for distinct files, and `via` for frontmatter, `with`, setter, or parent. Preserve structured former values such as grants and data positions under declared detail. Supply one finite fixture per typed split and one representative example per active template. Add a gallery section for the document group and show the related-location and multi-problem entries in the established report order.

### Wave 16

- [x] Document checkpoint
  - Regenerate the inventory and run `just user-event-catalog --check`, the scoped Darkmatter and Claudine L1 slices, and the gallery. Confirm the public output still matches the baseline except for previously verified frame changes. Confirm all document producers have a typed placement, including data loaders, alternate host input paths, and DMLS-only issues. Keep any established reference identity and approved-read metadata observable at the next boundary.

## Phase 7 — Migrate execution diagnostics

### Wave 17

- [x] Lifecycle producer migration
  - Migrate `shell`, `lifecycle`, `loop`, `command`, `config`, `integration`, and `sequence`. Use the typed stages and causes in `darkmatter/lib/src/lifecycle/{executor,md_host}.rs`, `markdown/compose/report_diagnostics.rs`, `config/registration/`, `claudine/lib/src/composition/error/mod.rs`, `composition/lifecycle/`, and `composition/sequence/preflight/`. Move Claudine schema and document wrapper branches to the typed Darkmatter projections from Phase 6. Apply the Phase 1 rules for wrappers and approval. Preserve typed validation problems for dropped optional values at the two source modules named there.
- [x] Provider producer migration
  - Migrate `agent`, `system`, `session`, `output`, `changes`, and `internal` in `claudine/lib/src/{error.rs,diagnostics/}` and `claudine/cli/src/{output/error_report.rs,commands/wrap/exec/spawn/semantic.rs,commands/wrap/harness_orch/loop_control/error_routing.rs}`. Preserve the existing provider attribution, cause selection, retry state, redaction, public-stream behavior through this phase, and run-control outcomes. Project typed runtime signals once and share their occurrence between live and final reporting. Keep raw output, tool calls, thinking, hooks, and final session prose on existing routes. Use `agent/rate-limited` for a short throttle, `agent/plan-capped[/5-hour|/weekly]` for the account window, `agent/out-of-credit` only for typed billing exhaustion, and `agent/exited` for a provider's nonzero exit without a narrower signal. The native exit classifier, `ProviderLimitKind`, and Claudine's existing registry expose the terminal and transient branches.
  - Apply the Phase 1 rule for generic network and filesystem errors. Carry a verified operation, reason, and path in the classified facts.
### Wave 18

- [x] Execution event templates
  - Write the execution templates using the classified inputs above and the draft crosswalk. Keep severity defaults independent of stopping policy. Finish the provider cap and auth parent templates plus the weekly child override, with the five-hour child inheriting the cap parent. Use the same detail types and presence for inherited fields. Update the parent-inheritance gallery case to use the five-hour child after adding the weekly override. Extend the deterministic gallery with retry timing, an uncertain preflight case, a dropped optional input, and selected failure/cause pairs. Keep planned system detections and passive always-true/always-false checks without producers, consistent with the draft tree's later-detector comments.

### Wave 19

- [x] Migration completeness
  - Join the two producer paths and templates. Regenerate the inventory, classification schema, and gallery. Make the crosswalk used by the cutover test cover the live Darkmatter diagnostic constants, DMLS code table, `ListErrorCode::ALL`, and Claudine `CodeSpec` registry with exact replacements or the routine-record cases listed in Phase 1. Test each catch-all's typed split through the owning report/failure boundary, including `composition.failed`, `dm.reference.failure`, `dm.compose.failure`, unclassified compose warnings, and `io.network`. Verify no typed production variant falls through to a message-based category. Run the embedded catalog verifier and scoped L1s in both areas, and assert that both public surfaces still emit their legacy codes and fields together.

## Phase 8 — Switch the public contract

### Wave 20

- [ ] CLI lifecycle cutover
  - Activate the finished occurrence for human diagnostics, every classified machine diagnostic slot, and the selected lifecycle `err` projection at the same integration checkpoint. Make `md` use `--timestamps` and Claudine show timestamps in its user entries. Keep early reporting and existing stream routes. Convert legacy selectors and update exact CLI code suggestions, help, recovery maps, and declared report schemas. Use `ReportSink` and the command envelope serializer in `darkmatter/cli/src/output/command.rs`, and Claudine's `document_check` emit path and `render_top_level_error` for delivery. Test two problems in report order, four `md` data formats, Markdown stdout, lifecycle `failed`/`failure` and cleanup ordering, and preserved run verdicts. Keep `DiagnosticSnapshot` for its existing persistence and wire users, and retire public aliases from `err` and report schemas. Remove the transitional old-code/projector fields used exclusively for switched readers once those readers compile with the public record.
- [ ] Editor and hosts
  - After the public field shape from Phase 1 is available, update the built-in host error inventories and DMLS `overlay/{error_codes,event_views,hosts}.rs`, `diagnostics/{codes,frontmatter}.rs`, `providers/frontmatter.rs`, configuration filters, and hover dispatch. Feed DMLS from the generated classification and prepared template schemas for the active surface. Preserve exact conditions, completion of derived fields, and independent `err` and `err.cause` proof. For `err.type` alone expose the intersection of reachable detail, and further narrow when `err.subtype` or `err.kind` is proved. Keep the current `KnownCodes` fallback for external host metadata. Test code filters, completion, bad and out-of-surface codes, common prefix fields, exact child-only fields, narrowing the cause separately, and hover content negotiation. Update `claudine/lib/src/composition/lifecycle/mod.rs::lifecycle_artifact` and `darkmatter/lib/src/lifecycle/host_profile.rs::lifecycle_artifact_with_errors`. Populate the existing host metadata envelope from the active catalog, supplying code and detail field names. DMLS resolves the types from its embedded templates. Verify generated artifacts and publication parity in the final checkpoint.
- [ ] Consumer migration
  - Update repository usages of retired codes and fields in active prompts, scripts, fixtures, and documentation. Use the Phase 7 crosswalk, including the exact selector expansion from `dm.expression.undeclared_property` and its member counterpart to both active sites, and preserve `missing-hyperlinks` and existing per-command policy exposure. Check `scripts/check-lifecycle-doc-facets.sh`, `prompts/_implement/`, `prompts/_reviews/`, `.github/`, Darkmatter CLI output schema imports, the exact guards in `prompts/_pr/{push,diagnose,open}.md`, and `claudine/docs/research/providers/agent-{cli,errors}/_research.md` for `err.msg` and the removed facet conveniences. Change the active examples and frozen behavior fixtures whose commands now expose the new contract. Preserve historical feature/fix plans and captured old reports as snapshots. Use `err.message`, `err.location`, and `err.disposition` in replacements, with `err.retry_at` for retry timing. Replace the current timeout-category guard with `err.type == 'session' && err.subtype == 'timed-out'`, covering both timeout kinds and their raisable parent. Replace `err.is_transient || err.is_throttled` with explicit equality checks on the two dispositions. Search the full crosswalk after the edits and account for retained routine and historical matches in the implementation log.

### Wave 21

- [ ] Docs and skills
  - Update the Darkmatter and Claudine READMEs where examples change, `darkmatter/docs/errors/{README,message-standard}.md`, `darkmatter/docs/cli/data-contracts.md`, `darkmatter/docs/topics/schemas/schema-triggers.md`, `claudine/docs/topics/error-architecture.md`, dry-run/preflight and lifecycle examples, and `biscuit-terminal/docs/components/status.md`. Explain how to read an entry, migrate data and selectors, author and check templates, and handle the same event in Darkmatter `failed` and Claudine `failure`. Include an exact and a partial classification example and a cause example. Use a short Mermaid flow from typed producer to report, lifecycle and display. Update the repo skills for changed projections and affected caller skills under each area's `docs/use-skills/`, then run each area's `just publish-skills` using the newly built `md`.
### Wave 22

- [ ] Final verification
  - Run `just user-event-catalog --check` from Darkmatter, `just shipped-schemas` from the root, and `just shipped-schemas --check` separately in `simplified-schema`, `darkmatter`, and `claudine`. Run `git diff --check` and the scoped build, test and lint recipes in `biscuit-terminal`, `darkmatter`, and `claudine`, sequentially on the host. The Darkmatter area recipe covers `darkmatter-lsp` and `zed-dmls-cli`. The finding and lifecycle record consumers are Darkmatter and Claudine. The new `StatusBlock` methods are additive. Use existing cross-platform test fixtures and record evidence by package and OS. Prove that `scripts/ci/test_inputs.py` recognizes the literal embed as a production Darkmatter reference for a template-only change. Exercise its scanner with the generated module in the repository and keep the existing CI workflow. Test the compiled catalog verifier and gallery from an unrelated launch directory without template files available at runtime.
  - Verify the twelve corpus cases and the new gallery across terminal, HTML, JSON and lifecycle projections. Record statuses, stream comparisons, the approval and retry behavior checks, and any explicit plan decisions that changed the draft. Include the rendered gallery and migration sequence for review after implementation. Mark the phase tasks complete and finish with the feature ready for review in this worktree.