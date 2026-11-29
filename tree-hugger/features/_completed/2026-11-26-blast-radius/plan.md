---
kind: plan
feature: 2026-11-26-blast-radius
total_phases: 6
created: 2026-11-26
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - sniff/lib/src/error.rs
    - sniff/lib/src/filesystem/mod.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/types.rs
    - sniff/lib/src/filesystem/git/status.rs
    - sniff/lib/src/filesystem/git/changed_paths.rs
    - sniff/lib/src/filesystem/git/git_path.rs
    - sniff/lib/src/filesystem/git/committed_tree.rs
    - sniff/lib/src/filesystem/git/changed_paths_tests.rs
    - sniff/lib/src/filesystem/git/index_reads_tests.rs
    - sniff/lib/src/filesystem/git/observe_changed_paths_tests.rs
    - sniff/lib/tests/l1/committed_tree.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/changed.rs
    - tree-hugger/cli/tests/changed/main.rs
    - tree-hugger/cli/tests/changed/bases.rs
    - tree-hugger/cli/tests/changed/cache.rs
    - tree-hugger/cli/tests/changed/empty.rs
    - tree-hugger/cli/tests/changed/failure.rs
    - tree-hugger/cli/tests/changed/index_corruption.rs
    - tree-hugger/cli/tests/changed/ownership.rs
    - tree-hugger/cli/tests/changed/parser.rs
    - tree-hugger/cli/tests/changed/paths.rs
    - tree-hugger/cli/tests/changed/selection.rs
    - tree-hugger/cli/tests/changed/type_changes.rs
    - tree-hugger/cli/tests/symbols/grouping_reports.rs
docs_updated_during_phase_1:
    - sniff/docs/sniff-library-architecture.md
    - sniff/docs/dependencies.md
    - sniff/lib/README.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/symbol-reports.md
    - tree-hugger/docs/symbol-reports/changed-files.md
    - tree-hugger/docs/symbol-reports/package-stats.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/testing.md
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/sniff/SKILL.md
    - .claude/skills/sniff/architecture.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/os/windows-paths.md
source_files_during_phase_2:
    - Cargo.lock
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/scan.rs
    - tree-hugger/cli/tests/changed/cache.rs
    - tree-hugger/cli/tests/changed/main.rs
    - tree-hugger/cli/tests/cli.rs
    - tree-hugger/cli/tests/command_feedback.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.json
    - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/level2_god_files.rs
    - tree-hugger/cli/tests/lint_severity_agreement.rs
    - tree-hugger/cli/tests/symbols/cache_lexical.rs
    - tree-hugger/cli/tests/symbols/cache_lookup.rs
    - tree-hugger/cli/tests/symbols/cache_robustness.rs
    - tree-hugger/cli/tests/symbols/cache_upgrade.rs
    - tree-hugger/cli/tests/symbols/filters.rs
    - tree-hugger/cli/tests/symbols/grouping_acceptance.rs
    - tree-hugger/cli/tests/symbols/main.rs
    - tree-hugger/cli/tests/symbols/refs.rs
    - tree-hugger/cli/tests/symbols/spelling.rs
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/lib/src/analysis/mod.rs
    - tree-hugger/lib/src/cache/mod.rs
    - tree-hugger/lib/src/cache/stored_evidence.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/file/mod.rs
    - tree-hugger/lib/src/file/query.rs
    - tree-hugger/lib/src/file/source_file.rs
    - tree-hugger/lib/src/file/tree_file/definitions.rs
    - tree-hugger/lib/tests/l1/cache_tests.rs
    - tree-hugger/lib/tests/l1/file_identity.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/reexports_equivalence.rs
    - tree-hugger/lib/tests/l1/symbols_cache.rs
    - tree-hugger/lib/tests/l1/symbols_cache_imports.rs
    - tree-hugger/lib/tests/l1/symbols_cache_lexical.rs
    - tree-hugger/lib/tests/l1/symbols_flags.rs
    - tree-hugger/lib/tests/l1/symbols_generics.rs
    - tree-hugger/lib/tests/l1/symbols_name_identity.rs
    - tree-hugger/lib/tests/l1/symbols_query_filters.rs
    - tree-hugger/lib/tests/l1/symbols_reexports.rs
    - tree-hugger/lib/tests/l1/symbols_reexports_go_lua.rs
    - tree-hugger/cli/src/cache_command.rs
    - tree-hugger/cli/tests/symbols/cache_command.rs
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/storage/evidence.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/store/reader.rs
    - tree-hugger/lib/src/cache/store/schema.rs
    - tree-hugger/lib/src/cache/store/tests.rs
    - tree-hugger/lib/src/cache/store/writer.rs
    - tree-hugger/lib/src/cache/testing.rs
    - tree-hugger/lib/tests/l1/cache_store.rs
docs_updated_during_phase_2:
    - docs/dependencies.md
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
    - tree-hugger/docs/cache-design.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/cache-design/lookup.md
    - tree-hugger/docs/cache-design/robustness.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/reexports.md
    - tree-hugger/docs/references.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/references/identity-and-written-names.md
    - tree-hugger/docs/references/upgrading-from-schema-4.md
    - tree-hugger/docs/symbol-kinds-and-visibility/scope-and-qualified-names.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/symbol-records/versions.md
    - tree-hugger/docs/symbol-reports.md
    - tree-hugger/docs/symbol-reports/json-reports.md
    - tree-hugger/docs/symbol-reports/selectors.md
    - tree-hugger/docs/testing.md
    - tree-hugger/lib/README.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/testing.md
packages:
    - sniff
    - tree-hugger-cli
    - tree-hugger
source_files_during_phase_3:
    - sniff/lib/src/error.rs
    - sniff/lib/src/filesystem/mod.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/tracked_state.rs
    - sniff/lib/src/filesystem/git/eol_reader.rs
    - sniff/lib/src/filesystem/git/eol_reader_tests.rs
    - Cargo.lock
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/src/change/mod.rs
    - tree-hugger/lib/src/change/facts.rs
    - tree-hugger/lib/src/change/matching.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/cache/mod.rs
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/cache/testing.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/storage/comparison.rs
    - tree-hugger/lib/src/analysis/mod.rs
    - tree-hugger/lib/src/analysis/coverage.rs
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/shared/schema_v2/mod.rs
    - tree-hugger/lib/src/file/mod.rs
    - tree-hugger/lib/src/file/query.rs
    - tree-hugger/lib/src/file/source_file.rs
    - tree-hugger/lib/src/file/tree_file.rs
    - tree-hugger/lib/src/file/extract/doc_comments.rs
    - tree-hugger/lib/src/package/mod.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/manifest.rs
    - tree-hugger/lib/src/package/tree_package.rs
    - tree-hugger/lib/src/scanner.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/change_compare.rs
    - tree-hugger/lib/tests/l1/changed_capture.rs
    - tree-hugger/lib/tests/l1/manifest_loaders.rs
    - tree-hugger/lib/tests/l1/comparison_facts.rs
    - tree-hugger/lib/tests/l1/symbols_member_spans.rs
    - tree-hugger/lib/tests/l1/cache_store.rs
    - tree-hugger/lib/tests/l1/cache_tests.rs
    - tree-hugger/lib/tests/l1/symbols_cache.rs
    - tree-hugger/lib/tests/l1/symbols_query.rs
    - tree-hugger/lib/tests/l1/symbols_reexports.rs
    - tree-hugger/cli/Cargo.toml
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/changed.rs
    - tree-hugger/cli/src/change_selection.rs
    - tree-hugger/cli/src/declarations.rs
    - tree-hugger/cli/src/declarations_grouping_tests.rs
    - tree-hugger/cli/src/classes.rs
    - tree-hugger/cli/src/render.rs
    - tree-hugger/cli/src/report.rs
    - tree-hugger/cli/src/scan.rs
    - tree-hugger/cli/src/order.rs
    - tree-hugger/cli/tests/changed/main.rs
    - tree-hugger/cli/tests/changed/declarations.rs
    - tree-hugger/cli/tests/changed/parser.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/support/terminal_report.rs
    - tree-hugger/cli/tests/symbols/terminal_scope.rs
    - tree-hugger/cli/tests/symbols/export_controls.rs
    - tree-hugger/cli/tests/symbols/cache_upgrade.rs
    - tree-hugger/cli/tests/symbols/order.rs
    - tree-hugger/cli/tests/symbols/reports.rs
    - tree-hugger/cli/tests/symbols/export_prose_markdown.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.json
    - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
    - tree-hugger/cli/tests/fixtures/golden/symbols.plain
    - tree-hugger/cli/tests/fixtures/golden/symbols.markdown
    - tree-hugger/cli/tests/fixtures/golden/symbols.prose
    - tree-hugger/cli/tests/fixtures/golden/symbols.tree
    - tree-hugger/cli/tests/fixtures/golden/symbols.tsv
    - tree-hugger/cli/tests/fixtures/golden/symbols-signatures-full.plain
docs_updated_during_phase_3:
    - docs/dependencies.md
    - sniff/docs/sniff-library-architecture.md
    - tree-hugger/cli/README.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/cache-design/lookup.md
    - tree-hugger/docs/cache-design/robustness.md
    - tree-hugger/docs/symbol-records/fields.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/symbol-reports.md
    - tree-hugger/docs/symbol-reports/changed-files.md
    - tree-hugger/docs/symbol-reports/json-reports.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/sniff/SKILL.md
    - .claude/skills/sniff/architecture.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/extraction.md
    - .claude/skills/tree-hugger/query-system.md
    - .claude/skills/tree-hugger/testing.md
source_files_during_phase_4:
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/mod.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/store/schema.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/changed.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/changed/main.rs
    - tree-hugger/cli/tests/level2_declarations.rs
docs_updated_during_phase_4:
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
    - tree-hugger/lib/README.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/cache-design/entry-format.md
docs_created_during_phase_4:
    - tree-hugger/docs/blast-radius.md
skills_files_updated_during_phase_4:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/cache.md
source_files_during_phase_5:
    - tree-hugger/lib/queries/vendor/rust/locals.scm
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/file/mod.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/references/config.rs
    - tree-hugger/lib/src/package/references/ecma.rs
    - tree-hugger/lib/src/package/references/ecma/facts.rs
    - tree-hugger/lib/src/package/references/ecma/specifier.rs
    - tree-hugger/lib/src/package/references/ecma/tsconfig.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/python.rs
    - tree-hugger/lib/src/package/references/python/facts.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/crates.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/rust/lookup.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/tests/l1/blast_depth.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/resolution_ecma.rs
    - tree-hugger/lib/tests/l1/resolution_python.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/resolution_support.rs
    - tree-hugger/lib/tests/l1/tree_file.rs
    - tree-hugger/lib/tests/l1/tsconfig_loader.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/refs.rs
    - tree-hugger/cli/src/scan.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/symbols/cache_upgrade.rs
    - tree-hugger/cli/tests/symbols/refs.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.json
    - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
docs_updated_during_phase_5:
    - docs/dependencies.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/lib/README.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/extraction.md
source_files_during_phase_6:
    - sniff/lib/src/filesystem/repo/go.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/src/refs.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/symbols/refs.rs
    - tree-hugger/lib/src/package/references/config.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/package/references/bash.rs
    - tree-hugger/lib/src/package/references/c.rs
    - tree-hugger/lib/src/package/references/c/facts.rs
    - tree-hugger/lib/src/package/references/cpp.rs
    - tree-hugger/lib/src/package/references/csharp.rs
    - tree-hugger/lib/src/package/references/csharp/facts.rs
    - tree-hugger/lib/src/package/references/go.rs
    - tree-hugger/lib/src/package/references/go/facts.rs
    - tree-hugger/lib/src/package/references/java.rs
    - tree-hugger/lib/src/package/references/java/facts.rs
    - tree-hugger/lib/src/package/references/java/namespaces.rs
    - tree-hugger/lib/src/package/references/lua.rs
    - tree-hugger/lib/src/package/references/lua/facts.rs
    - tree-hugger/lib/src/package/references/perl.rs
    - tree-hugger/lib/src/package/references/perl/facts.rs
    - tree-hugger/lib/src/package/references/php.rs
    - tree-hugger/lib/src/package/references/php/facts.rs
    - tree-hugger/lib/src/package/references/scala.rs
    - tree-hugger/lib/src/package/references/scala/facts.rs
    - tree-hugger/lib/src/package/references/shell.rs
    - tree-hugger/lib/src/package/references/shell/facts.rs
    - tree-hugger/lib/src/package/references/swift.rs
    - tree-hugger/lib/src/package/references/swift/facts.rs
    - tree-hugger/lib/src/package/references/zsh.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/resolution_support.rs
    - tree-hugger/lib/tests/l1/resolution_c.rs
    - tree-hugger/lib/tests/l1/resolution_cpp.rs
    - tree-hugger/lib/tests/l1/resolution_csharp.rs
    - tree-hugger/lib/tests/l1/resolution_go.rs
    - tree-hugger/lib/tests/l1/resolution_java.rs
    - tree-hugger/lib/tests/l1/resolution_lua.rs
    - tree-hugger/lib/tests/l1/resolution_perl.rs
    - tree-hugger/lib/tests/l1/resolution_php.rs
    - tree-hugger/lib/tests/l1/resolution_scala.rs
    - tree-hugger/lib/tests/l1/resolution_shell.rs
    - tree-hugger/lib/tests/l1/resolution_swift.rs
docs_updated_during_phase_6:
    - sniff/docs/sniff-library-architecture.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/lib/README.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/sniff/SKILL.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cli-architecture.md
source_code:
    - sniff/lib/src/error.rs
    - sniff/lib/src/filesystem/mod.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/types.rs
    - sniff/lib/src/filesystem/git/status.rs
    - sniff/lib/src/filesystem/git/changed_paths.rs
    - sniff/lib/src/filesystem/git/git_path.rs
    - sniff/lib/src/filesystem/git/committed_tree.rs
    - sniff/lib/src/filesystem/git/changed_paths_tests.rs
    - sniff/lib/src/filesystem/git/index_reads_tests.rs
    - sniff/lib/src/filesystem/git/observe_changed_paths_tests.rs
    - sniff/lib/tests/l1/committed_tree.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/changed.rs
    - tree-hugger/cli/tests/changed/main.rs
    - tree-hugger/cli/tests/changed/bases.rs
    - tree-hugger/cli/tests/changed/cache.rs
    - tree-hugger/cli/tests/changed/empty.rs
    - tree-hugger/cli/tests/changed/failure.rs
    - tree-hugger/cli/tests/changed/index_corruption.rs
    - tree-hugger/cli/tests/changed/ownership.rs
    - tree-hugger/cli/tests/changed/parser.rs
    - tree-hugger/cli/tests/changed/paths.rs
    - tree-hugger/cli/tests/changed/selection.rs
    - tree-hugger/cli/tests/changed/type_changes.rs
    - tree-hugger/cli/tests/symbols/grouping_reports.rs
    - Cargo.lock
    - tree-hugger/cli/src/scan.rs
    - tree-hugger/cli/tests/cli.rs
    - tree-hugger/cli/tests/command_feedback.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.json
    - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/level2_god_files.rs
    - tree-hugger/cli/tests/lint_severity_agreement.rs
    - tree-hugger/cli/tests/symbols/cache_lexical.rs
    - tree-hugger/cli/tests/symbols/cache_lookup.rs
    - tree-hugger/cli/tests/symbols/cache_robustness.rs
    - tree-hugger/cli/tests/symbols/cache_upgrade.rs
    - tree-hugger/cli/tests/symbols/filters.rs
    - tree-hugger/cli/tests/symbols/grouping_acceptance.rs
    - tree-hugger/cli/tests/symbols/main.rs
    - tree-hugger/cli/tests/symbols/refs.rs
    - tree-hugger/cli/tests/symbols/spelling.rs
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/lib/src/analysis/mod.rs
    - tree-hugger/lib/src/cache/mod.rs
    - tree-hugger/lib/src/cache/stored_evidence.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/file/mod.rs
    - tree-hugger/lib/src/file/query.rs
    - tree-hugger/lib/src/file/source_file.rs
    - tree-hugger/lib/src/file/tree_file/definitions.rs
    - tree-hugger/lib/tests/l1/cache_tests.rs
    - tree-hugger/lib/tests/l1/file_identity.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/reexports_equivalence.rs
    - tree-hugger/lib/tests/l1/symbols_cache.rs
    - tree-hugger/lib/tests/l1/symbols_cache_imports.rs
    - tree-hugger/lib/tests/l1/symbols_cache_lexical.rs
    - tree-hugger/lib/tests/l1/symbols_flags.rs
    - tree-hugger/lib/tests/l1/symbols_generics.rs
    - tree-hugger/lib/tests/l1/symbols_name_identity.rs
    - tree-hugger/lib/tests/l1/symbols_query_filters.rs
    - tree-hugger/lib/tests/l1/symbols_reexports.rs
    - tree-hugger/lib/tests/l1/symbols_reexports_go_lua.rs
    - tree-hugger/cli/src/cache_command.rs
    - tree-hugger/cli/tests/symbols/cache_command.rs
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/storage/evidence.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/store/reader.rs
    - tree-hugger/lib/src/cache/store/schema.rs
    - tree-hugger/lib/src/cache/store/tests.rs
    - tree-hugger/lib/src/cache/store/writer.rs
    - tree-hugger/lib/src/cache/testing.rs
    - tree-hugger/lib/tests/l1/cache_store.rs
    - sniff/lib/src/filesystem/git/tracked_state.rs
    - sniff/lib/src/filesystem/git/eol_reader.rs
    - sniff/lib/src/filesystem/git/eol_reader_tests.rs
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/src/change/mod.rs
    - tree-hugger/lib/src/change/facts.rs
    - tree-hugger/lib/src/change/matching.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/cache/storage/comparison.rs
    - tree-hugger/lib/src/analysis/coverage.rs
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/shared/schema_v2/mod.rs
    - tree-hugger/lib/src/file/tree_file.rs
    - tree-hugger/lib/src/file/extract/doc_comments.rs
    - tree-hugger/lib/src/package/mod.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/manifest.rs
    - tree-hugger/lib/src/package/tree_package.rs
    - tree-hugger/lib/src/scanner.rs
    - tree-hugger/lib/tests/l1/change_compare.rs
    - tree-hugger/lib/tests/l1/changed_capture.rs
    - tree-hugger/lib/tests/l1/manifest_loaders.rs
    - tree-hugger/lib/tests/l1/comparison_facts.rs
    - tree-hugger/lib/tests/l1/symbols_member_spans.rs
    - tree-hugger/lib/tests/l1/symbols_query.rs
    - tree-hugger/cli/Cargo.toml
    - tree-hugger/cli/src/change_selection.rs
    - tree-hugger/cli/src/declarations.rs
    - tree-hugger/cli/src/declarations_grouping_tests.rs
    - tree-hugger/cli/src/classes.rs
    - tree-hugger/cli/src/render.rs
    - tree-hugger/cli/src/report.rs
    - tree-hugger/cli/src/order.rs
    - tree-hugger/cli/tests/changed/declarations.rs
    - tree-hugger/cli/tests/support/terminal_report.rs
    - tree-hugger/cli/tests/symbols/terminal_scope.rs
    - tree-hugger/cli/tests/symbols/export_controls.rs
    - tree-hugger/cli/tests/symbols/order.rs
    - tree-hugger/cli/tests/symbols/reports.rs
    - tree-hugger/cli/tests/symbols/export_prose_markdown.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.plain
    - tree-hugger/cli/tests/fixtures/golden/symbols.markdown
    - tree-hugger/cli/tests/fixtures/golden/symbols.prose
    - tree-hugger/cli/tests/fixtures/golden/symbols.tree
    - tree-hugger/cli/tests/fixtures/golden/symbols.tsv
    - tree-hugger/cli/tests/fixtures/golden/symbols-signatures-full.plain
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/lib/queries/vendor/rust/locals.scm
    - tree-hugger/lib/src/package/references/config.rs
    - tree-hugger/lib/src/package/references/ecma.rs
    - tree-hugger/lib/src/package/references/ecma/facts.rs
    - tree-hugger/lib/src/package/references/ecma/specifier.rs
    - tree-hugger/lib/src/package/references/ecma/tsconfig.rs
    - tree-hugger/lib/src/package/references/python.rs
    - tree-hugger/lib/src/package/references/python/facts.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/crates.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/rust/lookup.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/tests/l1/blast_depth.rs
    - tree-hugger/lib/tests/l1/resolution_ecma.rs
    - tree-hugger/lib/tests/l1/resolution_python.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/resolution_support.rs
    - tree-hugger/lib/tests/l1/tree_file.rs
    - tree-hugger/lib/tests/l1/tsconfig_loader.rs
    - tree-hugger/cli/src/refs.rs
    - sniff/lib/src/filesystem/repo/go.rs
    - tree-hugger/lib/src/package/references/bash.rs
    - tree-hugger/lib/src/package/references/c.rs
    - tree-hugger/lib/src/package/references/c/facts.rs
    - tree-hugger/lib/src/package/references/cpp.rs
    - tree-hugger/lib/src/package/references/csharp.rs
    - tree-hugger/lib/src/package/references/csharp/facts.rs
    - tree-hugger/lib/src/package/references/go.rs
    - tree-hugger/lib/src/package/references/go/facts.rs
    - tree-hugger/lib/src/package/references/java.rs
    - tree-hugger/lib/src/package/references/java/facts.rs
    - tree-hugger/lib/src/package/references/java/namespaces.rs
    - tree-hugger/lib/src/package/references/lua.rs
    - tree-hugger/lib/src/package/references/lua/facts.rs
    - tree-hugger/lib/src/package/references/perl.rs
    - tree-hugger/lib/src/package/references/perl/facts.rs
    - tree-hugger/lib/src/package/references/php.rs
    - tree-hugger/lib/src/package/references/php/facts.rs
    - tree-hugger/lib/src/package/references/scala.rs
    - tree-hugger/lib/src/package/references/scala/facts.rs
    - tree-hugger/lib/src/package/references/shell.rs
    - tree-hugger/lib/src/package/references/shell/facts.rs
    - tree-hugger/lib/src/package/references/swift.rs
    - tree-hugger/lib/src/package/references/swift/facts.rs
    - tree-hugger/lib/src/package/references/zsh.rs
    - tree-hugger/lib/tests/l1/resolution_c.rs
    - tree-hugger/lib/tests/l1/resolution_cpp.rs
    - tree-hugger/lib/tests/l1/resolution_csharp.rs
    - tree-hugger/lib/tests/l1/resolution_go.rs
    - tree-hugger/lib/tests/l1/resolution_java.rs
    - tree-hugger/lib/tests/l1/resolution_lua.rs
    - tree-hugger/lib/tests/l1/resolution_perl.rs
    - tree-hugger/lib/tests/l1/resolution_php.rs
    - tree-hugger/lib/tests/l1/resolution_scala.rs
    - tree-hugger/lib/tests/l1/resolution_shell.rs
    - tree-hugger/lib/tests/l1/resolution_swift.rs
documentation:
    - sniff/docs/sniff-library-architecture.md
    - sniff/docs/dependencies.md
    - sniff/lib/README.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/symbol-reports.md
    - tree-hugger/docs/symbol-reports/changed-files.md
    - tree-hugger/docs/symbol-reports/package-stats.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/testing.md
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
    - docs/dependencies.md
    - tree-hugger/docs/cache-design.md
    - tree-hugger/docs/cache-design/lookup.md
    - tree-hugger/docs/cache-design/robustness.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/reexports.md
    - tree-hugger/docs/references.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/references/identity-and-written-names.md
    - tree-hugger/docs/references/upgrading-from-schema-4.md
    - tree-hugger/docs/symbol-kinds-and-visibility/scope-and-qualified-names.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/symbol-records/versions.md
    - tree-hugger/docs/symbol-reports/json-reports.md
    - tree-hugger/docs/symbol-reports/selectors.md
    - tree-hugger/lib/README.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/docs/symbol-records/fields.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/references/language-support.md
completed_phase: 6
implemented: true
---

# Symbol Blast Radius Implementation Plan

## Summary and Definition of Done

Implement the [functional specification](spec.md) across Sniff, the Tree Hugger library, and `hug`. Report
which declarations changed against a pinned local Git base and which declarations or source regions depend
on them. Preserve file-level selection as `--changed-files`. Make `hug refs` use the same package
resolution as blast radius.

The feature is ready for review when all six phases are complete and the following behavior is verified.

- All four base forms resolve locally. The file-only path uses one status walk and zero historical source
  reads. Symbol mode compares captured on-disk bytes against the pinned commit and reports additions,
  removals, modifications, file-level changes, and located file errors.
- The SQLite store serves all existing cache consumers and the new comparison and index queries. Uncached,
  cold, warm, and fallback runs agree for the same captured inputs. Concurrent updates preserve valid
  coverage, and maintenance leaves the old cache and foreign database layouts untouched.
- The declaration filters apply to individual added and modified records, maintain parent context and
  accurate totals, and attach comparison metadata at the report level. The blast-radius command renders
  stable text, JSON, JSONL, and count results with the specified exit codes.
- Proven references, direct name-only candidates, dangling references, and bounded transitive dependents
  follow the same evidence rules. Each of the 16 supported languages has fixtures for its published
  resolution and limits. Package boundaries, re-exports, ambiguity, lexical shadowing, and unsupported
  dispatch are observable in the reports.
- The changed package suites and lint pass. The verification record identifies what ran on Linux, macOS,
  native Windows, and WSL2 and which focus-safe terminal backends exercised the new views. The canonical
  docs, overview READMEs, dependency lists, and repo skills describe the shipped behavior.

Wave numbers are global. Each wave groups tasks that may run in concurrent non-interactive sessions. Phase
2's storage task joins Wave 1, as allowed by the spec. Shared CLI integration, docs conflicts, and
lockfile updates follow that wave in dependency order. All work belongs in the starting worktree. Update
task markers as work is verified and keep implementation results and spec departures beside the plan.
Review follows Phase 6.

## Phase 1 — Base resolution

### Necessary Rules

**Git and scope**

1. **Keep explicit and implicit bases distinct.** Keep `ChangedBase::Omitted` and `Reference(String)`.
   Add `Head`, `Upstream`, `DefaultBranch`, and `ChangedBase::from_token(&str)`.
   Parse only the three lowercase keywords through `from_token`; a programmatic `Reference` always means
   an explicit Git token. Represent the requested omitted base in reports as `head`. `Head` and `Omitted`
   on an unborn branch use an empty tree and a null commit ID. Explicit refs, including uppercase `HEAD`,
   use Sniff's existing rev-parse and commit-peel rules. The base metadata fields are `requested`,
   `selected_ref`, `commit_id`, and `merge_base`. Set `selected_ref` to `HEAD` for implicit or explicit
   head mode, the actual full tracking ref for merge-base modes, and a Git-resolved symbolic/ref name for
   explicit refs that resolve through a named ref. Raw object IDs and revision expressions without a
   resolved ref name use null. Evidence is
   `sniff/lib/src/filesystem/git/{types,discovery,working_state}.rs` and the spec's
   [base table](spec.md#choosing-the-base).
2. **Share the pinned Git observation.** Expose
   `GitRepo::observe_changed_paths(base: ChangedBase) -> Result<ChangedPaths>` and retain `changed_paths`
   as the file-only projection of the shared implementation.
   `ChangedPaths` carries `ResolvedChangedBase` and byte-sorted `GitPath` entries. Resolve one HEAD and
   one base, configure the shared status platform's `head_tree` with that HEAD's tree or the empty-tree
   ID, and use the same HEAD for the optional tip diff. Collect conflicts across the entire index. Open
   the committed base separately with `committed_tree_at` using the observed commit ID. The empty base has
   no snapshot or blob reads. Add re-exports in `sniff/lib/src/filesystem/{mod.rs,git/mod.rs}`.
   `GitRepo::working_state` stays on the existing projection. Sniff's separate
   `filesystem/blast_radius.rs::collect_changed_paths` serves changed-path and document discovery and
   keeps its existing contract. Evidence is `GitRepo::changed_paths`,
   `status::{status_platform,collect_path_status}`,
   `discovery::{head_id_opt,resolve_commit_base,tip_diff_paths}`, and `CommittedTreeSnapshot`.
3. **Use the configured upstream and enumerate every best merge base.** Resolve `branch.<name>.remote = .`
   through `branch_remote_ref_name` and tracked remotes through `branch_remote_tracking_ref_name` in the
   fetch direction. Require a checked-out local branch for upstream. Default reads the symbolic
   `refs/remotes/origin/HEAD` and requires its target to exist. Peel the selected tip and use gix's
   `merge_bases_many(HEAD, &[tip])` with the same single-result check as `merge_conflicts.rs`. Report
   separate missing-ref, unborn or detached, no-common-ancestor, incomplete shallow history, and
   multiple-best-base outcomes. A walk reaching a shallow boundary without a unique reliable result
   reports incomplete history. Give `--base default` for missing upstream and an explicit local ref for
   failed default or ancestry. Use `--changed=<ref>` or `--changed-files=<ref>` in declaration diagnostics
   according to the supplied flag. Evidence is gix's `Repository::branch_remote_ref_name`,
   `branch_remote_tracking_ref_name`, `shallow_commits`, and Sniff's `merge_conflicts.rs::participating_paths`.
4. **Carry Git path bytes through selection and object reads.** Add `GitPath::as_bytes`, a checked
   `GitPath::to_native_path`, and `CommittedTreeSnapshot::{read_git_path,entries_under}`. `entries_under`
   walks metadata for a repository-relative subtree in byte order, returning regular files, symlinks and
   gitlinks without loading blob contents. Keep the existing string `read_file` and `paths` contracts for
   their current callers. Validate components before joining native paths, retain Unix bytes and reject
   Windows-unrepresentable components, including NT path forms that could alias another entry. Use
   `biscuit_file::PathIdentity` for new component comparisons. The legacy path projection returns a typed path error for an unrepresentable entry. A symbol report adds a file
   error with escaped Git bytes for a path it cannot express losslessly in its portable output, and
   continues. Evidence is `status.rs::bstr_to_path` (lossy on Windows),
   `committed_tree.rs::{read_file,paths,tree_entries}` (UTF-8 API), and
   `file/naming.rs::lossless_portable_relative`. Keep historical path projection lexical relative to the
   captured checkout root; today's symlinks never rewrite a historical path.
5. **Keep filters out of symbol comparison.** The existing gix status walk constructs a to-Git filter
   pipeline. Share a private changed-path implementation with an explicit status policy. In both modes
   derive the status tree from the captured commit ID or gix's empty tree ID, which pins staged selection
   to the same observation. For symbol analysis, clone the trusted repository and remove all `filter`
   sections from its in-memory `config_snapshot_mut` before building that request's walk. For legacy
   file-only selection and `working_state`, preserve the existing status pipeline. Both modes share base
   resolution, ignore handling and the guarded index walk. Never change repository config on disk. In
   Phase 3 expose a request-scoped Sniff EOL reader using the guarded index and `attributes_only` with
   `WorktreeThenIdMapping`. Reuse the lazy index-blob access from `tracked_state.rs::Probe::blob_id`.
   Match `text`, `eol` and legacy `crlf` with gix's precedence and feed the resulting digest,
   `core.autocrlf`/`core.eol`, and a lazy index-blob callback to
   `gix::filter::plumbing::eol::convert_to_git`. Only the EOL rule transforms comparison data. Disable
   round-trip enforcement because the operation writes no Git data. Evidence is gix 0.90's
   `status/index_worktree.rs::index_worktree_status`, `config/snapshot/_impls.rs::DerefMut`,
   `filter.rs::extract_drivers`, and gix-filter's `pipeline/util.rs::Configuration::at_path`. Exercise
   auto text with an index CRLF blob, explicit `-text`, ordinary tracked LF, and a configured driver whose
   sentinel remains absent.
6. **Use one Tree Hugger checkout and source-selection implementation.** Move
   `cli/src/changed.rs::{checkout_path,checkout_owns_path}` and its 40-hop, ancestor and reparse checks
   intact to `lib/src/package/checkout.rs` in Phase 3. Route changed modes through Sniff discovery and
   expose a library `ChangedCheckout` whose preflight pins Git before scanning. File-only mode retains the
   current scanner intersection and existing ownership-error behavior. Symbol mode records side/path
   source errors and continues. For blast radius, use the nearest actual package or invocation-directory
   scope with `find_package_root` classification, and exclude nested packages, gitlinks and independent
   repositories on both sides. Use the active scope's checkout-relative prefix for the base inventory and
   recompute its facts from the base tree. Label a package by its captured manifest name when available
   and its root basename otherwise; include its root path and scope kind. The declaration commands retain
   ordinary explicit-file widening in the active checkout. `hug refs` retains declaration discovery and
   uses the selected file's own scope for package lookup. Replace `find_git_root`'s directory-only `.git`
   walk at the CLI boundary with Sniff for these affected paths. Resolve the Git-dependent CLI roots from
   the already captured checkout rather than discovering it again. A linked worktree uses its own root and
   index, and a broken Git checkout propagates discovery failure. Evidence is
   `cli/src/main.rs::{run,run_refs}`, `cli/src/changed.rs`,
   `lib/src/package/tree_package.rs::{find_git_root,find_package_root,has_package_manifest}`, and
   `cli/tests/changed/ownership.rs`.
7. **Filter historical sources with the same scanner policy.** In `lib/src/scanner.rs` share the
   override/language/explicit-target predicates with historical selection. Use current scanner admission
   for paths present on disk, then read their corresponding pinned base entries. Apply historical
   eligibility to deleted paths using the pinned tree's ancestor ignore files (compiled with
   `ignore::gitignore::GitignoreBuilder`) and manifest boundaries. Preserve explicit-target overrides,
   including an explicit deleted file path, and capture repository/global ignore settings once. A scanner
   exclusion cannot turn a present path into a deletion. Read only candidate blobs, their required
   ancestor metadata, and selected resolver config until dangling search needs a base inventory. Default
   walking skips symlinks as `WalkBuilder` does. An eligible committed symlink or nonregular replacement
   on a source side is a located file error, and a gitlink or nested checkout is outside scope. The
   current side honors explicit aliases only after checkout ownership verification, preserves the current
   canonical identity, and keeps paths for error messages. Reuse captures by canonical identity and keep
   native Git spelling for matching opposite historical sides. Support default excludes, file globs,
   explicit includes, language detection and forced-language rules already in `collect_selected_files`.
   Treat present-but-unreadable source, malformed UTF-8 and recovered syntax as errors, and a genuinely
   missing entry as an absent side. Evidence is the spec's [source rules](spec.md#changed-symbols),
   `lib/src/scanner.rs::collect_selected_files`, and `CommittedEntry`.

**Store and comparison**

8. **Retain `SymbolCache` as the optional analysis API and replace the JSON backing API in place.** Use
   lazy `SymbolCache::open(path: PathBuf) -> Self` and
   `SymbolCache::configured() -> Result<Self, CacheError>`. Preserve `query`, `query_retaining`, `key`,
   `with_query_text` and the lookup/write-error result semantics. Add a checked `configured_db_path`
   shared with maintenance. Interpret `TREE_HUGGER_DB` as an OS-native path, relative to the invocation
   directory when relative, and reject an explicitly empty value. The default uses
   `biscuit_file::home_dir().join(".tree-hugger.db")`; a missing home fails path/maintenance and gives
   normal scans verbose uncached fallback. Delete the old `PersistentCache` JSON I/O and port all its
   `SymbolCache` callers in `cli/src/main.rs::symbol_cache`, `cli/src/scan.rs::Analyzer` and
   `lib/tests/l1` cache suites. Reuse unrelated in-process caches in `cache/mod.rs`. The repository search
   found no production `PersistentCache` call sites outside the Tree Hugger CLI and cache implementation
   and no caller-skill source in the repository for these areas. Evidence is
   `cache/mod.rs::PersistentCache`, `cache/symbol_cache.rs::SymbolCache`, and the
   [database rules](spec.md#rules).
9. **Use a single WAL database with independently versioned compressed sections.** In
   `lib/src/cache/{database,storage}.rs` use bundled `rusqlite` 0.31, `postcard` 1.1 with `alloc`, and
   `zstd` 0.13 at compression level 3. Use SQLite application ID `0x48554731` and layout version 1,
   section wire version 1, and a 250 ms busy timeout. Verify identity/layout before attempting WAL changes
   on an existing file. Initialize a missing or zero-byte store transactionally, then recheck identity
   inside the write transaction to handle concurrent first open. Reject an existing foreign SQLite
   database, an unknown version, a corrupt store, or an unreadable store. Use the same bounded fallback
   for locking and unavailable WAL. Encode a dedicated positional DTO for each section with a BLAKE3
   checksum over compressed bytes, a checked uncompressed length, full-consumption decode, and semantic
   validation. Public serde types retain their wire attributes. Encode extension values through a
   storage-specific tagged tree for null, bool, signed/unsigned/float numbers, strings, arrays and maps.
   Evidence is `Cargo.lock`'s rusqlite and postcard versions, `biscuit-icon/lib/Cargo.toml`,
   `shared/schema_v2/mod.rs::SymbolRecord`, and the spec's
   [typed decoding and read measurements](spec.md#encoding-sections-and-store-overhead).
10. **Use content-addressed analyses and path-free record links.** Build a BLAKE3 key from raw source
    bytes and `FingerprintInputs::records_fingerprint` plus explicit extraction facts. Include grammar
    identity, test-file classification, ECMAScript module extension classification, and forced-language
    provenance. Keep diagnostic options and fingerprints scoped to diagnostics so other sections stay
    reusable. Keep the public `SourceFile::hash` xxHash and current stable IDs. Represent links by in-file
    kind, qualified name, and ordinal rather than flat old IDs. Rebind every path, ID and linked ID to the
    caller's current canonical or historical lexical identity before `SymbolQueryResult::finish` and
    display projection. Preserve source-written import strings. Keep content sections free of scan-root
    metadata and resolved package bindings. Evidence is `file/source_file.rs`,
    `file/extract/{flags,visibility/ecma}.rs`,
    `shared/schema_v2/mod.rs::{stable_symbol_key,symbol_id_from_stable_key}`, and
    `cache/{symbol_cache,stored_evidence,stored_reexports}.rs`.
11. **Publish complete coverage and projections together.** Sections are items/members, locals,
    imports/exports/re-exports, occurrences/coverage, docs/metrics, comparison, and diagnostics. Use row
    absence for missing data and an explicit completed mask with coverage for computed-empty data. Read
    the closed set of sections required by `SymbolQuery::required_capabilities`, preserving
    `analysis/coverage.rs::{project,record_passes_suffice,add_record_passes}`. Keep all-kind and subset
    coverage distinct. Mark a name projection complete only against the occurrence section and a
    declaration/import/export/member projection complete only against its source section. Store a
    projection completion marker, revision and expected cardinality/digest per section. Mutations to
    projection rows invalidate their marker through SQL triggers; the writer inserts the marker after
    replacing all rows in the same transaction. Validate the marker and section generation before relying
    on an exclusion and validate returned candidate keys against decoded evidence. The warm path can check
    markers without enumerating every stored name. Use explicit path-free symbol locators and capture
    `impl` member type/trait facts when building the items section. Persist declaration, import, export,
    impl member and distinct normalized-use-name tables keyed by analysis key with per-key and lookup
    indexes. Correct local export leakage at `TreeFile::exports_from` and audit
    `analysis/mod.rs::export_record` and the direct `exported_symbols` path for the same scope invariant.
    Evidence is `analysis/mod.rs`, `analysis/coverage.rs`, `file/tree_file.rs::exports_from`, and
    `analysis/name_identity.rs::key`.
12. **Use one reader and one writer per opened store per process.** A cloned handle shares them. Coalesce
    queued reads, up to 64 analysis keys per short read transaction, return owned row bytes, then decode
    and validate on analysis workers. Workers encode/compress; a single writer commits queued bundles, up
    to 64 per `BEGIN IMMEDIATE`, acknowledges the result, and drains on orderly shutdown. Publish section
    rows and their projections in the same transaction. Re-read the latest section generation/coverage
    inside the write transaction. Retain a valid covering row; for incomparable coverage, return the union
    to the analysis worker for recomputation using its retained source and retry against the latest
    generation. Treat a stale or invalid projection as a miss and rebuild it atomically. Bound optimistic
    retries to three attempts per write, preserve the wider stored result on contention, and return the
    already correct in-memory result with a verbose write-fallback reason. Evidence is
    `cli/src/scan.rs::{Analyzer,in_file_order}`, `SymbolCache::query_retaining`, and the spec's
    [reads, writes and concurrency rules](spec.md#rules).
13. **Make maintenance explicit and inventory-backed.** Use foreign keys from `file` and
    projection/section rows to `analysis` and from `file` to `package`; persist path keys losslessly using
    native bytes on Unix and UTF-16 units on Windows, with a tagged encoding. Reconcile only a fully
    enumerated and captured current scope using a transaction and a scope generation captured before its
    walk. Skip deletion on a generation mismatch and keep queries on the run's verified inventory. A
    failed or incomplete inventory cannot remove previous mappings. Batch touches for reused current and
    base analyses and package use. After a complete current inventory, claim collection once per 24-hour
    UTC interval from its last successful transaction. Delete observed-missing roots and roots idle at
    least 30 days; preserve roots whose existence check fails. Recheck root timestamps/generation before
    deletion and remove only unreferenced analyses idle at least 30 days in the same transaction.
    `cache path` does no open/create, `cache clear` uses a recognized-store transaction and treats an
    absent path as success, and `cache dump` probes an exact key read-only with no writes, touches, parse
    or scan. Evidence is the spec's [collection and maintenance rules](spec.md#rules) and the portable
    path contract in `file/naming.rs`.
14. **Use captured raw bytes for source identity and references, and an EOL-adjusted comparison view.**
    Add
    `SourceFile::from_historical_bytes(path: PathBuf, bytes: Vec<u8>, language: Option<ProgrammingLanguage>) -> Result<Self, TreeHuggerError>`
    in `file/source_file.rs`. The supplied path is absolute and lexical. Share language/UTF-8/hash
    construction with `from_identity`; track current/base role outside stored records. Keep raw spans and
    calculate line-ending-normalized fingerprints from a separate comparison parse only where the Git EOL
    conversion changed bytes. Map normalized byte offsets back to raw offsets, store the conversion
    mode/version in comparison section identity, and leave current evidence and reported spans in the
    original source coordinates. Historical source is already in Git form. Analyze captured current
    sources through the same bytes and cache key for selector output and references. Evidence is
    `SourceFile::{from_identity,parse,query_retaining}` and the byte/span contract in
    `shared/schema_v2/{facets,types}.rs`.
15. **Extract comparison facts from the same declaration nodes that produce records.** In
    `lib/src/file/tree_file/definitions.rs` and
    `file/extract/{declaration,header,doc_comments,rust_impl}.rs`, retain name span, full declaration span
    and attached-doc ranges. For fields and enum variants extend the existing declaration span and
    preserve the name span for binding, highlighting and cached identity validation. Use the full written
    trait subtree with layout-insensitive significant tokens from the enclosing impl, including
    qualification and generic arguments; use the written self type and remaining impl header in the member
    header fingerprint to distinguish same-trait impl twins. A type's declared relations belong to its own
    header. Build fingerprints by framing node-kind/grammar shape and significant leaves with unambiguous
    boundaries and BLAKE3. Skip ordinary comments and exclude attached documentation nodes from the two
    syntax hashes. Fingerprint docs by extracted content. Retain literal payloads and structural layout
    changes. Split the header/body using the same language-specific declaration boundaries as extraction.
    Include the field type, enum payload and enum discriminant in the member header, and put field
    initializer expressions in its body. Fingerprint the declaration-owned syntax only. Drop member
    subtrees and member docs without leaving child-list punctuation or empty wrapper differences; preserve
    the container's own delimiter/header semantics. A comparison parse containing any error or missing
    node fails that side. Ordinary recovery remains in the existing query path. Evidence is
    `definitions.rs` member/variant reconciliation, `rust_impl::{impl_of_member,impl_header}`, the docs
    attachment code, and the spec's [matching and attribution](spec.md#matching).
16. **Use deterministic matching and scoped attribution.** Group on language, kind, unprefixed qualified
    name and written impl trait. Pair equal signature+body first with exact docs+owned text ties, then
    equal docs, then equal owned text, then source order. Pair remaining equal headers, then remaining
    entries in source order. Preserve all classes in the spec's order. Establish context for rename hints
    by matched parent and written impl context, and require one unmatched old and one unmatched new with
    the same body containing a significant token beyond structural delimiters. Compare primary
    items/members for blast radius and separately include local records for declaration mode when its
    normal query selects them. A local comparison never subtracts those nodes from the primary containing
    item/member. Generate file-level ranges by diffing uncovered syntax atoms and mapping hunks to source
    spans. Use `gix-imara-diff` 0.3 Histogram hunks, already pinned transitively, over significant syntax
    atoms by default and raw uncovered fragments for formatting mode. A present empty file whose absent
    side has no uncovered source produces no ordinary file-level entry. Pair a unique exact-byte,
    same-language delete/add within eligible scope before seed predicates, verify equality after hash
    lookup, and emit one move-only file-level entry. Compare both paths for file filters. Expand capture
    beyond the selected paths only to find competing opposite-side moves within the eligible changed set;
    no parse is required to reject unmatched move candidates. Edited/ambiguous moves remain removals and
    additions. Exact moves have no removed symbol or file-level dependents. The moved-file dangling
    fixture therefore uses an edited move, which produces removals. Evidence is the spec's
    [rename note and source attribution](spec.md#matching), plus the existing `status.rs` use of Histogram
    for path diffs.
17. **Keep declaration selection and output in the current reporting pipeline.** Query normal command
    kinds/scopes and capabilities through `Declarations::query`, compare unfiltered files once, and
    intersect current IDs with `Selection` before all output paths. In `classes::summarize`, preserve the
    existing class and member predicate semantics, then retain selected changed records and the context
    required for surviving members. In outlines retain parents solely for context. Count actual selected
    changes in listings, stats, count, and descendant totals, and omit contextual rows in flat exports
    that do not need them. Keep `symbols` objects as records. Add sparse per-file `changes_by_id` to
    `report.rs::FileEntry` for JSON and optional `change` to `JsonLine` for JSONL. Each value gives change
    kind, ordered classes and both explicit sides. Use the emitted ID as the map key. Keep existing
    declaration report version 1 because the metadata is additive and emitted only in the new symbol mode.
    Evidence is `cli/src/{declarations,classes,grouping,stats,report}.rs`, and the spec's requirement that
    records remain independent of comparison.

**Reports and reference evidence**

18. **Expose typed library requests and keep CLI parsing/rendering at the boundary.** Use
    `lib/src/change/mod.rs` for
    `compare_changes(ChangeRequest<'_>) -> Result<ChangeReport, ChangeRequestError>`,
    `lib/src/blast_radius/mod.rs` for
    `blast_radius(BlastRadiusRequest<'_>) -> Result<BlastRadiusReport, ChangeRequestError>`, and
    `lib/src/package/references/mod.rs` for
    `package_references(PackageReferenceRequest<'_>) -> Result<PackageReferenceReport, TreeHuggerError>`.
    Re-export requests/results from the relevant modules and `lib.rs`. Use a borrowed
    `CachePolicy::Use(&SymbolCache)` or `CachePolicy::Disabled`; pass start path, `ChangedBase`, scanner
    options and a `SymbolQuery` for existing record predicates. Keep a separate boolean for the presence
    of declaration selectors so a selector with an empty result still excludes file-level entries. Use
    `DependentSearch::Skip` or `Search { depth: NonZeroUsize, include_name_only: bool }` and typed
    change/class sets. Default blast-radius seeds are items/members; explicit local scope flags are
    accepted as normal selectors and an exclusively local seed filter produces no blast-radius entries.
    Evidence is `file/query.rs::SymbolQuery`, `cli/src/selection.rs::{SelectionArgs,Selection}`, and the
    spec's [library and CLI contract](spec.md#hug-blast-radius).
19. **Use independent, stable report versions and one sort order.** Blast radius starts at report version
    1 and `refs` moves to its own report version 2 in Phase 5. Keep `SchemaVersion::CURRENT` for reusable
    records, treating widened member spans as an extractor correction. Use snake_case change kinds and
    tiers, explicit base/current side objects, and `coverage.dependents_searched` and per-symbol
    `name_only_counts`. Set `dependents_searched` only after searching an eligible symbol. Empty,
    file-level-only and formatting-only selections skip package capture. Omit per-symbol candidate
    counts for symbols that were never searched. Always emit file errors last in JSON; JSONL repeats metadata with each change and
    prints errors to stderr only. Count skips all reference work and still exits 1 on file errors.
    Arguments fail before discovery with code 2, fatal Git/object errors before stdout with code 1, and
    partial source errors retain valid entries with code 1. Use checkout-relative portable paths for blast
    radius, scope separately, and the existing scan-root projection for declaration and refs reports.
    Order changes by current path/position or base for removals with kind and stable ID ties. Order
    dependents by distance, tier strength, path, owner span and ID, and order evidence by file, span, kind
    and written reference. Evidence is `cli/src/report.rs::{JsonReport,portable_relative}`,
    `cli/src/refs.rs::{Envelope,RefsReport}`, and the spec's [output table](spec.md#hug-blast-radius).
20. **Build candidates from a verified inventory and a conservative lookup result.** Use a run-local
    path-to-key map of captured package sources. Dependents include eligible tests and use all supported
    languages by normal detection across the scope, with standard scanner exclusions. Positional filters,
    explicit files, `--exclude-files`, forced language, and declaration predicates only constrain the
    seeds. Query normalized distinct-use projections joined to exactly those captured keys; warm queries
    decode occurrence detail for matching files only. Cold requests fill missing projections from the
    captured sources. In-memory fallback supplies the same lookup. The resolver returns `Unique`,
    `Missing`, or `Limited` with candidate/evidence data. Treat lexical bindings to other declarations,
    recordless locals, imports proven elsewhere, incompatible kinds and explicit incompatible qualifiers
    as exclusions. Keep uncertain uses with a reason. An alias is looked up by its written import
    binding/module route, so its spelling need not equal the seed. Deduplicate relation and occurrence
    evidence at the same target and source site. Attribute to the innermost item/member and retain
    genuinely ownerless region spans. Classify file-local proven edges as established, package-proven
    edges in a different file as resolved, and ambiguous or otherwise unproven edges as name-only. Count
    distinct direct sites and distinct files; list detail at five files or fewer, and list all on explicit
    inclusion. Include the method dispatch limit even when there are zero proven edges. Evidence is
    `analysis/{occurrences,name_identity}.rs`, `shared/schema_v2/{facets,occurrences,reexports}.rs`, and
    the [dependent contract](spec.md#dependents).
21. **Reconstruct the base solely for eligible removed seeds and traverse only proven edges.** Run the
    same resolver against pinned base files and config. Current missing is a positive lookup outcome after
    all supported routes are checked, distinct from limited or unreadable. Re-evaluate surviving written
    references at their base module position, including edited use sites; a module absent from the base
    cannot support dangling evidence. Require a unique base target equal to the removed symbol and no
    current target. A current replacement or uncertainty rules it out. Base and current provenance is
    explicit; a removed edge lands at the surviving current owner or region. Breadth-first rank by
    shortest path, then by maximum bottleneck strength along shortest paths. Deduplicate owners by file+ID
    or file+owner span, retain distinct incoming sites, and never expand ownerless regions or name-only
    edges. Include a direct recursive root edge once without expanding the root again. Depth one remains
    the default, and Phase 4 uses depth one before the flag lands. Evidence is the spec's
    [dangling and depth rules](spec.md#dependents) and `cli/src/refs.rs::build_report`'s current
    separation of occurrence sites and coverage.
22. **Keep the existing file-local contract and extend `hug refs` via the package result.** `run_refs` and
    `refs::select` preserve name/ID selection, ambiguity, current file filtering and call-only directions.
    Pass the selected file's retained capture to the library rather than reading it again. Keep the
    existing name-only suggestion behavior and add package coverage, proven incoming `resolved` rows and
    explicit cross-file `resolved_target` on outgoing call rows, including destination file/ID/span and
    route evidence. `files` lists the selected file and participating evidence/target files in stable
    order with each file's coverage; empty reports include the discovery scope and support notice.
    Preserve `Occurrence`'s file-local target and imported-binding meaning and keep existing recursion,
    lint, and relationship-summary rules on the file-local path. Collect package-only member evidence
    separately from those consumers and share it with both reports. Evidence is
    `cli/src/refs.rs::{select,build_report,write_json,write_terminal,BOUNDARY}`,
    `analysis/mod.rs::bind_references`, and `analysis/scope/{rust,ecma}.rs`.

**Resolver and validation policy**

23. **Prove a binding in its own namespace before emitting it.** Build a language-dispatched module graph
    from captured sources and validated config; store source-written structured import, module, type and
    re-export facts with the owning source's analysis. Compute package bindings in memory. Each lookup
    respects direct declaration/import precedence, scope and visibility, namespace, and an uncertainty
    flag for conditional or unsupported competing routes. For explicit and wildcard forwarding use a
    deterministic worklist of unique declaration candidates; deduplicate cycles by module, namespace, name
    and origin, keep ambiguous candidates, and apply shadowing before promotion. Ambiguous module
    routes, conditional declarations and trait/overload ambiguity cannot become proven through a later
    re-export.
    Preserve the existing `ReexportReport` syntax/declared/exposed and conditional/caveat states; carry
    only definite identity-preserving routes. Evidence is `analysis/reexports/{mod,rust,python,ecma}.rs`,
    `Occurrence::import_span`, and the spec's
    [resolution limits and glob measurements](spec.md#import-resolution).
24. **Use closed, conservative first-pass resolution rules.** For Rust, derive distinct crate/target
    module namespaces from the package manifest and Cargo's conventional lib, bin, test, example and bench
    roots. Respect explicit target paths and Cargo auto-discovery flags. Honor file modules, inline
    modules and literal `#[path]`; preserve multiple competing file routes and unsupported conditional
    targets as limitations. A binary/integration target may see the package's own library through its
    crate name; other crates remain outside scope. Follow named, alias and glob imports and re-exports,
    and qualified module and associated-item paths. Resolve Rust macro token-tree paths as written without
    expansion. For ECMAScript, probe exact compatible files, then extensionless source suffixes, then directory index
    files. Use `.js`, `.jsx`, `.mjs`, and `.cjs` for JavaScript importers. Add `.ts`, `.tsx`, `.mts`,
    `.cts`, and `.d.ts` for TypeScript importers. In the TS case, a missing explicit `.js`, `.jsx`, `.mjs`
    or `.cjs` admits compatible TS substitutions (`.ts`/`.tsx`/`.d.ts`, `.tsx`, `.mts`, and `.cts`
    respectively). Exact files take precedence. Multiple eligible files in the same probe tier are
    limited. Only follow local files captured in that language-aware inventory. Resolve
    `baseUrl` and `paths` in the package, including exact mappings before single-star mappings with
    longest literal prefix and declaration-order target fallback. Resolve the package's own name and
    `exports` using exact subpaths before single-star patterns and only the supported `types`, `import`,
    `require`, and `default` conditions in their declared order. Select only conditions proved by the use.
    Use ordered property storage for exports conditions. Respect explicit blocked subpaths, including
    null. Prove literal `require` only for unshadowed bindings and definite CommonJS or ECMAScript
    forwarding. For Python, resolve explicit relative imports and absolute names in the captured regular
    package or flat/`src` roots, using `__init__.py` and `pyproject.toml` presence without interpreting
    build-backend configuration. Add import binding, aliasing and local shadowing to the Python scope
    model. Follow wildcard imports only through a literal `__all__` and an unambiguous forwarded
    declaration. Unsupported custom layouts, dynamic lookup and conflicting roots are limitations.
    Evidence is the [first-pass support table](spec.md#import-resolution), `package/tree_package.rs`,
    `file/tree_file.rs::extract_*_import_metadata`, and shipped language-specific re-export extractors.
25. **Resolve members from written type evidence.** Capture member token/receiver, path, usage kind and
    declared types in the package evidence query, including Rust field reads, writes, shorthands, literal
    initializers and patterns. Keep read/write roles in package evidence, and deduplicate the field site
    separately from a shorthand's local value use. Resolve `self`/`this`, explicit parameter and local
    types, written literal types, constructors whose resolved signature guarantees the same return type,
    and chains of declared fields. Recognize language-native reference access and only standard pointer
    identities the resolver can prove. For Python prove written parameter or local annotations and unique
    members in supported classes. For JS/TS prove explicit TS types, `this` in a declared class and
    uniquely scoped class construction. Calls through unknown values, conditional or multiple trait impls,
    overloads, aliases without a unique exposed type and dynamic receiver forms degrade with precise
    coverage reasons. Evidence is `analysis/occurrences.rs::{qualified_parent,member_name}`,
    `file/extract/rust_impl.rs`, and the spec's [member forms](spec.md#member-access).
26. **Validate input at the loader boundary.** The
    [Input Robustness Matrix below](#input-robustness-matrix) fixes loader, field, error and default
    behavior. Keep a shared bytes-to-facts path for current and base configuration. Existing public
    `find_package_root` callers outside changed/package-report modes keep their compatibility projection.
    Use a fallible package classifier for scope-sensitive workflows, and distinguish malformed scope input
    from a valid workspace-only manifest and from a missing file. Evidence is
    `tree_package.rs::{has_package_manifest,is_cargo_package,is_node_package}`, which currently converts
    parse failure to a negative result, versus the spec's requirements to respect scope and report
    coverage limits.
27. **Use the measured design directly.** Schedule no spike or new benchmark series. The spec's real
    history, typed decoding, SQLite, name-index, and language measurements choose content sections, WAL,
    fingerprint-based pairing, the five-file threshold, and Rust globs. They make no timing promise. Use
    work counters and correctness fixtures to check skipped work and real platform suites to prove locking
    and paths. The input spec explicitly calls its measurements design findings and gives normal OS checks
    as acceptance.
28. **Build and verify each phase with existing repo entry points.** Use `just test` and `just lint` from
    the changed areas. Use `just test-l2` from `tree-hugger/` for changed styled views and preserve tmux,
    WezTerm and Kitty checks with the existing focus-safe harness. Put hermetic library fixtures in the
    consolidated `tree-hugger/lib/tests/l1/main.rs` test binary and CLI wiring in the existing
    changed/symbol suites. Set `TREE_HUGGER_DB` to a test-owned path for every cache-enabled CLI fixture.
    Use `Scratch`, runtime fixture/bin paths and the existing tier macros. Run only in-scope package
    validation and preserve the repo's platform evidence rules. Evidence is both area justfiles,
    `tree-hugger/cli/tests/{changed,symbols}/main.rs`, `level2_declarations.rs`, and the OS and
    rust-testing skills.

29. **Ship the second-pass support below.** These are source-level, package-bounded proofs. Each row fixes
    the positive contract for its adapter. Require a unique explicit binding with compatible visibility
    and no intervening shadowing, reassignment, or uncertain alternative. Reuse existing re-export
    evidence and keep its conditional and source-unresolved limits. For members, use written receiver
    types only and support the closed dispatch forms named in the row. A form outside the positive column
    produces name-only or uncovered evidence with a concrete reason. Evidence is the occurrence/capture
    inventory in `tree-hugger/docs/references/language-support.md`, forwarding forms in
    `docs/reexports.md`, and the corresponding language modules under `lib/src/analysis/reexports/` and
    `lib/queries/`.

| Language | Forms that can prove a cross-file target | Forms that stay limited |
| --- | --- | --- |
| Go | Same-directory, same-package top-level declarations. Explicit same-module named imports and aliases, using `go.mod`'s module path and each file's written package clause. Exported `type X = pkg.Y` preserves identity. Selector access to a unique field or non-interface method from an explicit concrete struct type, including a written literal. | Dot or blank imports, external modules, build-tag and OS/architecture-specific alternatives, embedding/promotion, interface dispatch, or unknown receiver types. Value copies remain distinct declarations. |
| Java | Written package, qualified types, same-package and explicit single-type imports, and single static member imports. Unique accessible static members and declared field types; explicitly typed receivers only for final classes or final member declarations with an unambiguous lookup. | Wildcard/static wildcard imports, modules and `requires transitive`, overload resolution, inherited or open virtual lookup, annotation-generated names. |
| C# | Written namespaces, including file-scoped namespaces, fully qualified types, explicit `using Namespace;`, namespace/type alias and `using static` for unique accessible names in the captured scope. Explicitly typed fields and uniquely declared static, nonvirtual or sealed members. | Global/project implicit usings, unresolved assembly boundaries, extension/generic/overload resolution, partial-type merging, virtual dispatch and source-unresolved `TypeForwardedTo`. |
| C | Unconditional quoted includes whose relative path stays inside the inventory, including recursive includes; explicit visible header declarations with a unique compatible binding. Fields through a written tagged struct type or pointer dereference, using the declared field. | Angle or computed headers, include paths from build flags, conditional branches other than conventional include guards, macro-generated or token-pasted names, and linking a prototype to a separate definition. |
| C++ | The C include proof in a C++ translation unit, qualified namespace and type paths, and namespace-scope named `using` or bounded `using namespace` fallback. Explicitly typed fields and unique static or nonvirtual members of a written class. | External or module imports, templates needing instantiation, overloads and ADL, dependent bases, inherited/virtual lookup, conditional or macro-dependent routes. |
| Swift | Top-level declarations within a conventional `Sources/<module>` or `Tests/<module>` group. Unique local module and selective imports. Definite literal `@_exported import` with its unstable-feature coverage notice. Member access on a written nominal type for fields and unique static/final declarations. | Custom target layout, conditional compilation, external modules, protocol/generic dispatch, extensions needing compiler lookup, and unresolved overloads. |
| Scala | Written package paths, explicit named and renamed imports, unique qualified object/static paths, and definite Scala 3 named, renamed and wildcard exports honoring exclusions. Written receiver type with unique declared field or final/object member. | Given/implicit search, extension dispatch, erased overloads, macro-generated names, conditional or ambiguous wildcard routes and uncovered export syntax. |
| PHP | Written namespace, explicit `use` aliases for classes, functions and constants, fully qualified names, and unconditional in-scope literal includes or captured declarations with explicit namespace identity. Written class references to unique fields or static/final members. | Composer runtime autoload assumptions, variable includes, dynamic member access, trait conflict resolution, magic methods, and `class_alias`. |
| Perl | Explicit qualified subroutine names in captured packages. Statically mapped `lib/Foo/Bar.pm` or scope-relative `Foo/Bar.pm`, with explicit literal `use Foo::Bar qw(...)` and literal Exporter name/tag lists. Follow exported named forwarding when the originating subroutine is unique. | Custom `import`, conflicting module paths, runtime `@INC`, computed export lists, typeglob rebinding, method inheritance/dynamic dispatch. |
| Lua | Unshadowed literal `require("a.b")` with one scope-relative `a/b.lua` or `a/b/init.lua` under static default-style lookup. Local alias and `alias.member` through an unchanged literal returned table or the existing definite module/field forwarding report. | Modified `package.path`/loader state, dynamic require, shadowed require, metatables, mutation and arbitrary value receiver chains. |
| Bash | An unconditional earlier `source` or `.` of an in-scope literal absolute path or the exact script-relative `"${BASH_SOURCE[0]%/*}/literal"` form where an absolute source path establishes that the anchor has a directory component. A unique imported top-level function used as a literal bare command, with no shadowing by a local function or intervening source. | Cwd- or PATH-dependent source paths, script anchors without a proven directory, dynamically selected commands, aliases, `eval`, conditional sourcing, and environment/exported functions. |
| Zsh | An unconditional earlier `source` or `.` of an in-scope literal absolute path or a script-anchored `${${(%):-%N}:A:h}` with a literal suffix. A unique imported top-level function used as a literal bare command, with no shadowing by a local function or intervening source. | Cwd- or PATH-dependent source paths, `autoload`/`fpath`, aliases, `eval`, dynamically selected commands and conditional sourcing. |

### Input Robustness Matrix

The default for an invalid shape is a located error and zero facts, actions or published data from that
loader invocation. A malformed boundary manifest document, invalid root shape, or invalid boundary field
gives a located request failure before scope widening. Resolver config errors become located coverage
limitations that disable all proof derived from the affected language configuration on that side.
Independent valid source changes and unaffected resolver outputs remain reportable. A known-layout
database row rejected by its loader produces a cache miss, and public queries may publish only the
independently recomputed result. Test these outcomes through the public report or cache result.

| Loader and load-bearing inputs | Valid shapes and exceptions to the default |
| --- | --- |
| Cargo TOML via `biscuit_file::Toml::from_str`. Root `package`, `workspace`, `lib`, target arrays `bin`, `test`, `example`, `bench`, target `name`/`path`, `package.name` and `autolib`/`autobins`/`autotests`/`autoexamples`/`autobenches` | Missing `package` with a workspace is workspace-only. A present empty `[package]` still bounds existing scratch fixtures; it supplies no library crate name. Missing target arrays mean convention-based discovery, empty arrays add no explicit targets, missing target paths use Cargo's conventional path for their declared name, omitted auto flags are true and explicit false disables that target category's automatic enumeration. A path must be nonempty and stay in the captured scope. Ignore unrelated valid TOML fields. |
| Node package boundary and `exports` via one strict JSON loader. Root object, `workspaces`, `name`, `exports` and its subpath/condition values | Absent `workspaces` means package. A string-array value or an object with a `packages` string array means workspace-only, including an explicit empty collection. Missing `name` disables self-name lookup. Absent `exports` permits ordinary in-package package-name probing; null blocks exports and an empty map explicitly exports nothing. Support nonempty package-relative target strings, subpath maps and supported condition maps; valid ordered alternatives beyond those forms are a located unsupported-config limitation. Do not infer a route from other or out-of-scope package fields. |
| TypeScript JSONC using `jsonc-parser` 0.33's ranged AST. Root object, `compilerOptions`, `baseUrl`, `paths`, ordered path target arrays, `extends` and `references` | Allow comments and trailing commas only among parser extensions. Absent compiler options and an empty option object supply no overrides. Absent baseUrl uses the config directory for paths and gives no bare baseUrl match; a nonempty relative baseUrl must stay within scope. Absent paths and an empty paths map supply no aliases; an empty target array is invalid. A nonempty string or nonempty array of nonempty strings in `extends`, or a nonempty project `references` array of objects with a nonempty `path`, produces a located unsupported-config limitation after shape validation. An empty references array adds no referenced projects. |
| Go `go.mod` module directive. Expose a fallible byte/text variant of Sniff's `filesystem/repo/go.rs::go_module_name_from_content` for the resolver | Missing manifest means directory scope with same-directory package lookup. A present manifest requires one nonempty module directive, accepts a valid unquoted or quoted Go module path, and permits Go's inline comments. A duplicate, malformed directive or trailing noncomment on that directive is invalid. Other valid Go directives do not alter this package resolver; replacements and workspace configuration give a limitation for affected routes. |
| Sniff's existing Git config, index and attributes loaders used by changed modes | Missing config/attributes use Git defaults, and an absent or valid empty index is accepted. Keep Git's legal repeated config/attribute assignment and precedence semantics. Verify boolean `core.autocrlf` and `input`, the Git EOL modes, `text=auto` and `-text`, and a malformed EOL setting through the request result. Preserve the corrupt-index suite's absent/empty/malformed distinctions. |
| SQLite header and postcard+zstd section decoder. Identity/layout, section revision, key, size, checksum, capability/kind coverage, link/span data and projection metadata | Missing DB is a normal cold analysis and an absent maintenance clear succeeds. Missing sections/projections yield misses, and valid computed-empty sections satisfy only their claimed coverage. Empty recognized DB after clear is valid. Unknown layouts and corrupt databases are refused as a whole. Wrong types, orphan links, conflicting or duplicated entries, invalid spans, truncation, trailing bytes, oversized frames and inconsistencies fail the affected section and projection together. |

Exercise each collection and scalar validator with a control and applicable absent, null, wrong whole
type, wrong one element, wrong every element, and empty cases once. TOML has no null literal. Check each
additional field using a shared validator with one positive and one invalid wiring mutation. Start each fixture from
a representative tool manifest and change one input per case. Check
duplicate decoded keys before building a JSON map. The strict JSON loader rejects comments and trailing
commas; the JSONC AST enables both, rejects other extensions, and catches duplicates and trailing content.
Reuse the located duplicate and source-position pattern from
`sniff/lib/src/filesystem/indentation/inputs.rs` and `biscuit_file::data_locations`. Validate TOML
duplicate keys and invalid/trailing text through the TOML loader. Keep storage decoder mutations
in-process and assert fallback result equality or the explicit dump error. Use one positive and one or two
negative CLI wiring tests per loader, including diagnostic location and evidence that the refused input
performed no resolver work. Audit the load-bearing reads for `#[serde(default)]`, presence-collapsing
`Option<T>`, `filter_map(...as_str())`, `unwrap_or_default()`, and dropped errors via `.ok()`. Review
fixes cover the affected validator row and loader column before closing the finding.

### Wave 1 — Git and storage foundations

- [x] Pin Git bases
  - Implement Rules 1–5 in Sniff, including the shared status observation, checked native paths and path
    reader. The EOL reader itself lands with the Phase 3 comparison input task.
  - Use `changed_paths_tests.rs`, `index_reads_tests.rs`, and the committed-tree tests to prove each base
    mode, explicit tag/commit and uppercase HEAD, local and remote upstream mapping, divergence, missing
    refs, detached/unborn, criss-cross, shallow history, conflicts, corrupt/absent index, linked worktree,
    and native path/read behavior. Assert one status walk and zero historical source reads through the
    existing walk probe and Git work counters. Use a scratch filter sentinel to cover status alone.
  - Update `sniff/docs/sniff-library-architecture.md`, `sniff/lib/README.md`, and
    `.claude/skills/sniff/{SKILL,architecture}.md`. Run `just test` and `just lint` from `sniff/`.
  - Phase 2's **Build SQLite store** runs in this wave and owns the Tree Hugger cache files exclusively.

### CLI and validation

- [x] Add file selector
  - After **Pin Git bases**, add `--changed-files[=BASE]` in
    `cli/src/main.rs::{ChangedArgs,Command::changed}` and route both spellings to
    `cli/src/changed.rs::resolve`. Preserve `require_equals`, empty-token rejection, prelude conflicts,
    complete indexes and the existing scan/ownership rules. The two flags conflict. The original flag
    still selects files until Phase 3.
  - Move existing changed-file CLI assertions to the new spelling in `cli/tests/changed/` and
    `cli/tests/symbols/grouping_reports.rs`. Keep explicit Phase 1 coverage for the old spelling and both
    flags' new bases. Verify stdout stays empty for Git failures.
  - Update `tree-hugger/docs/{cli,symbol-reports/changed-files}.md` and
    `.claude/skills/tree-hugger/cli-architecture.md` for the available flags and base forms. Run
    `just test` and `just lint` from `tree-hugger/`.

## Phase 2 — Sectioned SQLite store

### Storage foundation

- [x] Build SQLite store
  - Run this task in Wave 1. Implement Rules 8–13 in `tree-hugger/lib/src/cache/`. Own the SQLite schema,
    path-free DTOs, key/section codec, reader and writer, maintenance API, projection validation, and
    coverage integration. Add the storage components alongside the existing backing during the wave. Keep
    the live cache route and its constructor through Phase 1 validation; switch the route and delete the
    JSON backing in **Switch cache callers**.
  - Add `cache::database::{configured_db_path,clear,dump}`. Return a typed dump of the sections present
    and their coverage with source path and analysis key. Report a miss when no valid section belongs to
    the exact captured source. A stored damaged section is an explicit dump read failure. Clear uses the
    same open/version validation as normal queries and does not unlink.
  - Expose store-internal batched name lookup against verified keys and transactional
    current-inventory/touch APIs for Phase 4. Complete all section kinds used by current commands. The
    comparison row type is reserved for Phase 3; package binding facts begin in Phase 5.
  - Port
    `lib/tests/l1/{cache_tests,symbols_cache,symbols_cache_imports,symbols_cache_lexical,symbols_reexports,symbols_reexports_go_lua,file_identity,reexports_equivalence}.rs`
    and the other `PersistentCache` consumers found by the phase's repository search. Use test-owned
    database paths and controlled clock inputs. Verify full ID/link rebinding for current-to-current reuse
    and exercise absent, invalid, narrow, wide and computed-empty sections and projection repair.
  - Keep the manifest and lockfile changes with this task. Phase 1's Sniff work uses existing gix features
    and dependencies.

### Store integration and validation

- [x] Switch cache callers
  - After the storage foundation and Phase 1 CLI work, replace the old backing cache at
    `main.rs::symbol_cache` and `scan.rs::Analyzer`. Add `Command::Cache` as an early route with `path`,
    `clear`, and `dump <file>`. Take a single native `PathBuf` and use `SourceFile::read_with_language`
    for dump, accept `--language` on dump, print JSON for dump, and return exit 1 with a located stderr
    error on misses or maintenance failures. Use no source discovery for path or clear.
  - Port
    `cli/tests/symbols/{cache_robustness,cache_lookup,cache_upgrade,cache_package_boundaries,cache_lexical}.rs`
    and `cli/tests/changed/cache.rs` from old JSON mutation to SQLite section/metadata mutation. Update
    their command constructors, `cli/tests/support`, and terminal fixtures to isolate `TREE_HUGGER_DB`.
    Keep corruption, missing projection, wrong identity, stale revision, capability and byte-reuse cases,
    including clear/read interleaving. Keep old-cache files present and byte-identical through scans and
    maintenance.
  - Bump `EXTRACTOR_REVISION` for the export correction and add its upgrade fixture. Check that the entire
    complete index and direct export API exclude local declarations of exported callables. Verify ordinary
    declarations never open occurrence or comparison sections and that queries using imports, references,
    lint, re-exports and prelude preserve their behavior.
  - Prove two unrelated checkouts with identical inputs share analyses but retain their own absolute
    paths, export targets, relationship targets, occurrence owners and candidates. Use overlapping writer
    transactions/processes for superset, incomparable coverage, locked store fallback and safe invalid-row
    replacement. Check cleanup against current, missing, idle and inaccessible roots, recently read
    base-style analyses, and a concurrent reference addition. Use local scratch fixtures for these cases.
  - Rewrite `tree-hugger/docs/cache-design.md` and
    `docs/cache-design/{entry-format,lookup,robustness}.md`; update
    `docs/{cli,library,overview,dependencies}.md`, root `docs/dependencies.md`, area and library/CLI
    overview READMEs, and
    `.claude/skills/tree-hugger/{SKILL,cache,analysis-pipeline,testing,api-reference}.md`. Run Tree
    Hugger's `just test` and `just lint`.

## Phase 3 — Changed symbols and declaration selection

### Wave 2 — Comparison inputs and extraction

- [x] Capture comparison inputs
  - Implement Rules 4–7 and 14 across Sniff's committed-tree/EOL reader and Tree Hugger's
    `package/{checkout,tree_package}.rs`, `scanner.rs`, and `file/source_file.rs`. Add the historical
    scanner view with lazy ancestor metadata reads. Extract shared scanner matching/classification so
    current and historical eligibility use the same filters. Implement the fallible boundary classifier
    and the strict package JSON and Cargo TOML loader foundations from the matrix here. Add `jsonc-parser`
    0.33 and `sniff` with `default-features = false` to the library and keep the CLI dependency only for
    its direct Git use during the transition.
  - Use typed preflight errors for repository, base, and index failures and keep historical object
    failures fatal before report output. Route side/path source read and parse failures into the
    comparison result. Add work counters for base source reads, base inventory walks, and current
    comparison captures at their I/O boundaries. Distinguish a metadata-only inventory from blob reads.
  - Add fixtures for deleted paths, package/workspace and historical ignore changes, unreadable and
    unsupported sides, unrepresentable names, linked worktrees, nested repositories, submodule gitlinks,
    independent/owned aliases, and current scanner exclusion behavior. Include CRLF literals with
    `core.autocrlf`, `text/eol`, `-text`, and indexed CRLF protection. Assert raw report offsets and no
    filter command execution.
- [x] Extract comparison facts
  - Implement Rule 15 in the analyzer/extraction code and reserve shared file/capability edits for the
    integration task. The parser-stage fact builder returns plain path-free facts keyed by the declaration
    locators introduced in Phase 2. Use declaration ranges from the owning syntax nodes and the dedicated
    name spans used by lexical binding. Keep doc spans available even when the ordinary report does not
    request doc display.
  - Extend field and variant spans across the supported grammar wrappers and audit existing owner/target
    lookups, highlighting spans, node-to-record matching and exact assertions. Bump `EXTRACTOR_REVISION`
    for the bounds correction. Port span-sensitive goldens and add the new cache-revision upgrade row.
  - Test fingerprint invariants with attached doc attributes, conditional twins, same-trait impls on
    different self types, overloaded headers, member punctuation/reordering, closures, Rust raw literal
    content, TypeScript/JavaScript ASI and Python indentation. Exercise error recovery only through the
    comparison path.

### Comparison and declaration integration

- [x] Implement symbol comparison
  - After Wave 2, wire `Capability::Comparison` through `file/query.rs`, `analysis/{mod,coverage}.rs` and
    the store's comparison row. Add `lib/src/change/{mod,matching}.rs` for Rules 15–18. Produce both-sided
    records/spans and class sequences, file-level uncovered ranges, exact move records, and rename hints.
    Store comparison facts and raw attributed offsets as a separate reusable section. Changing Git EOL
    treatment selects its corresponding comparison row without invalidating other sections.
  - Preflight and capture source before opening the report writer. Keep historical scans bounded to the
    changed candidate paths and needed ancestor data. Retain `SourceFile` after comparison for any current
    record/reference request from the same run. Use all reportable item/member kinds as primary and
    preserve locals only under the additional declaration-selection comparison.
  - Add hermetic library cases for staged-but-restored disk bytes, add/remove/modify, same-file rename
    hints, exact/edited/ambiguous moves, method-only edits, nested declarations, additions and reordering
    of members, file-level import changes, multiple classes, formatting-only changes, and recovered parse
    failures producing a single-side error with no fabricated symbol changes.
- [x] Select changed declarations
  - Move CLI changed-file preflight and ownership calls to `ChangedCheckout` and update
    `main.rs::{run,Command::record_selector_flags,reject_json_full_misuse}`. Make `--changed` select
    current comparison IDs and reject full indexes/prelude. Keep file-only behavior and full-index
    compatibility under `--changed-files`.
  - Thread change metadata through
    `declarations.rs::{DeclarationScan,run,prepare,selected_records,write_json,write_json_lines,tally,write_tree}`,
    `classes.rs::summarize`, `grouping.rs`, and `report.rs`. All report modes consume the same selected
    IDs. Reuse retained comparison bytes when a presentation query widens coverage. Keep parent context
    out of metadata and totals unless the parent itself qualifies.
  - Cover default function/type scopes, explicit local selection, nested functions, unchanged classes and
    outline parents, stats, tree, JSON/JSONL, count, export order, empty reports, fatal Git stdout and
    partial errors. Assert `--changed-files --json-full` still serves complete indexes. Convert direct
    Sniff use remaining in production CLI to the library boundary and remove the CLI's Sniff dependency in this
    task. The current direct Git import is confined to
    `cli/src/changed.rs`; preserve fixture dev-dependencies required by tests.
  - Update `tree-hugger/docs/{cli,library,symbol-records}.md`, `symbol-records/fields.md`,
    `symbol-reports/{changed-files,json-reports}.md`, overview READMEs and the Tree Hugger repo skill.
    Update root and area dependency docs for the Sniff dependency move and Histogram diff crate. Run Tree
    Hugger and Sniff `just test` and `just lint`. Run the focused L2 declaration tests covering changed
    parent/context rendering with the existing background spawns.

## Phase 4 — Blast-radius command and direct evidence

### Wave 3 — Package inventory and report wiring

- [x] Index package evidence
  - Build `lib/src/package/references/{mod,inventory}.rs` and the shared package report types from Rules
    18–20. Capture one eligible current scope, reuse comparison captures, verify each content key once,
    and use the store's declarations, imports, exports and name projections to find candidate files.
    Project the same candidates in memory with caching disabled or unavailable.
  - Add direct same-file established, relation evidence and direct name-only results. Use whole scope
    eligibility regardless of seed filters and no package inventory for skipped dependents. Populate
    explicit coverage reasons for unavailable resolvers, inaccessible sources and unsupported use forms. A
    recovered parse in a dependent file limits that file instead of manufacturing evidence. Use strict
    file errors for compared source sides.
  - Prove selected seeds see test callers, nested packages/checkouts are excluded, receiver/kind/qualifier
    and local-shadow exclusions work, relations deduplicate with occurrences, ownerless regions retain
    ranges, and five/six-file listings preserve counts. Check edited/new/deleted/renamed caller freshness,
    cold/warm/disabled/fallback equality, and reuse/skip counters.
- [x] Render blast reports
  - Work in new `cli/src/blast_radius.rs` and its fixture module against the Rule 18–19 contract. Leave
    shared CLI dispatch edits to **Wire blast command**. Render base and scope notices, labeled
    added/removed/modified/file-level rows, first class headings, evidence groups, summaries and errors.
    Reuse `render.rs::Renderer`, `Prose`, `UnorderedList`, terminal capability detection and existing
    terminal escaping. Render plain output with the same ordering.
  - Implement JSON/JSONL/count from the typed report, using explicit sides and versioned metadata. Render
    the full Git hex ID in structured outputs and abbreviate it to seven characters in text. Group errors
    deterministically with side/path. Validate stable output without hardcoded OS absolute paths.
  - Add consolidated CLI fixture cases for empty modes, visible formatting entries without dependents,
    base-side file/kind filters, one mixed symbol/file-level count, errors ordered last, no stdout on
    Git/object failure, and partial stdout plus exit 1 for source errors. Compare report bytes with one
    and four workers through cold, warm and uncached runs.

### Command integration

- [x] Wire blast command
  - After Wave 3, implement `lib/src/blast_radius/mod.rs::blast_radius` by sequencing comparison, seed
    selection, and optional direct evidence. Add `Command::BlastRadius` with early argument validation in
    `cli/src/main.rs`. Reuse `DiscoveryArgs`, `SelectionArgs`, `TargetArgs`, `classify_filters`, and the
    same record predicates as `symbols`. Phase 4 supports all specified blast-radius flags except
    `--depth`, which lands in Phase 5. Accept repeatable `--change`, `--class` and `--include` with OR
    within each family and AND across families.
  - Validate `--class formatting` requires formatting inclusion, `--json-full` is an error, output modes
    conflict, and `--include name-only` conflicts with count and skipped dependents. Allow redundant
    `--count --no-dependents`. Show the root and actual package/directory scope, including empty results.
    Apply file filters to both file-level paths with OR semantics and declaration predicates to the
    reported symbol side.
  - Register the new test modules in the existing consolidated targets. Add a shared `check_blast_radius`
    scenario to `cli/tests/level2_declarations.rs` through its tmux, WezTerm and Kitty macro registrations
    and scope captures with `terminal_report.rs`. Assert tier headings, path/line links where supported,
    visible wrapping and no focus changes.
  - Create `tree-hugger/docs/blast-radius.md` with examples and a Mermaid flow from pinned input through
    comparison, optional package evidence, and output. Document the supported Phase 4 command in
    `docs/cli.md` with planned items marked according to the current phase. Update the overview READMEs
    and CLI repo skill. Run `just test`, `just lint` and `just test-l2` from `tree-hugger/`.

## Phase 5 — Rust, TypeScript, JavaScript and Python resolution

### Shared resolver foundation

- [x] Build resolver contract
  - Extend `lib/src/package/references/` with `resolver.rs` and `config.rs`. Implement Rules 20 and 23–26
    for a captured source/config provider, stable module keys, candidate bindings, worklist forwarding and
    proof states. Extend only the path-free evidence the common lookup needs. Keep public occurrence
    target semantics intact.
  - Extend the Phase 3 package JSON and Cargo TOML loaders for resolver fields and add TypeScript JSONC
    through the same `jsonc-parser` 0.33 AST with JSONC options. Share ranged config loading across live
    and pinned inputs. Use parsed file facts for Python marker presence. Place language-specific
    extraction in separate modules so Wave 4 has disjoint ownership. Keep package-local file/config fact
    captures reusable without persisting resolved graph edges.
  - Implement and verify the common loader matrix in the library. Use captured package IDs,
    module-qualified paths, and proof traces through alias and forwarding hops. A `Limited` result
    includes the relevant path or source span and a stable reason.

### Wave 4 — First-pass language resolvers

- [x] Resolve Rust packages
  - Implement Rules 23–25 in `package/references/rust.rs`. Reuse `analysis/scope/rust.rs`,
    `analysis/reexports/rust.rs`, and `file/extract/rust_impl.rs`; put package-only Rust syntax facts in `package/references/rust/facts.rs`. Fix both `use super::*` and `use super::super::*`
    through `lib/queries/vendor/rust/locals.scm` and `TreeFile::extract_rust_import_metadata` so wildcard
    records carry the complete prefix and are never named lexical imports.
  - Exercise separate crate roots with explicit target paths, module ambiguity, conditional declarations,
    cyclic globs, pub-use chains, aliases/shadowing, impl members in separate files, variant and
    macro-written paths, typed params/locals, built-in reference access, declared field chains and struct
    literal/pattern shorthands. Keep trait ambiguities and untyped dynamic calls name-only.
- [x] Resolve ECMAScript packages
  - Implement Rules 23–25 in `package/references/ecma.rs`. Reuse `analysis/scope/ecma.rs` and
    `analysis/reexports/ecma/`. Test ESM and literal CommonJS, extension/index probing, config-relative
    paths, aliases/barrels, condition/subpath exports and standalone package proof with config edits only.
    Reject escapes from the captured scope and shadowed or dynamic loaders. Cover written TS receiver
    types, constructor proof, and JS/TS `this` in a unique class.
- [x] Resolve Python packages
  - Implement Rules 23–25 in `package/references/python.rs` and add Python binding facts in
    `analysis/scope/python.rs`. Wire Python grammar captures without exposing a new package-only target on
    the public file-local occurrence. Bind imports, assignments, parameters and declarations according to
    module/function/class roles; decline proofs around unmodeled `global`/`nonlocal`, dynamic class
    mutation and unsupported comprehension cases.
  - Test relative and absolute imports, aliases and shadowing, `src` layout, package-root qualification,
    literal `__all__` forwarding, typed member access, and conflicting or dynamic module routes.

### Reference integration and validation

- [x] Trace dangling uses
  - Integrate Wave 4 and implement Rule 21. Keep one Git base/tree open. Reconstruct historical package,
    module inventory and config only for selected removals with dependency search enabled. Look up current
    use sites in their historical module context, including a removed forwarding module, a deleted
    declaration file and an edited move. Use the current report's capture for owner and evidence
    coordinates.
  - Add the integration fixtures in each first-pass family for direct imports, alias or forwarding, local
    shadowing, removed symbol, deleted file, edited move and removed re-export. Cover a new module, an
    edited use in an existing module, and replacement/ambiguous current bindings. Verify absence of base
    inventory source work on no-removal, filtered-out-removal, count and no-dependents runs.
  - Add `--depth` as a positive integer in `cli/src/{main,blast_radius}.rs` and reject explicit depth with
    count or no-dependents. Compare breadth-first traversals through cycles, a recursive root, two equally
    short paths with different bottleneck tiers, a longer stronger path, duplicate sites and ownerless
    endpoints.
- [x] Expand refs reports
  - Implement Rule 22 in `cli/src/main.rs::run_refs` and `cli/src/refs.rs`. Use the selected declaration's
    package instead of the invocation package for the dependency search, even for explicit external-file
    selection. Outside Git use the discovered source scope. Preserve selectors and report errors. Return
    proven cross-file callers and outgoing targets with route evidence and a scoped boundary notice even
    when empty.
  - Add the refs version 2 fixtures for the expanded files, established and resolved groups, current
    working directory versus selected declaration scope, and `--callers`/`--callees`. Prove local-only
    queries still produce their existing lexical target, recursion and relationship results. Verify the
    caller/callee CLI wiring and focus-safe styled output on each registered L2 backend.
  - Bump `EXTRACTOR_REVISION` for the import-record/capture corrections, add the corresponding
    cache-upgrade row, and update the JSON/coverage docs, `docs/references.md` and
    `docs/references/{language-support,hug-refs,coverage,name-lookup,invocation-forms}.md`. Update
    `docs/{blast-radius,cli,library,dependencies}.md`, root dependency docs and the repo skill. Run
    `just test`, `just lint` and `just test-l2` from `tree-hugger/`.

## Phase 6 — Remaining language resolution

### Support documentation

- [x] Publish language tables
  - Before opening Wave 5, turn Rule 29's settled support table into user-facing tables in
    `tree-hugger/docs/references/language-support.md`, marking the forms planned until their fixtures
    pass. Provide one positive and one limited example per language and link these from the blast-radius
    and refs pages. Include named, alias, forwarding, member and shadowing limits where the language has
    those forms.
  - Prepare the shared fixture harness for library assertions on both proof and limits. Each resolver task
    writes its own module and fixtures. Keep registration, revision bump, shared CLI fixtures and
    documentation integration in **Verify complete feature**.

### Wave 5 — Remaining language resolvers

- [x] Resolve compiled modules
  - Add Go, Swift and Scala adapters in `lib/src/package/references/{go,swift,scala}.rs` with the exact
    forms in Rule 29. Reuse existing `analysis/reexports` facts. For Go, expose the fallible
    captured-content reader in Sniff and exercise the Go row of the robustness matrix. Verify conditional
    and dynamic alternatives stay limited.
- [x] Resolve native includes
  - Add C and C++ adapters in `lib/src/package/references/{c,cpp}.rs`. Use literal, scoped include and
    namespace evidence from Rule 29 and reuse C++ re-export evidence. Prove distinct declarations and
    supported written receiver forms; exercise macro/conditional include, pointer, overload and ambiguous
    target limits.
- [x] Resolve managed namespaces
  - Add Java, C# and PHP adapters in `lib/src/package/references/{java,csharp,php}.rs`. Build from
    namespace/declaration and import evidence named in Rule 29. Check explicit import/alias paths, same
    namespace/package lookup, typed constrained members, shadowing, and named ambiguity. Preserve C#
    type-forwarding limitations and PHP's dynamic loading limits.
- [x] Resolve script imports
  - Add Perl, Lua, Bash and Zsh adapters in `lib/src/package/references/{perl,lua,bash,zsh}.rs`, with
    shell-token fact extraction shared between Bash and Zsh. Consume Rule 29's literal entry, forwarding
    and order rules. Include lexical shadowing, reassignment and dynamic loading tests so none of those
    cases inherits a proven cross-file target.

### End-to-end verification

- [x] Verify complete feature
  - Register every adapter and its hermetic fixture module. Every Rule 29 proof family gets a positive
    case; each limits cell has fixtures covering distinct proof failures. Include a first-pass regression
    set and exercise both blast radius and refs against shipped binaries with the same supported and
    limited evidence.
  - Remove the planned markings after the corresponding fixtures pass. Include a detached-upstream error
    example and a named method with limited receiver proof in the final CLI docs. Finish
    `docs/{blast-radius,cli,references,library,overview,dependencies}.md`, the linked reference docs, root
    dependency docs, affected overview READMEs, and `.claude/skills/{tree-hugger,sniff}/`. Update or
    delete drifted code comments beside changed behavior. Include any extractor revision bumps and focused
    upgrade cases for newly captured facts.
  - Run final `just test` and `just lint` in `tree-hugger/` and `sniff/`. Run focus-safe Tree Hugger
    `just test-l2` with tmux, WezTerm and Kitty on hosts where each backend is configured. Use repo-root
    `just cross-check <package> --os all` for `sniff`, `tree-hugger`, and `tree-hugger-cli` to cover
    configured macOS, native Windows and WSL2 hosts. The current host has `BUILD_MACOS`, `BUILD_WIN` and
    `BUILD_WSL` declared. Use only configured unattended destinations and keep L1/terminal-backend
    evidence distinct. A platform infrastructure failure is recorded with the exact failed command and
    outstanding evidence; continue the remaining platform and local checks.
  - Verify all outcomes in the spec's [acceptance checklist](spec.md#acceptance-and-verification) against
    tests or work counters. Attach the command results, platform/backend coverage, any unavailable
    infrastructure evidence, representative styled/plain and structured reports, and implemented spec
    departures to the implementation log. Run every phase without a human gate. Leave the feature in its
    active directory for review.