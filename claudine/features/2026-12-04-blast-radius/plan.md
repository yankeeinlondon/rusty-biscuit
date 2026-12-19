---
kind: plan
total-phases: 6
created: 2026-12-07
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - Cargo.lock
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/cli/Cargo.toml
    - darkmatter/lib/Cargo.toml
    - tree-hugger/lib/src/shared/symbol.rs
    - tree-hugger/lib/src/error.rs
    - tree-hugger/lib/src/file/source_file.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/ignore_directives.rs
    - tree-hugger/lib/src/queries/mod.rs
    - tree-hugger/lib/src/file/extract/attributes.rs
    - tree-hugger/lib/src/file/extract/classify.rs
    - tree-hugger/lib/src/file/extract/complexity/tests.rs
    - tree-hugger/lib/src/package/references/c/facts.rs
    - tree-hugger/lib/src/package/references/csharp/facts.rs
    - tree-hugger/lib/src/package/references/go/facts.rs
    - tree-hugger/lib/src/package/references/java/facts.rs
    - tree-hugger/lib/src/package/references/lua/facts.rs
    - tree-hugger/lib/src/package/references/perl/facts.rs
    - tree-hugger/lib/src/package/references/php/facts.rs
    - tree-hugger/lib/src/package/references/python/facts.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/scala/facts.rs
    - tree-hugger/lib/src/package/references/shell/facts.rs
    - tree-hugger/lib/src/package/references/swift.rs
    - tree-hugger/lib/src/package/references/swift/facts.rs
    - tree-hugger/cli/src/report.rs
    - tree-hugger/lib/tests/l1/grammar_tiers.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/phase6_neovim_query_reuse.rs
    - tree-hugger/lib/tests/l1/query_compile.rs
    - tree-hugger/lib/tests/l1/rule_registry_consistency.rs
    - tree-hugger/lib/tests/l1/symbols_occurrences.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/report.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/blast_radius_report.rs
docs_updated_during_phase_1:
    - tree-hugger/README.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/symbol-reports/streaming-and-failures.md
    - darkmatter/README.md
    - darkmatter/docs/dependencies.md
    - docs/dependencies.md
docs_created_during_phase_1:
    - tree-hugger/docs/grammar-tiers.md
    - darkmatter/docs/topics/blast-radius-report.md
skills_files_updated_during_phase_1:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
packages:
    - tree-hugger
    - tree-hugger-cli
    - darkmatter
    - sniff
    - claudine
    - claudine-cli
    - simplified-schema
    - darkmatter-cli
    - darkmatter-lsp
source_files_during_phase_2:
    - sniff/lib/src/filesystem/git/changed_paths.rs
    - sniff/lib/src/filesystem/git/changed_paths_tests.rs
    - sniff/lib/src/filesystem/git/discovery.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/status.rs
    - sniff/lib/src/filesystem/repo/lockfile/cargo.rs
    - sniff/lib/src/filesystem/repo/manifest_index.rs
    - sniff/lib/src/filesystem/repo/mod.rs
    - sniff/lib/tests/l1/main.rs
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/analysis/coverage.rs
    - tree-hugger/lib/src/analysis/mod.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/mod.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/cache/testing.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/change/mod.rs
    - tree-hugger/lib/src/file/query.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/manifest.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/lookup.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/shared/schema_v2/mod.rs
    - tree-hugger/lib/tests/l1/cache_tests.rs
    - tree-hugger/lib/tests/l1/comparison_facts.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/symbols_query.rs
    - tree-hugger/lib/tests/l1/symbols_reexports.rs
    - sniff/lib/src/filesystem/git/observe_renames_tests.rs
    - sniff/lib/tests/l1/cargo_lock_dependencies.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/repository/code.rs
    - tree-hugger/lib/src/blast_radius/witnesses.rs
    - tree-hugger/lib/src/cache/storage/input_reads.rs
    - tree-hugger/lib/src/package/references/evidence.rs
    - tree-hugger/lib/src/package/references/input_reads.rs
    - tree-hugger/lib/src/package/references/rust/dependencies.rs
    - tree-hugger/lib/src/package/references/rust/dependencies/tests.rs
    - tree-hugger/lib/src/package/references/rust/exports.rs
    - tree-hugger/lib/src/package/references/rust/reads.rs
    - tree-hugger/lib/src/package/references/rust/workspace.rs
    - tree-hugger/lib/src/package/references/rust/workspace/tests.rs
    - tree-hugger/lib/tests/l1/blast_radius_repository.rs
    - tree-hugger/lib/tests/l1/blast_radius_witnesses.rs
    - tree-hugger/lib/tests/l1/cargo_dependency_edges.rs
    - tree-hugger/lib/tests/l1/rust_input_reads.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/resolution_damaged_alternatives.rs
docs_updated_during_phase_2:
    - sniff/docs/sniff-library-architecture.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/symbol-records/file-index.md
docs_created_during_phase_2:
    - tree-hugger/docs/input-reads.md
    - tree-hugger/docs/repository-facts.md
skills_files_updated_during_phase_2:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
source_files_during_phase_3:
    - just/devops.just
    - claudine/cli/src/commands/mod.rs
    - claudine/cli/src/commands/blast_radius/mod.rs
    - claudine/cli/src/commands/blast_radius/slices.rs
    - claudine/cli/src/commands/blast_radius/slices/listing.rs
    - claudine/cli/src/commands/blast_radius/slices/tests.rs
    - claudine/cli/tests/fixtures/blast_radius/nextest-list.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/report.rs
    - darkmatter/lib/src/blast_radius/brackets.rs
    - darkmatter/lib/src/blast_radius/documents.rs
    - darkmatter/lib/src/blast_radius/documents_tests.rs
    - darkmatter/lib/src/blast_radius/findings.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/reference/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/user-events/blast-radius/ambiguous-symbol/event.md
    - darkmatter/user-events/blast-radius/git-observation-failed/event.md
    - darkmatter/user-events/blast-radius/invalid-base/event.md
    - darkmatter/user-events/blast-radius/invalid-document-root/event.md
    - darkmatter/user-events/blast-radius/listing-invalid/event.md
    - darkmatter/user-events/blast-radius/malformed-entry/event.md
    - darkmatter/user-events/blast-radius/missing-path/event.md
    - darkmatter/user-events/blast-radius/missing-symbol/event.md
    - darkmatter/user-events/blast-radius/no-checkout/event.md
    - darkmatter/user-events/blast-radius/outdated-entry/event.md
    - darkmatter/user-events/blast-radius/uncheckable-entry/event.md
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/blast_radius_brackets.rs
    - darkmatter/lib/tests/l1/blast_radius_events.rs
    - darkmatter/lib/tests/l1/context_construction_guard.rs
    - darkmatter/lib/tests/l1/error_contract_domains.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/repository/code.rs
    - tree-hugger/lib/src/blast_radius/witnesses.rs
    - tree-hugger/lib/tests/l1/blast_radius_repository.rs
    - tree-hugger/lib/tests/l1/blast_radius_witnesses.rs
docs_updated_during_phase_3:
    - darkmatter/docs/topics/blast-radius-report.md
    - darkmatter/docs/errors/user-events.md
    - tree-hugger/docs/repository-facts.md
    - docs/testing-strategy.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/tree-hugger/SKILL.md
source_files_during_phase_4:
    - claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scaling.rs
    - claudine/lib/tests/l1/additive_registration.rs
    - claudine/lib/tests/l1/claudine_identification.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/registration/action.yaml
    - claudine/registration/blast-radius.yaml
    - claudine/registration/lifecycle-events.yaml
    - darkmatter/cli/schemas/output/schema-triggers.yaml
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/tests/l1/compose_additive_suggestions.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/blast_radius/documents.rs
    - darkmatter/lib/src/blast_radius/findings.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/symbols.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/passive.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/output/command/data.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/preparation_memo.rs
    - darkmatter/lib/src/markdown/schemas/slots/cache.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/markdown/schemas/slots/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/scope_tests.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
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
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/additive_triggers.rs
    - darkmatter/lib/tests/l1/blast_radius_events.rs
    - darkmatter/lib/tests/l1/blast_radius_functions.rs
    - darkmatter/lib/tests/l1/context_construction_guard.rs
    - darkmatter/lib/tests/l1/function_binding_registry.rs
    - darkmatter/lib/tests/l1/glob_implementation_guard.rs
    - darkmatter/lib/tests/l1/host_template_bundle_scope.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/functions.yaml
    - darkmatter/registration/partials/lifecycle.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/blast-radius/git-observation-failed/event.md
    - darkmatter/user-events/blast-radius/invalid-base/event.md
    - darkmatter/user-events/blast-radius/invalid-document-root/event.md
    - darkmatter/user-events/blast-radius/invalid-symbol-query/event.md
    - darkmatter/user-events/blast-radius/no-checkout/event.md
    - darkmatter/user-events/blast-radius/symbol-index-unavailable/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve/bundle.rs
    - simplified-schema/lib/src/slots.rs
    - simplified-schema/lib/src/slots/pending.rs
    - simplified-schema/lib/src/slots/reads.rs
    - simplified-schema/lib/src/slots/substitute.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/triggers/mod.rs
    - simplified-schema/lib/tests/l1/dynamic_slots.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/registration_mode.rs
    - simplified-schema/schemas/schema-trigger.yaml
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/tests/l1/symbols_cache.rs
docs_updated_during_phase_4:
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/blast-radius-report.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/language-core.md
    - simplified-schema/docs/topics/language/slots.md
    - simplified-schema/docs/topics/selecting-schema-files.md
    - tree-hugger/docs/library.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/simplified-schema/schema-documents.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
source_files_during_phase_5:
    - claudine/cli/src/args.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/telemetry.rs
    - claudine/cli/src/commands/help.rs
    - claudine/cli/src/commands/blast_radius/mod.rs
    - claudine/cli/src/commands/blast_radius/render.rs
    - claudine/cli/src/commands/blast_radius/slices.rs
    - claudine/cli/src/completion/root_menu.rs
    - claudine/cli/src/completion/engine/tests.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/blast_radius_command.rs
    - claudine/cli/tests/l1/completion_cli.rs
    - claudine/cli/tests/l1/error_guards/transport-allow.toml
    - claudine/cli/tests/l1/snapshots/l1__wrap_basics__help_lists_wrapper_subcommands.snap
    - claudine/cli/tests/l1/snapshots/l1__blast_radius_command__the_redirected_human_report_with_a_finding_and_a_limited_search.snap
    - claudine/cli/tests/level2/main.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - claudine/lib/tests/l1/additive_registration.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/symbols.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/markdown/schemas/slots/cache.rs
    - darkmatter/lib/src/markdown/schemas/slots/scope_tests.rs
    - darkmatter/lib/tests/l1/additive_triggers.rs
    - darkmatter/dmls/src/lib.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/src/symbol_jobs.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/symbol_suggestions.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
docs_updated_during_phase_5:
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/blast-radius-report.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_6:
    - claudine/cli/src/commands/blast_radius/render.rs
docs_updated_during_phase_6:
    - claudine/README.md
    - claudine/docs/cli/index.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/composition.md
    - darkmatter/docs/topics/blast-radius-report.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cli.md
    - docs/testing-strategy.md
    - prompts/_test-scope.md
docs_created_during_phase_6:
    - claudine/docs/topics/blast-radius.md
skills_files_updated_during_phase_6:
    - .claude/skills/os/build-hosts.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/tree-hugger/SKILL.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
source-code:
    - Cargo.lock
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/cli/Cargo.toml
    - darkmatter/lib/Cargo.toml
    - tree-hugger/lib/src/shared/symbol.rs
    - tree-hugger/lib/src/error.rs
    - tree-hugger/lib/src/file/source_file.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/ignore_directives.rs
    - tree-hugger/lib/src/queries/mod.rs
    - tree-hugger/lib/src/file/extract/attributes.rs
    - tree-hugger/lib/src/file/extract/classify.rs
    - tree-hugger/lib/src/file/extract/complexity/tests.rs
    - tree-hugger/lib/src/package/references/c/facts.rs
    - tree-hugger/lib/src/package/references/csharp/facts.rs
    - tree-hugger/lib/src/package/references/go/facts.rs
    - tree-hugger/lib/src/package/references/java/facts.rs
    - tree-hugger/lib/src/package/references/lua/facts.rs
    - tree-hugger/lib/src/package/references/perl/facts.rs
    - tree-hugger/lib/src/package/references/php/facts.rs
    - tree-hugger/lib/src/package/references/python/facts.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/scala/facts.rs
    - tree-hugger/lib/src/package/references/shell/facts.rs
    - tree-hugger/lib/src/package/references/swift.rs
    - tree-hugger/lib/src/package/references/swift/facts.rs
    - tree-hugger/cli/src/report.rs
    - tree-hugger/lib/tests/l1/grammar_tiers.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/phase6_neovim_query_reuse.rs
    - tree-hugger/lib/tests/l1/query_compile.rs
    - tree-hugger/lib/tests/l1/rule_registry_consistency.rs
    - tree-hugger/lib/tests/l1/symbols_occurrences.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/report.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/blast_radius_report.rs
    - sniff/lib/src/filesystem/git/changed_paths.rs
    - sniff/lib/src/filesystem/git/changed_paths_tests.rs
    - sniff/lib/src/filesystem/git/discovery.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/status.rs
    - sniff/lib/src/filesystem/repo/lockfile/cargo.rs
    - sniff/lib/src/filesystem/repo/manifest_index.rs
    - sniff/lib/src/filesystem/repo/mod.rs
    - sniff/lib/tests/l1/main.rs
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/analysis/coverage.rs
    - tree-hugger/lib/src/analysis/mod.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/mod.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/testing.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/change/mod.rs
    - tree-hugger/lib/src/file/query.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/manifest.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/lookup.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/shared/schema_v2/mod.rs
    - tree-hugger/lib/tests/l1/cache_tests.rs
    - tree-hugger/lib/tests/l1/comparison_facts.rs
    - tree-hugger/lib/tests/l1/symbols_query.rs
    - tree-hugger/lib/tests/l1/symbols_reexports.rs
    - sniff/lib/src/filesystem/git/observe_renames_tests.rs
    - sniff/lib/tests/l1/cargo_lock_dependencies.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/repository/code.rs
    - tree-hugger/lib/src/blast_radius/witnesses.rs
    - tree-hugger/lib/src/cache/storage/input_reads.rs
    - tree-hugger/lib/src/package/references/evidence.rs
    - tree-hugger/lib/src/package/references/input_reads.rs
    - tree-hugger/lib/src/package/references/rust/dependencies.rs
    - tree-hugger/lib/src/package/references/rust/dependencies/tests.rs
    - tree-hugger/lib/src/package/references/rust/exports.rs
    - tree-hugger/lib/src/package/references/rust/reads.rs
    - tree-hugger/lib/src/package/references/rust/workspace.rs
    - tree-hugger/lib/src/package/references/rust/workspace/tests.rs
    - tree-hugger/lib/tests/l1/blast_radius_repository.rs
    - tree-hugger/lib/tests/l1/blast_radius_witnesses.rs
    - tree-hugger/lib/tests/l1/cargo_dependency_edges.rs
    - tree-hugger/lib/tests/l1/rust_input_reads.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/resolution_damaged_alternatives.rs
    - just/devops.just
    - claudine/cli/src/commands/mod.rs
    - claudine/cli/src/commands/blast_radius/mod.rs
    - claudine/cli/src/commands/blast_radius/slices.rs
    - claudine/cli/src/commands/blast_radius/slices/listing.rs
    - claudine/cli/src/commands/blast_radius/slices/tests.rs
    - claudine/cli/tests/fixtures/blast_radius/nextest-list.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/src/blast_radius/brackets.rs
    - darkmatter/lib/src/blast_radius/documents.rs
    - darkmatter/lib/src/blast_radius/documents_tests.rs
    - darkmatter/lib/src/blast_radius/findings.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/reference/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/user-events/blast-radius/ambiguous-symbol/event.md
    - darkmatter/user-events/blast-radius/git-observation-failed/event.md
    - darkmatter/user-events/blast-radius/invalid-base/event.md
    - darkmatter/user-events/blast-radius/invalid-document-root/event.md
    - darkmatter/user-events/blast-radius/listing-invalid/event.md
    - darkmatter/user-events/blast-radius/malformed-entry/event.md
    - darkmatter/user-events/blast-radius/missing-path/event.md
    - darkmatter/user-events/blast-radius/missing-symbol/event.md
    - darkmatter/user-events/blast-radius/no-checkout/event.md
    - darkmatter/user-events/blast-radius/outdated-entry/event.md
    - darkmatter/user-events/blast-radius/uncheckable-entry/event.md
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/blast_radius_brackets.rs
    - darkmatter/lib/tests/l1/blast_radius_events.rs
    - darkmatter/lib/tests/l1/context_construction_guard.rs
    - darkmatter/lib/tests/l1/error_contract_domains.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scaling.rs
    - claudine/lib/tests/l1/additive_registration.rs
    - claudine/lib/tests/l1/claudine_identification.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/registration/action.yaml
    - claudine/registration/blast-radius.yaml
    - claudine/registration/lifecycle-events.yaml
    - darkmatter/cli/schemas/output/schema-triggers.yaml
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/tests/l1/compose_additive_suggestions.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/lib/src/blast_radius/symbols.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/passive.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/output/command/data.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/preparation_memo.rs
    - darkmatter/lib/src/markdown/schemas/slots/cache.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/markdown/schemas/slots/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/scope_tests.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/l1/additive_triggers.rs
    - darkmatter/lib/tests/l1/blast_radius_functions.rs
    - darkmatter/lib/tests/l1/function_binding_registry.rs
    - darkmatter/lib/tests/l1/glob_implementation_guard.rs
    - darkmatter/lib/tests/l1/host_template_bundle_scope.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/registration/partials/functions.yaml
    - darkmatter/registration/partials/lifecycle.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/blast-radius/invalid-symbol-query/event.md
    - darkmatter/user-events/blast-radius/symbol-index-unavailable/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve/bundle.rs
    - simplified-schema/lib/src/slots.rs
    - simplified-schema/lib/src/slots/pending.rs
    - simplified-schema/lib/src/slots/reads.rs
    - simplified-schema/lib/src/slots/substitute.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/triggers/mod.rs
    - simplified-schema/lib/tests/l1/dynamic_slots.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/registration_mode.rs
    - simplified-schema/schemas/schema-trigger.yaml
    - tree-hugger/lib/tests/l1/symbols_cache.rs
    - claudine/cli/src/args.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/telemetry.rs
    - claudine/cli/src/commands/help.rs
    - claudine/cli/src/commands/blast_radius/render.rs
    - claudine/cli/src/completion/root_menu.rs
    - claudine/cli/src/completion/engine/tests.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/blast_radius_command.rs
    - claudine/cli/tests/l1/completion_cli.rs
    - claudine/cli/tests/l1/error_guards/transport-allow.toml
    - claudine/cli/tests/l1/snapshots/l1__wrap_basics__help_lists_wrapper_subcommands.snap
    - claudine/cli/tests/l1/snapshots/l1__blast_radius_command__the_redirected_human_report_with_a_finding_and_a_limited_search.snap
    - claudine/cli/tests/level2/main.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/dmls/src/lib.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/src/symbol_jobs.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/symbol_suggestions.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
documentation:
    - .claude/skills/os/build-hosts.md
    - tree-hugger/README.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/symbol-reports/streaming-and-failures.md
    - darkmatter/README.md
    - darkmatter/docs/dependencies.md
    - docs/dependencies.md
    - tree-hugger/docs/grammar-tiers.md
    - darkmatter/docs/topics/blast-radius-report.md
    - sniff/docs/sniff-library-architecture.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/input-reads.md
    - tree-hugger/docs/repository-facts.md
    - darkmatter/docs/errors/user-events.md
    - docs/testing-strategy.md
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/language-core.md
    - simplified-schema/docs/topics/language/slots.md
    - simplified-schema/docs/topics/selecting-schema-files.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/simplified-schema/schema-documents.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - .claude/skills/darkmatter/dmls.md
    - claudine/README.md
    - claudine/docs/cli/index.md
    - claudine/docs/topics/composition.md
    - tree-hugger/docs/cli.md
    - prompts/_test-scope.md
    - claudine/docs/topics/blast-radius.md
    - .claude/skills/claudine/cli-commands.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
completed-phase: 6
implemented: true
---

# Implement repository blast radius

### Refreshed on 2026-12-08

Checked against the tree at `3b414a04b`. Every cited file and symbol in Tree Hugger,
Sniff, SimplifiedSchema, Biscuit File, the `just` recipes, and Claudine's CLI is where
the plan says, apart from the rows below. `2026-12-05-event-templates-own-their-messages`
landed after this plan was written and changed how an event is registered and located.

| Change in the tree | Effect on this plan |
| --- | --- |
| Producers now send typed facts only and the template writes the whole message (`assert_no_inner_sentence` and the corpus guard in `darkmatter/lib/tests/l1/user_event_sentences.rs`). Each crate has a `tests/l1/located_diagnostic_guard.rs` table that fails on an unlisted construction of a located position | Rule 10 names the registration steps as they are now: `classification_table.rs`, `catalog::ACTIVE_CLASSIFICATIONS`, a closed `$schema.detail`, `PRODUCER_CONTRACTS`, the guard table, and `darkmatter/docs/errors/user-events.md`. It says the template, not the producer, words the `invalid-base` advice |
| The catalog artifacts are regenerated by `just user-event-catalog --write` in `darkmatter/` before the root `just shipped-schemas` | "Regenerate shipped schemas" runs the catalog recipe first and checks it afterward |
| None. The expression function registry is `darkmatter/lib/src/markdown/compose/expression/functions/`; there is no `darkmatter/lib/src/expression/` | Rule 10 spells both paths in full |
| None. `matching_isolated_keys` has never existed; the passive reader of matched trigger payloads' isolated keys is `DarkmatterSchemas::isolated_keys_for` | Rule 12 names that function |
| None. `claudine/lib/src/composition/schema/bundle.rs` defines no `load_embedded`; it calls Darkmatter's `config::registration::{load_embedded, load_embedded_deferred}` | "Layer additive triggers" names those calls |
| None. `prompts/implement.md` creates and reads `implementation-log.md` beside the spec | The two tasks that wrote `./implementation.md` now write `./implementation-log.md` |
| The spec's `open-rulings` list is removed in the working tree (uncommitted when checked) | Rule 1 no longer says the strings are still in the spec |

Left as written, for the author to decide:

- **Rule 1's baseline is not what the earlier plans deliver.** The plans ahead of this one
  run as `2026-12-06-blast-radius-search-loops`, `2026-12-04-runnable-test-dependents`,
  then `2026-12-06-symbol-index`. The symbol-index plan delivers a trial, a **planned**
  design page, and a delivery sequence; it states that production code belongs to later
  stages. Its stages 1 and 2 (cache layout 2 with eviction, a declaration inventory and
  refresh API; name lookups and public suggestions through `hug`, Darkmatter, and DMLS)
  are delivered by no plan ahead of this one, and `2026-12-06-cache-eviction` is still
  planned. Rules 1, 3, 11, and 14 and the tasks "Bind report functions", "Bind document
  scope", "Refresh editor suggestions", and "Measure report path" consume an indexed
  query, index generations, and background refresh that will not exist at the start.
- **Three symbol-function contracts differ from the symbol-index plan's rule 9.** That
  plan raises `symbol-index/not-ready` from `get_symbols` and `find_symbol` unless the
  search is current and complete; rules 3 and 11 here return `[]` or `null` for a cold
  scope and register `blast-radius/symbol-index-unavailable`. That plan orders records
  by path, declaration start, kind, and index ID; rule 11 orders by qualified name,
  path, kind, and span. That plan spells a colliding suggestion as `path#Name`; rule 11
  omits it.
- **Rule 7's bracket 1 order has no place for a file-fallback test.** The
  runnable-test-dependents plan reports `selection` (`changed_test`, `reference_path`,
  `file_fallback`) separately from a nullable `tier`; rule 7 ranks `changed_test`,
  `established`, `resolved`, `name_only` and does not say where a null tier sorts.

## Summary and Definition of Done

`claudine blast-radius` and Darkmatter's `blast_radius()` produce the same
version 1 report for a pinned local Git comparison. The report names changed
paths and declarations, proposes three brackets of Rust testing with traceable
evidence, and locates documentation that may need an edit. It describes what
each search covered, including on a clean comparison. An opt-in nextest listing
step turns bracket 1 candidates into exact runtime names and applies a single
budget across package areas. The workflow runs the resulting slices through
`just test-slice`.

The same source context and indexed declaration data serve `get_symbols`,
`find_symbol`, and `get_public_symbols`. Claudine publishes one open schema for
`blast-radius`. `md`, Claudine, and DMLS apply it while preserving host ownership.
An empty index, denied lookup, or pending editor refresh leaves schema validation
usable. The final phase verifies report parity, placed and missing selectors,
historical evidence, schema precedence, and the terminal presentation. Canonical
docs, the test-scope prompt, and published caller skills describe the landed behavior.

## Phase 1 — Establish repository contracts

### Necessary Rules

1. **Use the numbered rulings and begin from the delivered dependency baseline.**
   Rulings 12–15 settle the three questions [the spec](./spec.md) listed as `open-rulings`.
   The delivery order is `2026-12-06-symbol-index` schema and its staged library
   query and refresh interface, `2026-12-06-cache-eviction`,
   `2026-12-06-blast-radius-search-loops`, `2026-12-04-runnable-test-dependents`,
   then this integration. These are start dependencies, and every phase below
   runs unattended on that baseline. At planning time, the symbol-index
   spec is still a draft and the three related implementations are marked
   unimplemented. The symbol-index spec owns persistence format and its measurement
   decisions. This plan consumes checkout-scoped indexed queries, freshness and
   coverage, background refresh, and fresh reference lookup with the index's
   prescribed fallback. It adds no second index or database. The existing
   `cache/store/{schema,writer,reader}.rs` stores content facts and the symbol-index
   spec assigns it current inventory and link authority.

2. **Ship Rust runner support in version 1.** Keep runner identity and syntax
   in a runner-tagged selector. Emit file-level changes and typed unselected-test
   coverage for every other recognized language. With a compiled grammar, also
   include its declaration changes. JavaScript and TypeScript selection is the
   next delivery, followed by the remaining languages. Ruling 5 sets that order
   and distinguishes it from the binary tiers. In `tree-hugger/lib/Cargo.toml`,
   make every grammar optional using `lang-<name>` features, spelled
   `lang-javascript`, `lang-typescript`, `lang-cpp`, and `lang-csharp` for those
   languages. `core` contains Rust, Python, Bash, JavaScript, TypeScript, Lua, and
   Go. `extended` adds Zsh, PHP, C, C++, C#, Java, Scala, Swift, and Perl. Keep
   `extended` as Tree Hugger's library default for existing callers. Set
   `default-features = false` with `features = ["extended"]` in
   `tree-hugger/cli/Cargo.toml` and `features = ["core"]` in
   `darkmatter/lib/Cargo.toml`. `md`, DMLS,
   and Claudine already link that Darkmatter library. The unconditional extension
   recognition in `shared/symbol.rs::ProgrammingLanguage::from_path` remains
   available. Return a typed unavailable-grammar error at the grammar boundary and
   update the `grammar_for_path` calls in `file/source_file.rs`,
   `cache/symbol_cache.rs`, and `file/extract/{attributes,classify}.rs`, grammar
   inventory in `queries/`, and direct grammar consumers under `package/references/`.
   C and C++ header guessing and the Bash and Zsh family obey the actual
   features of each grammar.

3. **Share the current SQLite binding and configured cache.** Keep `rusqlite`
   0.31 and `libsqlite3-sys` 0.28 for this integration. All four direct SQLite
   users, including `biscuit-icon/lib/Cargo.toml`, already resolve to the same pair
   in `Cargo.lock`, so the trial binary's alignment concern requires no upgrade.
   Call `tree_hugger::cache::SymbolCache::configured` using the captured launch
   environment and home through a shared library entry point. Retain the CLI's
   native relative `TREE_HUGGER_DB` semantics and default `~/.tree-hugger.db`.
   The report falls back to uncached analysis with scoped coverage on a cache
   failure. Explicit indexed symbol calls return a typed lookup error when the
   index cannot be opened, and a successful cold index returns empty. Background
   refresh and report population use the dependency's maintenance and publication
   path. Use biscuit-hash fingerprints keyed to the extractor and the individual
   grammar so compatible Core and Extended analyses share rows. A report or index
   operation never needs the daemon.

4. **Pin and capture once per report.** Add `tree_hugger::blast_radius::repository_facts`
   with a `RepositoryRequest` and `RepositoryFacts` in
   `tree-hugger/lib/src/blast_radius/repository.rs`. Take the admitted checkout root,
   `ChangedBase`, positive depth, captured package catalog, and a local-read
   observer with an admission callback before path or listing probes and an
   observation callback after reads, missing paths, or listings.
   Use `ChangedCheckout`, `BaseTree`, and the capture in `change/compare.rs`, factoring
   `compare_changes` to accept an already pinned capture internally. Obtain current
   and historical ownership from Sniff and the manifests captured on each side.
   Create the all-path change ledger before source filtering. Keep added, deleted,
   modified, moved, declaration-free, ignored-by-source-scanner, and unavailable
   grammar cases visible when Git reports the path. An ignored untracked file never
   enters the ledger. Preserve byte-native identities through matching and use the
   existing lossless portable path projection at the report boundary. Share captured
   current bytes and faults across comparison, manifests, analysis, and document
   scanning. Discard no ledger entry because a later read or parse failed.

   `sniff/lib/src/filesystem/git/{changed_paths,status}.rs` currently flattens
   renames into add/delete pairs. Add a repository-report observation mode that
   retains gix rename edges on base-to-HEAD, tree-to-index, and index-to-worktree
   comparisons with Git's 50% similarity and the existing 1,000-candidate limit.
   Reuse `discovery.rs::committed_rewrites` with copies disabled for the committed
   pass and retain the relevant `status.rs` rewrite variants for the working pass.
   Use the same pinned HEAD, index observation, disabled filter drivers, and
   checked-out endpoints. Join unique
   chains with a base-only source and a current-only destination. Leave conflicting
   or intermediate-only edges unpaired. Apply Tree Hugger's unique exact-content
   move pairing to remaining add/delete pairs, including non-code and nonignored
   untracked destinations. Feed paired captured sides through the ordinary declaration
   matcher so an edited move can carry additions, removals, and modifications. Keep
   ordinary `observe_changed_paths` and `hug` selection policies on their current path.

5. **Use manifest identity for proof.** Use Sniff's package catalog, area, and
   ownership lookup for discovery and grouping. `sniff::Package::depends_on` and
   `used_by` are name lists and cannot establish a binding. Extend
   `tree-hugger/lib/src/package/manifest.rs::load_cargo_manifest` with normalized
   dependency declarations, then build the manifest-keyed edge map in
   `package/references/rust/dependencies.rs`. Admit in-checkout Cargo path
   dependencies, including `workspace = true` with a path in the pinned workspace
   dependency table. Use the edge's local alias with Cargo's hyphen-to-underscore
   spelling and the provider library target. Use normal dependencies for library
   and binary source, dev dependencies for test/example/bench placements and
   proved test contexts, and build dependencies only for build scripts. Honor
   the placement's known feature and target conditions. Optional, target-conditional,
   registry, Git, patch, or replacement edges without sufficient modeled evidence
   carry an explicit limitation or lead. Never infer a proven edge from a package
   name, lockfile name, or shared spelling. Follow proven `pub use` chains through
   package targets, keep trait and receiver proof at the existing resolver tier,
   and bound cycles by manifest, target, and declaration identity. Current bindings
   use current configuration. Removed exports use base edges and base ownership
   and retain only surviving, unrebound current reference sites as dangling evidence.
   A built test suggestion always uses its current placement. The existing seams
   are `rust/{crates,lookup}.rs`, `rust/lookup.rs`'s `OutsideScope` outcomes, and
   `references/search.rs`'s witness traversal.

6. **Prove repository reads from declaration facts.** Add relocatable cached facts
   under Tree Hugger's Rust reference analysis, with reader owner and span, path
   spelling, anchor, and read kind. Resolve a literal `include_str!` or
   `include_bytes!` beside its declaring file. Recognize literal joins to a proven
   repository root or manifest root, one same-file binding of that root, `.parent()`
   hops, and full repository literals in a file that establishes a root-based read.
   Retain component-bounded directory reads for explicitly named subdirectories.
   Omit generic top-level directory literals, dynamic paths, process launches, and
   scratch fixture names. Record `shipped_embed` only for a compiled non-test
   target's embed, and `test_read` for a placed test or its reached helper. Recognize
   existing tests and integration-target membership through the prerequisite's
   placement rules. Use a whole-binary lead only where the test target is proved
   and no test within it can be narrowed. An unproved target stays unplaced. Follow
   static `::file` chains with the Darkmatter reader in rule 9. Bump the relevant
   extraction fingerprint and keep path rebasing out of the content-keyed payload.
   `docs/cicd/test-inputs.md` supplies the spellings and deliberate omissions.

7. **Decide brackets from evidence, with three seam states.** A package is
   changed when an owned source, manifest, build input, test, or test asset changed.
   Attribute a deleted asset with base ownership. Treat the owning workspace
   manifest or lockfile as a build input. Use the two captured manifest graphs
   and lockfile dependency facts to identify affected members. Expose a narrow
   `parse_cargo_lock_dependencies(path, bytes)` from Sniff's repository facade,
   reusing `lockfile/cargo.rs::CargoLock::parse` and `manifest_index.rs::CargoLockDocument`.
   Extend the strict view with dependency references and keep its lenient version
   enrichment separate. Normalize lock records by name, version, and source.
   Trace changed records back to uniquely matched workspace members through both
   dependency graphs. Keep ambiguous matches and members without attributable
   evidence as `needs_review`. For bracket 1, merge changed tests
   at distance zero, proven paths through the requested depth, direct name-only
   leads, and known same-package reads. Keep one shortest witness per evidence kind.
   Sort by the smallest numbered distance, then proof (`changed_test`,
   `established`, `resolved`, `name_only`), then manifest path, target kind/name,
   runtime selector, and source location. Pure file-read evidence sorts after
   numbered distances, including whole-binary leads. Bracket 2 proposes full
   changed Rust package runs and separate focused changed-input runs for outside
   readers. A shipped embed without a test reader can still establish an owner and
   a seam change. Bracket 3 proposes only trusted narrowed selectors for consumers
   outside the bracket 2 full runs and retains file-read evidence. Unknown or
   unplaceable consumers get `needs_review`. Keep the prompt's manual dependent-run
   review criteria and its ceiling of 200 for a full dependent run.

   Set `changed` for added, removed, signature- or visibility-changed exported
   non-test declarations and for added, removed or redirected proven public aliases
   or re-exports. Also trigger on changed or removed existing integration tests,
   changed known golden/snapshot inputs, and changed shipped templates or schemas.
   Use the reader/target facts first and recognize an owned test asset under
   `tests/snapshots/`, `tests/golden/`, `tests/goldens/`, or `tests/l1/snapshots/`
   as conventional evidence. A shipped Markdown, YAML, JSON, or TOML non-code embed
   is observable content regardless of its directory. Attach every trigger path.
   Set `undetermined` where incomplete inspection could hide a trigger and none was
   proved, otherwise set `unchanged`. A plain body edit or an added test alone leaves
   the seam unchanged. These outcomes implement rulings 2, 3, 7, 12, and 13.

8. **Keep report and built plan distinct.** Own the serializable `BlastRadiusReport`,
   `BlastRadiusOptions`, `BlastRadiusRequest`, `BlastRadiusError`, and
   `BlastRadiusProvider` in `darkmatter/lib/src/blast_radius/`. Expose
   `blast_radius(&BlastRadiusRequest) -> Result<BlastRadiusReport, BlastRadiusError>`.
   `BlastRadiusOptions` uses `ChangedBase`, `NonZeroUsize` defaulting to 2, and
   `Option<Vec<String>>` for `document_roots`. The public boundary supplies the
   admitted local context and read policy to the default in-process provider. The
   provider returns the whole report with coverage, allowing a future host-backed
   implementation to return the same contract. The report has `version: 1`, `base`
   with `requested` and nullable `commit` for an unborn HEAD, `changes`, `brackets`,
   `documents`, `coverage`, and `diagnostics`. Keep one row per logical file change,
   retaining both paths,
   owners, language and the Tree Hugger classes. Use the prerequisite's target and
   placement records under the selector's runner tag. Include a seam decision and
   its evidence on package rows and distinguish area from recipe launch directory.
   Serialize the report once through Serde for both callers. Use repository-relative
   paths and stable ordering on all nested collections. Coverage names stage, scope,
   status (`searched`, `skipped`, `limited`), and typed reason, including depth
   truncation where the frontier has unseen candidates, unavailable input evidence,
   unplaced selectors, and the exclusion of outside consumers. Include coverage
   for empty stages. `tree_hugger::BlastRadiusReport` remains the package contract.

9. **Resolve authored evidence against both sides.** Inspect static authored text
   with Darkmatter's `Markdown::reference_graph` machinery and raw frontmatter
   locations. Add a passive mode in `markdown/reference/graph.rs` that consumes
   captured bytes, preserves source offsets, follows only local static `::file`
   edges, and retains other valid edges around a malformed or denied one. Share
   the captured node map across document roots and test-read transclusions. Include
   local Markdown links and static transclusion targets as inferred path evidence.
   Walk the static reverse chain from changed paths with a visited set. Extract
   inline code spans with the existing `Event::Code` offset iterator, matching
   complete qualified names in the document scope. An ambiguous or unqualified
   span produces no inferred symbol reason. Keep inferred evidence and declared
   evidence on the same document row.

   Default roots are root `docs/`, `README.md`, `.claude/skills/`, and `docs/` plus
   `README.md` under every Sniff area, deduplicated by path identity. Skip ignored
   paths, nested checkouts, Git build/output directories (`target`, `node_modules`,
   `dist`, `build`, and `generated`), and out-of-checkout targets. An explicit
   `document_roots: []` disables the document scan. Other explicit roots must be
   existing local directories within the checkout. CLI explicit relative roots use
   the launch directory, expression roots use the composing document's context, and
   implicit roots start at the checkout in both. For authored entries, use
   `FileReference` or `GlobReference`. Implicit references start at checkout root
   and explicit relative references start beside the document. Match deleted
   targets against committed paths using the same normalized reference spelling.
   Apply the existing read gates before probing or enumerating paths, including in
   a cached answer.
   A refusal in an authored entry is located and leaves the entry uncheckable.

   A standalone path or glob matches current and base paths. Classify an authored
   string as a path by `/`, `#`, glob syntax, or an extension recognized by
   `biscuit_file::detect_from_extension` or `ProgrammingLanguage::from_path`,
   keeping a dotted symbol such as `Geometry.Point` a name. In `path#Name` require
   one literal file and one nonempty name. Standalone globs have no `#` fragment.
   Scope names without a path to the document's area, or its package where there
   is no area. Use exact short-name or qualified suffix equality, without smart
   case. Deduplicate the same declaration exposed in multiple target placements.
   A module match covers its module and descendant declarations. An out-of-scope
   name needs a file. Evaluate ambiguity separately at the base and in the
   working tree, listing candidates with their side. Unavailable coverage yields
   an uncheckable entry. A unique base-only match yields an outdated finding and
   keeps the declared impact reason for a changed
   declaration or path. A well-formed selector with zero results on both covered
   sides is missing. Validate every item even on an empty diff. Build the current
   name view for the relevant scopes from the captured inventory and use the pinned
   base view for changed or historical scope, including surviving declarations
   needed to judge ambiguity. Advisory stale completions never establish report
   matches. These rules follow ruling 4 and the spec's different contracts for
   declared and inferred impact.

10. **Use the existing diagnostic and expression paths.** Define new authored
    findings `blast-radius/malformed-entry`, `missing-symbol`, `ambiguous-symbol`,
    `missing-path`, `outdated-entry`, and `uncheckable-entry`, all in the
    `blast-radius/` family. Use `entry`, nullable repository `path`, nullable
    `side`, typed `reason` where applicable, and ordered `candidates` (qualified
    name, kind, path, span) for ambiguity. Use event location for the YAML item
    or container. For fatal calls register `blast-radius/no-checkout`, `invalid-base`,
    `git-observation-failed`, `invalid-document-root`, `invalid-symbol-query`,
    `symbol-index-unavailable`, and `listing-invalid` with the specific failed
    input and typed failure reason. `invalid-base` carries `requested` and the
    mapped `ChangedCheckout` base-failure reason, and its template tells the
    reader to supply an existing local ref. Reuse existing codes for refused and failed
    reads and existing manifest validation errors. Register each code in
    `user_events/classification_table.rs` and `catalog::ACTIVE_CLASSIFICATIONS`,
    with a template at `darkmatter/user-events/blast-radius/<code>/event.md`
    that declares a closed `$schema.detail` and writes the whole message.
    Producers send typed facts only: `reason` is a snake_case token and no
    detail field carries a sentence. Add each code's detail paths to
    `user_events/producer_contracts.rs::PRODUCER_CONTRACTS` with its proof
    test, and use `assert_no_inner_sentence` in the producer tests. A finding
    is located, so capture its authored site where the producer holds the
    document text (`EventOccurrence::new_with_source`) and account for every
    new construction of a located position in that crate's
    `tests/l1/located_diagnostic_guard.rs` table. Update
    `darkmatter/docs/errors/user-events.md` with the new codes. Attach the events through
    `user_events/document.rs::attach`. Serialize the shared `Diagnostic` record,
    the same event surface consumed by Claudine diagnostics. Project failed calls
    through the expression error-to-occurrence path so Claudine's existing
    `DiagnosticSnapshot` exposes `err.code` and `err.detail`. The catalog and DMLS
    completions use those registered definitions. Scope-local faults belong in
    report coverage and diagnostics. An absent checkout, failed pin/observation,
    unusable explicit root, or output failure produces no report.

    Define the four built-ins and named `blast-radius-report` and `symbol-record`
    result types in `darkmatter/schemas/partials/functions.yaml` and wire runtime
    handlers in `darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs`.
    `blast_radius()` and
    `blast_radius({})` use `base: "default"`. Accept only `base`, `depth`, and
    `document_roots`. Resolve local bases with `ChangedBase::from_token` and
    keep `hug`'s argument vocabulary and its independent default. Add dedicated
    repository-comparison deferral in that directory's `mod.rs::passive_refusal` and
    reject this callable in schema slots. `SlotClass::Volatile` alone does not
    defer a call there. Bypass cross-request result reuse using the existing
    volatile observation path. Use `ComposeRequest`'s source-derived context,
    including admitted transcluded checkouts, and record manifest, listing, file,
    and missing-path observations on the existing runtime. No passive or editor
    evaluation reaches Git comparison.

11. **Keep symbol query and slot semantics explicit.** `get_symbols` and
    `find_symbol` accept a nonempty, case-sensitive qualified-name glob or a closed
    `{ name: "<glob>" }` object. A `path-glob#name-glob` string scopes that query to
    an admitted path pattern in the checkout. Use Tree Hugger's indexed query
    adapter for records `(name, qualified_name, kind, path, span)`, ordered by
    qualified name, path, kind and span. No match gives `[]` or `null` respectively.
    Scope the name-only queries and suggestions to the nearest enclosing package
    or area, using the validated/composing document. Outside both, names alone
    return no matches. `get_public_symbols` uses exported non-test declarations,
    prefers functions, structs/classes and enums as available by language, and
    then sorts by authored spelling. For each declaration choose the shortest
    suffix that uniquely identifies it among all authored-name candidates in its
    scope. For a package-scoped suggestion, also require uniqueness in the area's
    authored resolver from rule 9. Omit names without a unique authored spelling.
    Deduplicate, then take 5,000 names. Use request-local single-flight memoization
    by admitted checkout, document scope, and read authority. Reauthorize before
    serving a cached value and carry observations on every use. Ordinary `[]`
    represents an empty or cold admitted scope.

    Thread validated document scope through `SlotSession`, `SlotEvaluator`, and
    DMLS `overlay/schema.rs::SlotUse`. Include the derived scope in slot resolution
    keys via `markdown/schemas/slots/cache.rs::resolution_key`, keeping the defining
    schema's context for relative references and other functions. Add an indexed
    read kind to the existing `ReadFact` binding and gate, and record the committed
    index generation with the admitted source observations. Use generation changes
    to invalidate results, including writes that are still in SQLite's WAL. DMLS
    reads the existing index without
    waiting for analysis. On opening a document in an admitted scope it queues one
    coalesced background refresh per checkout and scope, publishes only a complete
    index generation, and invalidates resolved slot pins and overlays for that scope
    on publication. Serve the last permitted snapshot while refreshing. Reuse the
    cancellable worker/scheduling pattern of `darkmatter/dmls/src/slot_jobs.rs` and
    keep enrichment off the completion request. Rulings 14 and 15 assign the
    index and target of 200 ms to this path.

12. **Opt in on the registered trigger member.** Add `registration-mode: additive`
    to the `schema-trigger` envelope. Omission means identifying, and the only
    explicit value is `additive`. Extend SimplifiedSchema's envelope contract,
    semantic loader and `member_envelope.rs` used by Claudine's inventory build.
    No registration manifest schema/version change is needed because members and
    their digests already travel through both installed and embedded paths. Carry
    the mode in `RegisteredTrigger`. `config/registration.rs::load_trigger` applies
    `admit_identifying_trigger` only to identifying members and requires an open
    root property mapping for an additive member. Reject additive members without
    a payload or with root closure, defaults, required keys, mutations, or host-only
    side effects. Keep the mode in trace and effective schema identity. Select hosts
    with identifying triggers only in `registration/selection.rs::identify`.
    Collect verified matching additive members independently of the selected host
    in `markdown/schemas/mod.rs::resolve_trigger_layers`, its passive identification
    and metadata paths, and `DarkmatterSchemas::isolated_keys_for`. Place the additive layer
    below selected-host typing, schema-root triggers, and document/inline schemas,
    in stable host/member order at the existing registered-layer position. Apply
    higher-layer shadowing before evaluating the additive slot. A bundle also
    visible as a schema root contributes a member once. Host-conflicted or refused
    bundles contribute no additive members. Pure schema-root discovery treats an
    additive envelope as an ordinary type layer and never uses it as a host claim.

    Ship `claudine/registration/blast-radius.yaml` with a match requiring
    `blast-radius: unknown(required)` and a `none` child for
    `blast-radius: null(required)`. The matcher tests show that `unknown(required)`
    alone also matches null. Type the property as an isolated open-schema
    `symbol[]`, using `symbol: "string(no-coerce; suggest({{ try(get_public_symbols(), []) }}))"`.
    The frontmatter belongs to its own document, and `isolated` supplies the
    workspace's ordinary inheritance rule. Describe the three entry forms in hover.
    In `simplified-schema/lib/src/slots/substitute.rs::dynamic_list`, remove an
    empty resolved suggestion constraint and deduplicate suggestions with an
    ordered output vector and a set of semantic candidate keys. Keep the existing
    invalid empty enum and literal rules. The author may type a string absent from
    the suggestions.

13. **List through the locked recipe, then count once.** Keep the parent's
    `claudine blast-radius --json` source report pure. Put the opt-in built list
    workflow at `claudine blast-radius select-tests`, accepting the same base,
    depth and root arguments and emitting a separate versioned JSON slice plan.
    `just test-slice '<filter>' --list-json` uses the existing `_test_local_all`
    `BISCUIT_TEST_LIST_FILE` path with `nextest list --message-format json` and the
    host lock. This mode returns zero and oversized match sets on stdout. Listing
    errors go to stderr. Keep the normal path's count checks and test invocation.
    Refuse list mode outside the local nextest build, with missing nextest, or with
    extra run flags before the build starts. Use Just's `[positional-arguments]`
    recipe mode for parameter forwarding and Bash arrays for passing them to
    `just test`. Keep launch area as metadata and use the nearest enclosing
    area whose `just test` uses the local slice contract as launch directory.
    `sniff repo package-areas` lists `darkmatter/dmls`, which has no own justfile.
    `darkmatter/justfile::test` includes `dmls`. Packages without a compatible
    recipe keep their runner selectors and are marked unlistable in the built view.

    List the union of bracket 1 candidate binary filters per launch directory.
    Match test names in the resulting inventory. Group unions by binary and split
    listing and execution filters at an 8 KiB encoded-argument budget to leave
    room for Windows process quoting. An individual unaddressable selector stays
    visible with a typed limitation. Listing batches and execution slices share
    the same per-area result and global count.
    Match `rust-suites` by Cargo manifest directory (`cwd` in the real nextest list),
    package, binary kind/name and `binary-id`, then match exact, `T` or `T::…`
    family, or whole binary. Accept only nonignored cases with `filter-match.status`
    `matches`. Retain source selectors that match no case and groups that cannot be
    listed. Deduplicate cases globally by manifest, target and exact runtime name,
    keeping the nearest rank and merging witness kinds. Count once using positive
    `BISCUIT_SLICE_MAX_TESTS` (default 200). Output total reached, selected,
    overflow, cutoff rank, absent selectors, unavailable areas, and exact union
    filters per launch directory. Use the prerequisite's nextest matcher escaping
    and include exact binary ID and exact test name. A runner identity that cannot
    be addressed uniquely is unavailable instead of getting a broad filter.
    Brackets 2 and 3 keep their report evidence independent of the bracket 1 cap.

    The prompt takes a fresh selection immediately before executing bracket 1,
    repeats it after edits that change the build, and passes each exact filter and
    `--expect-count=<N>` to the normal recipe. Add that recipe option to compare
    the freshly listed, exact runnable set under the same lock before starting it.
    Validate the cap and expected count as positive decimal integers before the
    local build. Omission of the cap uses 200 and omission of the expected count
    preserves normal `test-slice` behavior.
    A stale, empty, or oversized exact selection runs nothing. After any area has
    run, an invalidated plan leaves pending cases to bracket 2 for that pass. This
    keeps the pass at one global budget and uses the existing recipe's second
    preflight to catch changes between planning and execution. Nextest remains the
    oracle for runtime names, including parameterized families.

14. **Use existing local evidence for performance choices.** Schedule no design
    spike in this integration. The spec's 44.7 MB measured Extended growth,
    6 MB Core grammar estimate, two measured search loops, and 5,000-name / 26 ms
    suggestion sample settle tier, batching, and cap choices. The dependency owns
    index-design measurements. Record one bounded warm cross-package report sample
    and one warm indexed suggestion sample on the final implementation host, as
    verification with stage timings and coverage. Use a temporary cache and the
    hermetic multi-package acceptance fixture for both. Cite `ae1fd0fea` as the
    historical point of comparison already measured in the spec. Report size and
    timing observations for final review.

### Shared dependency wiring

- [x] **Declare analysis dependency**
  - Land the Cargo feature declarations, dependency edges, and lockfile update
    from rules 2 and 3 before Wave 1. Leave grammar dispatch and report types to
    their respective tasks. The Wave 1 checkpoint builds both together.

### Wave 1 — Grammar tiers and public types

- [x] **Tier grammar builds**
  - Own Tree Hugger grammar availability, feature gates, and grammar-call
    migration. Verify isolated Core, Extended, and no-grammar
    builds plus recognition of an unavailable extension. Confirm a Core build and
    an Extended build reuse the same Rust analysis from a test-owned shared cache.
  - Prove SQLite alignment with targeted `cargo tree --locked -p` runs for
    `tree-hugger-cli`, `darkmatter-cli`, `dmls`, and `claudine-cli`. Verify individual
    release-package feature closures separately from unified test builds.

- [x] **Define report types**
  - Own the Darkmatter public report/request/provider types, public export, and
    deterministic version 1 serialization contract. Include fixture assertions
    for both-sided changes, typed coverage, absence, stable ordering, and a provider
    double used later to prove the passive boundary without a Git operation.

## Phase 2 — Capture code and runner evidence

- [x] **Capture pinned changes**
  - Own Sniff's opt-in rename observation and Tree Hugger's repository capture.
    Add mutable-before/after fixtures for a linked worktree, staged and unstaged
    changes, nonignored untracked paths, edited and exact moves, unavailable grammar,
    and deleted package ownership. Put capture instrumentation in a focused L1
    fixture to prove one current read per identity and one pinned base per report.
  - Implement the strict Sniff lockfile projection from rule 7 and verify its
    result through the public repository facts alongside manifest ownership.

### Wave 2 — Dependency facts and input facts

- [x] **Resolve Cargo edges**
  - Own `package/manifest.rs`, Rust `dependencies.rs`, and cross-package lookup.
    Test current and base alias resolution, inherited path entries, dependency kind,
    changed library target and test placement, two-hop re-export and its redirect,
    removed export with surviving use, and unrelated same-spelling uses. Record
    branch limits in typed source evidence. Reuse the placement prerequisite's
    fixture and strict manifest loader for the changed fields.

- [x] **Extract repository reads**
  - Own the Rust input-read facts and cache codec, in a separate analysis module
    from manifest and lookup changes. Verify macros, package/root joins with
    bindings, literal table entries, component-bounded directory reads, and excluded
    temporary/dynamic paths. Prove a warm analysis rebases the same fact in a second
    checkout. Expose reader versus embed facts and their exact locations.

### Code evidence checkpoint

- [x] **Trace runnable witnesses**
  - Integrate the Wave 2 branches into `repository_facts` and
    `package/references/search.rs` after both land. Return changed symbol and export
    deltas, per-seed test evidence, read evidence and placement, and configuration
    and source coverage. Run reference fixtures with depth 1 and 2, changed tests at
    distance zero, a helper reached by three tests, a removed input, and an input
    whose owner is a test binary with no provable test path. Check old `hug`
    package-report tests against the optimized and repository paths.

## Phase 3 — Assemble documents and brackets

### Wave 3 — Passive inspection and slice listing

- [x] **Inspect authored evidence**
  - Own `darkmatter/lib/src/blast_radius/documents.rs` and the passive reference
    adapter. Index current and base scope candidates in batches. Use the carried
    bytes for frontmatter, graph, and code spans. Verify root overrides, explicit
    and implicit relative references, glob and `path#Name`, module descendants,
    qualified spans, malformed entries, removed or moved declarations, ambiguity on
    each side, missing and unreadable entries, ignored targets, outside reads,
    static transclusion cycles, and read-through-transclusion evidence.

- [x] **List slice candidates**
  - Own `just/devops.just` and the structured listing decoder and allocator in
    `claudine/cli/src/commands/blast_radius/slices.rs`. Implement recipe modes,
    the cap, exact filters, and the local L1 listing contract. Capture a real nextest
    listing from a small temporary workspace with target-name collisions and a
    parameterized family. Freeze a minimal portable copy and cover a single family
    of 214 cases, two areas of 130 each, ignored and unbuilt tests, and overlapping
    candidates with different evidence strengths. Use a counter to prove that
    list-only and preflight-mismatch paths launch zero test cases. Force a build
    change between listings and verify selection is recomputed before execution.

### Repository report checkpoint

- [x] **Assemble repository report**
  - Combine Tree Hugger code/reader facts, Sniff ownership, and the Wave 3 document
    graph in `darkmatter/lib/src/blast_radius/{mod,brackets}.rs`. Use the same
    passive graph for non-code readers and docs. Add table-driven L1 coverage for
    seam triggers, incomplete coverage, workspace manifest and lockfile attribution,
    and a dependent without a trusted selector. Prove a body-only edit leaves
    bracket 3 skipped and an edited shipped diagnostic template changes the seam.
    Finish the event producers and verify the public report on a clean and partial
    comparison, including coverage when candidate arrays are empty.

## Phase 4 — Wire expressions and schema layers

### Wave 4 — Callable and registration infrastructure

- [x] **Bind report functions**
  - Own the callable catalog, runtime handlers, argument validation, diagnostic
    projection and indexed query adapter. Prove types in the catalog and validate
    calls from admitted nested documents and another checkout. Prove `md` compose
    can evaluate the report, passive evaluation records the expected deferral with
    zero Git comparisons, and read refusals do not leak metadata through a warm
    cache. Expose the capture observations needed for slot invalidation.

- [x] **Layer additive triggers**
  - Own SimplifiedSchema envelope/substitution work and Darkmatter registration
    collection and layering. Reuse the same member bytes for Claudine inventory,
    publication and the embedded load in `composition/schema/bundle.rs`
    (Darkmatter's `config::registration::{load_embedded, load_embedded_deferred}`). Ship the
    `blast-radius` member and test legacy registrations, a second registered host,
    an overlapping schema-root file, a Claudine prompt, an `md` skill, and local/
    inline precedence. Confirm a non-null wrong-typed value activates validation
    and null alone does not match. Prove an empty dynamic suggestion is an ordinary
    string constraint and a large list stays ordered as candidates are deduplicated.

### Schema execution checkpoint

- [x] **Regenerate shipped schemas**
  - Resolve generated artifacts once after both Wave 4 tasks land. Run
    `just user-event-catalog --write` from `darkmatter/` for the new event
    templates, then the root `just shipped-schemas`, then
    `just user-event-catalog --check`. Run each area's
    `just shipped-schemas --check` with the final verification.

- [x] **Bind document scope**
  - Integrate scope, read reauthorization, memoization, and observations through
    schema slot execution after Wave 4. Use one scoped fixture with sibling
    packages, area-level docs, an unowned document, an unavailable index, and a
    read denied by policy. Assert `try(..., [])` leaves validation passing and one
    command queries each permitted scope once. Validate a schema file outside the
    documented area to catch accidental use of the defining schema's package.

## Phase 5 — Deliver CLI and editor wiring

### Wave 5 — Command and editor surfaces

- [x] **Expose report command**
  - Add `Commands::BlastRadius` in `claudine/cli/src/args.rs` and dispatch in
    `main.rs` before config creation and first-run setup, beside `Doctor`. Use the
    captured launch snapshot from `request.rs`. Add the command to the custom
    catalog in `commands/help.rs` and prove clap-derived shell completion.
    Render pinned base, packages and coverage, brackets, documents,
    and findings through `biscuit-terminal` components. Preserve filter strings as
    data. Exit 0 for a produced report, including partial coverage or findings,
    1 for setup or output failure, and 2 for invalid usage. `--json` writes one
    report and keeps logging on stderr. Connect `select-tests` to the Phase 3
    allocator using the in-memory report and native `just` arguments. The source
    report and expression start no builds or tests.

- [x] **Refresh editor suggestions**
  - Own DMLS scope scheduling and overlay invalidation. Prove with controlled work
    completion that a cold editor answers empty while indexing, refreshes after
    publication, isolates scoped results between documents, and keeps an ordinary
    validation result on denied or failed lookups. Exercise function signatures and
    `err.code` and typed detail completion and validation from the registered events.
    Reuse DMLS's existing test client and slot worker tests without opening an editor.

### Surface parity checkpoint

- [x] **Verify surface parity**
  - Run the same workspace fixture through Claudine JSON and effectful composition
    and compare parsed version 1 data for empty change, removed export, known fixture
    read, and incomplete coverage. Freeze human output for plain redirected stdout
    with a typed finding and limited search. Capture the styled view in the existing
    focus-safe L2 harness. Exercise installed registration through `md compose`
    and the embedded Claudine validation path with a `blast-radius`-only document.
    Verify preserved host ownership in both.

## Phase 6 — Prove and document the workflow

### Wave 6 — Documentation and measurement

- [x] **Document supported workflow**
  - Update Claudine's README and `claudine/docs/cli/index.md`. Add
    `claudine/docs/topics/blast-radius.md` with
    source report, manual review items, built listing, exits, and a declared-entry
    example with an `err.code` failure handler. Add the schema row to
    `claudine/docs/topics/schemas.md`. Link the repository report from
    `tree-hugger/docs/{cli,blast-radius}.md`, describe the grammar tiers and scope
    coverage. Update `darkmatter/docs/topics/darkmatter-expressions.md`,
    `host-registration.md`, and `schemas/schema-slots.md` with the callable
    signatures, additive registration, and document-bound slot behavior. Update the relevant
    dependency tables and repo skills. Update `docs/testing-strategy.md` for the
    slice recipe and `prompts/_test-scope.md` for fresh selection, global overflow,
    and focused changed-input runs. Keep the manual Bracket 3 guard and OS guidance.
  - Update Claudine and Darkmatter caller-skill sources in `docs/use-skills/` and
    publish from each area with `just publish-skills`. Verify composed examples
    survive with literal expression syntax. Use `docs/` as the current record.

- [x] **Measure report path**
  - Run the one-host samples in rule 14. Record fixture, comparison base, Core
    build, cache state, report stage work, and suggestion time in `./implementation-log.md`.
    Verify indexed lookups perform no source walks and list-only measurements start
    no tests. Attach the human report sample and any implementation departures for
    review after the phase finishes.

### Release checkpoint

- [x] **Verify release scope**
  - Apply the input matrix below. Run focused checks with each area's
    `just test-slice`, then build, lint, and run full L1 for Tree Hugger,
    SimplifiedSchema, Sniff, Darkmatter/DMLS, and Claudine serially. Run the
    relevant Claudine terminal test through `just test-l2` without focusing any
    window. Run `just check-test-interrupts` from root after changing the recipe,
    and run the shipped schema checks. Verify actual consumers of changed shared
    APIs using the repo's verification-scope process. Use the OS skill and
    qualifying evidence per environment for cross-platform checks, recording each
    environment and scope actually proved. Keep CI scheduling and the CI test-input
    implementation untouched. Record commands, results, and review artifacts in
    `./implementation-log.md`. Finish ready for review.

### Input Robustness Matrix

Build each row from a positive real-tool fixture and alter one field or document
shape at a time. The default for any invalid shape is a located typed error and
no facts, execution, or publication from that input. A bad manifest or authored
entry limits its scope in the repository report, which preserves independent
coverage. A malformed listing prevents the entire built slice plan from being
published. A missing optional tool or recipe is an explicit coverage result.

| Validator or loader | Positive control and shape coverage |
| --- | --- |
| Cargo dependency table and entry | Use a real path workspace with a local rename and an inherited path. Exercise absent and empty tables, wrong table and entry types, `path`/`package` string shape and empty spellings, `workspace`/`optional` boolean shape, nested target/kind tables, feature list element shapes, and missing inherited entries. TOML null spelling belongs to the loader. Omitted dependency tables and empty tables both define no edges. Omitted `package` uses the dependency key, omitted `optional` is false, and a valid nonlocal dependency creates coverage instead of a local edge. An explicit empty feature list adds no features. Walk the shared validators once and add a control and one bad value at every other use. |
| Cargo manifest and lockfile TOML | Exercise duplicate keys, valid text with trailing garbage, invalid UTF-8, valid comments, and dotted and nested tables. A lockfile with no attributable delta leaves members in review. Apply the shared map, string, and array cases to the lockfile `package`, `name`, `version`, `source` and dependency facts used in attribution, with an omitted `source` meaning a local package record and an omitted dependency list meaning no dependencies. Extend the typed lockfile loader at `sniff/lib/src/filesystem/repo/lockfile/cargo.rs` and preserve exact versions and sources for similarly named packages. |
| Registered trigger YAML | Use the published member as control. Mutate `registration-mode` through absent, explicit null, wrong type, empty, and unknown value. Absent preserves identifying behavior. For additive use, exercise missing, null, wrong and empty payloads, root closure, and a positive open property layer. Cover duplicate keys, trailing/invalid text, YAML empty-value null, and a second document once at the shared strict loader. Do not add tests per installed and embedded serialization format beyond one wiring proof each. |
| Authored `blast-radius` list | Start from the documented list with one entry of each form. Omitted, explicit null, and `[]` each produce no entries, with null following the trigger convention and `[]` an explicit active no-op. Distinguish wrong whole field, mixed and all-wrong element shapes, and an empty string entry as located errors. Test raw YAML item offsets and a duplicate `blast-radius` key via the existing frontmatter loader. Run a clean report to prove entry checking is independent of diff size. |
| Nextest JSON listing | Freeze a real `nextest list --message-format json` result. Mutate the `rust-suites` map, suite identity (`cwd`, package, kind/name, binary ID), suite status, `testcases` map, `ignored`, and `filter-match.status` via shared map, scalar and enum validators. Require shape and presence for every consumed field. A `skipped` suite may omit `testcases` and contributes no cases. A listed suite with `{}` is a valid zero-case suite. A `mismatch` is a valid nonselected case. Unknown unrelated metadata is accepted. Test duplicate keys in load-bearing maps, a trailing document or garbage, decoded Unicode escapes, and conflicting binary identities. |
| Slice limit input | Exercise the default 200 budget, an explicit smaller budget, empty, signed, nondecimal, zero, overflow, and non-Unicode input to `BISCUIT_SLICE_MAX_TESTS`. Use the same decimal constraints for `--expect-count`, where omission leaves the existing preflight in effect. Assert refusal before invoking the local build. |
| Public function inputs | Exercise omitted and empty `blast_radius` options, and absent options members. Reject explicit null, invalid shapes, unknown keys, invalid base spelling, zero/negative/fractional depth, mixed or invalid root elements, and out-of-checkout paths. Accept an explicit empty roots list. Require a nonempty glob or exactly one `name` field in symbol query objects. Prove no-match returns through both query functions. |

Use the crate's public report, schema, loader-backed repository result, or slice
allocator result for the permutations. At CLI boundaries run one control and one
or two bad cases per distinct loader, with located output and no test execution.
Audit load-bearing uses of `#[serde(default)]`, `Option<T>`, `filter_map(...as_str())`,
`unwrap_or_default()`, and `.ok()` against these outcomes. A review finding about
one shape includes the state of the other shapes for the same validator and loader.