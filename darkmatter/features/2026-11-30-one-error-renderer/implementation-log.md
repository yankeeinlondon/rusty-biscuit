---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/features/2026-11-30-one-error-renderer/spec.md"
plan: "darkmatter/features/2026-11-30-one-error-renderer/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
decisions-for-review:
    - |-
      The rectangle-marker entry has no blank line between its header and the bar, and no blank first bar row, matching the spec's examples. The plan only said to keep the existing layout for existing callers, which it does: the icon header still has its blank line and leading blank bar row. Alternative: keep the old spacing in marker mode too, which costs two lines per entry. Redoing it is one branch in `StatusBlock::to_render_node` plus re-blessing the entry snapshots in Darkmatter and Claudine.
    - |-
      `md compose` renders its own document failures as entries and returns `ReportedExit(1)`, so `main.rs` never sees them. Every other command's document failure is drawn by `main.rs` at the top-level error return. Within compose, only authored shell-directive errors (parse, expression, missing value, template grammar) are tagged as document failures; shell execution, refusal, and approval failures keep the old block. Alternative: leave every failure to `main.rs`. That would need the compose route's dedup state (warnings already printed) to reach `main.rs`.
    - |-
      Warnings made blocking by `--deny` keep the severity of their published record. `md compose` and link-title warnings therefore show a `Warning` entry while the command exits 1, as the spec asks. `md render`'s denied style warnings show an `Error` entry, because the record `stop_if_denied` publishes (and the data output already carries) is an error. With `--deny`, compose now also shows the earlier warnings the stop held back, as its data output and `md render` already did. Alternative: re-grade denied style warnings to Warning in the terminal only, which would make terminal and data disagree.
    - |-
      Some facts that only the old terminal paths printed are not in the entries, because the records never carried them: the lifecycle surface name on call warnings, "inside inserted text", "Column 31" on a directive parse error whose record points at column 1, the multi-key YAML excerpt, the runtime binder detail for `number("pear")`, and the problem-kind word in schema rows (the code still carries it). The spec says entries use the record's wording. Facts that were evidence (supplier, failure class, schema property path, reference reason/detail, data location) are kept as display-only notes. Restoring any other fact means adding a display note at its producer.
    - |-
      Every entry whose record has a reference failure class shows a `failure: <class>` evidence line (for example `failure: no-match`), because the spec lists the failure class as evidence. Old row reports did not print it, so Claudine's dry-run snapshots gained the line. Removing it is one line in `DiagnosticEntry::with_labels`.
    - |-
      Standalone reference reports (`md validate refs`, `md graph --validate`) show the published legacy record. They add the issue's reason phrase, detail, supplier, and remedy hint as display-only evidence, because the old table showed them and the legacy record does not carry them. Their JSON and Markdown baselines are byte-identical. Alternative: show the newer `md compose` record (resolver evidence included), which would make terminal and data disagree for these commands.
    - |-
      The corpus tests `include_str!` the inputs under `darkmatter/features/2026-11-30-one-error-renderer/corpus/`, as the plan directs, so CI's test-input index maps them. Moving the feature to `_completed` will break compilation until those literals are updated. Alternative: copy the inputs into `darkmatter/cli/tests/fixtures/error_renderer/inputs/` now and point `gallery.py` at either copy. That means a duplicate of nine small files, and the move would no longer break anything.
    - |-
      To carry schema-problem excerpts, `MarkdownError::SchemaValidationFailed.expression_origins` changed from `Box<BTreeMap<..>>` to `Box<ProblemOrigins>`. That type holds the old map plus the document's loaded text as a shared `Arc<str>`, kept only when the frontmatter has its own raw source. Adding a separate field would have broken the struct literals in `darkmatter-cli` and Claudine; both build the field with `Default::default()`. Alternative: a per-problem excerpt list captured in problem order, which needs the same type change.
source_files_during_phase_1:
    - biscuit-file/lib/src/source_position.rs
    - biscuit-file/lib/tests/l1/data_locations.rs
    - biscuit-terminal/lib/src/components/status_block.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_file_choices.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - darkmatter/cli/src/args/cli.rs
    - darkmatter/cli/src/commands/clean.rs
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/commands/frontmatter.rs
    - darkmatter/cli/src/commands/graph.rs
    - darkmatter/cli/src/commands/mod.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/detect.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/src/commands/trigger_findings.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/src/main.rs
    - darkmatter/cli/src/output/command.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/cli/src/output/report.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/common/protected_env.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/clean_frontmatter.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_interpolation.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_loader_wiring.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_refs_and_missing.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_shared_observations.rs
    - darkmatter/cli/tests/l1/compose_state_set.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/context_construction_guard.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slots.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/finding_identity_matrix.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/hash_kind_save_diff.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_basic.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/supplied_section_recovery.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/generic.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/presentation/reference.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/transclusion/section_site.rs
    - darkmatter/lib/src/markdown/compose/transclusion/types.rs
    - darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/reference/report.rs
    - darkmatter/lib/src/markdown/reference/types.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/src/markdown/types.rs
    - darkmatter/lib/tests/l1/diagnostic_entry.rs
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/report_diagnostics.rs
    - darkmatter/lib/tests/l1/shared_diagnostics.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_empty_body_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
    - just/devops.just
docs_updated_during_phase_1:
    - biscuit-terminal/docs/components/status.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/render.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/inline/call-check.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/biscuit-terminal/components.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-darkmatter/library.md
packages:
    - biscuit-terminal
    - biscuit-file
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine-cli
message-to-agent: |-
    Phase 1 landed the shared entry (`darkmatter::findings::DiagnosticEntry`, `lib/src/findings/presentation/entry.rs`) on `StatusBlock::with_rectangle_marker`, display-only `Diagnostic::display` (excerpt + notes, excluded from wire and equality), and every `md` command's terminal report. Claudine's dry-run and preflight reports already draw entries through the shared report; its real-run `ErrorBlock` boxes and `claudine/scripts/error_gallery.py` were NOT touched. Claudine's "never prints the standard error block" guards now look for a line starting with `┃` at column 0 (report entries are indented two spaces), so a real-run migration must revisit them. Compose's pattern for owning document failures is `StderrEntries` in `darkmatter/cli/src/commands/compose.rs` plus `ClassifiedFailure::about_document` / `document_failure_records` in `cli/src/output/report.rs`. The corpus tests `include_str!` this feature's `corpus/` inputs, so moving the feature breaks compilation until those paths move. `MarkdownError::SchemaValidationFailed.expression_origins` is now `Box<ProblemOrigins>`. Pre-existing: Claudine's malformed-JSONL finding uses the catch-all `composition.failed`.
---

# Implementation Log for 2026-11-30-one-error-renderer (2 phases)

## Phase 1

- 2026-12-03: phase started on `feat/fix-sequence` (HEAD `00c8d9edb`).
- Rectangle marker: `StatusBlock::with_rectangle_marker()` and `StatusBlock::body_nodes()` in `biscuit-terminal/lib/src/components/status_block.rs`. The marker is a `status-block__marker` span styled with the resolved border color (tree path) or an SGR-colored literal (custom-border path); the title is unstyled. In marker mode the body bar starts on the line after the header with no blank lines (the default icon header keeps its blank line and leading `┃` blank, unchanged for existing callers). Tests: seven new `status_block::tests` (default header, literal mark, plain profile, three severity colors, border override, custom border path, literal body nodes). `just test-slice 'test(/status_block::tests::/)'` → 51 passed. Docs: `biscuit-terminal/docs/components/status.md` ("Status Blocks").
- `SourcePositions::line(one_based_line)` in `biscuit-file/lib/src/source_position.rs` (CRLF CR dropped, lone CR kept); test `data_locations::indexed_source_lines_drop_only_their_terminator`.
- Display metadata: `Diagnostic::display: DiagnosticDisplay` (`excerpt: Option<DiagnosticExcerpt>`, `notes`), equality-neutral like `FindingIdentity`, never serialized (the wire struct lists its fields explicitly). `Diagnostic::{set_location, with_excerpt, excerpt, with_display_note}`; `excerpt()` returns the stored line only while `source` still names its file, line, and column and is not inserted. `DiagnosticExcerpt::{at_offset, of_line}`. `FindingSink::push`/`fill` move the excerpt with a location upgrade and fill a missing one only from a record proving the held location; display notes are filled, deduplicated.
- Excerpt capture (subagent): `report_diagnostics.rs` (`located`, `condition_source`, `parse_failure_source`, YAML parse char column → byte caret, fence mismatch, `spread_operand_source`, `with_iteration_context` via `set_location`), `InclusionSite` gained an equality-neutral `excerpt` filled in `of_directive` and `of_section_value` (document branch only), `AuthoredReferenceLocation::line_text` from `AuthoredLocator::location` (BOM-adjusted caret), undeclared-property warnings (line-only, from the text that proved the line; `ComposeWarning::display`), schema problems (`MarkdownError::SchemaValidationFailed.expression_origins` is now `Box<ProblemOrigins>` holding the old map plus the loaded text as a shared `Arc<str>`), `ExpressionDiagnostic::locate`, link-title warnings. Not wired (no text held): `InclusionSite::new` callers in `graph.rs`/`engine.rs`/`collect.rs`, shell sources, `directive_source`, the `SectionShape` supplier branch. Tests: `darkmatter/lib/tests/l1/diagnostic_excerpts.rs` (14). The subagent also fixed `just/devops.just::test-slice`: `just --show test | grep -Eq` failed under `pipefail` when `grep -q` closed the pipe early; the recipe text is now read into a variable first.
- Shared renderer: `darkmatter/lib/src/findings/presentation/entry.rs::DiagnosticEntry` (`new`, crate-internal `with_labels`/`without_context`). Body order: message; notes, display notes, reference evidence (`reference_evidence`), `failure: <class>`; location line (OSC 8 `file://` link with `line`/`column`/`heading` params only for an absolute local file) plus the excerpt rows in one literal block; related; inclusion context; hint. Controls become visible escapes (`\e`, `\xNN`, `\u{NN}`); tabs expand to four-cell stops; the excerpt is cut to one slice holding the caret with `…` at clipped edges. `FindingReport::render_human` draws entries indented two cells under each subject heading (blank line between entries, grouped `not checked:` rows kept); `FindingPresentation::render_terminal` calls it; `ReferencePresentation::render_terminal` keeps title/heading/listing/summary folds and draws each group's issues as entries; `ReferenceRecords::{Standalone, Compose}` chooses the record (standalone = published legacy record plus display-only reason, detail, supplier, remedy hint). Portable `as_prose` paths unchanged.
- CLI output adapters (`darkmatter/cli/src/output/`): `document_failure_records`, `ClassifiedFailure::about_document`, `OutputEnvironment::stderr_entry_terminal(plain)`, `document_entries_text`, `emit_document_entries`, the `test-fixtures`-only `MD_TEST_STDERR_COLUMNS`. Unit tests in `output::report::tests` (typed document error, tagged vs untagged classification, empty sentinel, non-document/reported/usage errors, explicitly plain stream).
- Compose delivery (subagent): `commands/compose.rs::StderrEntries` (one detection, one `FindingSink` for cross-batch dedup) carries warnings, reference warnings, held trigger/not-saved warnings, and failures as entries; compose renders its own document failures and returns `ReportedExit(1)`; lifecycle `ComposeHost::fail` and the post-`drive` branch draw entries. `warning_rows` and `render_reference_warnings` removed. `render_reference_report` uses `ReferenceRecords::Compose`. Extra display notes in `report_diagnostics.rs` (supplied-value origin; schema problem property path) and `data:` location in the entry, so the entry keeps facts the old terminal paths showed. `StatusBlock::prose_plain_text` now uses a fixed optimistic profile instead of `Terminal::builder().build()` (the builder ran host detection for every header, which broke `compose_terminal_detection`). Tests added: `compose_lifecycle_refusals::a_document_failure_is_one_entry_before_the_failed_and_finalize_output`, `compose_member_warnings::the_warning_is_one_plain_entry_on_stderr`, `compose_data_output::the_terminal_entries_show_the_records_the_data_output_carries`, `compose_shared_observations::a_terminal_failure_entry_adds_no_source_reads`; ~40 compose and adjacent modules refreshed to the entry layout.
- Command diagnostics (subagent): `main.rs::report_document_failure` at the top-level error return (clap, `ReportedExit`, non-document fallbacks untouched; data outputs unchanged); `about_document` tags in `render_style.rs`, `graph.rs`, `schema/detect.rs`, render's `stop_if_denied`, `md set` validation; render link/style warnings, `trigger_findings::emit_warnings`, `schema validate` baseline failure (stderr) and `Slots` entries (stdout), `clean` parse failure and trigger findings as entries; `validate refs`/`graph --validate` stdout entries with byte-identical JSON/Markdown baselines (three `*_plain.txt` baselines re-blessed). `DocumentArgumentError::entry()` keeps the resolver reason, failure class, and hint as display notes. L2 `level2_reference_report` rewritten (7 tmux pass; the WezTerm hyperlink test skips: no WezTerm on this host). Docs touched: `darkmatter/docs/cli/{validate,graph,index}.md`, `darkmatter/docs/errors/file-reference-failures.md`.
- Shared entry tests: `darkmatter/lib/tests/l1/diagnostic_entry.rs` (8: the spec's exact parse-failure entry, three severities with marker/bar color and a no-escape plain profile, literal markup/backticks/underscores/authored link/controls, the only link is the proven location, reference evidence and related order, narrow widths 30/40/60 with the caret on its character, tabs and wide characters, stale/inserted/file-only locations) plus unit tests in `findings::presentation::entry::tests` (caret, line-only, tab stops, wide chars, controls, narrow slice, left-edge slice). `just test-slice 'test(/^diagnostic_entry::/)'` → 8 passed; `test(/^findings::/)` → 62 passed (insta plain snapshots of `findings::reported_codes` re-blessed to the entry layout; their test terminal now disables OSC 8 links like the other plain helper).
- Corpus fixtures (subagent): `darkmatter/cli/tests/l1/error_renderer_corpus.rs` (20 tests: human and JSON route per case, parity of code/severity/message/location/hint between JSON records and entries, an unlimited-pipe control for case 02, a normalization unit test) with 80-column plain snapshots `darkmatter/cli/tests/fixtures/error_renderer/md-compose-0{1..9}-*.stderr.txt` (bless with `BLESS_ERROR_RENDERER_CORPUS=1`). Verdicts match the before gallery: 01 exits 0 with a `Warning` entry, 02–09 exit 1 with one `Error` entry each; no escape bytes; JSON stderr empty. The messages of cases 01 and 05 embed the absolute temp path, so those two paragraphs are stored joined (their wrap point depends on the host's temp path length). `output_envelope::warning_then_failure_in_{json5,yaml,toml}` added. `MD_TEST_STDERR_COLUMNS` is declared through `rendering_input`. Slices: `test(/^error_renderer_corpus::/)` 20/20, `test(/^output_envelope::/)` 186/186.
- Observation (pre-existing, not changed): an undeclared-property warning and a legacy link-title warning are not in a failing run's envelope (a document with `{{ nmae }}` then `{{ 3 / 0 }}` reports only the evaluation failure). Case 07's caret is at the `::block` opener (column 1), matching the record's `source.column`.
- Claudine expectations (subagent): 34 `dry_run_check` human snapshots and the hand-written expectations in `dry_run_check.rs`, `sequence_preflight_baselines.rs`, `dry_run_{body_mode,missing_inputs,portable_paths,file_choices}.rs`, `sequence_referenced_state.rs` refreshed to entries; no JSON snapshot, finding count, code, or exit status moved. The "never prints the standard error block" guards now look for a line that starts with `┃` (the real-run block's gutter is at column 0; report entries are indented). It also removed a stray `display: Default::default()` my field sweep had added to a `PreflightTask` literal in `claudine/cli/src/commands/wrap/sequence/task_run/tests.rs` (that file now matches HEAD). Slices: `dry_run_check` 151, `sequence_preflight_baselines` 16, `dry_run_occurrence_matrix` 48, plus every L1 module whose name contains `dry_run`, `preflight`, `report`, `outcome`, `document_check`, or `finding`, and the matching unit-test modules, all green.
- Docs and skills (subagents): `darkmatter/docs/errors/{README,message-standard,composition-problems,file-reference-failures}.md`, `darkmatter/docs/cli/{compose,render,validate,graph,schema,clean,index}.md`, `darkmatter/docs/inline/call-check.md`, `darkmatter/docs/topics/schemas/schema-triggers.md`, caller skill `darkmatter/docs/use-skills/use-darkmatter/{cli,library}.md`; Claudine dry-run/preflight examples in `claudine/docs/cli/sequence.md`, `claudine/docs/topics/{composition,configuration,error-architecture,pre-flight-checks}.md`, `claudine/docs/topics/flow-control/sequences.md`, `claudine/docs/use-skills/use-claudine/{composition,sequences}.md`; repo skills `.claude/skills/darkmatter/{SKILL,errors}.md`, `.claude/skills/biscuit-terminal/components.md`, `.claude/skills/claudine/SKILL.md`. Examples were captured from real runs of the rebuilt binaries. `just publish-skills` ran in `darkmatter/` and `claudine/` (only unrelated warnings from `docs/research/summary/*`). While capturing real output the Claudine docs pass also corrected examples that no longer matched the binary (the provider chain's listed sources, a tolerated broken inclusion now being a `dm.reference.missing_transclusion` warning entry, an `error-architecture.md` example switched from `seq.md` to `seq.yaml` because a Markdown sequence can no longer hold `prompt:` tasks). It noted that the malformed-JSONL finding reports the catch-all `composition.failed` (pre-existing; out of scope here).
