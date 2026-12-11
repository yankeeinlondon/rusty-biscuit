---
kind: plan
total-phases: 6
created: 2026-12-05
status: planned
phase: 7
agent: claude/sonnet
yolo: 'true'
source_files_during_phase_1:
    - darkmatter/lib/src/config/widening.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/registration_baseline.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - darkmatter
    - simplified-schema
    - claudine
    - darkmatter-cli
    - darkmatter-lsp
    - claudine-cli
source_files_during_phase_2:
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/schema/shipped.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/locate.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/tests/l1/builtin_namespaces.rs
    - darkmatter/lib/tests/l1/global_catalog.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/shipped_artifacts.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/yaml_documents/semantic.rs
    - simplified-schema/lib/tests/l1/embedded_namespaces.rs
    - simplified-schema/lib/tests/l1/main.rs
docs_updated_during_phase_2:
    - simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/simplified-schema/schema-documents.md
source_files_during_phase_3:
    - .github/ci/permission-inputs.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/registration/action.yaml
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/l1/built_in_definitions.rs
    - darkmatter/dmls/tests/l1/config_contracts.rs
    - darkmatter/dmls/tests/l1/content_policy_baseline.rs
    - darkmatter/dmls/tests/l1/current_members.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs
    - darkmatter/dmls/tests/l1/yaml_document_editor.rs
    - darkmatter/justfile
    - darkmatter/lib/benches/fixtures/claudine-schemas/action.yaml
    - darkmatter/lib/examples/expression_doc_generator.rs
    - darkmatter/lib/examples/lifecycle_schema_generator.rs
    - darkmatter/lib/examples/user_event_catalog.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/schema.rs
    - darkmatter/lib/src/config/widening.rs
    - darkmatter/lib/src/effects/types.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/lifecycle/schema_projection.rs
    - darkmatter/lib/src/markdown/cleanup/rules.rs
    - darkmatter/lib/src/markdown/compose/context/catalog.rs
    - darkmatter/lib/src/markdown/compose/expression/catalog/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/catalog/tests.rs
    - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/markdown/schemas/embedded.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/resolve.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/src/markdown/schemas/tests/baseline_grammar.rs
    - darkmatter/lib/src/markdown/schemas/tests/embedded_sources.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/tests/content_policy_fixtures/mod.rs
    - darkmatter/lib/tests/fixtures/aggregate_catalog.yaml
    - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
    - darkmatter/lib/tests/l1/builtin_namespaces.rs
    - darkmatter/lib/tests/l1/callable_catalog_validation.rs
    - darkmatter/lib/tests/l1/config_widening.rs
    - darkmatter/lib/tests/l1/content_policy_disk_baseline.rs
    - darkmatter/lib/tests/l1/content_policy_embedded_baseline.rs
    - darkmatter/lib/tests/l1/global_catalog.rs
    - darkmatter/lib/tests/l1/host_functions.rs
    - darkmatter/lib/tests/l1/host_registration_companions.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/meta_schema_phase1.rs
    - darkmatter/lib/tests/l1/meta_schema_phase5.rs
    - darkmatter/lib/tests/l1/meta_schema_phase6.rs
    - darkmatter/lib/tests/l1/recent_commits_shared_type.rs
    - darkmatter/lib/tests/l1/schema_enhancements_matrix/envelope.rs
    - darkmatter/lib/tests/l1/shipped_artifacts.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_records.rs
    - darkmatter/lib/tests/l1/yaml_document_selection.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - darkmatter/registration/ctx.yaml
    - darkmatter/registration/current.yaml
    - darkmatter/registration/darkmatter-config.yaml
    - darkmatter/registration/darkmatter-host.yaml
    - darkmatter/registration/env.yaml
    - darkmatter/registration/err.yaml
    - darkmatter/registration/fm.yaml
    - darkmatter/registration/list.yaml
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/registration/partials/error.yaml
    - darkmatter/registration/partials/fm.yaml
    - darkmatter/registration/partials/function-examples/as_line_separated.yaml
    - darkmatter/registration/partials/function-examples/as_ordered_list.yaml
    - darkmatter/registration/partials/function-examples/as_tsv.yaml
    - darkmatter/registration/partials/function-examples/as_unordered_list.yaml
    - darkmatter/registration/partials/functions.yaml
    - darkmatter/registration/partials/lifecycle.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/registration/partials/mutations.yaml
    - darkmatter/registration/partials/style.yaml
    - darkmatter/registration/partials/timing.yaml
    - darkmatter/registration/partials/user-event-template.yaml
    - darkmatter/registration/partials/user-event.yaml
    - darkmatter/registration/timing.yaml
    - darkmatter/schemas/darkmatter-config.yaml
    - darkmatter/schemas/darkmatter-host.yaml
    - darkmatter/schemas/darkmatter.yaml
    - darkmatter/schemas/list.yaml
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/context-variables.yaml
    - darkmatter/schemas/partials/error.yaml
    - darkmatter/schemas/partials/fm.yaml
    - darkmatter/schemas/partials/function-examples/as_line_separated.yaml
    - darkmatter/schemas/partials/function-examples/as_ordered_list.yaml
    - darkmatter/schemas/partials/function-examples/as_tsv.yaml
    - darkmatter/schemas/partials/function-examples/as_unordered_list.yaml
    - darkmatter/schemas/partials/functions.yaml
    - darkmatter/schemas/partials/lifecycle.yaml
    - darkmatter/schemas/partials/md-lifecycle.yaml
    - darkmatter/schemas/partials/mutations.yaml
    - darkmatter/schemas/partials/style.yaml
    - darkmatter/schemas/partials/timing.yaml
    - darkmatter/schemas/partials/user-event-template.yaml
    - darkmatter/schemas/partials/user-event.yaml
    - darkmatter/schemas/user-event-template.trigger.yaml
    - prompts/_add/add-context-variables.md
    - prompts/_add/add-expressions.md
    - scripts/ci/test_affected_scope.py
    - scripts/ci/test_permission_scope.py
    - simplified-schema/lib/src/embedded.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/tests/l1/scanner_corpus.rs
    - simplified-schema/lib/tests/l1/shipped_artifacts.rs
    - simplified-schema/lib/tests/l1/shipped_corpus.rs
docs_updated_during_phase_3:
    - darkmatter/docs/functions/load-data.md
    - darkmatter/docs/functions/try.md
    - darkmatter/docs/schemas/darkmatter-schema.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/schema/shipped.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/schema.rs
    - darkmatter/lib/src/lifecycle/host_profile.rs
    - darkmatter/lib/src/markdown/schemas/about.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/rewrite.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/inspection.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/src/work_counters.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_records.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/error.yaml
    - darkmatter/registration/partials/user-event.yaml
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
    - darkmatter/user-events/command/invalid-value/event.md
    - darkmatter/user-events/config/invalid-value/event.md
    - darkmatter/user-events/config/malformed-path/event.md
    - darkmatter/user-events/data/invalid-option/event.md
    - darkmatter/user-events/data/invalid-type/event.md
    - darkmatter/user-events/data/malformed/event.md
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
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/lifecycle/failed/event.md
    - darkmatter/user-events/lifecycle/invalid-type/event.md
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/list/cycle/event.md
    - darkmatter/user-events/list/empty/event.md
    - darkmatter/user-events/list/invalid-type/event.md
    - darkmatter/user-events/list/invalid-value/event.md
    - darkmatter/user-events/list/malformed/event.md
    - darkmatter/user-events/list/missing/event.md
    - darkmatter/user-events/list/not-allowed/event.md
    - darkmatter/user-events/list/runaway/event.md
    - darkmatter/user-events/list/unknown/event.md
    - darkmatter/user-events/loop/never-ends/event.md
    - darkmatter/user-events/output/empty/event.md
    - darkmatter/user-events/output/invalid-value/event.md
    - darkmatter/user-events/output/missing/event.md
    - darkmatter/user-events/output/unchanged/event.md
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/sequence/conflict/event.md
    - darkmatter/user-events/sequence/invalid-type/event.md
    - darkmatter/user-events/sequence/missing/event.md
    - darkmatter/user-events/sequence/not-allowed/event.md
    - darkmatter/user-events/session/context/low/event.md
    - darkmatter/user-events/session/incomplete/event.md
    - darkmatter/user-events/session/interrupted/event.md
    - darkmatter/user-events/session/runaway/event.md
    - darkmatter/user-events/session/timed-out/event.md
    - darkmatter/user-events/shell/failed/event.md
    - darkmatter/user-events/shell/malformed/event.md
    - darkmatter/user-events/shell/timed-out/event.md
    - darkmatter/user-events/system/file/not-readable/event.md
    - darkmatter/user-events/system/network/error-response/event.md
    - darkmatter/user-events/system/network/failed/event.md
    - darkmatter/user-events/system/network/slow/event.md
    - darkmatter/user-events/system/network/unreachable/event.md
    - darkmatter/user-events/system/program/launch-failed/event.md
    - darkmatter/user-events/transclude/malformed-path/event.md
    - darkmatter/user-events/transclude/malformed-url/event.md
    - darkmatter/user-events/transclude/missing-file/event.md
    - darkmatter/user-events/transclude/not-approved/event.md
    - darkmatter/user-events/transclude/not-readable/event.md
    - darkmatter/user-events/transclude/not-ready/event.md
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/src/format.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/schema/export.rs
    - simplified-schema/lib/src/shipped/registry.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/serialize.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_error_records.rs
    - darkmatter/lib/src/user_events/contracts.rs
    - darkmatter/lib/tests/l1/error_contract_index.rs
    - darkmatter/lib/tests/l1/error_record_contracts.rs
    - simplified-schema/lib/tests/l1/error_records.rs
docs_updated_during_phase_4:
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - simplified-schema/docs/topics/custom-vocabulary.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/simplified-schema/SKILL.md
source_files_during_phase_5:
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/lifecycle/tests/call_check.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/test_support.rs
    - claudine/lib/tests/fixtures/claudine-schemas/bundle-in-then.md
    - claudine/lib/tests/fixtures/claudine-schemas/depth3.md
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/type_scope_ownership_guard.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/facts.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/shape.rs
    - darkmatter/lib/src/user_events/inspection.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/error_contract_guards.rs
    - darkmatter/lib/tests/l1/error_contract_handlers.rs
    - darkmatter/lib/tests/l1/error_contract_index.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/user-events/expression/unknown/event.md
docs_updated_during_phase_5:
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/use-skills/use-dmls/features.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/expressions.md
source_files_during_phase_6:
    - claudine/cli/tests/l1/doctor.rs
    - darkmatter/lib/src/markdown/schemas/tests/clean_quoting.rs
    - darkmatter/lib/tests/l1/error_contract_handlers.rs
    - darkmatter/lib/tests/l1/error_record_contracts.rs
    - darkmatter/lib/tests/l1/shipped_artifacts.rs
docs_updated_during_phase_6:
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/state-management/context-variables.md
    - claudine/docs/topics/state-management/drift.md
    - claudine/docs/topics/state-management/expression-engine.md
    - claudine/docs/topics/state-management/side-effects.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/rendering/style.md
    - darkmatter/docs/topics/configuration.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/expression-engine.md
    - darkmatter/docs/topics/host-functions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/permissions.md
    - darkmatter/docs/topics/schemas/authoring-schemas.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/topics/schemas/schema-discovery.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - docs/topics/ci-cd.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
    - simplified-schema/docs/topics/language/schema-documents.md
    - simplified-schema/docs/topics/shipped-artifacts.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/cli-reference.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/expressions.md
    - .claude/skills/darkmatter/library-surfaces.md
    - .claude/skills/darkmatter/lifecycle.md
    - .claude/skills/darkmatter/schema.md
source-code:
    - claudine/cli/tests/l1/doctor.rs
    - .github/ci/permission-inputs.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/lifecycle/tests/call_check.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/test_support.rs
    - claudine/lib/tests/fixtures/claudine-schemas/bundle-in-then.md
    - claudine/lib/tests/fixtures/claudine-schemas/depth3.md
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/registration/action.yaml
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_error_records.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/l1/built_in_definitions.rs
    - darkmatter/dmls/tests/l1/config_contracts.rs
    - darkmatter/dmls/tests/l1/content_policy_baseline.rs
    - darkmatter/dmls/tests/l1/current_members.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/type_scope_ownership_guard.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs
    - darkmatter/dmls/tests/l1/yaml_document_editor.rs
    - darkmatter/justfile
    - darkmatter/lib/benches/fixtures/claudine-schemas/action.yaml
    - darkmatter/lib/examples/expression_doc_generator.rs
    - darkmatter/lib/examples/lifecycle_schema_generator.rs
    - darkmatter/lib/examples/user_event_catalog.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/locate.rs
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/config/schema.rs
    - darkmatter/lib/src/config/widening.rs
    - darkmatter/lib/src/effects/types.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/lifecycle/host_profile.rs
    - darkmatter/lib/src/lifecycle/schema_projection.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/cleanup/rules.rs
    - darkmatter/lib/src/markdown/compose/context/catalog.rs
    - darkmatter/lib/src/markdown/compose/expression/catalog/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/catalog/tests.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/facts.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/shape.rs
    - darkmatter/lib/src/markdown/schemas/about.rs
    - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/markdown/schemas/embedded.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/resolve.rs
    - darkmatter/lib/src/markdown/schemas/rewrite.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/src/markdown/schemas/tests/baseline_grammar.rs
    - darkmatter/lib/src/markdown/schemas/tests/clean_quoting.rs
    - darkmatter/lib/src/markdown/schemas/tests/embedded_sources.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/contracts.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/inspection.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/src/work_counters.rs
    - darkmatter/lib/tests/content_policy_fixtures/mod.rs
    - darkmatter/lib/tests/fixtures/aggregate_catalog.yaml
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
    - darkmatter/lib/tests/l1/builtin_namespaces.rs
    - darkmatter/lib/tests/l1/callable_catalog_validation.rs
    - darkmatter/lib/tests/l1/config_widening.rs
    - darkmatter/lib/tests/l1/content_policy_disk_baseline.rs
    - darkmatter/lib/tests/l1/content_policy_embedded_baseline.rs
    - darkmatter/lib/tests/l1/error_contract_guards.rs
    - darkmatter/lib/tests/l1/error_contract_handlers.rs
    - darkmatter/lib/tests/l1/error_contract_index.rs
    - darkmatter/lib/tests/l1/error_record_contracts.rs
    - darkmatter/lib/tests/l1/global_catalog.rs
    - darkmatter/lib/tests/l1/host_functions.rs
    - darkmatter/lib/tests/l1/host_registration_companions.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/meta_schema_phase1.rs
    - darkmatter/lib/tests/l1/meta_schema_phase5.rs
    - darkmatter/lib/tests/l1/meta_schema_phase6.rs
    - darkmatter/lib/tests/l1/recent_commits_shared_type.rs
    - darkmatter/lib/tests/l1/registration_baseline.rs
    - darkmatter/lib/tests/l1/schema_enhancements_matrix/envelope.rs
    - darkmatter/lib/tests/l1/shipped_artifacts.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_records.rs
    - darkmatter/lib/tests/l1/yaml_document_selection.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - darkmatter/registration/ctx.yaml
    - darkmatter/registration/current.yaml
    - darkmatter/registration/darkmatter-config.yaml
    - darkmatter/registration/darkmatter-host.yaml
    - darkmatter/registration/env.yaml
    - darkmatter/registration/err.yaml
    - darkmatter/registration/fm.yaml
    - darkmatter/registration/list.yaml
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/registration/partials/error.yaml
    - darkmatter/registration/partials/fm.yaml
    - darkmatter/registration/partials/function-examples/as_line_separated.yaml
    - darkmatter/registration/partials/function-examples/as_ordered_list.yaml
    - darkmatter/registration/partials/function-examples/as_tsv.yaml
    - darkmatter/registration/partials/function-examples/as_unordered_list.yaml
    - darkmatter/registration/partials/functions.yaml
    - darkmatter/registration/partials/lifecycle.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/registration/partials/mutations.yaml
    - darkmatter/registration/partials/style.yaml
    - darkmatter/registration/partials/timing.yaml
    - darkmatter/registration/partials/user-event-template.yaml
    - darkmatter/registration/partials/user-event.yaml
    - darkmatter/registration/timing.yaml
    - darkmatter/schemas/darkmatter-config.yaml
    - darkmatter/schemas/darkmatter-host.yaml
    - darkmatter/schemas/darkmatter.yaml
    - darkmatter/schemas/list.yaml
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/context-variables.yaml
    - darkmatter/schemas/partials/error.yaml
    - darkmatter/schemas/partials/fm.yaml
    - darkmatter/schemas/partials/function-examples/as_line_separated.yaml
    - darkmatter/schemas/partials/function-examples/as_ordered_list.yaml
    - darkmatter/schemas/partials/function-examples/as_tsv.yaml
    - darkmatter/schemas/partials/function-examples/as_unordered_list.yaml
    - darkmatter/schemas/partials/functions.yaml
    - darkmatter/schemas/partials/lifecycle.yaml
    - darkmatter/schemas/partials/md-lifecycle.yaml
    - darkmatter/schemas/partials/mutations.yaml
    - darkmatter/schemas/partials/style.yaml
    - darkmatter/schemas/partials/timing.yaml
    - darkmatter/schemas/partials/user-event-template.yaml
    - darkmatter/schemas/partials/user-event.yaml
    - darkmatter/schemas/user-event-template.trigger.yaml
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
    - darkmatter/user-events/command/invalid-value/event.md
    - darkmatter/user-events/config/invalid-value/event.md
    - darkmatter/user-events/config/malformed-path/event.md
    - darkmatter/user-events/data/invalid-option/event.md
    - darkmatter/user-events/data/invalid-type/event.md
    - darkmatter/user-events/data/malformed/event.md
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
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/lifecycle/failed/event.md
    - darkmatter/user-events/lifecycle/invalid-type/event.md
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/list/cycle/event.md
    - darkmatter/user-events/list/empty/event.md
    - darkmatter/user-events/list/invalid-type/event.md
    - darkmatter/user-events/list/invalid-value/event.md
    - darkmatter/user-events/list/malformed/event.md
    - darkmatter/user-events/list/missing/event.md
    - darkmatter/user-events/list/not-allowed/event.md
    - darkmatter/user-events/list/runaway/event.md
    - darkmatter/user-events/list/unknown/event.md
    - darkmatter/user-events/loop/never-ends/event.md
    - darkmatter/user-events/output/empty/event.md
    - darkmatter/user-events/output/invalid-value/event.md
    - darkmatter/user-events/output/missing/event.md
    - darkmatter/user-events/output/unchanged/event.md
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/sequence/conflict/event.md
    - darkmatter/user-events/sequence/invalid-type/event.md
    - darkmatter/user-events/sequence/missing/event.md
    - darkmatter/user-events/sequence/not-allowed/event.md
    - darkmatter/user-events/session/context/low/event.md
    - darkmatter/user-events/session/incomplete/event.md
    - darkmatter/user-events/session/interrupted/event.md
    - darkmatter/user-events/session/runaway/event.md
    - darkmatter/user-events/session/timed-out/event.md
    - darkmatter/user-events/shell/failed/event.md
    - darkmatter/user-events/shell/malformed/event.md
    - darkmatter/user-events/shell/timed-out/event.md
    - darkmatter/user-events/system/file/not-readable/event.md
    - darkmatter/user-events/system/network/error-response/event.md
    - darkmatter/user-events/system/network/failed/event.md
    - darkmatter/user-events/system/network/slow/event.md
    - darkmatter/user-events/system/network/unreachable/event.md
    - darkmatter/user-events/system/program/launch-failed/event.md
    - darkmatter/user-events/transclude/malformed-path/event.md
    - darkmatter/user-events/transclude/malformed-url/event.md
    - darkmatter/user-events/transclude/missing-file/event.md
    - darkmatter/user-events/transclude/not-approved/event.md
    - darkmatter/user-events/transclude/not-readable/event.md
    - darkmatter/user-events/transclude/not-ready/event.md
    - prompts/_add/add-context-variables.md
    - prompts/_add/add-expressions.md
    - scripts/ci/test_affected_scope.py
    - scripts/ci/test_permission_scope.py
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/src/embedded.rs
    - simplified-schema/lib/src/format.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/schema/export.rs
    - simplified-schema/lib/src/shipped/registry.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/serialize.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/semantic.rs
    - simplified-schema/lib/tests/l1/embedded_namespaces.rs
    - simplified-schema/lib/tests/l1/error_records.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/scanner_corpus.rs
    - simplified-schema/lib/tests/l1/shipped_artifacts.rs
    - simplified-schema/lib/tests/l1/shipped_corpus.rs
documentation:
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/state-management/context-variables.md
    - claudine/docs/topics/state-management/drift.md
    - claudine/docs/topics/state-management/expression-engine.md
    - claudine/docs/topics/state-management/side-effects.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/functions/load-data.md
    - darkmatter/docs/functions/try.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/rendering/style.md
    - darkmatter/docs/schemas/darkmatter-schema.md
    - darkmatter/docs/topics/configuration.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/expression-engine.md
    - darkmatter/docs/topics/host-functions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/topics/permissions.md
    - darkmatter/docs/topics/schemas/authoring-schemas.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/topics/schemas/schema-discovery.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - docs/topics/ci-cd.md
    - simplified-schema/docs/topics/custom-vocabulary.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
    - simplified-schema/docs/topics/language/schema-documents.md
    - simplified-schema/docs/topics/shipped-artifacts.md
completed-phase: 6
implemented: true
---

# Plan: register Darkmatter's built-in schemas and type lifecycle errors

## Summary and Definition of Done

This plan implements [spec.md](./spec.md) in two parts.

1. **Relocation.** Darkmatter's shipped schema sources move from
   `darkmatter/schemas/` to `darkmatter/registration/`. The aggregate
   `darkmatter.yaml` catalog becomes six `kind: namespace-schema` files. Only
   the repository-local `user-event-template` trigger stays in `schemas/`.
2. **Typed lifecycle errors.** `err` and `err.cause` get typed common fields and
   a closed `detail` contract selected by code. Schema validation, DMLS, and
   composition preflight enforce the same declarations. Claudine's
   `composition.cancelled` record gets its own contract.

The work also closes the three findings in [review-1.md](./review-1.md):
R1-F1 (relocation), R1-F2 (record validation accepts invalid records), and
R1-F3 (preflight and DMLS disagree).

The work is done when all of the following hold:

- `darkmatter/schemas/` contains only `user-event-template.trigger.yaml`, and
  `darkmatter/registration/` holds every other former shipped source.
- The golden comparisons captured in Phase 1 (document baseline, global
  declarations, permission defaults) match after the move.
- Every acceptance criterion in the spec has a passing test, and every cell of
  the [Input Robustness Matrix](#input-robustness-matrix) is proven.
- Artifacts are current: `just shipped-schemas --check` passes in
  `simplified-schema/`, `darkmatter/`, and `claudine/`.
- `just user-event-catalog --check` passes in `darkmatter/`.
- `just test` and `just lint` pass in `simplified-schema/`, `darkmatter/`,
  `claudine/`, and `content-policy/`.
- Docs, repo skills, and caller skills describe the new layout and the typed
  error fields, and caller skills are published.
- `spec.md` frontmatter says `implemented: true`. The fix directory stays where
  it is.

Standing constraints for every task: never run `cargo fmt`; never stage or
commit; never use `git stash`; stay in this worktree; the session is
non-interactive (repeat that in any sub-agent brief); use `just test`,
`just test-slice`, and `just lint`; write US English; open no terminal or
browser window from tests. Record every departure from the spec in
`implementation-log.md` beside this plan. New production code that builds a
located position (`DiagnosticSource::at`, or a `DiagnosticSource`,
`EventLocation`, or `WarningLocation` literal with a line) is listed in that
crate's `tests/l1/located_diagnostic_guard.rs` table in the same task, and an
entry whose item this plan moves or removes is updated with it.

File and line positions named below were read on 2026-12-05 while the
dependency fix was still in progress. Locate code by symbol name.

### Refreshed on 2026-12-08 after event-templates closed

`2026-12-05-event-templates-own-their-messages` is finished: its `spec.md`
says `implemented: true` and `LEGACY_DETAIL_USAGE` is gone from
`darkmatter/lib/src/`, so both R1 checks pass in this tree. Every file and
symbol this plan cites was checked again. The relocation half (R2 to R8,
Phases 2 and 3) is unchanged: `catalog.rs`, `embedded.rs`, and `shipped.rs`
under `markdown/schemas/` have not changed since 2026-12-03. What the refresh
changed:

| Change in the tree | Effect on this plan |
| --- | --- |
| `user_events::catalog::embedded_detail(Classification) -> Option<&'static DetailDeclaration>` exists (commit `8b74cae6d`). It selects the longest-prefix template, prepares its `$schema.detail` alone, and caches one cell per embedded template. `host_profile::builtin_error_codes` and DMLS `error_codes.rs::template_detail` already read it | R13's classified entries, R19, and R21 use it. No second declaration-only reader or per-template cache is added |
| DMLS adds `list_codes()` only to the external and open catalogs; `KnownCodes::from_metadata` leaves the `dm.list.*` codes out of a built-in host's closed surface, which carries the classified `list/*` codes | R13 keeps the `dm.list.*` codes on the external and open catalogs instead of adding them to `EventTypeCatalog::builtin` |
| No template declares `delay_ms` or `elapsed_ms` any longer, and the dependency added numeric detail members that R18's list never saw | R18 names them and applies its own producer test to each |
| Claudine's fact producers also live under `claudine/lib/src/composition/error/user_events/` | R18's evidence names that directory |
| SimplifiedSchema's custom keywords raise their refusals through `format::raise` with a typed `KeywordFault`, `ValidationProblem` gained `validator_words_end` and `supplier`, and event templates declare closed `reason` enums and `validation_problems[]` members | R12 says how the new keyword and the check's problems fit those types |
| `darkmatter/{lib,cli,dmls}` and `claudine/{lib,cli}` each have a `tests/l1/located_diagnostic_guard.rs` table that must list every production construction of a located position | Added to the standing constraints |
| `GlobalCatalog::from_text` is `pub(crate)` and `GlobalCatalog::load` is private | R6 says their visibility is kept, not that all four are public |
| Three Phase 6 doc paths did not exist as written | The Phase 6 lists name `docs/functions/try.md`, `claudine/docs/cli/setup.md`, `claudine/docs/topics/state-management/`, and the `simplified-schema/docs/topics/` pages |

`2026-12-04-dmls-hot-paths` is implemented before this fix and plans to
change `embedded_detail`'s return type and to cache `KnownCodes` per built-in
host. Use those symbols as they stand when work starts.

## Input Robustness Matrix

**Default outcome:** every invalid shape produces a located error, runs
nothing, and publishes nothing. Only the exceptions listed here differ.

### Loader A: built-in namespace sources

Public result: `GlobalCatalog::from_namespace_sources` (added in Phase 2). The
envelope parser is shared with host registration, so each document shape is
tested once.

| Row | Cells | Expected |
| --- | --- | --- |
| Control | the six real files from `darkmatter/registration/`, one edit per cell | catalog loads |
| Document shapes | empty file; invalid YAML; trailing content; duplicate key; `namespace:` with no value; second YAML document | error naming the file, with a position where the parser has one |
| `kind` | absent; null; number; empty; `schema` | error |
| `namespace` | absent; null; number; empty; unknown name `fmx`; same name in two files; one of the six files omitted | error (`Missing`, `WrongType`, `Empty`, `Unknown`, `Duplicate`) |
| `extend` | `true`; null; string | error. **Exception:** absent and `false` load |
| `description` | number; empty | the shared namespace parser's existing verdict, asserted as the current behavior of host registration |
| `$schema` | absent; null; scalar; sequence; `object` | error. **Exception:** `{}` loads for `env` only; `{}` for each of the other five roots is `Empty`; a closed empty mapping on `env` is an error |
| `types` | null; scalar; one entry with an unknown type; an **unused** entry with an unknown type; an unused entry with an unresolvable import | error naming the declaration. **Exception:** absent and `{}` load |
| Cross-file | `current` shape differs from `ctx` | `Mismatch` |

### Loader B: public error records in frontmatter

Public result: `DarkmatterSchemas::validate` of a Markdown document whose
`$schema` is `event: user_event(required)@darkmatter:user-event` (classified)
or `event: cancellation_error(required)@darkmatter:user-event` (cancellation).
The classified control row is the `shell/failed` record in R1-F2 of
`review-1.md`. The cancellation control row is a record captured from
`CancellationCause::error_with`. Each cell is one edit and asserts the problem
path.

| Field | Cells | Exceptions to the default |
| --- | --- | --- |
| `code` | absent; null; number; empty; unregistered; registered but inactive | none |
| `type`, `subtype` | absent; null; number; segment of another code | none |
| `kind` | extra on a two-segment code; absent, null, or wrong on a three-segment code | absent on a two-segment code is valid |
| `severity` | absent; null; number; `warning` | any of `error`, `warn`, `info`, `debug` is a valid override |
| `app` (event and cause) | absent; null; `other` | `md`, `claudine`, `dmls` valid |
| `origin`, `disposition` | only one present; both absent on `error` and on `warn`; null; value outside the enum | both absent on `info` and `debug` is valid |
| `at`, `retry_at` | null; non-timestamp | `retry_at` absent is valid |
| `title`, `message` | absent; null; number; empty `title` | empty `message` is valid |
| `location` | null; scalar; unknown member; `line: 0`; `column: 1.5` | absent is valid |
| `trail`, `related` | absent; null; scalar; one element wrong type; every element wrong type; unknown frame; iteration `label` boolean | empty list valid; string and integer labels valid |
| `detail` | absent; null; list; undeclared member; mistyped member; `exit_code: 1.5`; optional member written as null; nested list element wrong (`lifecycle/not-allowed/resume` `changed`) | omitted optional member valid; `{}` valid for a closed empty contract; null valid only where declared `null` or `unknown` |
| `cause` | null; scalar; foreign segment; undeclared detail member; nested `cause.cause` | absent is valid |
| cancellation `detail.group`, `detail.leg` | absent; null; number | empty string is valid |
| cancellation `detail.cause` | absent; null; scalar; empty mapping; invalid initiating record; added `schema_version` | a classified record with its own cause, and a nested cancellation record, are valid |
| cancellation envelope | added `type`, `at`, or `title`; `severity: warn` | none |

CLI wiring for loader B (spawn `md schema validate`): the control row, a
`wrong subtype` row, and an `exit_code: 1.5` row. Assert exit status, the
problem location, and that the document bytes are unchanged.

### Loader C: shipped artifact global records

`GlobalDeclarationRecord.provenance` (Phase 2) is a load-bearing field of the
prepared artifact. Cells: key absent; wrong type; unknown member inside it;
one member position wrong type. Every cell refuses the artifact through the
existing refusal path and the embedded fallback yields the same catalog.
**Exception:** explicit null is valid (custom and host catalogs).

## Phase 1: Preconditions, rules, and baselines

### Necessary Rules

**R1. Dependency gate.** Work starts only when
`2026-12-05-event-templates-own-their-messages` is implemented: its `spec.md`
(searched in `darkmatter/fixes/` and `darkmatter/fixes/_completed/`) says
`implemented: true`, and `LEGACY_DETAIL_USAGE` no longer appears under
`darkmatter/lib/src/`. When either check fails, the session ends with a failure
message naming that fix and changes nothing. Evidence: spec ruling 2 and
`depends-on`; on 2026-12-05 that fix was in phase 2 of 6.

**R2. Layout.** `darkmatter/registration/` receives:
`fm.yaml`, `ctx.yaml`, `current.yaml`, `env.yaml`, `err.yaml`, `timing.yaml`
(new namespace files); `darkmatter-config.yaml`, `darkmatter-host.yaml`,
`list.yaml` (moved unchanged apart from paths); and `partials/` (every file now
in `darkmatter/schemas/partials/`, including `functions.yaml`,
`mutations.yaml`, and `function-examples/as_{line_separated,ordered_list,tsv,unordered_list}.yaml`).
`schemas/darkmatter.yaml` is deleted. `schemas/user-event-template.trigger.yaml`
stays, with `$extends: user_event_template@darkmatter:user-event-template` and
the same `match`. `fm.yaml`'s import
`../../../content-policy/schemas/content-policy.yaml` is unchanged because the
depth is equal. Evidence: spec "Source layout"; the file list of
`darkmatter/schemas/`.

**R3. Namespace file content.** Each file's top-level `description` is the
current global's description from `darkmatter.yaml`, copied verbatim (the
spec's `current.yaml` wording is illustrative). `fm`, `ctx`, `current`, `err`,
and `timing` use `$schema: {$extends: …}` with `fm@./partials/fm.yaml`,
`context@./partials/context-variables.yaml` (both `ctx` and `current`),
`err@./partials/error.yaml`, and `timing@./partials/timing.yaml`. `env` uses
`$schema: {}`. Evidence: `darkmatter.yaml`
globals; spec "Namespace declarations and loading".

**R4. Namespace preparation API.** In `simplified-schema` add
`simplified::standalone::parse_namespace_schema_document_with_mode` (the
existing `parse_namespace_schema_document` calls it with runtime admission) and
`resolve::prepare_embedded_namespace_document(text, virtual_path, documents,
sharing, shipped, mode) -> Result<PreparedNamespaceDocument,
NamespaceDocumentError>`. It builds on `prepare_embedded_inline_with_types` and
lowers every local `types` entry, used or not. Evidence:
`resolve.rs::prepare_namespace_document` and `check_declared_types` read disk;
`standalone.rs::parse_namespace_schema_document` has no mode.

**R5. Built-in assembly.** New module
`darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs`. It prepares the six
files, refuses `extend: true`, refuses names outside `DARKMATTER_GLOBALS`,
refuses missing and duplicate names, orders by the catalog requirement order,
runs `check_kind`, and enforces `current` equal to `ctx`. Public entry:
`GlobalCatalog::from_namespace_sources(&[(&str, &str)])`. `CatalogError` gains
`position: Option<SourcePosition>`; `CatalogErrorReason` gains `Duplicate` and
`Extension`; an unexpected name is `Unknown`. Host registration keeps
`config/registration/namespaces.rs` and its reserved-name checks unchanged.
Evidence: `catalog.rs::{CatalogError, CatalogErrorReason, GlobalRequirement}`.

**R6. Open `env`.** `check_kind` accepts an empty, non-closed inline object for
`GlobalKind::OpenObject` only. The assembly stores `env` as the `object`
primitive carrying the description, so `GlobalDeclaration::shape()` stays
`None` and no consumer changes. The old aggregate reader
(`GlobalCatalog::{from_documents, from_file, from_text, load}`) is unchanged
and keeps its visibility: `from_documents` and `from_file` are public,
`from_text` is `pub(crate)`, and `load` is private. Evidence: `catalog.rs::check_kind` rejects an empty inline
object today.

**R7. Artifact identity and provenance.** Replace `DARKMATTER_CATALOG_PATH`
with `DARKMATTER_CATALOG_IDENTITY = "darkmatter:globals"`. `shipped::sources()`
lists the six namespace paths. `GlobalDeclarationRecord` gains an
always-written, nullable `provenance: GlobalProvenance { source: String, line,
column, members: BTreeMap<String, MemberOrigin { source, line, column }> }`.
`members` covers each namespace's direct members; a member inherited through
`$extends` records the position of `types.<Type>.<member>` in the library that
authored it. Nested members navigate to their direct ancestor. Custom and host
catalogs write null. `GlobalDeclaration::provenance()` exposes it. Revisions:
Phase 2 increments Darkmatter's `PREPARATION_REVISION`
(`markdown/schemas/shipped.rs`) and Claudine's
(`composition/schema/shipped.rs`) by one for the record change; Phase 4
increments both again, and the Simplified Schema shipped registry revision, for
the new constraint and checks. Each increment is followed in the same task or
wave by root `just shipped-schemas`. Event declarations are not stored in
artifacts, so no source inventory gains event files. Evidence: `catalog.rs::GlobalCatalogRecord`
(`deny_unknown_fields`); `shipped.rs::accept_catalog`.

**R8. Editor navigation.** DMLS replaces `CURRENT_BASE_PATH` and
`catalog.rs::current_base_position` with provenance, and offers definition for
all six built-in globals and their members. A link is produced only when the
file at `repository_root()/source` exists and its CRLF-normalized bytes equal
the compiled source. Otherwise there is no link and hover names the embedded
path. Host `current` extension members keep linking to the host declaration.
Evidence: `dmls/src/providers/dsl.rs::{current_member_definition,
host_global_definition}` and `overlay/expressions.rs::current_member_hover`.

**R9. Classification facets.** `Classification::as_schema()` also generates
`subtype` and `kind` enum types into `classification.yaml`. `event_common` and
`err` use them. Per-code correlation comes from the contract index (R13), not
from a per-code union. Evidence: spec "Public records and code selection";
`error.yaml` types both as `string` today.

**R10. Record types.** In `partials/user-event.yaml`:
`finished_action` and `finished_routine` are replaced by one
`finished_record` (`$extends: event_common`, four-value `severity` required,
optional `origin` and `disposition`, `title` required and not empty, `message`
required). `user_event_cause` is a closed extension of it with
`$constraints: {closed: true, error-record: classified}`. `user_event` is the
same plus `cause: user_event_cause@this`. Add closed `cancellation_error`
(`code: literal(composition.cancelled; required)`, `severity: enum(info,
warning, error; required)`, `disposition` and `origin` required with the record
enums, `message`, `trail`, `related` required, `detail:
cancellation_detail(required)`), closed `cancellation_detail` (`group:
string(required)`, `leg: string(required)`, `cause:
public_error(required)@this`), and `public_error` (an open object with `code:
string(required)` and `$constraints: {error-record: public}`). The
cancellation record declares no `cause`, `app`, `at`, `title`, or
classification segments. `event_facts`, `event_action`, and `event_routine`
are unchanged. Evidence: `context.rs::LifecycleErrorInfo::to_value`;
`cancellation.rs::CancellationCause::error_with`;
`claudine/lib/src/diagnostics/registry/codes.rs` (`composition.cancelled`,
severity override `Warning`, detail `group, leg, cause`).

**R11. `err` declaration.** `partials/error.yaml` keeps one `err` object:
`code` keeps its two-arm union; `type`, `subtype`, `kind` use the generated
types; `severity` is a union of `enum(error, warn, info, debug; required)` and
`literal(warning; required)`; `app` and `title` stay optional because the
cancellation record lacks them; `detail` stays `object(required)`; `cause`
stays `user_event_cause`. Host narrowing comes from the index. Evidence: spec
"Preparation and reuse".

**R12. Record validation seam.** `simplified-schema` adds the object constraint
`$constraints: {error-record: classified | public}`
(`Constraint::ErrorRecord(RecordContract)`), lowered to the keyword
`x-darkmatter-error-record`, plus `pub type RecordCheck = Arc<dyn
Fn(RecordContract, &Value) -> Vec<ValidationProblem> + Send + Sync>` and
`ValidatorCache::with_record_check`. A cache with a check registers the
keyword and expands each failure into the check's problems, prefixed with the
record's instance path. Validators without a check (structural, coercion, and
completion probes) treat the keyword as an annotation. The cache key includes
the check's identity. Any other value of the constraint is a parse error
through the existing unknown-constraint-value path. Darkmatter installs its
check on the cache every `DarkmatterSchemas` and `rewrite.rs` validation uses.
The keyword's own failure is raised through `format::raise` with a new
`KeywordFault` variant, as every other custom keyword is, so no untyped
`ValidationError::custom` is added. Each problem the check returns sets a
`ValidationProblemCode`, typed `ValidationEvidence` where it has one, and
`None` for `validator_words_end` and `supplier`. A code or keyword fact that
the templates reporting schema validation do not declare (their `reason`
enums, `validation_problems[]`, and `keyword` members) is added to those
declarations and to the producer's `PRODUCER_CONTRACTS` entry in the same
task.
`classified` reports only what the structural schema cannot: inactive code,
segment mismatch, facet pairing, detail contract, and explicit nulls; it
reports nothing for a field the structural schema already rejects. `public`
dispatches on `code`: `composition.cancelled` validates the value as
`cancellation_error`, anything else as `user_event`, each compiled once.
Evidence: `validate.rs::build_validator_with` registers keywords;
`jsonschema` keywords return one error, so expansion is needed for exact paths.

**R13. Contract index.** Extend
`user_events::inspection::EventTypeCatalog`; add no second list of codes or
fields. Entry kinds: classified (the detail declaration returned by
`user_events::catalog::embedded_detail`, which already selects the template by
longest prefix, prepares its declaration alone, and caches it per template),
cancellation (shape read from `cancellation_error`), and names-only.
`EventTypeCatalog::builtin(host) -> Option<&'static Self>` serves `md` and
`claudine`; membership is `ACTIVE_CLASSIFICATIONS` filtered exactly as
`host_profile::builtin_error_codes` filters it, plus `composition.cancelled`
for `claudine`. The `dm.list.*` codes DMLS's `list_codes` adds today move into
the library as names-only entries on the catalogs that carry them today: the
external and the open one. `KnownCodes::from_metadata` leaves them out of a
built-in host's closed surface, and the built-in index does the same. External
hosts use
`EventTypeCatalog::external(published)`: an empty inventory is open; a
published inventory closes `err.code` to those codes, leaves `type`, `subtype`,
and `kind` as strings, and exposes detail names without types. Artifact format
and `builtin_error_codes` output are unchanged. The index never calls
`PreparedCatalog::parse` or template rendering. Evidence:
`inspection.rs::EventTypeCatalog`; `host_profile.rs::builtin_error_codes`;
`dmls/src/overlay/error_codes.rs::{KnownCodes, template_detail}`;
`user_events/catalog.rs::embedded_detail`.

**R14. Guarded selection.** Record boundaries are `err`, `err.cause`, and every
`err[.cause]` followed by one or more `.detail.cause` steps under the
cancellation code. Each boundary selects codes only from refined single-value
facts on its own `code`, `type`, `subtype`, `kind`. `code` equality is exact.
`composition.cancelled` is matched only by `code`. With no fact, envelope fields
use host-narrowed finite domains and `detail` is open. `err.cause` offers
classified codes; `detail.cause` offers every public record on the host. A cause
is nullable unless a guard proves it. Existing guard forms are unchanged.
Evidence: `scope/mod.rs::event_member_shape`; `inspection.rs::matches_selection`.

**R15. Family compatibility.** A member is proven under a multi-code selection
only when every selected code declares it. Equal definitions (mutual
`is_definition_subtype_with_definitions`) are kept. When one definition is a
supertype of all others, that definition is exposed. Objects and arrays of
objects intersect member by member, recursively. Any other difference removes
the member. Optionality and nullability are the union across codes. This
replaces the name-plus-`kind()` match in `EventTypeCatalog::members`. Evidence:
spec "Guarded editor and runtime checking".

**R16. Runtime and editor parity.** `lifecycle_call_checks` passes
`EventTypeCatalog::builtin(registry.host())` to
`lifecycle_call_checks_with_event_types`, so `reject_incompatible_calls` and
all its callers gain contracts with no signature change:
`darkmatter/cli/src/commands/compose/lifecycle.rs`, `compose.rs`,
`claudine/lib/src/composition/lifecycle/mod.rs`, and
`claudine/lib/src/composition/prepare.rs`. DMLS
`KnownCodes::template_types` returns the same index and, for external hosts,
the external one. `event_member_shape` applies to every `err` path, including
one-segment paths.

**R17. Templates.** Template admission keeps
`template/expressions.rs::cause_detail_schema`, which reads the same
declarations and must not call the index (that would re-enter template
preparation). DMLS template editing (`providers/dsl.rs::with_site_scope` and
`with_site_scopes`, template branch) attaches the `claudine` index, which holds
every active code, so guarded cause reads type the same way there.

**R18. Integer facts.** Change `number` to `number(integer)` in every template
`$schema.detail`, at any depth, for exactly these names: `exit_code`,
`status_code`, `timeout_ms`, `elapsed_ms`, `limit_ms`, `delay_ms`,
`retry_after_ms`, `attempts`, `lines`, `bytes`, `repeats`, `cycle_len`,
`incomplete_count`, `row`, `line`, `column`, `byte_offset`, `argument_count`,
`count`, `would_become`, `arm_index`, `indent`, `length`, `minimum_items`.
`minimum`, `maximum`, `limit`, `used`, `requested`, `target`, and `version`
stay as declared: their shared declarations carry schema bounds, author-written
values, or producers whose integer type is not established. Add no new minimum
constraints. Parents and children change together so `check_inherits` holds.
On 2026-12-08 no template declares `delay_ms` or `elapsed_ms`; they stay in the
list and match nothing. The dependency added these `number` detail members
after the list was read: `action`, `action_index`, `total_actions`,
`iteration`, `step`, `item`, `position`, `level`, `previous_level`,
`root_level`, `expected_count`, `count_before`, `count_after`, `children`,
`fields`, `names`, and `observed`. Apply the rule's own test to each: change it
to `number(integer)` where every producer of that member supplies a Rust
integer, leave it as declared otherwise, and record each decision with its
producer in `implementation-log.md`.
Evidence: producers in `user_events/{document_schema,execution}.rs`
(`status.as_u16()`, `u64::try_from(timeout.as_millis())`,
`MinimumNumber(limit)`), `claudine/lib/src/diagnostics/user_events.rs`, and
`claudine/lib/src/composition/error/user_events/` (integer millisecond,
attempt, index, and volume facts).

**R19. Contract completeness.** Darkmatter's payload preparation
(`shipped.rs::prepare_payload`) verifies, through `embedded_detail`, that
every active code selects a template whose declaration parses; a failure fails
generation naming the code. Today only `builtin_error_codes`' `expect` and the
test `the_detail_only_reading_equals_each_prepared_templates_detail` cover
this.
No prepared event type is stored.

**R20. Cancellation and stored snapshots.** No change to
`CancellationCause::error_with`, `to_value`, `DiagnosticSnapshot`, its schema
version, or registration readers. Contracts describe what they emit. The
initiating record is a classified record or a cancellation record; Claudine's
failure adapters attach a classified occurrence
(`composition/lifecycle/context.rs`).

**R21. Reuse measurement.** Add `Work::EventContractPreparation`, counted once
per template declaration prepared for the index, where `embedded_detail` fills
a template's cell. No performance spike.

**R22. Permission comparison.** The agent cannot create commits, so the
equality proof is a unit test in `darkmatter/lib/src/config/widening.rs`: Phase
1 records the four default probes (user and repository scope, no block and empty
block) resolved from `git show HEAD:darkmatter/schemas/darkmatter-config.yaml`
as a golden; after the move the test resolves the same probes from
`registration/darkmatter-config.yaml` and compares. `.github/ci/permission-inputs.json`
points at the new path. The base revision's checker reporting this one
comparison as unknown is expected and stays visible.

**R23. Authority.** No spec, plan, or log of another feature or fix is edited.
Docs never name a feature or fix.

### Wave 1

- [x] Dependency gate
    - Apply R1. Run both checks and record their output in
      `implementation-log.md`.
    - Confirm the dependency left a producer contract index in
      `user_events/producer_contracts.rs` and `$schema.detail` on every
      template.

### Wave 2

- [x] Baseline goldens
    - Prerequisite: Dependency gate. Complete before any source moves.
    - Add a test in `darkmatter/lib/tests/l1/` that writes deterministic JSON to
      compare against committed fixtures under
      `darkmatter/lib/tests/fixtures/registration_baseline/`: the prepared
      document baseline JSON Schema and its definition-free view with defaults;
      each global's name, description, lowered definition, and availability for
      the `md` registry; and a table of frontmatter validation verdicts
      covering defaults and arbitrary `env` keys.
    - Add the permission-default golden of R22.
    - Generate the fixtures from the current sources and show the tests pass.
    - Risk: the goldens must contain no source paths, or the move changes them
      for the wrong reason.

**Checkpoint:** the new golden tests pass on the old layout.

## Phase 2: Namespace preparation

### Wave 1 (parallel)

- [x] Embedded namespaces
    - Implement R4 in `simplified-schema/lib/src/{resolve.rs,simplified/standalone.rs}`.
    - Tests: an embedded namespace with `$extends` into an embedded partial; an
      unused local type with an unknown type and with an unresolvable import;
      uncached mode never reading a shipped artifact; no disk access.

- [x] Open object
    - Implement R6 in `catalog.rs::check_kind`, with tests for the empty open
      `env`, a closed empty `env`, and an empty named root.

### Wave 2

- [x] Built-in assembly
    - Prerequisite: Wave 1.
    - Implement R5. Test with inline fixture texts equal to the R3 content,
      covering the loader A rows.
    - Derive the Markdown baseline and its definition-free view from the
      resolved `fm` namespace
      (`catalog.rs::darkmatter_inline_baseline_with_mode`, keeping
      `Sharing::Off`). Custom baseline APIs are unchanged.

### Wave 3

- [x] Declaration provenance
    - Prerequisite: Built-in assembly (same module).
    - Implement the types and record field of R7. Take direct member positions
      from the namespace source map; follow `$extends` into the embedded
      library with `load_yaml_document` positions for inherited members,
      recursing through further `$extends`.
    - Claudine's `GlobalCatalogRecord` use
      (`composition/schema/shipped.rs`, `shipped/pool.rs`) writes null.
    - Increment the Phase 2 revisions of R7 and run root `just shipped-schemas`.
    - Test loader C.

**Checkpoint:** `just test` and `just lint` in `simplified-schema/` pass;
`just test-slice` for `darkmatter` catalog tests passes.

## Phase 3: Relocation

### Wave 1

- [x] Source move
    - Prerequisite: Phase 2. This task lands as one unit because every
      compile-time include moves with the files.
    - Move files per R2 and R3 (use plain file moves, not `git mv`, so nothing
      is staged).
    - `markdown/schemas/embedded.rs`: new virtual paths, partials prefix
      `darkmatter/registration/partials`, `CONFIG_SCHEMA_PATH`,
      `HOST_MANIFEST_SCHEMA_PATH`, `LIST_SCHEMA_PATH`; replace the catalog entry
      with the six namespace entries held outside the named-type import table.
      `config` and `host` aliases and `list.yaml`'s separate role are kept.
      Namespace files are not `$schema` targets or import sources.
    - `markdown/schemas/{catalog.rs,shipped.rs}`: runtime and fallback
      preparation use the built-in assembly; `PARTIALS`, `sources()`, and
      identity per R7.
    - Update path literals in `darkmatter/lib/src`
      (`config/registration/manifest.rs`, `config/schema.rs`,
      `effects/types.rs`, `lib.rs`, `lifecycle/schema_projection.rs`,
      `markdown/cleanup/rules.rs`, `markdown/compose/context/catalog.rs`,
      `markdown/compose/expression/catalog/{mod.rs,tests.rs}`,
      `markdown/schemas/{mod.rs,resolve.rs}` and `tests/{baseline_grammar,clean_quoting,embedded_sources}.rs`,
      `user_events/classification.rs`); in
      `lib/examples/{expression_doc_generator,lifecycle_schema_generator,user_event_catalog}.rs`;
      in `darkmatter/justfile`; and in `lib/tools/user_event_inventory.py` where
      it names a moved path.
    - Before deleting `darkmatter.yaml`, copy its text to the test fixture
      `darkmatter/lib/tests/fixtures/aggregate_catalog.yaml`. The old-reader
      tests (`embedded_sources.rs::mutation_columns` and
      `catalog.rs::the_catalog_envelope_is_detected_by_content`) include that
      fixture under their own virtual path
      `darkmatter/registration/aggregate-catalog.yaml`, so `./partials/`
      imports resolve. Namespace mutations are covered by loader A. Update the
      `catalog.rs` module doc that names the deleted file.
    - Rewrite the trigger per R2. Update the include in
      `dmls/src/overlay/mod.rs` tests and any trigger-name use in
      `user_events/authoring.rs`.

### Wave 2 (parallel)

- [x] Test references
    - Update moved paths and expected identities in darkmatter lib, cli, and
      dmls tests, fixtures, and benches, and in `simplified-schema` and
      `content-policy` source comments, tests, and fixtures that name them.
    - Add tests: a scan of the `darkmatter` package-area schema root finds the
      trigger and no registration file; `@darkmatter:config`, `:host`,
      partial stems, and `kind: list` work from a directory outside any
      checkout; each namespace file passes `md schema validate` and DMLS
      namespace checks.

- [x] Claudine references
    - Update `claudine/lib` and `claudine/cli` sources and tests that name moved
      paths (`registration.rs`, `registration/inspect.rs`, `legacy.rs`,
      `repair_tests.rs`, `config/setup.rs`, doctor, setup, the shipped-artifact
      test) and comments in `claudine/registration/action.yaml`.
    - Prove a host declaration of a built-in root is still refused and
      Claudine's `current.yaml` extension is admitted.

- [x] CI inputs
    - Apply R22 to `.github/ci/permission-inputs.json` and finish the golden
      comparison test.
    - Update `scripts/ci/test_permission_scope.py`,
      `scripts/ci/test_affected_scope.py`, `.github/ci/schemas/README.md`, and
      any `source-inputs` metadata naming a moved path.
    - Run both Python test files with `python3`.

- [x] Prompt references
    - Update active references in `prompts/_add/*.md`. Leave specs, plans, and
      logs alone (R23).

### Wave 3

- [x] Artifact regeneration
    - Prerequisite: Waves 1 and 2.
    - Run root `just shipped-schemas`, then `just shipped-schemas --check` in
      `simplified-schema/`, `darkmatter/`, and `claudine/`.
    - Run `just user-event-catalog --check` in `darkmatter/`; when it reports
      drift, run `--write` and re-check.
    - Test: generation succeeds with a stale artifact and with a malformed one;
      a stale identity is refused at runtime and the fallback result equals the
      artifact result.

- [x] Editor navigation
    - Prerequisite: Source move.
    - Implement R8, including semantic and protocol tests: `ctx`, base
      `current`, and an inherited `fm` member reach the moved library; a
      Claudine `current` member reaches Claudine's declaration; a workspace
      with an unrelated file at the same relative path gets no link.
    - Risk: CRLF checkouts on Windows; cover the normalization with a CRLF
      fixture.

**Checkpoint:** the Phase 1 goldens pass unchanged;
`rg -n "darkmatter/schemas/(partials|darkmatter|list)" --glob '!**/{fixes,features}/**'`
reports only documentation lines scheduled for Phase 6; `just test` and
`just lint` pass in all four areas.

## Phase 4: Error contracts

### Wave 1 (parallel)

- [x] Facet enums
    - Implement R9; regenerate `classification.yaml` with its generator and
      update the count assertions in `classification.rs`.
    - Add a test with an exhaustive `match` over `EventDisposition`,
      `EventOrigin`, `EventSeverity`, and `EventApp` that proves each serialized
      value is in the declared enums of `event_common`, the action and routine
      arms, and `err`.

- [x] Integer facts
    - Apply R18 across `darkmatter/user-events/**/event.md`.
    - Run `just user-event-catalog --write`, then `--check`; run the producer
      contract tests in Darkmatter and Claudine.
    - Test: `shell/failed` rejects `exit_code: 1.5`.

- [x] Record constraint
    - Implement the `simplified-schema` half of R12: `types.rs`, `grammar.rs`,
      `serialize.rs`, `convert.rs`, `json_shape.rs` keyword list, subtype
      comparison, `validate.rs` cache and problem expansion.
    - Tests: parse and serialize round trip; invalid value refused; a check's
      relative paths appear under the record path, including inside arrays and
      union arms; a cache without a check validates structurally.
    - Risk: `Constraint` is matched exhaustively in several crates; build the
      workspace members that depend on it.

### Wave 2

- [x] Record types
    - Prerequisite: Facet enums, Record constraint.
    - Apply R10 and R11. Replace every reference to `finished_action` and
      `finished_routine`. Check `darkmatter/cli/schemas/output/*.yaml` and
      `darkmatter/docs/schemas/err.yaml` against the new types.
    - Keep preparation acyclic: resolving `user-event.yaml` and `error.yaml`
      must not call `embedded_catalog` or load globals.

### Wave 3

- [x] Contract index
    - Prerequisite: Record types, Integer facts.
    - Implement R13, R14's boundary selection as a query API on the catalog,
      R15, and R21. Query lazily by code and path; build no per-document or
      per-guard copy of event and cause combinations.
    - Tests: every active code on each host has a usable detail shape, including
      codes without their own template; an inactive planned code is absent;
      `lifecycle/not-allowed` equality excludes `/resume` and `/shell`, each
      child exposes its own contract, and `detail.changed` elements are typed;
      two codes with equally named objects and different members expose only
      the shared members under a family selection; external names-only and
      absent inventories behave per R13.

### Wave 4

- [x] Record checker
    - Prerequisite: Contract index.
    - Add `darkmatter/lib/src/user_events/contracts.rs` implementing the R12
      check. Factor `PreparedTemplate::validate_facts` so both it and the check
      produce `ValidationProblem` values from one code path; strip `title`,
      `message`, and `cause` before the per-code check. Use strict validation
      with no coercion, defaults, reads, or evaluation.
    - Install the check per R12.
    - Prove loader B in-process, plus its three CLI rows.
    - Existing event-template and CLI output-schema tests must pass: a record
      Darkmatter emits that now fails is a producer or declaration defect, fixed
      in the template declaration or producer in this task.

- [x] Completeness check
    - Prerequisite: Contract index.
    - Implement R19 with a test that injects a code lacking a template.

- [x] Contract artifacts
    - Prerequisite: Record checker, Completeness check. Runs after both, as the
      wave's last step.
    - Increment the Phase 4 revisions of R7.
    - Regenerate with root `just shipped-schemas`; run the three `--check`
      commands and `just user-event-catalog --check`.

**Checkpoint:** R1-F2's invalid records are rejected by
`DarkmatterSchemas::validate` and `md schema validate`; `just test` and
`just lint` pass in `simplified-schema/`, `darkmatter/`, and `claudine/`.

## Phase 5: Guarded checking and real paths

### Wave 1

- [x] Scope narrowing
    - Rewrite `scope/mod.rs::event_member_shape` and
      `scope/projection.rs::DeclaredTypes::with_event_types` use onto the R13
      and R14 queries.
    - Keep the conservative guard rules (true conjunctions, then branches,
      enclosing guards; nothing from inequality or else).
    - Tests: unguarded reads assume no code; the spec's
      `lifecycle/failed` + `shell/failed` example; an outer guard alone selects
      no cause detail; a cause guard proves presence; family guards; nested
      cancellation boundaries; write invalidation still ends facts.

### Wave 2 (parallel)

- [x] Preflight wiring
    - Implement R16 in `lifecycle/validate.rs`. Update tests that name these
      functions, including the type-scope ownership guards in the darkmatter,
      claudine, and dmls test trees.
    - Tests: both R1-F3 reproductions are rejected by
      `reject_incompatible_calls`, by `md compose`, and by Claudine preparation,
      before any action runs.
    - Prove reuse with `Work::EventContractPreparation`: a second check of the
      same handlers adds zero, and an unguarded handler prepares no template.

- [x] Editor surfaces
    - Move `dmls/src/overlay/error_codes.rs` onto the index: remove its own
      detail-field derivation and `list_codes`; completion, hover, and
      diagnostics for `err`, `err.cause`, nested members, and enum values come
      from the catalog queries.
    - A names-only field is listed, and its hover says typed checking is
      unavailable; it gets no children and no mismatch diagnostic.
    - Apply R17.
    - Protocol tests: nested completion under guards; `exit_code` hover reports
      an integer; passing it to an object-only function is diagnosed; registered
      facet values accepted and unknown ones rejected on built-in hosts; event
      without cause; host-specific code; external names-only field; the same two
      R1-F3 handlers give the verdict preflight gives.

### Wave 3

- [x] Cancellation records
    - Prerequisite: Wave 2.
    - Drive `CancellationCause::error_with` through the real paths (Darkmatter
      runtime and run guard callers in `lib`; Claudine's
      `composition/lifecycle/cancellation.rs` and `sequence/task/group.rs`,
      next to `composition/lifecycle/tests/container_runtime.rs`) with a failing
      shell leg, a failing lifecycle action, and a nested cancellation.
    - Validate each emitted `to_value()` against `cancellation_error`, and
      assert no `type`, `at`, `title`, or snapshot-internal field appears.
    - Confirm the saved-snapshot round-trip tests pass unmodified.
    - Test DMLS and preflight typing of `err.detail.group` and
      `err.detail.cause.detail` under the exact guard on the Claudine host, and
      that a `type` guard excludes the cancellation record.

- [x] Handler coverage
    - Prerequisite: Wave 2.
    - Add a test that walks every active code on both hosts: its template
      example, as event and as immediate cause, validates through loader B; each
      `detail-usage` entry marked `lifecycle` and each fact the code's docs name
      for a handling decision resolves to a typed member; no such member is an
      open `object` or untyped leaf. Declarations that carry arbitrary caller
      data (`any`) are allowed only for caller values; a known recovery fact
      found inside one gets its own typed field in the template and producer.

**Checkpoint:** `just test` and `just lint` pass in `darkmatter/` and
`claudine/`.

## Phase 6: Documentation and final validation

### Wave 1

- [x] Matrix audit
    - Walk every row of the Input Robustness Matrix, add each missing cell, and
      list row-to-test names in `implementation-log.md`.
    - Grep the new code for `serde(default)`, `filter_map`, `unwrap_or_default`,
      and `.ok()`; give each hit on a load-bearing field a matrix cell.

### Wave 2 (parallel)

- [x] Darkmatter docs
    - Update the layout and namespace example in
      `darkmatter/docs/topics/{host-registration,configuration,permissions,host-functions,darkmatter-expressions,expression-engine}.md`,
      `topics/schemas/{authoring-schemas,definition,dmls-schema-support,schema-discovery}.md`,
      `topics/state-management/context-variables.md`,
      `docs/{cli/schema,functions/load-data,functions/try,rendering/style,schemas/darkmatter-schema}.md`,
      and the area README where it shows the layout. Explain `registration/`
      versus `schemas/`.
    - `docs/topics/lifecycle/error-handling.md` and
      `docs/errors/user-events.md`: typed fields table, the guarded detail read,
      the cause example from the spec, family-guard behavior, the cancellation
      record, external names-only behavior. Write for a developer new to the
      repository.

- [x] Neighbor docs
    - `claudine/docs` (`cli/{doctor,setup}.md`,
      `topics/{configuration,schemas}.md`, `topics/state-management/*.md`, and
      `topics/error-architecture.md`, the page covering
      `composition.cancelled`).
    - `simplified-schema/docs/topics`
      (`language/{objects-and-named-types,schema-documents}.md`,
      `shipped-artifacts.md`), documenting the `error-record` constraint as
      reserved for error record declarations.
    - `content-policy/docs`, `docs/topics/ci-cd.md`, `docs/cicd/evidence.md`,
      and `docs/dependencies.md` files only where they name a moved path.

- [x] Skills update
    - Repo skills: `.claude/skills/claudine/`,
      `.claude/skills/darkmatter/{SKILL,dmls,expressions,library-surfaces,lifecycle,schema,user-events}.md`,
      `.claude/skills/simplified-schema/` (including
      `shipped-and-identities.md`).
    - Caller skills: `darkmatter/docs/use-skills/use-darkmatter/authoring.md`,
      `use-dmls/schemas.md`, `claudine/docs/use-skills/use-claudine/config.md`,
      with the guarded read and cause example, transcluded from the docs with
      `::file … interpolate=false` where expressions must survive.
    - Run `just publish-skills` in `darkmatter/` and `claudine/` and read the
      published examples for accidental interpolation.

### Wave 3

- [x] Final validation
    - Run root `just shipped-schemas`, the three `--check` commands, and
      `just user-event-catalog --check`.
    - Run `just test` and `just lint` in `simplified-schema/`, `darkmatter/`,
      `claudine/`, and `content-policy/`; run `just test-l2` in `darkmatter/`.
      Treat a timeout as a failure.
    - Real `md` invocations from a temporary directory outside the checkout:
      validate a `@darkmatter:` reference, a `kind: list` document, and the two
      loader B CLI failures. From the repository: validate one
      `user-events/**/event.md` through the trigger.
    - Run `rg` for `schemas/darkmatter.yaml`, `schemas/partials`, and
      `finished_action` outside `fixes/` and `features/`; fix every hit.
    - Add no CI matrix, cell, or UI test tier. Native Windows and WSL2 coverage
      comes from the existing schedule; new path comparisons use forward-slash
      virtual paths and the CRLF fixture.

- [x] Review handoff
    - Complete `implementation-log.md` with departures, the matrix row-to-test
      list, and these items for post-implementation review: the six namespace
      descriptions; the `error-record` constraint spelling; the R15 family
      compatibility results for object members; the integer fields of R18 and
      the numeric names left unchanged; the lifecycle docs examples; the
      expected unknown permission comparison for the move.
    - State for each of R1-F1, R1-F2, and R1-F3 the tests that close it.
    - Set `implemented: true` in `spec.md` frontmatter. Leave the directory in
      place and commit nothing.