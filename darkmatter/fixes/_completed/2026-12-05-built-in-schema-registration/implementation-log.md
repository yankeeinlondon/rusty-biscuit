---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-built-in-schema-registration/spec.md"
plan: "darkmatter/fixes/2026-12-05-built-in-schema-registration/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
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
decisions-for-review:
  - |-
    The definition-free baseline was not switched to the `fm` namespace in Phase 2.
    The plan's Built-in assembly task says to derive it from there. The namespace files do not exist until Phase 3, so Phase 2 adds `inline_baseline`, proves it equals the published baseline, and leaves production on the aggregate catalog.
    Alternative: compile the fixture texts in now. That would keep two copies of the content for one phase. Reversing costs nothing once Phase 3 lands.
  - |-
    An error inside an imported library names that library's file, not the namespace file that imported it.
    The plan asks for file, field, reason, and position without saying which file. The author has to edit the library, so the position points there; the cost is that the namespace that reached it is not named.
    Reversing means changing `Namespace::refused` in `builtin_namespaces.rs` and its tests.
  - |-
    Go-to-definition of `fm.<key>` goes to the document's own key first, and nowhere when the document's schema retypes that key.
    The plan only says an inherited `fm` member reaches the library. Linking to the library in those two cases would show a declaration that does not apply.
    Reversing means removing the `document_root()` branch of `built_in_global_definition` in `dmls/src/providers/dsl.rs`.
  - |-
    Hover names the declaring file for every built-in global and member, in a matching checkout or not.
    The spec asks for embedded provenance outside a matching checkout. Hover does not check the checkout, so it says the same thing everywhere; the cost is one more line per hover. `current` members already did this.
    Reversing means removing the `declared_in` calls in `dmls/src/overlay/expressions.rs` and two pinned expectations.
  - |-
    `recursive_schema_golden/manifest.yaml` keeps the old paths.
    They name frozen fixture copies and where each was taken from, so the checkpoint's `rg` still lists them, beside two deliberate uses of the old identity in `shipped_artifacts.rs`.
  - |-
    Integer facts: three names outside the plan's list became `number(integer)` too.

    The plan said to change "exactly these names". `arm`, `authored_column`, and `collides_with` were left out, but they are array positions and column numbers that Rust always supplies as whole numbers. Leaving them as `number` would let a record claim column 1.5. To follow the plan literally, change those three back in the templates.
  - |-
    A number written for a text field of an error record is accepted, because document validation converts it first.

    The plan's test matrix lists `title: 3`, `message: 3`, a boolean iteration `label`, and a number for a cancellation's `group` or `leg` as errors. Darkmatter turns a scalar into text for every frontmatter value declared as a string, before anything is judged, so the record that is checked already holds "3". The same plan (R12) says conversion treats the record marker as a plain annotation, so it was left alone, and a test pins the behavior. Refusing them would mean switching conversion off inside error records. An event's `detail` is not converted, so `exit_code: "1"` is refused.
  - |-
    The sample `shell/failed` record in review-1.md is now refused.

    Its `detail` has only `exit_code`, while the code's template requires `reason`. The tests use the same record with `reason: execution_failed` added.
  - |-
    The editor now warns when a handler compares an error field with a value that field can never have.

    The plan asks for unknown facet values to be rejected but names no error for it. A comparison such as `err.severity == 'fatal'` is now the existing `expression/unknown` warning with a new reason, `unknown_event_value`, and the field's name in `detail.member`. It also covers a typed detail field such as `err.detail.reason`.

    Alternative: reuse the "unknown error code" reason, which would describe the mistake wrongly. Reversing means removing that branch from `error_code_diagnostics` in `dmls/src/diagnostics/frontmatter.rs` and the reason from the `expression/unknown` template.
  - |-
    Only a positive `==` comparison tells Darkmatter which error a handler has.

    The shared type checker could also work it out when every other value is ruled out (the `else` of a `!=`). The plan says nothing may be proven that way, so the checker records the compared value only for a true `==`. A handler written the other way round gets fewer checks, never wrong ones.
  - |-
    The shared list errors have no field types in the editor for hosts other than `md` and Claudine.

    Before, the editor showed types for `dm.list.*` fields there. The plan makes every external host's fields names only, so they now read "type is unknown". Reversing means giving those entries a declaration in `EventTypeCatalog::external`.
  - |-
    Three documented handlers were changed because the editor flags them.

    `err.type == 'agent' && err.detail.provider_message` reads a field that several agent errors do not have. The examples now use `err.code == 'agent/exited'`. The alternative is to stop flagging a family's uncommon fields, which would hide misspelled ones.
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

# Implementation Log for 2026-12-05-built-in-schema-registration (6 phases)

## Phase 1

### Dependency gate (R1): passes

| Check | Result |
| --- | --- |
| `spec.md` of `2026-12-05-event-templates-own-their-messages` (in `darkmatter/fixes/`) | `implemented: true` |
| `rg LEGACY_DETAIL_USAGE darkmatter/lib/src/` | no match (exit 1) |
| Producer contract index | `PRODUCER_CONTRACTS` in `darkmatter/lib/src/user_events/producer_contracts.rs` |
| Templates | all 158 `darkmatter/user-events/**/event.md` files name `detail` in their frontmatter |

### Baseline goldens

No production code changed. The goldens are under
`darkmatter/lib/tests/fixtures/registration_baseline/`, and no golden may name
a source path: the test fails if one does.

| Behavior a move must preserve | Test |
| --- | --- |
| Catalog order of the six globals | `registration_baseline::the_catalog_declares_the_goldens_globals_in_order` |
| Document baseline, lowered with shared types and definition-free (defaults included) | `registration_baseline::the_document_baseline_is_unchanged` |
| Each global's name, description, lowered definition, and availability in every `md` event | `registration_baseline::the_{fm,ctx,current,env,err,timing}_global_is_unchanged` |
| 30 frontmatter verdicts with their problems and applied defaults, and 7 verdicts for arbitrary `env` values | `registration_baseline::the_validation_verdicts_are_unchanged` |
| The four default permission probes | `config::widening::tests::the_shipped_permission_defaults_are_unchanged` |

- Tier and fidelity: all L1, in-process through the public API. The permission
  test is a unit test because the probe is private.
- The permission golden was extracted from
  `git show HEAD:darkmatter/schemas/darkmatter-config.yaml` by a separate
  script, not copied from the code under test.
- The expanded `fm` lowering is 2 MB, so it is pinned by length and BLAKE3
  digest; the shared form is stored in full.
- Globals are lowered with their acyclic types expanded, so those goldens do
  not pin which types the resolver stores.
- Negative control: changing one type in `timing.json` failed its test at the
  changed line; the file was then restored.
- The input robustness matrix does not apply: this phase reads no new format.

### Verification (Linux)

- Bracket 1: `just test-slice` over the new tests plus the
  `context_construction_guard` and `test_layout` guards: 18 passed.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/`: 20555 passed, 10
  skipped by the tier filter, none slow. `just lint` passes.
  `just check-tier-coverage darkmatter`: no stranded test.
- Bracket 3: skipped. Only test code and fixtures were added, so nothing a
  dependent package can observe changed.
- Cross-OS: no OS-specific, path, or process code changed, so the check is
  left to the final phase.
- The test and lint runs included the uncommitted work of
  `2026-12-04-dmls-perf-part2` that was already in the tree.

## Phase 2

The built-in globals can now be assembled from one namespace file each, and
each declaration records where it is authored. Production still reads the
aggregate `darkmatter.yaml`; Phase 3 switches it when the files move.

### What landed

- **Embedded namespaces** (`simplified-schema`):
  `prepare_embedded_namespace_document` and
  `parse_namespace_schema_document_with_mode`. The whole private `types` table
  is lowered, used or not.
- **Open object**: `check_kind` accepts an empty, unconstrained object for
  `OpenObject` only.
- **Built-in assembly**: `markdown/schemas/builtin_namespaces.rs`, reached
  through `GlobalCatalog::from_namespace_sources`.
- **Provenance**: `GlobalProvenance` and `MemberOrigin` on the declaration and
  its record. Darkmatter's preparation revision is 8 and Claudine's is 10; both
  artifacts are regenerated.

### Requirement to test

All are L1, in-process through the public API, except the one unit test named.

| Requirement | Test |
| --- | --- |
| R4: `$extends` into an embedded partial; `Sharing` honored | `embedded_namespaces::{a_namespace_composes_from_an_embedded_library, sharing_decides_whether_a_structured_member_is_stored}` |
| R4: an unused type that is unknown or unresolvable | `embedded_namespaces::an_unused_type_that_does_not_resolve_is_refused` |
| R4: uncached mode reads no artifact; no disk access | `embedded_namespaces::{uncached_preparation_reads_no_shipped_artifact, nothing_outside_the_supplied_documents_is_read}` |
| R5: same globals and order as the aggregate catalog | `builtin_namespaces::the_namespace_files_declare_the_aggregate_catalogs_globals` |
| R5: the `fm` namespace is the document baseline | `builtin_namespaces::the_fm_namespace_is_the_document_baseline` |
| R5: definition-free baseline | unit test `markdown::schemas::builtin_namespaces::tests::the_fm_namespace_resolves_inline_to_the_published_baseline` |
| R5: missing, duplicate, unknown name; `extend`; `current` differs from `ctx` | `builtin_namespaces::{a_missing_or_unexpected_file_is_refused, an_extension_is_refused_and_an_ordinary_declaration_loads, a_current_that_differs_from_ctx_is_refused}` |
| R6: empty open `env`, closed empty `env`, empty named root | `builtin_namespaces::{an_empty_env_is_an_open_object_naming_no_member, an_empty_root_other_than_env_is_refused}` |
| R7: every global and member located at its key | `builtin_namespaces::{every_global_and_member_is_located_where_it_is_authored, a_member_written_in_the_namespace_is_located_in_it}` |
| R7: record round trip; null for other catalogs | `builtin_namespaces::provenance_round_trips_through_a_record` |
| Loader A: document, `kind`, `namespace`, `extend`, `description`, `$schema`, unknown key, `types` | the remaining `builtin_namespaces::a*_refused`, `*_verdict`, and `*_loads` tests |
| Loader C: provenance absent, wrong type, unknown member, bad member position; null and valid load | `shipped_artifacts::{an_absent_provenance, a_provenance_of_the_wrong_type, an_unknown_provenance_member, a_member_position_of_the_wrong_type, a_recorded_position_is_served_and_a_null_one_is_none}` |

Four mutations of the new code (ignore a closed `env`, skip the duplicate
check, accept `extend: true`, misname a failing `types`) each failed exactly
the test that covers them; they were reverted.

### Verification (Linux)

| Gate | Result |
| --- | --- |
| Bracket 1: `hug blast-radius` per package | 63, 324, and 3 dependents listed; over the limit for Darkmatter, so only the changed tests were sliced (174 passed) and bracket 2 followed |
| Bracket 2: `just test --no-fail-fast` | `simplified-schema` 2819 + 2341, `darkmatter` (lib, CLI, DMLS, Zed CLI) 20578, `claudine` 17839: all passed |
| `just lint` in all three areas | passes; `simplified-schema` first failed on `result_large_err` in the new test file, fixed by boxing the error in its helpers and rerun |
| `just shipped-schemas --check` in all three areas | passes |
| `just check-tier-coverage` | passes; no stranded test |
| Bracket 3: dependents | the crates that use this seam are Darkmatter's CLI and DMLS and Claudine, all run in full in bracket 2; the other dependents only render Markdown |

The Phase 1 goldens pass unedited. No test took 5 s or more. The change adds
no OS-specific code and handles paths only as virtual strings, so the
cross-OS run is left to the final phase.

### Departures and notes

- `prepare_embedded_namespace_document` builds on `lower_embedded_schema`, not
  on `prepare_embedded_inline_with_types`, which wraps it without a sharing
  parameter.
- Provenance reads the declaring site that composition already records
  (`SchemaShape::composed_member_site`) instead of walking each library's YAML
  again.
- `CatalogErrorReason::WrongKind` is now a struct variant, because two formats
  expect different kinds. `NamespaceDocumentError` gained `UnresolvedTypes`.
- `DARKMATTER_CATALOG_PATH` stays until Phase 3, because the aggregate catalog
  is still read.
- An open object is one with no constraint at all; the plan says "non-closed".
- Smell grep over the diff (sleeps, ignored tests, feature names in comments):
  one `#[allow(clippy::too_many_arguments)]`, matching its neighbors.
- The agent skill and language page for namespace files describe the new
  function; the remaining documentation is Phase 6.

## Phase 3

Darkmatter's shipped sources moved to `darkmatter/registration/`. Six
namespace files replace `darkmatter.yaml`, and the runtime, fallback, and
generation paths all assemble the built-in catalog from them. The Phase 1
goldens pass unedited.

### Requirement to test

| Requirement | Test |
| --- | --- |
| Six namespace files are the built-in catalog, with positions | `builtin_namespaces::the_namespace_files_are_the_built_in_catalog`, `embedded::…::the_namespace_files_cover_every_global_outside_the_import_table` |
| Baseline, globals, and permission defaults unchanged | `registration_baseline::*`, `config::widening::tests::the_shipped_permission_defaults_are_unchanged` |
| The old one-file catalog means the same | `global_catalog::an_aggregate_catalog_loads_from_texts_alone_and_declares_the_built_in_globals` |
| The area's schema root finds the trigger and no registration file | `user_event_authoring::the_package_area_schema_root_holds_the_trigger_and_no_registration_file` |
| `@darkmatter:config`, `:host`, a partial stem, and `kind: list` outside a checkout | `schema_validate_shipped_artifacts::shipped_schemas_resolve_outside_any_checkout` |
| Each namespace file validates | `schema_validate_shipped_artifacts::each_built_in_namespace_file_validates_in_a_checkout` (`md`), `yaml_document_editor::the_built_in_namespace_files_are_valid_namespace_documents` (DMLS) |
| A host may not declare a built-in root | `host_namespaces::a_reserved_or_malformed_namespace_name_is_refused_at_the_name` (existing; names all six) |
| Claudine's `current` extension is admitted | `claudine` `host_catalog::current_is_extended_with_the_two_pid_members` (existing) |
| Generation over a stale or malformed artifact | `shipped_artifacts::the_generator_checks_emits_and_writes` |
| A stale identity is refused, and the fallback equals the artifact | `shipped_artifacts::a_catalog_of_another_identity` |
| Navigation to `ctx`, `current`, `fm`, `err`, `timing`, `env`; CRLF checkout | `built_in_definitions::built_in_globals_define_in_the_files_of_a_matching_checkout` |
| A Claudine `current` member reaches Claudine's file | `built_in_definitions::a_host_member_of_current_defines_in_the_hosts_file_beside_the_built_in_ones` |
| An unrelated file at the same path gets no link | `built_in_definitions::an_unrelated_file_at_the_same_path_is_no_definition` |

### Verification

| Area | `just test` | `just lint` |
| --- | --- | --- |
| `darkmatter` | 20585 passed | pass |
| `claudine` | 17839 passed | pass |
| `simplified-schema` | 2341 + 2819 passed | pass |
| `content-policy` | 177 passed | pass |

`just shipped-schemas --check` passes in all three areas, and
`just user-event-catalog --check` passes. `test_permission_scope.py` (21) and
`test_affected_scope.py` (494) pass.

Cross-OS, because navigation now reads and compares files:

| Package | Windows | WSL2 | macOS |
| --- | --- | --- | --- |
| `darkmatter-lsp` | 2658 | 2664 | 2665 |
| `darkmatter` | 14457 | 14524 | 14525 |
| `darkmatter-cli` | 3352 | 3374 | 3376 |

All passed in the first round.

Slow: the full runs reported 5 slow tests in `darkmatter` and 42 in
`claudine`, all existing, while both suites shared the host. No new test is
slow.

### Departures and notes

- The checkpoint's `rg` also lists `recursive_schema_golden/` (frozen copies
  that record where they came from) and two uses of the old identity in
  `shipped_artifacts.rs` (the value being refused).
- `prompts/_add/add-context-variables.md` named a file that did not exist,
  `darkmatter/docs/schemas/darkmatter.yaml`, so its launch check always
  failed. It now names `context-variables.yaml`.
- `a3_fault_item_hovers.json` changed for the new "Declared in" line.

## Phase 4

### What was built

- **Record constraint** (`simplified-schema`): `$constraints: {error-record: …}`,
  the `x-darkmatter-error-record` keyword, `RecordCheck`, and
  `ValidatorCache::with_record_check`.
- **Records**: `user_event_cause`, `user_event`, `cancellation_error`, and
  `public_error` in `registration/partials/user-event.yaml`; `finished_action`
  and `finished_routine` are replaced by one `finished_record`.
- **Record checker**: `user_events/contracts.rs`, installed by
  `document_validator_cache()` in `markdown/schemas/mod.rs`.
  `PreparedTemplate::validate_facts` uses the same functions.
- **Contract index**: `EventTypeCatalog` in `user_events/inspection.rs`.
- **Completeness**: `verify_detail_contracts`, called by `prepare_payload`.
- Preparation revisions: `simplified-schema` 7, `darkmatter` 9, `claudine` 11.

### Requirements and their tests

| Requirement | Test |
| --- | --- |
| R9 facets match the Rust enums | `user_event_records::declared_facets_list_every_value_a_record_serializes` |
| R10, R12, loader B, every row | `error_record_contracts::*` (10 tests, in-process) |
| Loader B, CLI rows | `darkmatter-cli` `schema_error_records::*` |
| R12 constraint: round trip, invalid value, paths in lists and unions, no check | `simplified-schema` `error_records::*` (9 tests) |
| R13 hosts, inactive code, external inventories | `error_contract_index::{every_code_of_a_built_in_host_has_a_typed_detail, a_built_in_index_lists_the_codes_the_host_publishes, an_external_host_publishes_codes_and_names_only}` |
| R14 boundaries and exact codes | `error_contract_index::{a_code_is_matched_exactly_and_each_child_has_its_own_contract, an_unguarded_record_has_the_hosts_codes_and_an_open_detail, a_cause_is_selected_by_its_own_facts_and_may_be_absent, a_cancellation_is_selected_by_code_and_holds_any_record}` |
| R15 families | `error_contract_index::a_family_exposes_only_what_every_code_proves` |
| R18 `exit_code: 1.5` | `error_record_contracts::detail_follows_the_codes_own_declaration` |
| R19 | `user_events::contracts::tests::every_active_code_has_a_contract_and_a_code_without_one_is_named` |
| R21 | `error_contract_index::a_contract_is_prepared_once_for_the_codes_a_query_selects` |

All are L1. The cancellation control is a record `CancellationCause::error_with`
produced; its test host knows only `composition.cancelled`, because Darkmatter
has no catalog that does.

### R18 decisions

Every name on R18's fixed list that a template declares changed. Each of the
17 added names changed too, because every producer supplies a Rust integer:

| Names | Producer |
| --- | --- |
| `action`, `action_index`, `total_actions`, `iteration` | `claudine` `error/user_events/lifecycle_facts.rs` |
| `step`, `item`, `observed` | `claudine` `error/user_events/` sequence and provider facts |
| `position` (heading line), `level`, `previous_level`, `root_level`, `children` | `user_events/document_schema.rs` |
| `expected_count` | `markdown/hash/stored.rs`, `document_schema.rs` |
| `count_before`, `count_after` | `compose/shell_expansion/parser.rs`, `compose/frontmatter_shell_expansion.rs` |
| `fields`, `names` | `compose/report_diagnostics/document_events.rs` |

### Gates

| Area | `just test` | `just lint` |
| --- | --- | --- |
| `simplified-schema` | 2827 + 2349 passed | pass |
| `darkmatter` (with CLI and DMLS) | 20607 passed, 10 skipped | pass |
| `claudine` | 17839 passed, 16 skipped | pass |
| `content-policy` | 177 passed, 4 skipped | not run; no source changed |

Dependents: `messenger`'s 31 research tests pass, and the other crates that use
Darkmatter (`research`, `playa-cli`, `sniff-detection-cli`, `biscuit-icon-cli`,
`biscuit-speaks-cli`, `biscuit-terminal-cli`, `claudine-gen`) compile with
their tests. They use no changed item, so no more of their tests were run.

`just shipped-schemas --check` passes in all three areas, as do
`just user-event-catalog --check` (158 templates, 172 codes) and
`just check-tier-coverage` (none stranded). No new test is slow. The OS check
is left to the final phase: no path, filesystem, or process code changed.

The first full Darkmatter run had 5 failures, all fixed:

- `context_construction_guard`: the checker built its own file context; it now
  shares `config::schema::shipped_only_context`.
- `registration_baseline::the_err_global_is_unchanged` and
  `a3_fault_item_hovers`: regenerated for the new `err` declaration.
- `registered_error_codes`: a detail column is now `number(integer)`.
- `shipped_schema_corpus`: `user-event.yaml` is listed as using `unknown`.

### Departures and notes

- `arm`, `authored_column`, and `collides_with` are also `number(integer)`;
  R18 does not list them (see `decisions-for-review`).
- A scalar written for a text field is converted before the record is judged,
  so five matrix cells are accepted (see `decisions-for-review`). The test is
  `error_record_contracts::a_scalar_written_for_an_envelope_string_is_converted`.
- No active code has an empty closed contract, so the `{}` row uses
  `session/interrupted`, which requires nothing.
- `error-record` is not in `json_shape.rs`'s list of unmodeled keywords, and
  subtype comparison is unchanged: conversion and comparison already ignore
  constraints they do not know, which is what R12 asks for.
- An existing test used `internal/bug` with an empty `detail`; that code
  requires `invariant`, so the test now supplies it.
- `error-record` is offered by DMLS inside `$constraints`, because the catalog
  must list every key the grammar accepts.
- `just test-slice` does not work in `simplified-schema/`; slices there used
  `cargo nextest run -p simplified-schema` with a filter.

## Phase 5

### What was built

- **Scope**: `event_member_shape` reads recorded guard facts only and asks
  `EventTypeCatalog::record_members`, for every path at or below `err`. A true
  `==` records its string (`ScopedType::equal_text`); nothing else selects a
  record.
- **Preflight**: `lifecycle_call_checks` passes the registry host's index. Its
  signature is unchanged.
- **Editor**: `KnownCodes` holds an `EventTypeCatalog` and derives no types.
  Completion and diagnostics cover every member that lists its values.
- **Templates**: the template branch of `with_site_scope` attaches Claudine's
  index for `err.cause` and applies the enclosing `::block` guards.
- **`expression/unknown`**: new reason `unknown_event_value` and fact `member`.

### Requirements and their tests

| Requirement | Test (all L1) |
| --- | --- |
| R14, R15 guards: unguarded, the spec example, outer only, cause presence, families, inequality and else, nested cancellation, writes | `darkmatter` `error_contract_guards::*` |
| R16, both R1-F3 reproductions, in-process | `error_contract_guards::preflight_rejects_a_call_the_guarded_record_can_never_satisfy` |
| R16, `md compose`, before any action | `darkmatter-cli` `compose_call_warnings::a_call_the_guarded_error_can_never_satisfy_is_refused_before_anything_runs` |
| R16, Claudine preparation, and cancellation typing there | `claudine` `call_check::a_call_the_guarded_error_can_never_satisfy_fails_preparation` |
| R21 reuse | `error_contract_guards::preflight_prepares_a_guarded_contract_once` |
| Editor: nested completion, integer hover, rejected calls, values, cancellation, host codes, external names | `darkmatter-lsp` `registered_error_codes::record_types::*` |
| R17 | `darkmatter-lsp` `user_event_templates::a_guarded_cause_is_typed_by_the_causes_own_code` |
| R20 real paths: container runner, run guard, group legs with a shell and a lifecycle failure, nested records | `claudine` `container_runtime::cancellation_records::*`, `container_regressions::a_sibling_failure_reaches_every_cancelled_descendant_as_a_public_record` |
| Handler coverage | `error_contract_handlers::*` |

Darkmatter's own runner and run guard are driven through Claudine's host,
because `md` reports no cancellation record. The snapshot round-trip tests
(`claudine` `diagnostics::snapshot::tests`) are unmodified.

### Gates

| Area | `just test` | `just lint` |
| --- | --- | --- |
| `darkmatter` (with CLI and DMLS) | 20629 passed, 10 skipped | pass |
| `claudine` | 17844 passed, 16 skipped | pass |

Test scope, smallest first:

1. Slices of the changed modules and new tests in both areas, until green.
2. The full suites above. The first run had two failures in each area: the
   `a3_lifecycle_faults` golden and the `depth3` fixture in Darkmatter, and in
   Claudine the two `host_catalog::lifecycle_artifact` tests, whose artifact
   needed regenerating for the new `member` field. All are fixed.
3. Dependents: no crate outside these two areas names a changed item, so none
   of their tests were run.

`just user-event-catalog --check`, `just shipped-schemas --check` (in
`simplified-schema`, `darkmatter`, and `claudine`), and
`just check-tier-coverage` pass. `just slow-tests fresh` lists no new test.
The OS check is left to the final phase: no path, filesystem, or process code
changed.

### Departures and notes

- `every_documented_handler_reads_typed_facts` found three documented handlers
  that read a field their guard does not prove; the docs were corrected.
- Two test fixtures compared `err.type` with `'cap'`, a retired value the
  editor now flags; they use `'agent'`. The `a3_lifecycle_faults` golden gained
  the same new warning for `err.kind == 'timeout'`.
- No known recovery fact was found inside a declaration without a type; only
  `parameters/*`'s `value` (the caller's own) has none.

## Phase 6

Documentation, the input matrix audit, and the final gates. No production code
changed in this phase: one doc comment, four test files, docs, and skills.

### Requirement to test

| Requirement | Test |
| --- | --- |
| Matrix gaps found by the audit | new cells in `error_record_contracts::{detail_follows_the_codes_own_declaration, a_cancellation_record_wraps_the_failure_that_began_it}`; new `shipped_artifacts::an_unreadable_provenance_falls_back` |
| Every documented handler reads typed facts, now including the lifecycle error page | `error_contract_handlers::every_documented_handler_reads_typed_facts` |
| Shipped schemas work without a checkout | `schema_validate_shipped_artifacts::shipped_schemas_resolve_outside_any_checkout`, and the `md` runs below |

### Input matrix: row to test

Loader A, in `darkmatter/lib/tests/l1/builtin_namespaces.rs`:

| Row | Test |
| --- | --- |
| Control | `the_namespace_files_are_the_built_in_catalog`, `the_fm_namespace_is_the_document_baseline` |
| Document shapes | `a_file_that_is_not_one_yaml_mapping_is_refused`, `an_unknown_key_is_refused` |
| `kind` | `a_kind_other_than_namespace_schema_is_refused` |
| `namespace` | `a_malformed_namespace_name_is_refused`, `a_missing_or_unexpected_file_is_refused` |
| `extend` | `an_extension_is_refused_and_an_ordinary_declaration_loads` |
| `description` | `a_description_gets_the_shared_parsers_verdict` |
| `$schema` | `a_schema_that_is_not_one_mapping_is_refused`, `an_empty_env_is_an_open_object_naming_no_member`, `an_empty_root_other_than_env_is_refused` |
| `types` | `an_invalid_private_type_is_refused_and_a_valid_table_loads` |
| Cross-file | `a_current_that_differs_from_ctx_is_refused` |

Loader B, in `darkmatter/lib/tests/l1/error_record_contracts.rs`:

| Row | Test |
| --- | --- |
| `code`, `type`, `subtype`, `kind` | `a_code_and_its_segments_agree` |
| `severity`, `app`, `at`, `retry_at`, `title`, `message`, `location` | `the_envelope_fields_hold_their_declared_values` |
| `origin`, `disposition` | `origin_and_disposition_go_together_on_an_actionable_record` |
| `trail`, `related` | `trail_and_related_are_lists_of_declared_frames` |
| `detail` | `detail_follows_the_codes_own_declaration`, `a_contract_requiring_nothing_accepts_an_empty_detail_and_null_needs_a_declaration` |
| `cause` | `an_immediate_cause_has_its_own_contract` |
| cancellation rows | `a_cancellation_record_wraps_the_failure_that_began_it` |
| A scalar written for a text field (converted) | `a_scalar_written_for_an_envelope_string_is_converted`, and the `group`/`leg` cells |
| CLI wiring | `schema_error_records::schema_validate_rejects_a_record_that_breaks_its_codes_contract` |

Loader C, in `darkmatter/lib/tests/l1/shipped_artifacts.rs`: control and null,
`a_recorded_position_is_served_and_a_null_one_is_none`; refusals,
`an_absent_provenance`, `a_provenance_of_the_wrong_type`,
`an_unknown_provenance_member`, `a_member_position_of_the_wrong_type`; fallback
to the same catalog, `an_unreadable_provenance_falls_back`.

Code-smell grep over the fix's production changes (`serde(default)`,
`filter_map`, `unwrap_or_default`, `.ok()`): no `serde(default)`. The hits on a
load-bearing read are three, each guarded by a test that fails if it ever
discards something: `contracts.rs` preparing the record types (every refusal
cell of Loader B), `inspection.rs` reading a code's detail
(`every_code_of_a_built_in_host_has_a_typed_detail`, and artifact generation
through `verify_detail_contracts`), and `builtin_namespaces.rs` reading a
library for a position (`every_global_and_member_is_located_where_it_is_authored`).
The rest format text or read editor state.

### Review findings closed

- **R1-F1 (relocation).** `builtin_namespaces::*`, `registration_baseline::*`,
  `shipped_artifacts::*`,
  `config::widening::…::the_shipped_permission_defaults_are_unchanged`,
  `user_event_authoring::the_package_area_schema_root_holds_the_trigger_and_no_registration_file`,
  and DMLS `built_in_definitions::*` and `current_members::*`.
- **R1-F2 (record validation).** `error_record_contracts::*`,
  `schema_error_records::*`, `error_contract_handlers::*`, Simplified Schema's
  `error_records::*`, and Claudine's
  `a_sibling_failure_reaches_every_cancelled_descendant_as_a_public_record`,
  `a_cancelled_container_holds_a_public_record`, and
  `a_cancelled_runs_cleanup_reads_the_public_record`.
- **R1-F3 (preflight and editor agree).** `error_contract_guards::*`,
  `compose_call_warnings::a_call_the_guarded_error_can_never_satisfy_is_refused_before_anything_runs`,
  Claudine's `a_call_the_guarded_error_can_never_satisfy_fails_preparation`,
  and DMLS `registered_error_codes::…::{a_guarded_cause_number_is_an_integer_in_hover_completion_and_calls, the_calls_preflight_rejects_are_flagged}`.

### For the review

- **Namespace descriptions** (copied from the old catalog): `fm` "the
  frontmatter; its resolved definition is the built-in document baseline";
  `ctx` "context captured once at the start of the document's lifecycle";
  `current` "the same context, materialized lazily when an event reads it, plus
  any members the selected host adds"; `env` "environment variables captured
  once at the start of the document's lifecycle"; `err` "the active failure";
  `timing` "observed durations".
- **Constraint spelling:** `$constraints: { error-record: classified }` or
  `public`, block form only.
- **Family guards over objects** (`error_contract_index::a_family_exposes_only_what_every_code_proves`):
  objects and object lists intersect member by member; a member with two
  different types is removed; the wider of two compatible types is kept; a
  member is optional or nullable when it is for any code.
- **Integer facts:** R18's names where a template declares them, the
  dependency's `action`, `action_index`, `total_actions`, `iteration`, `step`,
  `item`, `position`, `level`, `previous_level`, `root_level`,
  `expected_count`, `count_before`, `count_after`, `children`, `fields`,
  `names`, and `observed`, plus three more listed under `decisions-for-review`.
  Numeric precision follows the producer: schema-validation `minimum` facts
  may remain fractional, while integer-valued occurrences of `minimum`,
  `maximum`, `limit`, `used`, `requested`, `target`, and `version` now declare
  `number(integer)`.

  > **2026-12-11 review correction:** This paragraph previously said those
  > seven names were left as `number`. That no longer describes the repaired
  > implementation. Verified by inspecting their declarations under
  > `darkmatter/user-events/**/event.md` and running
  > `error_contract_handlers::every_declared_fact_has_a_precise_type` through
  > `just test-slice`; its explicit exceptions preserve fractional schema
  > minimum values. Text-valued occurrences of these names keep their own
  > declarations.
- **Lifecycle doc examples:** `darkmatter/docs/topics/lifecycle/error-handling.md`,
  "Guard `detail` before you read it".
- **Permission comparison:** the base revision's checker reads the old schema
  path, so it reports this one comparison as unknown. That is expected and
  stays visible; the unit test above proves the defaults are equal.

### Departures and notes

- The caller skills write the guarded example out rather than transcluding it.
  `::file` can leave sections out but cannot select one, and the pages
  that hold the example are long.
- References to the old layout were left in frozen test fixtures
  (`recursive_schema_golden`, `host_registration_v2`,
  `schema_enhancements_matrix/PROVENANCE.md`), a dated research note, and
  Claudine's `timeline.md`: each records the layout of its date.
- Docs drift fixed on the way: `user-events.md` said the classification
  library has three types (it has five), and DMLS's repo skill named the
  removed `CURRENT_BASE_PATH`.

### Gates

| Gate | Result |
| --- | --- |
| Linux L1 | darkmatter area 20,630, simplified-schema 2,827 and 2,349 (two runs), content-policy 177, claudine area 17,844: all passed |
| `just lint` in the four areas; darkmatter `just test-l2`; `just check-tier-coverage` | pass |
| `just shipped-schemas`, the three `--check` commands, `just user-event-catalog --check` | current |
| `md` outside the checkout and through the repository trigger | as specified |

- The first darkmatter run had 13 `darkmatter-cli` failures and one slow test
  (5.46 s). A `just _repo_md` run beside it had rebuilt `target/debug/md`
  underneath it, which is the likely cause: the rerun with nothing beside it
  passed, none slow.
- Cross-OS ran because the fix touches more than three packages. Seven
  packages, no failures, no fix rounds:

| Package | macOS | Windows | WSL2 |
| --- | --- | --- | --- |
| simplified-schema | 2,827 | 2,826 | 2,827 |
| content-policy | 132 | 129 | 132 |
| darkmatter | 14,560 | 14,492 | 14,559 |
| darkmatter-cli | 3,378 | 3,354 | 3,376 |
| darkmatter-lsp | 2,673 | 2,666 | 2,672 |
| claudine | 8,226 | 8,127 | 8,226 |
| claudine-cli | 9,296 | 7,895 | 9,297 |

- After those runs `doctor.rs` was edited (below). Its tests were rerun on all
  four environments and Claudine's lint was rerun; the full suites were not.

### Slow tests

macOS and Linux had none. The Windows and WSL2 legs were run at the same time,
and the two rigs are one machine, so their package-run timings are inflated:
612 tests at or above 5 s on Windows (claudine-cli 572, darkmatter-lsp 34,
darkmatter-cli 4, darkmatter 1, claudine 1) and 846 on WSL2 (claudine-cli 835,
darkmatter-lsp 10, claudine 1). No non-overlapped package run was made.

Measured one at a time afterwards: every one of those outside `claudine-cli`,
and the 50 slowest `claudine-cli` tests on each rig. All but one took under
5 s. The other `claudine-cli` tests were not measured alone.

| Test | Windows alone | Change |
| --- | --- | --- |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | 5.80 s, now 2.90 s | one attempt: the test's two in-process registration loads now overlap the `doctor` child beside each |
