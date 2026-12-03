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
    - |-
      The undeclared-property message (`unknown_identifiers::message`) no longer Markdown-escapes the document path and key. The escaping existed only for the old Prose rendering, and now that entries print messages literally it put `\_` and doubled Windows separators into both the terminal and the data output (found by the Windows cross-check). This changes the JSON message text for paths with underscores or backslashes. Alternative: keep escaping in the data and unescape in the entry, which would leave the data output wrong.
    - |-
      A live typed file-reference failure retains its document location, remedy, and resolver evidence even where the existing dry-run record omits those fields. The shared mapping takes these facts from the typed error; display-only notes preserve the event, property, failure class, and ordered candidates. The published dry JSON remains unchanged, as required by the spec. Alternatives are to drop known live evidence, or add fields to dry JSON; the former loses useful information and the latter changes the data contract. A different choice requires revising the live projection or the dry record and its snapshots.
    - |-
      The old invalid-file-reference renderer searched nearby filenames only while drawing a terminal error. Terminal delivery still performs that directory listing once, from the error's captured authoring directory and FileReference candidate plan, and adds only display evidence. The shared library mapping and data output remain free of directory reads and unchanged. The alternative is to collect and store suggestions when the error is produced, which changes error payloads and the hot evaluation path; that can be done later by moving the small terminal-delivery helper into the producer. Dropping suggestions would regress existing terminal behavior and tests.
    - |-
        I kept the historical Markdown sequence fixtures unchanged and added YAML
        equivalents for the current sequence invocation. The plan calls for the
        twelve baseline cases, but their old Markdown sequence shape now fails
        before the missing-task or input defect each case is meant to exercise.
        Testing only that old shape would miss those defects; rewriting the
        original fixtures would erase the before-gallery evidence. If the review
        requires current Markdown examples instead, replace the three YAML
        equivalents and recapture their process snapshots and after-gallery rows.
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
    - "biscuit-file"
    - "biscuit-terminal"
    - "claudine"
    - "claudine-cli"
    - "darkmatter"
    - "darkmatter-cli"
    - "darkmatter-lsp"
source_files_during_phase_2:
    - "claudine/cli/src/commands/compose/loop_run.rs"
    - "claudine/cli/src/commands/compose/mod.rs"
    - "claudine/cli/src/commands/compose/prep.rs"
    - "claudine/cli/src/commands/document_check/inputs.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/outcome.rs"
    - "claudine/cli/src/commands/document_check/positions.rs"
    - "claudine/cli/src/commands/document_check/preview.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/schema_interactive/mod.rs"
    - "claudine/cli/src/commands/sequence.rs"
    - "claudine/cli/src/commands/wrap/sequence/iterate.rs"
    - "claudine/cli/src/commands/wrap/sequence/jit.rs"
    - "claudine/cli/src/commands/wrap/sequence/mod.rs"
    - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
    - "claudine/cli/src/log.rs"
    - "claudine/cli/src/main.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/src/output/error_walker/tests.rs"
    - "claudine/cli/tests/common/mod.rs"
    - "claudine/cli/tests/l1/characterization_error_routes.rs"
    - "claudine/cli/tests/l1/command_routing.rs"
    - "claudine/cli/tests/l1/compose_caller_file_provenance.rs"
    - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
    - "claudine/cli/tests/l1/compose_presence_parity.rs"
    - "claudine/cli/tests/l1/compose_prompt_tiers.rs"
    - "claudine/cli/tests/l1/compose_removed_grammar.rs"
    - "claudine/cli/tests/l1/compose_schema_cli.rs"
    - "claudine/cli/tests/l1/context_construction_guard.rs"
    - "claudine/cli/tests/l1/ctx_per_run.rs"
    - "claudine/cli/tests/l1/current_pid.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_dropped_optionals.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/dry_run_missing_inputs.rs"
    - "claudine/cli/tests/l1/dry_run_portable_paths.rs"
    - "claudine/cli/tests/l1/dry_run_schema_reference_template.rs"
    - "claudine/cli/tests/l1/effective_diagnostic_render.rs"
    - "claudine/cli/tests/l1/error_renderer_corpus.rs"
    - "claudine/cli/tests/l1/handoff_owners.rs"
    - "claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs"
    - "claudine/cli/tests/l1/inline_prompt_shell_preflight.rs"
    - "claudine/cli/tests/l1/launch_trigger_schemas.rs"
    - "claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs"
    - "claudine/cli/tests/l1/level1_provided_partial_file_pty.rs"
    - "claudine/cli/tests/l1/level1_review_router_partial_pty.rs"
    - "claudine/cli/tests/l1/lifecycle_message_drain.rs"
    - "claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs"
    - "claudine/cli/tests/l1/lifecycle_refusal_reports.rs"
    - "claudine/cli/tests/l1/lifecycle_root_preparation.rs"
    - "claudine/cli/tests/l1/live_recovered_warnings.rs"
    - "claudine/cli/tests/l1/main.rs"
    - "claudine/cli/tests/l1/section_value_origin.rs"
    - "claudine/cli/tests/l1/sequence_dry_run.rs"
    - "claudine/cli/tests/l1/sequence_initialize_include_preflight.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__shared_fact_typed_snapshot.snap"
    - "claudine/cli/tests/l1/supplied_value_origin.rs"
    - "claudine/cli/tests/l1/with_file_provenance.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/cli/tests/level2/level2_explicit_operation_file_miss.rs"
    - "claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs"
    - "claudine/cli/tests/level2/level2_malformed_frontmatter_capture.rs"
    - "claudine/cli/tests/level2/level2_schema_parse_capture.rs"
    - "claudine/cli/tests/level2/level2_typed_error_render_capture.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/mod.rs"
    - "claudine/lib/src/composition/frontmatter_excerpt.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/mod.rs"
    - "claudine/lib/src/composition/report_diagnostics/tests.rs"
    - "claudine/lib/src/composition/report_diagnostics/warning.rs"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/10-sequence-missing-prompt/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/11-sequence-with-key-typo/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/12-sequence-step-missing-name/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.py"
    - "darkmatter/lib/src/findings/report.rs"
    - "darkmatter/lib/tests/l1/diagnostic_excerpts.rs"
docs_updated_during_phase_2:
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/error-architecture.md"
    - "claudine/docs/topics/schemas.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/implementation-log.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/plan.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/spec.md"
docs_created_during_phase_2:
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery-after.md"
skills_files_updated_during_phase_2:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/claudine/architecture.md"
    - ".claude/skills/darkmatter/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/rust-testing/l2-tests.md"
    - "claudine/docs/use-skills/use-claudine/cli.md"
    - "claudine/docs/use-skills/use-claudine/composition.md"
    - "claudine/docs/use-skills/use-claudine/sequences.md"
    - "darkmatter/docs/use-skills/use-darkmatter/library.md"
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
- Windows cross-check (`just cross-check <pkg> --os windows <filters>`, native Windows host). `darkmatter` with `diagnostic_entry diagnostic_excerpts findings reference_report presentation::entry`: 151/151. `darkmatter-cli` with `error_renderer_corpus reference_report output::report compose_inclusion_failure_findings compose_portable_paths`: the first run had 4 failures, now fixed:
    - Two `output::report` unit tests built their `SourceContext` at `/work/doc.md`, which is not absolute on Windows, so the record named no file. The fixture now uses `std::env::temp_dir().join("doc.md")`.
    - Corpus case 01 (human and JSON) was a real defect. `unknown_identifiers::message` escaped the document path for Prose markup (`Prose::escape_text`), so the record message carried `\_` for underscores and `\\` for every Windows separator. Entries print messages literally, so the escapes showed on the terminal and were already in the data output. The message now keeps the path and key verbatim. Its unit test became `message_keeps_author_text_verbatim`, and `darkmatter/docs/errors/message-standard.md` now says a message is plain text with no Markdown escapes. Claudine's dry run shows `_a_b_/_x_y_.md` intact (checked by hand), and Claudine's `authored_text_rendering` and `dry_run_collection_deferrals` slices pass (38/38).
    - Rerun, with `compose_unknown_identifiers` added: 93/93.
- Gates (no subagent running):
    - `darkmatter`: `just test` passed 19351, 10 skipped, none at or above 5.0 s. `just lint` passed, and again after the Windows fix. `just test-l2 level2_reference_report::` passed 8/8. `just check-tier-coverage darkmatter biscuit-terminal biscuit-file` (repository root) stranded 0.
    - `biscuit-terminal`: `just test` passed 4030, none slow; `just lint` clean.
    - `biscuit-file`: `just test` passed 1351, none slow; `just lint` clean.
    - `claudine`: `just test` passed 16556, none at or above 5.0 s.
    - After the Windows fix: `just test-slice 'test(/output::report|error_renderer_corpus|unknown_identifier|undeclared/)'` passed 162/162.
    - Host load averaged 20 to 35 from other sessions. Some `dry_run_collection_deferrals` tests ran over 5 s in a loaded slice, but one alone takes 2.9 s, its file is unchanged, and the full Claudine run recorded none at or above 5 s.


## Phase 2

Implementation resumed from the uncommitted Phase 2 changes already present in this worktree. Earlier phase log entries were not read. No formatting, staging, or commits are authorized.

### Requirement-to-test map (before implementation)

- Failure projection: library report-diagnostic tests cover transparent and semantic wrappers, specific Darkmatter causes, multiple schema problems, raw-schema missing inputs, and supplied values; the public records must preserve code, order, severity, source, hint, and honest excerpts (F1, L1). Existing dry-run missing-input and portable-path process tests prove report wiring (F2, L1).
- Warning projection: public record tests cover authored versus supplied optional drops and retained source lines; process corpus tests cover successful provider launch with undeclared-property and dropped-value warnings, strict dry-run verdicts, and machine ordering (F2, L1). Trigger and silent controls remain covered by their focused suites.
- Live delivery: effective_diagnostic_render, lifecycle_refusal_reports, and error_walker tests cover document entries, standalone provider/usage controls, original typed cause, and exactly-once delivery before failure/finalize actions (F2, L1). The four existing terminal capture modules cover source/caret, marker color, proven location hyperlinks, and NO_COLOR in detached tmux and background WezTerm (F3, L2).
- Acceptance corpus: twelve original authoring inputs run through real, dry human, and dry JSON routes, asserting exits, preview, launch, entry structure, data facts/order, typed handler snapshot, and preflight task/skip context (F2, L1). Historical gallery is preserved; an after gallery records the final output.
- Guidance: canonical topic pages and caller skills describe the implemented behavior; publish-skills validates composed caller examples. Full Claudine and Darkmatter L1/lint gates, tier coverage, and focused downstream consumers run serially after implementation.

This phase changes mapping and rendering, not configuration loading, so the configuration robustness matrix does not apply.

### Integration progress

- Removed unfinished debug prints from sequence task delivery; centrally retained document failure entries before task errors become lifecycle snapshots. Step status and early-emitted markers suppress a second copy.
- Added actual inline-compose document-error/provider-runtime controls and a process test asserting entry → failure → finalize order with no provider launch. Existing characterization helpers now recognize coded error entries without counting unrelated system/agent prompt frames.
- Updated the four L2 capture modules from full-frontmatter appendix/highlight expectations to the proven authored line, column caret where known, severity marker, and location links. A schema-grammar failure retains a line only; its original capture did not prove a column.
- Initial targeted failures were old glyph/headline assumptions, debug-output duplication, and test assertions that counted unrelated prompt frames. Exact failing tests were rerun after fixes. Inline composition evaluates its prompt, not its body: the new regression places the malformed call in prompt frontmatter and expects no excerpt for the rewritten value.
- Warning-only dry runs exit 1 in committed HEAD (errors exit 2), while the historical gallery says 2. This phase preserves HEAD and records the drift in the after gallery. Real preflight retains error/warning records and filters informational skipped-check rows; grouped skipped context remains tested on the dry route rather than changing preflight selection.
- Canonical guidance and caller skills published successfully with `just publish-skills` in Claudine. Existing unrelated research-summary warnings: plugins.md references undeclared err; steering.md is empty and skipped.

### Focused verification complete

- `just test-slice 'test(/^composition::report_diagnostics::tests::/)'`: 16 passed, longest 0.020 s; includes typed-wrapper/Darkmatter cause, schema fan-out, supplied inputs, native/quoted authored drops, no source reread, trigger filtering, provider controls, and source/remedy/evidence regression (red before fix, green after).
- `just test-slice 'test(/^dry_run_missing_inputs::/) | test(/^dry_run_portable_paths::/)'`: 10 passed, longest 2.986 s.
- `just test-slice 'test(/^effective_diagnostic_render::/) | test(/^lifecycle_refusal_reports::/) | test(/^output::error_walker::tests::/) | test(/^characterization_error_routes::/)'`: 70 passed, longest under 2 s. Added exact controls `inline_document_failure_uses_entries_but_provider_runtime_failure_keeps_its_output`, `an_early_document_entry_precedes_failure_and_finalize_once`, and `a_step_does_not_repeat_an_early_evaluation_entry`; their exact rerun passed.
- `INSTA_UPDATE=no just test-slice 'test(/^error_renderer_corpus::/)'`: 16 passed, zero slow, longest 2.427 s. Three earlier sequence cases took 5.117/5.621/5.845 s with load 7.70 on 16 cores (no loaded-host exemption). Split their independent live versus dry/data routes, preserving every input, launch, preview, and parity assertion; final cases take at most 2.427 s.
- `python3 -I darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.py --md target/debug/md --claudine target/debug/claudine --fake-goose target/debug/claudine-fake-goose` generated `corpus/gallery-after.md`. Original gallery and Markdown sequence fixtures are preserved; YAML variants exercise the same authoring mistakes through current sequence syntax. Comparison retains codes, order, severity, messages and hints. The historical gallery lacks the already-existing `models` field, and YAML fixtures shift source line offsets. Lifecycle snapshots retain `composition.expression_invalid` while report entries use `dm.expression.parse_failure`.

All subagents completed and their command outcomes were read before phase-wide gates began. The unrelated untracked directory present at session start remains untouched.

The required affected-scope shell command was attempted after metadata saves. Its xargs stage reported an unmatched quote from the unrelated, pre-existing untracked directory name; its partial JSON still selected claudine, claudine-cli, darkmatter, darkmatter-cli, and test-toolkit (change_class package). This is not qualifying empty-scope evidence, so no gate is skipped.

Tier coverage initially failed to list Claudine's default-feature tests: two new process tests used the test-fixtures-only fake provider without their feature gate. Added the same test-fixtures gate CI and the area's L1 recipe enable; Darkmatter tier coverage passed. Claudine's tier audit will be rerun after all edits.

### Gate follow-up

The first full Claudine L1 run stopped after 8,077 tests (8,075 pass, two stale routing assertions; no slow tests). Focused follow-up kept the original inputs and updated assertions to coded entries and stderr stream policy, including FORCE_COLOR on a pipe. Rendering controls now cover schema codes rather than old summary headlines and normalize frame gutters/wrapped paths.

Terminal capture and supplied-origin controls exposed real evidence losses, which were fixed before resuming gates:

- Schema entries retain each problem's property path as display-only evidence.
- `FrontmatterExcerpt` retains a resolved document identity and primary authored property lines computed during its existing capture pass. Source-aware enrichment carries these facts into live prompt/schema entries; parent enrichment never relabels a child. Raw-text capture claims no new identity. Supplied values still show no displaced authored line.
- Terminal delivery retains nearby-file suggestions by planning the failed reference through FileReference from its captured authoring directory and listing siblings once. The shared mapping remains free of I/O; serialized fields remain unchanged.
- Lifecycle entries keep their typed event/property context and nested-literal rewrite suggestions as display evidence while retaining Darkmatter's specific report code and the original handler code.

Focused follow-up: 116 schema, trigger, preflight, and supplied-origin controls passed (max 2.226 s). The legacy/provider/lifecycle slice passed 111 of 112 before the final nested-literal suggestion regression was fixed; that exact original incident then passed. Both nearby-file suggestion terminal captures passed. The four-module final terminal run is being checked with detached tmux and a private headless WezTerm mux server that is terminated when the command ends. Initial L2 invocation failures were shell argument quoting and a global required-backend proof applied to an empty generator selection; neither skipped a required capture.

Final terminal controls: `just test-l2 <module>::` passed all four requested capture modules (14 typed-error, 4 file-reference, 1 malformed-frontmatter, 1 schema-parse; 20 total, no slow tests). WezTerm's automatic-link test executed against the private headless mux (0.419 s); tmux remained detached. The extra `level2_explicit_operation_file_miss::` module also passed both original non-PTY/PTY controls after the shared mapper retained its already-held resolver base, candidate order, and suggestions.

`INSTA_UPDATE=always just test-slice 'test(/^dry_run_check::/)'` passed all 151 tests (max 3.373 s). Reviewed all changed snapshots: only human views gained proven source lines/carets; no existing JSON/data snapshot changed. A reserved-input live assertion and malformed-transclusion live headline assertion were updated to their existing coded records; exits and no-launch/file-preservation checks remain.

The extra L2 controls were reached because repeated nextest `-E` filters are unioned with the recipe's tier filter. The testing skill now documents positional module-prefix narrowing. All private mux servers and their children were terminated by the command's cleanup.

Coordinator-only scope adjustment: the two full Claudine runs each cleared the roughly 8,000 library tests before encountering additional old CLI wording assertions. To finish the stderr assertion sweep without repeatedly executing those passing library tests, the coordinator uses `BISCUIT_SLICE_MAX_TESTS=9000 just test-slice 'package(claudine-cli)'`. This is one serial L1 run on the area's canonical build, not a subagent run or a changed CI cell. The final full-area `just test` remains required.

Additional report controls exposed missing resolver evidence on a top-level file miss. The entry now keeps absolute-candidate provenance, and an `@` miss lists the already-captured search roots (configured-root markers and order) instead of joined candidates. The original `@prompts/missing.md`, `@/absent-payload-probe.md`, absolute, and implicit-relative inputs remain in `compose_prompt_tiers`; its fixed-width fixture now sets Claudine's documented `TERM_WIDTH`. Missing-input and removed-grammar tests retain their original input, refusal/no-launch, and remedy assertions while selecting the coded entry header.

The new public `FindingReport::filling_excerpts` API has an F1/L1 regression, `diagnostic_excerpts::a_host_fills_only_missing_report_excerpts_without_changing_report_data`: it observes missing versus existing excerpts, stale positions, report equality, and serialized data through the public report. Canonical Darkmatter guidance and caller/repo skills now describe this retained-source callback, and the overview correctly scopes Claudine's remaining typed blocks to provider/runtime/usage errors.

The coordinator's assertion sweep omits earlier alphabetical modules after their passing slices, to avoid repeating them while finding later legacy headings. It remains a temporary slice on the canonical build; the final full-area gate includes every L1 module. Exact reruns precede every fix. Sniff's `repo package-dependencies --json darkmatter claudine` confirms Claudine and its CLI/contract plus Darkmatter's area and listed downstream consumers. The large unrelated consumers do not call the changed report/excerpt APIs (text-search verified), so their unrelated suites are outside the symbol-based scope.

Integration refinement: the inline-compose regression initially expected no excerpt after prompt evaluation. Source-aware enrichment now retains the exact authored `prompt:` field, so the final test requires that original line and forbids an invented column caret. Supplied-value controls still require no authored excerpt. The live raw-hint schema tests assert property evidence and message separately, retaining the unchanged typed snapshot code; schema-reference template tests normalize frame wrapping while keeping the original literal reference and no-launch check.

The inline-sequence F2 controls found lost legacy explanation rather than a test-only headline change. `prompt_property_diagnostic` now retains the conflicting `prompt`/`sequence` explanation and existing sections guidance as display notes. New F1/L1 `an_inline_sequence_mismatch_keeps_the_conflicting_properties_and_sections_guidance` compares the full published record with its previous data contract. All 18 mapper/process controls passed after the fix; only the human inline-sequence snapshot gains those notes. Hop-limit controls retain the active chain's final adopted document, refused-target count, lifecycle event history, and original limit while matching the record's existing message.

The existing L1 PTY mismatch tests now assert the shared styled entry and document link, retaining their original comment/anchor/alias/block-scalar fixture. A conflict in two properties has no proven primary position, so both piped and PTY tests reject the old full-YAML appendix without inventing an excerpt. Their stale TTY-only appendix comments were corrected in the same change; both PTY controls passed in under 0.3 s.

Slow-test correction: `lifecycle_message_drain::a_top_level_error_after_a_send_still_drains_and_exits_one` took 10.730 s and failed while waiting for the removed generic title; the exact rerun reproduced it. Host load was 5.03/6.15/6.37 on 16 cores, so no allowance applies. Waiting for `dm.expression.unknown_function` instead makes the same original send/failure/drain/exit test pass in 2.177 s. The listener remains withheld until the test proves the process is still draining. Its final full-area timing must also stay below 5 s.

A NUL-safe affected-scope invocation succeeded with packages `[claudine, claudine-cli, darkmatter, test-toolkit, darkmatter-cli]`, change_class `package`; no gate is skipped. The toolkit selection comes from changed guidance read by CI contract tests, so those relevant contracts are added to the final scoped verification rather than running unrelated toolkit tests.

The final wrapper slice passed 260 tests, zero slow (max 2.701 s). The remaining assertion changes preserve original inputs, source/supplier identity, typed snapshots, event ordering, no-launch checks, and persisted artifacts; only terminal wording, literal tokens, or wrapping expectations change. Full-area tests/lints now run serially, followed by tier coverage, the final shared-report/corpus controls, required detached terminal captures, the four small direct consumers, and the two guidance-reading toolkit contracts.

Exact slow regression reproduction was 10.646 s; its corrected isolated run was 2.177 s. The full final gate will decide completion. Supplier-origin controls now pass all 17 cases (max 3.472 s) with their dry/data source assertions intact. The malformed inline section control also requires its proven source line in the live entry. Prep/proxy overlay controls require the specific unknown-function entry and original lifecycle property, and still prove no target composition or provider launch.

Final gate follow-up: the full Claudine run reached 11,452 tests with none at or above 5 s, then stopped on an inline-prompt assertion that accepted only the former property labels instead of `at frontmatter.prompt`. Its exact rerun reproduced the assertion. A source-ownership review also identified a needed F1/L1 regression: a schema error naming a child file must never borrow the retained line of a parent source wrapper, even when both have a property with the same name. The new public mapper regression will first demonstrate that missing identity check.

The child/parent identity regression failed first: the child record acquired line 2 from the parent. The mapper now checks the wrapper's resolved document identity against the typed source before attaching its retained excerpt. Existing child-owned diagnostics/excerpts are preserved; unrelated outer text is ignored. The inline shell test accepts the literal property identity carried by its coded shell-failure record, retaining all no-generated-position and no-launch checks. Canonical error guidance and the Claudine repo skill document this identity guard.

Loaded-run timing follow-up: during the restarted full gate, `dry_run_check::an_unknown_task_field_offers_its_near_miss` passed in 7.377 s. `uptime` immediately afterward reported 29.59/20.13/14.81 on 16 cores (the prior sample was 13.28). No subagent or second test suite is running. This is below the loaded-host 10 s ceiling but is not cleared until its exact isolated measurement is at most 5 s. The gate runner stops before later gates when any such timing needs review.
