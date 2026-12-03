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
      The undeclared-property message (`unknown_identifiers::message`) retains the published Markdown escaping of the document path and key. The first implementation removed it, but the first review's repair restored it to preserve data field values, as the spec requires. Entries display that record literally; their separate location line uses the authored path without those message escapes. Review correction (2026-12-03): the former claim that escaping remained removed, and that retaining it made data output wrong, was false. Verified the restored producer, the four-format message compatibility test, and the underscored-path terminal test during review 2.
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
    - "claudine/cli/tests/l1/sequence_live_empty_prompt.rs"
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
source-code:
    - "biscuit-file/lib/src/source_position.rs"
    - "biscuit-file/lib/tests/l1/data_locations.rs"
    - "biscuit-terminal/lib/src/components/status_block.rs"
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
    - "claudine/cli/tests/l1/dry_run_file_choices.rs"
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
    - "claudine/cli/tests/l1/sequence_live_empty_prompt.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_referenced_state.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap"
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
    - "darkmatter/cli/src/args/cli.rs"
    - "darkmatter/cli/src/commands/clean.rs"
    - "darkmatter/cli/src/commands/compose.rs"
    - "darkmatter/cli/src/commands/compose/lifecycle.rs"
    - "darkmatter/cli/src/commands/frontmatter.rs"
    - "darkmatter/cli/src/commands/graph.rs"
    - "darkmatter/cli/src/commands/mod.rs"
    - "darkmatter/cli/src/commands/render.rs"
    - "darkmatter/cli/src/commands/schema/detect.rs"
    - "darkmatter/cli/src/commands/schema/triggers.rs"
    - "darkmatter/cli/src/commands/schema/validate.rs"
    - "darkmatter/cli/src/commands/trigger_findings.rs"
    - "darkmatter/cli/src/io/mod.rs"
    - "darkmatter/cli/src/main.rs"
    - "darkmatter/cli/src/output/command.rs"
    - "darkmatter/cli/src/output/mod.rs"
    - "darkmatter/cli/src/output/report.rs"
    - "darkmatter/cli/src/render_style.rs"
    - "darkmatter/cli/tests/common/protected_env.rs"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt"
    - "darkmatter/cli/tests/fixtures/findings/notes_plain.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt"
    - "darkmatter/cli/tests/l1/clean_fidelity.rs"
    - "darkmatter/cli/tests/l1/clean_frontmatter.rs"
    - "darkmatter/cli/tests/l1/collection_blocks.rs"
    - "darkmatter/cli/tests/l1/compose_call_warnings.rs"
    - "darkmatter/cli/tests/l1/compose_combined_report.rs"
    - "darkmatter/cli/tests/l1/compose_data_output.rs"
    - "darkmatter/cli/tests/l1/compose_diagnostic_identity.rs"
    - "darkmatter/cli/tests/l1/compose_expression_failures.rs"
    - "darkmatter/cli/tests/l1/compose_file_interpolate.rs"
    - "darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs"
    - "darkmatter/cli/tests/l1/compose_interpolation.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs"
    - "darkmatter/cli/tests/l1/compose_loader_wiring.rs"
    - "darkmatter/cli/tests/l1/compose_member_warnings.rs"
    - "darkmatter/cli/tests/l1/compose_portable_paths.rs"
    - "darkmatter/cli/tests/l1/compose_refs_and_missing.rs"
    - "darkmatter/cli/tests/l1/compose_report_diagnostics.rs"
    - "darkmatter/cli/tests/l1/compose_schema.rs"
    - "darkmatter/cli/tests/l1/compose_schema_enhancements.rs"
    - "darkmatter/cli/tests/l1/compose_shared_observations.rs"
    - "darkmatter/cli/tests/l1/compose_state_set.rs"
    - "darkmatter/cli/tests/l1/compose_unknown_identifiers.rs"
    - "darkmatter/cli/tests/l1/compose_value_provenance.rs"
    - "darkmatter/cli/tests/l1/context_construction_guard.rs"
    - "darkmatter/cli/tests/l1/diagnostic_positions.rs"
    - "darkmatter/cli/tests/l1/dynamic_schema_slots.rs"
    - "darkmatter/cli/tests/l1/error_renderer_corpus.rs"
    - "darkmatter/cli/tests/l1/finding_identity_matrix.rs"
    - "darkmatter/cli/tests/l1/get_set_rm.rs"
    - "darkmatter/cli/tests/l1/hash_kind_save_diff.rs"
    - "darkmatter/cli/tests/l1/invalid_trigger_warnings.rs"
    - "darkmatter/cli/tests/l1/link_titles.rs"
    - "darkmatter/cli/tests/l1/list_data.rs"
    - "darkmatter/cli/tests/l1/load_data.rs"
    - "darkmatter/cli/tests/l1/main.rs"
    - "darkmatter/cli/tests/l1/output_envelope.rs"
    - "darkmatter/cli/tests/l1/policy_verbs.rs"
    - "darkmatter/cli/tests/l1/reference_report.rs"
    - "darkmatter/cli/tests/l1/render_basic.rs"
    - "darkmatter/cli/tests/l1/render_style_carried_warnings.rs"
    - "darkmatter/cli/tests/l1/schema_key_hints.rs"
    - "darkmatter/cli/tests/l1/schema_recursive.rs"
    - "darkmatter/cli/tests/l1/schema_triggers.rs"
    - "darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs"
    - "darkmatter/cli/tests/l1/standalone_baseline.rs"
    - "darkmatter/cli/tests/l1/supplied_section_recovery.rs"
    - "darkmatter/cli/tests/l1/validate_refs.rs"
    - "darkmatter/cli/tests/level2/level2_reference_report.rs"
    - "darkmatter/dmls/tests/l1/expression_call_diagnostics.rs"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/10-sequence-missing-prompt/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/11-sequence-with-key-typo/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/12-sequence-step-missing-name/seq.yaml"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.py"
    - "darkmatter/lib/src/findings/mod.rs"
    - "darkmatter/lib/src/findings/presentation/entry.rs"
    - "darkmatter/lib/src/findings/presentation/generic.rs"
    - "darkmatter/lib/src/findings/presentation/mod.rs"
    - "darkmatter/lib/src/findings/presentation/reference.rs"
    - "darkmatter/lib/src/findings/report.rs"
    - "darkmatter/lib/src/findings/sink.rs"
    - "darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs"
    - "darkmatter/lib/src/markdown/compose/context/report.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/expression/mod.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/schema_validation.rs"
    - "darkmatter/lib/src/markdown/compose/transclusion/section_site.rs"
    - "darkmatter/lib/src/markdown/compose/transclusion/types.rs"
    - "darkmatter/lib/src/markdown/compose/unknown_identifiers.rs"
    - "darkmatter/lib/src/markdown/mod.rs"
    - "darkmatter/lib/src/markdown/reference/graph.rs"
    - "darkmatter/lib/src/markdown/reference/report.rs"
    - "darkmatter/lib/src/markdown/reference/types.rs"
    - "darkmatter/lib/src/markdown/reference/validate.rs"
    - "darkmatter/lib/src/markdown/types.rs"
    - "darkmatter/lib/tests/l1/diagnostic_entry.rs"
    - "darkmatter/lib/tests/l1/diagnostic_excerpts.rs"
    - "darkmatter/lib/tests/l1/diagnostic_projection.rs"
    - "darkmatter/lib/tests/l1/findings.rs"
    - "darkmatter/lib/tests/l1/findings_portable_paths.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/reference_report.rs"
    - "darkmatter/lib/tests/l1/report_diagnostics.rs"
    - "darkmatter/lib/tests/l1/shared_diagnostics.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_empty_body_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap"
    - "just/devops.just"
documentation:
    - ".claude/skills/biscuit-terminal/components.md"
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/claudine/architecture.md"
    - ".claude/skills/darkmatter/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/rust-testing/l2-tests.md"
    - "biscuit-terminal/docs/components/status.md"
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/configuration.md"
    - "claudine/docs/topics/error-architecture.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "claudine/docs/topics/schemas.md"
    - "claudine/docs/use-skills/use-claudine/cli.md"
    - "claudine/docs/use-skills/use-claudine/composition.md"
    - "claudine/docs/use-skills/use-claudine/sequences.md"
    - "darkmatter/docs/cli/clean.md"
    - "darkmatter/docs/cli/compose.md"
    - "darkmatter/docs/cli/graph.md"
    - "darkmatter/docs/cli/index.md"
    - "darkmatter/docs/cli/render.md"
    - "darkmatter/docs/cli/schema.md"
    - "darkmatter/docs/cli/validate.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/docs/errors/composition-problems.md"
    - "darkmatter/docs/errors/file-reference-failures.md"
    - "darkmatter/docs/errors/message-standard.md"
    - "darkmatter/docs/inline/call-check.md"
    - "darkmatter/docs/topics/schemas/schema-triggers.md"
    - "darkmatter/docs/use-skills/use-darkmatter/cli.md"
    - "darkmatter/docs/use-skills/use-darkmatter/library.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery-after.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/implementation-log.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/plan.md"
    - "darkmatter/features/2026-11-30-one-error-renderer/spec.md"
completed-phase: 2
implemented: true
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
    - Corpus case 01 initially prompted removal of the message's path and key escaping. That changed published data values and was repaired after review 1: `unknown_identifiers::message` again uses `Prose::escape_text`, the unit test is `message_preserves_the_published_path_and_key_escaping`, and the message standard documents this legacy exception. Review correction (2026-12-03): the former statement that the message now kept paths and keys verbatim no longer described the implementation, and removing those escapes violated the spec's field-value compatibility requirement. Review 2 reran the four-format message compatibility test and Claudine's dry-run JSON regression successfully; entries retain the escaped message and show the unescaped path on the location line.
    - Rerun, with `compose_unknown_identifiers` added: 93/93.
- Gates (no subagent running):
    - `darkmatter`: `just test` passed 19351, 10 skipped, none at or above 5.0 s. `just lint` passed, and again after the Windows fix. The implementation run recorded `just test-l2 level2_reference_report::` as passing 8/8; see the dated review correction below for the indexed-color failure. `just check-tier-coverage darkmatter biscuit-terminal biscuit-file` (repository root) stranded 0.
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

The restarted full gate reached 12,868 tests: one empty-body location assertion failed (`line 5: review` versus the record's existing `review (line 5)` wording), reproduced by its exact rerun. All original conditional cause, hint, exit, and no-launch checks remain. Two loaded timings cleared individually before any wider follow-up: unknown-task near-miss 7.377 → 3.139 s; bounded group frames 5.891 → 2.698 s. Host load was 28.83/23.98/17.93 at the full run's end and 23.13/23.15/17.91 after isolated measurements (16 cores). Both full-run times are below the loaded 10 s ceiling; no test at or above 10 s is being excused.

Concurrent Git-state change: while validation was running, another process staged the work and created Phase 2 implementation/progress commits (including `96704cf5e`). This agent ran no staging or commit command and leaves that index/history untouched. File inventories now compare with the Phase 1 closing commit `b67e96f85`, including additions since that commit, so external commits cannot truncate the requested phase-wide inventory. The pre-existing unrelated directory remains outside this implementation.

The full Claudine gate completed: 16,597 assertions passed, 16 existing ignores. Host load rose through 35.86, 42.74, 43.29, 44.80, 48.06, 51.62, and 52.95 on Sniff-confirmed 16 logical/physical cores. There were 422 timings from 5.0 to 7.559 s, none at the loaded 10 s ceiling. They are not yet cleared. Their exact names are selected in batches of at most 150 through canonical `just test-slice`, with `--test-threads=1`: nextest starts each fresh test process alone, so this measures every outlier without concurrent test load while avoiding repeated build/list setup. No selection, deadline, tier, or slow threshold is weakened; later gates remain stopped until all isolated measurements are at most 5 s.

### Claudine full gate and isolated timing clearance

`just test` passed 16,597 tests (16 existing ignores). All 422 loaded-run timings cleared in three canonical slices of 150, 150, and 122 exact names, each with `--test-threads=1`; every test ran alone in its own nextest process. Maximum full-run outlier: 7.559 s; maximum isolated measurement: 3.676 s. Load fell to 2.28–5.08 during isolation. No timeout, tier, test selection, assertion, or 10 s ceiling was weakened. The following table records every clearance.

| Package / test | Full run (s) | Isolated (s) |
| --- | ---: | ---: |
| `claudine::doctor::registration::tests::an_invalid_member_with_an_updated_digest_is_an_error::case_1_schema_library` | 5.197 | 3.020 |
| `claudine::claudine_schemas::container_loop_schema_shapes` | 5.674 | 2.692 |
| `claudine::claudine_schemas::group_leg_sequence_cancelled_rejects_forbidden_actions` | 6.966 | 3.154 |
| `claudine::claudine_schemas::group_cancelled_rejects_forbidden_actions` | 7.428 | 3.182 |
| `claudine::claudine_schemas::nested_sequence_child_cancelled_rejects_forbidden_actions` | 6.706 | 3.177 |
| `claudine::claudine_schemas::task_when_schema_shapes` | 5.306 | 2.592 |
| `claudine::claudine_schemas::task_cancelled_rejects_forbidden_actions` | 6.475 | 3.187 |
| `claudine::sequence_schema::every_container_level_is_typed` | 5.076 | 2.364 |
| `claudine::sequence_schema::sequence_declarations_are_typed_alike_on_disk_and_embedded` | 5.020 | 2.625 |
| `claudine::sequence_schema::task_references_refuse_a_scalar_and_accept_reference_text` | 5.271 | 2.342 |
| `claudine-cli::compose_initialize_staged_boot::early_catch_shells_cannot_run_or_enable_another_catch_shell::an_adopted_proxy_target` | 5.029 | 2.220 |
| `claudine-cli::current_pid::shell_approval_boundary::agent_pid::later_sequence_task` | 5.348 | 2.373 |
| `claudine-cli::current_pid::shell_approval_boundary::agent_pid::sequence_start_event` | 5.194 | 2.375 |
| `claudine-cli::doctor::a_changed_bundle_darkmatter_refuses_is_a_fixable_error_in_json_and_is_left_without_fix` | 5.588 | 2.808 |
| `claudine-cli::doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_the_human_report_and_is_left_without_fix` | 6.002 | 2.800 |
| `claudine-cli::doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | 6.144 | 2.677 |
| `claudine-cli::dry_run_body_mode::a_group_with_a_failed_start_cannot_register_the_earlier_write_back` | 5.010 | 2.144 |
| `claudine-cli::dry_run_body_mode::a_prompt_file_accepts_the_suggested_provider_flag_or_its_own_mapping` | 5.426 | 2.710 |
| `claudine-cli::dry_run_body_mode::admitted_group_of_inline_sequence_registers` | 5.054 | 2.146 |
| `claudine-cli::dry_run_body_mode::admitted_selected_catalog_group_registers` | 5.448 | 2.526 |
| `claudine-cli::dry_run_body_mode::admitted_group_of_referenced_sequence_registers` | 6.167 | 2.623 |
| `claudine-cli::dry_run_body_mode::admitted_group_from_whole_root_reference_registers` | 6.544 | 2.518 |
| `claudine-cli::dry_run_body_mode::admitted_standalone_task_group_registers` | 5.404 | 2.810 |
| `claudine-cli::dry_run_body_mode::competing_groups_with_chained_registration` | 5.319 | 2.193 |
| `claudine-cli::dry_run_body_mode::graph_refusal_before_groups_stays_primary` | 5.009 | 2.121 |
| `claudine-cli::dry_run_body_mode::nested_group_preserves_conflict_order` | 5.140 | 2.114 |
| `claudine-cli::dry_run_body_mode::referenced_group_conflict_precedes_competing_group` | 5.613 | 2.508 |
| `claudine-cli::dry_run_body_mode::referenced_sequence_preserves_conflict_order` | 5.347 | 2.542 |
| `claudine-cli::dry_run_body_mode::referenced_registering_group_respects_capacity` | 6.112 | 2.770 |
| `claudine-cli::dry_run_body_mode::rejected_group_from_whole_root_reference_does_not_register` | 5.733 | 2.737 |
| `claudine-cli::dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register` | 5.643 | 2.807 |
| `claudine-cli::dry_run_body_mode::rejected_selected_catalog_group_does_not_register` | 5.899 | 2.770 |
| `claudine-cli::dry_run_body_mode::removed_external_group_grammar_does_not_register` | 6.231 | 2.866 |
| `claudine-cli::dry_run_body_mode::rejected_standalone_task_group_does_not_register` | 6.991 | 3.207 |
| `claudine-cli::dry_run_body_mode::selected_catalog_group_conflict_precedes_competing_group` | 5.609 | 2.763 |
| `claudine-cli::dry_run_body_mode::valid_group_from_expression_rows_registers` | 5.096 | 2.386 |
| `claudine-cli::dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | 6.307 | 2.995 |
| `claudine-cli::dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | 7.559 | 3.676 |
| `claudine-cli::dry_run_body_sections::a_section_expression_reads_the_rewritten_key_at_the_body_turn` | 5.469 | 2.724 |
| `claudine-cli::dry_run_body_sections::append_leaves_the_body_unchecked_and_rehearses_its_known_section` | 5.290 | 2.669 |
| `claudine-cli::dry_run_body_sections::earlier_group_finalize_adds_section` | 5.241 | 2.798 |
| `claudine-cli::dry_run_body_sections::earlier_group_success_adds_section` | 5.382 | 2.787 |
| `claudine-cli::dry_run_body_sections::earlier_sequence_success_adds_section` | 5.163 | 2.776 |
| `claudine-cli::dry_run_body_sections::earlier_sequence_finalize_adds_section` | 5.369 | 2.657 |
| `claudine-cli::dry_run_body_sections::entry_adds_epilogue` | 5.367 | 2.711 |
| `claudine-cli::dry_run_body_sections::entry_adds_prologue` | 5.283 | 2.688 |
| `claudine-cli::dry_run_body_sections::entry_appends_body` | 5.043 | 2.563 |
| `claudine-cli::dry_run_body_sections::entry_appends_body_via_dot` | 5.558 | 2.604 |
| `claudine-cli::dry_run_body_sections::entry_replaces_missing_prologue` | 5.064 | 2.533 |
| `claudine-cli::dry_run_body_sections::entry_merges_literal_section` | 5.944 | 2.872 |
| `claudine-cli::dry_run_body_sections::entry_replaces_blank` | 5.771 | 2.752 |
| `claudine-cli::dry_run_body_sections::entry_replaces_old_text` | 5.743 | 2.643 |
| `claudine-cli::dry_run_body_sections::group_start_adds_section` | 5.414 | 2.552 |
| `claudine-cli::dry_run_body_sections::prompt_success_adds_section` | 5.309 | 2.671 |
| `claudine-cli::dry_run_body_sections::root_start_adds_section` | 5.677 | 2.479 |
| `claudine-cli::dry_run_body_sections::task_file_references_rewritten_sequence` | 6.493 | 3.155 |
| `claudine-cli::dry_run_check::an_unknown_task_field_offers_its_near_miss` | 6.676 | 3.014 |
| `claudine-cli::dry_run_check::unavailable_work_reports_one_status_per_unread_container` | 5.574 | 2.547 |
| `claudine-cli::dry_run_check::unavailable_work_keeps_prompt_checks_at_the_task_occurrence` | 6.642 | 2.810 |
| `claudine-cli::dry_run_check::unavailable_work_keeps_the_sibling_of_a_refused_task_file_child` | 6.407 | 2.994 |
| `claudine-cli::dry_run_check::unavailable_work_describes_referenced_shells_and_effects_without_dispatch` | 7.048 | 3.223 |
| `claudine-cli::dry_run_collection_deferrals::a_filter_beside_an_unrelated_write_composes` | 5.777 | 2.820 |
| `claudine-cli::dry_run_collection_deferrals::a_filter_over_a_source_an_earlier_task_writes_is_not_checked` | 5.422 | 2.694 |
| `claudine-cli::dry_run_collection_deferrals::a_filter_gate_reading_outputs_is_not_checked` | 6.002 | 2.752 |
| `claudine-cli::dry_run_collection_deferrals::a_filter_predicate_reading_outputs_is_not_checked` | 5.924 | 2.705 |
| `claudine-cli::dry_run_collection_deferrals::a_filter_predicate_reading_the_position_composes` | 5.861 | 2.689 |
| `claudine-cli::dry_run_collection_deferrals::a_map_beside_an_unrelated_write_composes` | 5.267 | 2.748 |
| `claudine-cli::dry_run_collection_deferrals::a_map_gate_reading_outputs_is_not_checked` | 5.673 | 2.715 |
| `claudine-cli::dry_run_collection_deferrals::a_map_transform_reading_the_position_composes` | 5.322 | 2.735 |
| `claudine-cli::dry_run_collection_deferrals::a_map_over_a_source_an_earlier_task_writes_is_not_checked` | 5.662 | 2.711 |
| `claudine-cli::dry_run_collection_deferrals::a_map_transform_reading_outputs_is_not_checked` | 6.152 | 2.755 |
| `claudine-cli::dry_run_collection_deferrals::a_page_block_inside_a_map_reading_outputs_is_not_checked` | 6.036 | 2.720 |
| `claudine-cli::dry_run_collection_deferrals::effectful::an_effectful_callback_in_a_sequence_inline_prompt_is_not_checked` | 5.147 | 2.512 |
| `claudine-cli::dry_run_collection_deferrals::inline_item_binding::a_sequence_inline_prompt_map_reading_its_item_is_not_an_undeclared_read` | 6.061 | 2.777 |
| `claudine-cli::dry_run_discovery_shapes::a_prompt_task_command_reading_its_own_shell_expansion_is_the_discovery_refusal` | 5.164 | 2.243 |
| `claudine-cli::dry_run_discovery_shapes::pending_section_chained_task_keeps_its_scope` | 5.119 | 2.286 |
| `claudine-cli::dry_run_dropped_optionals::a_referenced_documents_body_step_refuses_its_invalid_optional` | 5.412 | 2.443 |
| `claudine-cli::dry_run_dropped_optionals::a_sequence_root_drops_its_own_invalid_optional` | 5.048 | 2.526 |
| `claudine-cli::dry_run_dropped_optionals::an_inline_prompt_task_refuses_its_documents_invalid_optional` | 5.489 | 2.427 |
| `claudine-cli::dry_run_duration_flags::sequence::valid_durations` | 5.474 | 2.473 |
| `claudine-cli::dry_run_group_scope::a_body_interpolation_of_group_is_unchecked` | 5.055 | 2.350 |
| `claudine-cli::dry_run_group_scope::a_bracket_read_outside_any_group_is_refused_by_both` | 5.189 | 2.238 |
| `claudine-cli::dry_run_group_scope::a_frontmatter_value_of_group_is_unchecked` | 5.080 | 2.397 |
| `claudine-cli::dry_run_group_scope::a_catalog_entry_leg_bracket_read_is_conditional` | 6.012 | 2.815 |
| `claudine-cli::dry_run_group_scope::a_catalog_entry_leg_parenthesized_read_is_conditional` | 5.947 | 2.821 |
| `claudine-cli::dry_run_group_scope::a_group_file_leg_dotted_read_is_conditional` | 5.351 | 2.791 |
| `claudine-cli::dry_run_group_scope::a_group_file_leg_parenthesized_read_is_conditional` | 5.323 | 2.859 |
| `claudine-cli::dry_run_group_scope::a_catalog_entry_leg_dotted_read_is_conditional` | 6.524 | 2.856 |
| `claudine-cli::dry_run_group_scope::a_group_file_leg_bracket_read_is_conditional` | 6.250 | 2.820 |
| `claudine-cli::dry_run_group_scope::a_nested_sequence_in_a_leg_dotted_read_is_conditional` | 5.059 | 2.344 |
| `claudine-cli::dry_run_group_scope::a_nested_sequence_in_a_leg_parenthesized_read_is_conditional` | 5.140 | 2.411 |
| `claudine-cli::dry_run_group_scope::a_static_inclusion_guarded_by_group_is_conditional` | 5.039 | 2.392 |
| `claudine-cli::dry_run_group_scope::a_with_input_reading_group_is_known_at_the_tasks_turn` | 5.239 | 2.489 |
| `claudine-cli::dry_run_group_scope::an_inline_group_leg_bracket_read_is_conditional` | 5.255 | 2.481 |
| `claudine-cli::dry_run_group_scope::an_enum_on_a_group_value_draws_no_verdict` | 5.769 | 2.456 |
| `claudine-cli::dry_run_group_scope::an_inline_prompt_on_a_leg_is_conditional` | 5.134 | 2.543 |
| `claudine-cli::dry_run_group_scope::another_topic_is_not_predicted` | 5.054 | 2.280 |
| `claudine-cli::dry_run_group_scope::collections::a_collection_reading_group_launches` | 5.152 | 2.453 |
| `claudine-cli::dry_run_group_scope::collections::filter_sort` | 5.237 | 2.016 |
| `claudine-cli::dry_run_group_scope::named_by_group::a_file_target` | 5.067 | 2.221 |
| `claudine-cli::dry_run_group_scope::named_by_group::a_prologue_target` | 5.068 | 2.294 |
| `claudine-cli::dry_run_independent_references::a_code_target_reading_an_effectful_with_value_is_not_checked` | 5.021 | 2.034 |
| `claudine-cli::dry_run_independent_references::an_empty_body_beside_an_unread_prologue_is_not_proven_empty` | 5.077 | 2.084 |
| `claudine-cli::dry_run_initialized_files::a_referenced_prompts_code_directive_on_an_initialized_file_is_not_checked::generated` | 5.347 | 2.397 |
| `claudine-cli::dry_run_initialized_files::a_referenced_prompts_file_directive_on_an_initialized_file_is_not_checked::generated` | 5.075 | 2.408 |
| `claudine-cli::dry_run_initialized_files::a_referenced_prompts_prologue_on_an_initialized_file_is_not_checked::generated` | 5.123 | 2.516 |
| `claudine-cli::dry_run_initialized_files::a_referenced_prompts_epilogue_on_an_initialized_file_is_not_checked::generated` | 5.804 | 2.371 |
| `claudine-cli::dry_run_initialized_files::a_templated_body_empty_read_is_not_checked::generated` | 5.121 | 2.535 |
| `claudine-cli::dry_run_initialized_files::a_sequence_inline_prompt_inclusion_of_an_initialized_file_is_not_checked::generated` | 5.455 | 2.723 |
| `claudine-cli::dry_run_initialized_files::a_sequence_inline_prompt_inclusion_of_an_initialized_file_is_not_checked::unrelated` | 5.455 | 2.426 |
| `claudine-cli::dry_run_initialized_files::a_templated_catalog_file_leaves_its_task_unchecked::generated` | 5.662 | 2.596 |
| `claudine-cli::dry_run_initialized_files::a_templated_code_directive_is_not_checked::unrelated` | 5.035 | 2.289 |
| `claudine-cli::dry_run_initialized_files::a_templated_data_file_leaves_its_interpolation_unchecked::generated` | 5.243 | 2.433 |
| `claudine-cli::dry_run_initialized_files::a_templated_epilogue_is_not_checked::generated` | 5.307 | 2.420 |
| `claudine-cli::dry_run_initialized_files::a_templated_file_leaves_a_listing_unchecked::generated` | 5.501 | 2.443 |
| `claudine-cli::dry_run_initialized_files::a_templated_file_leaves_a_listing_unchecked::unrelated` | 5.233 | 2.338 |
| `claudine-cli::dry_run_initialized_files::a_templated_frontmatter_read_is_not_checked::generated` | 5.050 | 2.473 |
| `claudine-cli::dry_run_initialized_files::a_templated_frontmatter_read_is_not_checked::unrelated` | 5.549 | 2.362 |
| `claudine-cli::dry_run_initialized_files::a_templated_group_file_leaves_its_task_unchecked::generated` | 5.817 | 2.660 |
| `claudine-cli::dry_run_initialized_files::a_templated_nested_sequence_file_leaves_its_task_unchecked::generated` | 5.300 | 2.423 |
| `claudine-cli::dry_run_initialized_files::a_templated_referenced_prompt_inclusion_is_not_checked::unrelated` | 5.447 | 2.336 |
| `claudine-cli::dry_run_initialized_files::a_templated_schema_file_leaves_the_schema_and_preview_unchecked::generated` | 5.332 | 2.395 |
| `claudine-cli::dry_run_initialized_files::a_templated_schema_file_leaves_the_schema_and_preview_unchecked::unrelated` | 5.332 | 2.283 |
| `claudine-cli::dry_run_initialized_files::a_templated_sequence_inline_prompt_inclusion_is_not_checked::generated` | 5.273 | 2.629 |
| `claudine-cli::dry_run_initialized_files::a_templated_title_read_is_not_checked::generated` | 5.083 | 2.431 |
| `claudine-cli::dry_run_initialized_files::a_templated_task_file_leaves_its_task_unchecked::generated` | 5.840 | 2.676 |
| `claudine-cli::dry_run_initialized_files::an_appended_include_is_not_checked::unrelated` | 5.236 | 2.274 |
| `claudine-cli::dry_run_initialized_files::an_appended_include_is_not_checked::generated` | 5.272 | 2.361 |
| `claudine-cli::dry_run_initialized_files::an_appended_line_leaves_a_data_condition_unchecked::generated` | 5.304 | 2.444 |
| `claudine-cli::dry_run_initialized_files::an_appended_record_leaves_a_data_condition_unchecked::generated` | 5.186 | 2.433 |
| `claudine-cli::dry_run_initialized_files::an_appended_line_leaves_a_data_condition_unchecked::unrelated` | 5.330 | 2.362 |
| `claudine-cli::dry_run_initialized_files::an_appended_root_list_leaves_the_tasks_unchecked::unrelated` | 5.732 | 2.593 |
| `claudine-cli::dry_run_initialized_files::an_ensured_existing_data_file_keeps_the_empty_body_verdict` | 5.123 | 2.308 |
| `claudine-cli::dry_run_initialized_files::an_earlier_tasks_initializer_does_not_create_the_file_before_preflight` | 5.609 | 2.311 |
| `claudine-cli::dry_run_initialized_files::an_ensured_existing_include_keeps_the_empty_body_verdict` | 5.397 | 2.335 |
| `claudine-cli::dry_run_initialized_files::an_existing_appended_prompt_file_leaves_its_task_unchecked` | 5.231 | 2.409 |
| `claudine-cli::dry_run_initialized_files::an_existing_initialized_inclusion_is_checked_as_it_is` | 5.044 | 2.459 |
| `claudine-cli::dry_run_initialized_files::an_existing_initialized_data_file_is_checked_as_it_is` | 5.491 | 2.464 |
| `claudine-cli::dry_run_initialized_files::an_existing_initialized_schema_is_checked_as_it_is` | 5.518 | 2.537 |
| `claudine-cli::dry_run_initialized_files::an_independent_sibling_beside_a_templated_file_is_still_checked` | 5.515 | 2.416 |
| `claudine-cli::dry_run_initialized_files::an_initialized_body_empty_read_is_not_checked::generated` | 5.554 | 2.472 |
| `claudine-cli::dry_run_initialized_files::an_initialized_catalog_file_leaves_its_task_unchecked::generated` | 5.232 | 2.585 |
| `claudine-cli::dry_run_initialized_files::an_initialized_data_file_leaves_its_interpolation_unchecked::generated` | 5.512 | 2.455 |
| `claudine-cli::dry_run_initialized_files::an_initialized_document_leaves_a_frontmatter_condition_unchecked::unrelated` | 5.094 | 2.350 |
| `claudine-cli::dry_run_initialized_files::an_initialized_document_leaves_a_lazy_try_condition_unchecked::unrelated` | 5.034 | 2.359 |
| `claudine-cli::dry_run_initialized_files::an_initialized_document_leaves_a_lazy_try_condition_unchecked::generated` | 5.336 | 2.496 |
| `claudine-cli::dry_run_initialized_files::an_initialized_document_leaves_a_try_frontmatter_condition_unchecked::generated` | 5.623 | 2.481 |
| `claudine-cli::dry_run_initialized_files::an_initialized_flag_file_leaves_the_block_condition_unchecked::generated` | 5.018 | 2.427 |
| `claudine-cli::dry_run_initialized_files::an_initialized_file_leaves_a_listing_unchecked::unrelated` | 5.079 | 2.370 |
| `claudine-cli::dry_run_initialized_files::an_initialized_flag_file_leaves_the_block_condition_unchecked::unrelated` | 5.282 | 2.333 |
| `claudine-cli::dry_run_initialized_files::an_initialized_group_file_leaves_its_task_unchecked::generated` | 5.111 | 2.640 |
| `claudine-cli::dry_run_initialized_files::an_initialized_named_type_import_read_by_validate_schema_is_not_checked::generated` | 5.719 | 2.400 |
| `claudine-cli::dry_run_initialized_files::an_initialized_schema_read_by_validate_schema_is_not_checked::generated` | 5.071 | 2.407 |
| `claudine-cli::dry_run_initialized_files::an_initialized_schema_file_leaves_the_schema_and_preview_unchecked::generated` | 5.280 | 2.443 |
| `claudine-cli::dry_run_initialized_files::an_initialized_schema_read_by_validate_schema_is_not_checked::unrelated` | 5.160 | 2.372 |
| `claudine-cli::dry_run_initialized_files::an_initialized_task_file_leaves_its_task_unchecked::generated` | 6.140 | 2.680 |
| `claudine-cli::dry_run_initialized_files::an_initialized_title_read_is_not_checked::generated` | 5.031 | 2.487 |
| `claudine-cli::dry_run_initialized_files::an_initialized_validated_document_is_not_checked::generated` | 5.348 | 2.441 |
| `claudine-cli::dry_run_initialized_files::an_unresolvable_destination_leaves_a_read_it_cannot_create_refused` | 5.364 | 2.343 |
| `claudine-cli::dry_run_inline_prompt_declarations::sequence_null_leaves_the_chained_prompt_available::case_3_formal_yaml_with_explicit_step` | 5.212 | 2.083 |
| `claudine-cli::dry_run_interactive_session::a_sequence_task_document_interactive_needs_no_model` | 5.098 | 2.393 |
| `claudine-cli::dry_run_interactive_session::a_sequence_task_composing_inline_interactively_is_refused` | 5.465 | 2.493 |
| `claudine-cli::dry_run_interactive_session::a_sequence_task_document_interactive_under_no_interactive_needs_a_model` | 5.189 | 2.290 |
| `claudine-cli::dry_run_interactive_session::a_sequence_task_composing_inline_without_interactive_launches` | 5.574 | 2.649 |
| `claudine-cli::dry_run_interactive_session::a_sequence_task_interactive_with_a_timeout_flag_is_refused` | 5.207 | 2.220 |
| `claudine-cli::dry_run_interactive_session::a_sequence_with_the_interactive_flag_needs_no_model` | 5.274 | 2.410 |
| `claudine-cli::dry_run_interactive_session::model_presence::a_task_with_an_empty_hint_can_use_its_enclosing_model` | 5.105 | 2.391 |
| `claudine-cli::dry_run_interactive_session::model_presence::a_task_without_a_hint_can_use_its_enclosing_model` | 5.024 | 2.461 |
| `claudine-cli::dry_run_interactive_session::model_presence::chained_task::absent` | 5.460 | 2.216 |
| `claudine-cli::dry_run_interactive_session::model_presence::inline_task::populated` | 5.745 | 2.624 |
| `claudine-cli::dry_run_interactive_session::model_presence::inline_task::absent` | 6.250 | 2.384 |
| `claudine-cli::dry_run_later_state::a_body_interpolation_on_the_step_position_passes_both_runs_in_every_spelling::s1` | 5.304 | 2.529 |
| `claudine-cli::dry_run_later_state::a_false_step_position_is_the_proven_empty_body` | 5.155 | 2.508 |
| `claudine-cli::dry_run_later_state::a_frontmatter_value_comparing_the_step_position_passes_in_every_spelling::s1` | 5.091 | 2.555 |
| `claudine-cli::dry_run_later_state::a_body_interpolation_on_the_step_position_passes_both_runs_in_every_spelling::s0` | 5.900 | 2.684 |
| `claudine-cli::dry_run_later_state::a_frontmatter_value_comparing_the_step_position_passes_in_every_spelling::s0` | 5.415 | 2.623 |
| `claudine-cli::dry_run_later_state::a_frontmatter_value_failing_on_an_unbound_step_position_is_refused_by_discovery_in_every_spelling::s0` | 5.132 | 2.360 |
| `claudine-cli::dry_run_later_state::a_body_interpolation_on_the_step_position_passes_both_runs_in_every_spelling::s2` | 5.929 | 2.545 |
| `claudine-cli::dry_run_later_state::a_frontmatter_value_comparing_the_step_position_passes_in_every_spelling::s2` | 5.770 | 2.550 |
| `claudine-cli::dry_run_later_state::a_frontmatter_value_reading_no_host_root_passes::s0` | 5.574 | 2.606 |
| `claudine-cli::dry_run_later_state::a_later_steps_outputs_are_known_only_at_launch` | 5.302 | 2.538 |
| `claudine-cli::dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s1` | 5.258 | 2.515 |
| `claudine-cli::dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s2` | 5.149 | 2.586 |
| `claudine-cli::dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s1` | 5.295 | 2.665 |
| `claudine-cli::dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s2` | 5.785 | 2.527 |
| `claudine-cli::dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s0` | 5.923 | 2.576 |
| `claudine-cli::dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s3` | 6.048 | 2.652 |
| `claudine-cli::dry_run_later_state::a_reference_after_an_unrelated_write_is_checked_before_the_run` | 5.213 | 2.287 |
| `claudine-cli::dry_run_later_state::a_reference_after_a_write_of_its_key_is_still_checked_before_the_run` | 5.663 | 2.284 |
| `claudine-cli::dry_run_later_state::a_reference_on_later_outputs_is_checked_against_the_runs_first_state_in_every_spelling::s2` | 5.644 | 2.317 |
| `claudine-cli::dry_run_later_state::a_reference_on_the_step_position_is_checked_against_the_runs_first_state_in_every_spelling::s0` | 5.131 | 2.316 |
| `claudine-cli::dry_run_later_state::a_reference_on_the_step_position_is_checked_against_the_runs_first_state_in_every_spelling::s1` | 5.314 | 2.333 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_a_false_step_position_is_empty_in_every_spelling::s0` | 5.615 | 2.388 |
| `claudine-cli::dry_run_later_state::a_root_body_step_after_a_tasks_write_of_its_key_is_the_probes_empty_body` | 5.778 | 2.360 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_a_false_step_position_is_empty_in_every_spelling::s1` | 5.672 | 2.372 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_a_false_step_position_is_empty_in_every_spelling::s2` | 5.277 | 2.398 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_a_true_step_position_composes_in_every_spelling::s1` | 5.500 | 2.616 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_a_true_step_position_composes_in_every_spelling::s0` | 5.717 | 2.561 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_later_outputs_is_the_probes_empty_body_in_every_spelling::s0` | 5.226 | 2.381 |
| `claudine-cli::dry_run_later_state::a_root_body_step_on_later_outputs_is_the_probes_empty_body_in_every_spelling::s3` | 5.119 | 2.337 |
| `claudine-cli::dry_run_later_state::a_true_step_position_composes` | 5.377 | 2.557 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_a_false_step_position_is_refused_in_every_spelling::s2` | 5.506 | 2.554 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_a_false_step_position_is_refused_in_every_spelling::s0` | 5.649 | 2.622 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s0` | 5.612 | 2.722 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_a_false_step_position_is_refused_in_every_spelling::s1` | 6.002 | 2.657 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_later_outputs_is_refused_by_discovery_and_not_judged_in_every_spelling::s0` | 5.077 | 2.514 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s2` | 5.774 | 2.806 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s1` | 6.096 | 2.723 |
| `claudine-cli::dry_run_later_state::an_included_frontmatter_value_failing_on_an_unbound_step_position_matches_the_real_run_in_every_spelling::s1` | 5.111 | 2.331 |
| `claudine-cli::dry_run_later_state::an_enum_property_on_later_outputs_is_refused_by_discovery_and_not_judged_in_every_spelling::s3` | 5.421 | 2.491 |
| `claudine-cli::dry_run_later_state::page_block_after_a_write_of_its_key_is_conditional` | 5.223 | 2.512 |
| `claudine-cli::dry_run_later_state::page_block_after_an_unrelated_write_is_the_proven_empty_body` | 5.156 | 2.428 |
| `claudine-cli::dry_run_later_state::schema_after_a_write_of_its_key_is_not_judged` | 5.174 | 2.676 |
| `claudine-cli::dry_run_later_state::with_chain_beside_an_unrelated_write_is_the_proven_constraint` | 5.145 | 2.577 |
| `claudine-cli::dry_run_later_state::with_chain_to_a_written_key_is_known_at_the_tasks_turn` | 5.200 | 2.852 |
| `claudine-cli::dry_run_later_state::schema_after_an_unrelated_write_is_the_proven_constraint` | 5.957 | 2.536 |
| `claudine-cli::dry_run_launch_hints::a_frontmatter_agent_beside_an_unrelated_write_is_refused_in_both_runs` | 5.101 | 2.272 |
| `claudine-cli::dry_run_later_state::with_chain_under_another_name_is_known_at_the_tasks_turn` | 5.528 | 2.651 |
| `claudine-cli::dry_run_later_state::with_literal_beside_an_unrelated_write_is_proven` | 5.570 | 2.758 |
| `claudine-cli::dry_run_launch_identity::decided_at_launch_defers` | 5.211 | 2.360 |
| `claudine-cli::dry_run_launch_identity::chained_task_matches` | 5.307 | 2.365 |
| `claudine-cli::dry_run_launch_identity::probe_inline_agent_matches` | 5.197 | 2.431 |
| `claudine-cli::dry_run_launch_identity::referenced_inline_differing_is_refused_early` | 5.054 | 2.375 |
| `claudine-cli::dry_run_launch_identity::referenced_inline_matching_is_refused_early` | 5.021 | 2.521 |
| `claudine-cli::dry_run_launch_values::controls::a_with_value_is_judged` | 5.172 | 2.358 |
| `claudine-cli::dry_run_launch_values::durations::task_invalid_timeout` | 5.765 | 2.343 |
| `claudine-cli::dry_run_launch_values::durations::task_invalid_step_timeout` | 6.057 | 2.404 |
| `claudine-cli::dry_run_launch_values::durations::task_valid_timeout_launches` | 5.765 | 2.429 |
| `claudine-cli::dry_run_launch_values::failed_preview::chained_task_literal_mode` | 6.045 | 2.364 |
| `claudine-cli::dry_run_launch_values::failed_preview::inline_task_literal_mode` | 6.558 | 2.585 |
| `claudine-cli::dry_run_launch_values::failed_preview::with_mode_is_located_in_the_selected_data_row` | 5.172 | 1.965 |
| `claudine-cli::dry_run_launch_values::failed_preview::nested_body_keeps_its_schema_and_preview_errors` | 6.254 | 2.244 |
| `claudine-cli::dry_run_launch_values::failed_preview::with_mode_is_used` | 5.335 | 2.308 |
| `claudine-cli::dry_run_launch_values::failed_preview::root_owner_does_not_hide_its_childs_schema_refusal` | 6.224 | 2.630 |
| `claudine-cli::dry_run_launch_values::guards::task_no_pattern` | 5.751 | 2.247 |
| `claudine-cli::dry_run_launch_values::independent_timeouts::referenced_inline_warning_leaves_both_launch_refusals` | 5.411 | 2.411 |
| `claudine-cli::dry_run_launch_values::raw_hints::a_tasks_templated_yolo_is_one_row_for_the_composed_value` | 5.308 | 2.380 |
| `claudine-cli::dry_run_launch_values::raw_hints::a_tasks_yolo_from_with_is_its_barriers_schema_verdict` | 5.288 | 2.339 |
| `claudine-cli::dry_run_launch_values::session_mode::a_task_interpolated_interactive_needs_no_model` | 5.052 | 2.359 |
| `claudine-cli::dry_run_launch_values::session_mode::a_task_defaulted_interactive_needs_no_model` | 5.310 | 2.416 |
| `claudine-cli::dry_run_launch_values::session_mode::a_with_value_overrides_a_default` | 5.101 | 2.316 |
| `claudine-cli::dry_run_launch_values::session_mode::the_no_interactive_flag_overrides_a_default` | 5.111 | 2.406 |
| `claudine-cli::dry_run_missing_inputs::a_referenced_task_names_the_file_that_accepts_its_missing_input` | 5.835 | 2.848 |
| `claudine-cli::dry_run_root_independent::authored_identity_mixed_nested_shape_and_schema` | 6.088 | 2.823 |
| `claudine-cli::dry_run_root_independent::authored_identity_two_nested_occurrences_keep_their_own_body_error` | 5.086 | 2.195 |
| `claudine-cli::dry_run_root_independent::body_divisor_alone` | 5.009 | 2.308 |
| `claudine-cli::dry_run_root_independent::inline_both` | 5.235 | 2.476 |
| `claudine-cli::dry_run_root_independent::inline_include_alone` | 5.042 | 2.428 |
| `claudine-cli::dry_run_root_independent::inline_divisor_alone` | 5.487 | 2.397 |
| `claudine-cli::dry_run_root_independent::owner_alone` | 5.152 | 2.176 |
| `claudine-cli::dry_run_root_independent::owner_and_task_include` | 5.347 | 2.204 |
| `claudine-cli::dry_run_root_independent::owner_fixed` | 5.234 | 2.362 |
| `claudine-cli::dry_run_root_independent::task_include_alone` | 5.440 | 2.281 |
| `claudine-cli::dry_run_root_probe::kind_task_file::nonzero_completes` | 5.323 | 2.711 |
| `claudine-cli::dry_run_schema_key_occurrences::a_consumed_authored_key_supplies_the_prompt_without_unsafe_advice` | 5.010 | 2.812 |
| `claudine-cli::dry_run_schema_key_occurrences::a_failed_occurrence_does_not_make_the_next_one_a_cycle` | 5.394 | 2.875 |
| `claudine-cli::dry_run_schema_key_occurrences::a_selected_catalog_entrys_keys_are_reported_at_their_occurrence` | 5.028 | 2.407 |
| `claudine-cli::dry_run_schema_key_occurrences::closed_json5_catalog_leg` | 5.234 | 2.370 |
| `claudine-cli::dry_run_schema_key_occurrences::closed_json5_task` | 5.068 | 2.639 |
| `claudine-cli::dry_run_schema_key_occurrences::closed_json5_group_leg` | 5.362 | 2.301 |
| `claudine-cli::dry_run_schema_key_occurrences::closed_json_group_leg` | 5.356 | 2.327 |
| `claudine-cli::dry_run_schema_key_occurrences::closed_json_task` | 5.443 | 2.767 |
| `claudine-cli::dry_run_schema_key_occurrences::inline_yaml_sequences_advise_as_their_referenced_equivalents` | 5.039 | 2.333 |
| `claudine-cli::dry_run_schema_key_occurrences::markdown_catalog_keys::live_keeps_shared_keys_and_original_refusal` | 5.959 | 2.772 |
| `claudine-cli::dry_run_schema_key_occurrences::markdown_group_keys::live_keeps_shared_keys_and_original_refusal` | 5.954 | 2.658 |
| `claudine-cli::dry_run_schema_key_occurrences::markdown_task_keys::live_keeps_shared_keys_and_original_refusal` | 6.693 | 2.981 |
| `claudine-cli::dry_run_schema_key_occurrences::selecting_rows_excludes_the_formal_list_at_the_same_ordinal` | 5.463 | 2.485 |
| `claudine-cli::dry_run_shared_observations::one_open_per_source::referenced_sequence_files_reached_once_are_opened_once` | 5.691 | 2.486 |
| `claudine-cli::dry_run_shared_observations::one_open_per_source::referenced_sequence_files_reached_twice_are_opened_once` | 5.885 | 2.597 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::finalize::matching` | 5.665 | 2.899 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::initialize::unrelated` | 5.533 | 2.814 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_sequence_file_reads_its_entry_events::start::unrelated` | 5.041 | 2.326 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::initialize::matching` | 6.375 | 2.913 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_sequence_file_reads_its_entry_events::start::matching` | 5.134 | 2.499 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_sequence_file_reads_its_entry_events::finalize` | 5.521 | 2.381 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::start::unrelated` | 5.905 | 2.831 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_sequence_file_reads_its_entry_events::initialize::matching` | 5.608 | 2.486 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::success::unrelated` | 5.857 | 2.838 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::success::matching` | 6.028 | 2.892 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_sequence_file_reads_its_entry_events::initialize::unrelated` | 5.584 | 2.434 |
| `claudine-cli::dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::start::matching` | 6.720 | 2.887 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::finalize` | 6.752 | 3.041 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::initialize::matching` | 6.254 | 3.139 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::initialize::unrelated` | 6.163 | 3.070 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_an_inline_list_reads_its_entry_events::initialize::matching` | 5.575 | 2.406 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::success` | 6.389 | 3.141 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching` | 6.772 | 3.185 |
| `claudine-cli::dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::unrelated` | 6.912 | 3.049 |
| `claudine-cli::dry_run_task_turn_writes::a_containers_start_write_leaves_a_childs_with_value_unchecked::matching` | 5.256 | 2.440 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::initialize::matching` | 5.644 | 2.971 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::finalize::unrelated` | 5.808 | 2.884 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::start::matching` | 5.853 | 2.860 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::finalize::matching` | 6.095 | 2.873 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::initialize::unrelated` | 6.023 | 2.818 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::success::unrelated` | 5.489 | 2.823 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::success::matching` | 6.220 | 2.892 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_catalog_entry_reads_its_entry_events::finalize` | 5.198 | 2.751 |
| `claudine-cli::dry_run_task_turn_writes::a_group_file_s_events_reach_the_following_sibling::start::unrelated` | 6.618 | 2.835 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_catalog_entry_reads_its_entry_events::initialize::matching` | 6.138 | 2.921 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_catalog_entry_reads_its_entry_events::initialize::unrelated` | 5.596 | 2.729 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_catalog_entry_reads_its_entry_events::start::unrelated` | 5.455 | 2.901 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_catalog_entry_reads_its_entry_events::start::matching` | 6.682 | 2.891 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_group_file_reads_its_entry_events::finalize` | 5.744 | 2.795 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_group_file_reads_its_entry_events::initialize::unrelated` | 5.569 | 2.755 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_group_file_reads_its_entry_events::start::unrelated` | 5.466 | 2.763 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_group_file_reads_its_entry_events::start::matching` | 5.848 | 2.902 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_catalog_entry_reads_its_entry_events::success` | 6.527 | 2.903 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_group_file_reads_its_entry_events::initialize::matching` | 6.445 | 2.845 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_group_file_reads_its_entry_events::success` | 5.826 | 2.844 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::finalize` | 5.784 | 3.221 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::initialize::matching` | 6.714 | 3.223 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::initialize::unrelated` | 7.054 | 3.111 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::start::unrelated` | 6.208 | 3.044 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::start::matching` | 6.748 | 3.144 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::success` | 6.136 | 3.182 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_an_inline_group_reads_its_entry_events::initialize::unrelated` | 5.088 | 2.292 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_an_inline_group_reads_its_entry_events::success` | 5.027 | 2.331 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_an_inline_group_reads_its_entry_events::initialize::matching` | 5.676 | 2.458 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_an_inline_group_reads_its_entry_events::start::unrelated` | 5.417 | 2.375 |
| `claudine-cli::dry_run_task_turn_writes::a_leg_of_an_inline_group_reads_its_entry_events::start::matching` | 5.691 | 2.450 |
| `claudine-cli::dry_run_task_turn_writes::a_missing_static_inclusion_beside_repeated_bindings_refuses_before_any_task` | 5.467 | 2.368 |
| `claudine-cli::dry_run_task_turn_writes::a_reader_before_its_writer_keeps_its_verdict` | 5.105 | 2.237 |
| `claudine-cli::dry_run_task_turn_writes::a_prompts_success_write_reaches_the_following_sibling::matching` | 5.516 | 2.568 |
| `claudine-cli::dry_run_task_turn_writes::a_repeated_agent_after_a_root_initialize_write_is_decided_at_launch::matching` | 5.243 | 2.493 |
| `claudine-cli::dry_run_task_turn_writes::a_root_finalize_write_does_not_reach_its_reader` | 5.198 | 2.332 |
| `claudine-cli::dry_run_task_turn_writes::a_root_initialize_write_leaves_the_first_reader_unchecked::matching` | 5.309 | 2.411 |
| `claudine-cli::dry_run_task_turn_writes::a_root_success_write_does_not_reach_its_reader` | 5.031 | 2.348 |
| `claudine-cli::dry_run_task_turn_writes::a_root_start_write_leaves_the_first_reader_unchecked::unrelated` | 5.347 | 2.293 |
| `claudine-cli::dry_run_task_turn_writes::a_sequence_file_s_events_reach_the_following_sibling::finalize::unrelated` | 5.138 | 2.383 |
| `claudine-cli::dry_run_task_turn_writes::a_sequence_file_s_events_reach_the_following_sibling::start::matching` | 5.981 | 2.518 |
| `claudine-cli::dry_run_task_turn_writes::a_sequence_prompt_reading_a_rewritten_document_is_not_checked::unrelated` | 5.100 | 2.294 |
| `claudine-cli::dry_run_task_turn_writes::a_sequence_prompt_reading_a_rewritten_document_is_not_checked::matching` | 5.187 | 2.421 |
| `claudine-cli::dry_run_task_turn_writes::a_sequence_file_s_events_reach_the_following_sibling::success::matching` | 5.502 | 2.502 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::finalize::unrelated` | 6.503 | 3.192 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::initialize::matching` | 6.661 | 3.270 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::finalize::matching` | 7.297 | 3.214 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::start::unrelated` | 6.297 | 3.152 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::initialize::unrelated` | 6.758 | 3.051 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::start::matching` | 6.569 | 3.225 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::success::matching` | 6.470 | 3.198 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::initialize::matching` | 5.851 | 3.305 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::success::unrelated` | 6.462 | 3.102 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::initialize::unrelated` | 5.825 | 3.085 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::finalize::unrelated` | 6.712 | 3.124 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::start::unrelated` | 6.329 | 3.109 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::finalize::matching` | 7.141 | 3.174 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::start::matching` | 6.939 | 3.203 |
| `claudine-cli::dry_run_task_turn_writes::a_writer_inside_a_group_reaches_the_following_sibling::unrelated` | 5.087 | 2.360 |
| `claudine-cli::dry_run_task_turn_writes::a_writer_inside_a_nested_sequence_reaches_the_following_sibling::matching` | 5.261 | 2.409 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::success::unrelated` | 6.405 | 3.081 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::chained_block::matching` | 5.689 | 2.621 |
| `claudine-cli::dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::success::matching` | 7.307 | 3.267 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::in_parentheses::unrelated` | 5.061 | 2.352 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::enum_input::matching` | 6.020 | 2.639 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::in_parentheses::matching` | 5.703 | 2.615 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::inline_block::unrelated` | 5.020 | 2.615 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::inline_block::matching` | 5.737 | 2.690 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::other_prompt::matching` | 5.383 | 2.660 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::other_prompt::unrelated` | 5.248 | 2.420 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::renamed_field::matching` | 5.643 | 2.690 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::renamed_field::unrelated` | 5.504 | 2.403 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::same_prompt::matching` | 5.833 | 2.697 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::two_bindings_in_one_task::matching` | 5.190 | 2.524 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::two_bindings_in_one_task::unrelated` | 5.104 | 2.329 |
| `claudine-cli::dry_run_task_turn_writes::after_a_root_initialize_write::unrelated_second_path` | 5.530 | 2.526 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::chained_block::unrelated` | 5.243 | 2.418 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::chained_block::matching` | 5.831 | 2.604 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::enum_input::matching` | 5.704 | 2.659 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::in_parentheses::matching` | 5.477 | 2.697 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::other_prompt::matching` | 5.071 | 2.714 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::same_prompt::matching` | 5.166 | 2.646 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::two_bindings_in_one_task::unrelated` | 5.018 | 2.329 |
| `claudine-cli::dry_run_task_turn_writes::after_a_task_write::unrelated_second_path` | 5.475 | 2.548 |
| `claudine-cli::dry_run_task_turn_writes::an_agent_after_the_same_input_after_a_root_initialize_write_is_decided_at_launch::matching` | 5.822 | 2.675 |
| `claudine-cli::dry_run_task_turn_writes::an_agent_after_the_same_input_in_one_task_is_decided_at_launch::matching` | 5.333 | 2.387 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_append_leaves_a_later_inclusion_unchecked::matching` | 5.381 | 2.406 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_append_leaves_a_later_inclusion_unchecked::unrelated` | 5.523 | 2.301 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_ensured_file_leaves_a_later_existence_check_unchecked::unrelated` | 5.059 | 2.309 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_record_leaves_a_later_data_check_unchecked::matching` | 5.278 | 2.434 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_record_leaves_a_later_data_check_unchecked::unrelated` | 5.036 | 2.293 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_write_does_not_create_an_inclusion_before_preflight` | 5.056 | 2.298 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_write_leaves_a_later_inline_prompt_unchecked::matching` | 5.503 | 2.585 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_write_leaves_a_later_inline_prompt_unchecked::unrelated` | 5.213 | 2.514 |
| `claudine-cli::dry_run_task_turn_writes::an_earlier_write_leaves_a_later_with_value_unchecked::matching` | 5.481 | 2.426 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_group_s_events_reach_the_following_sibling::finalize::matching` | 5.131 | 2.479 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_group_s_events_reach_the_following_sibling::finalize::unrelated` | 5.172 | 2.370 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_group_s_events_reach_the_following_sibling::initialize::unrelated` | 5.141 | 2.301 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_group_s_events_reach_the_following_sibling::start::matching` | 5.307 | 2.448 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_group_s_events_reach_the_following_sibling::success::matching` | 5.492 | 2.460 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_group_s_loop_gate_reaches_the_following_sibling::gate::unrelated` | 5.138 | 2.360 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_list_s_events_reach_the_following_sibling::initialize::matching` | 5.412 | 2.437 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_list_s_events_reach_the_following_sibling::initialize::unrelated` | 5.052 | 2.380 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_list_s_events_reach_the_following_sibling::success::unrelated` | 5.159 | 2.388 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_list_s_loop_gate_reaches_the_following_sibling::gate::unrelated` | 5.113 | 2.357 |
| `claudine-cli::dry_run_task_turn_writes::an_inline_list_s_loop_gate_reaches_the_following_sibling::gate::matching` | 5.577 | 2.526 |
| `claudine-cli::dry_run_with_defects::invalid_arity_in_with_is_located` | 5.132 | 2.214 |
| `claudine-cli::dry_run_with_defects::with_can_read_a_value_changed_by_an_earlier_step` | 5.104 | 2.425 |
| `claudine-cli::dry_run_with_defects::with_is_not_evaluated_on_a_skipped_step` | 5.187 | 2.482 |
| `claudine-cli::dry_run_with_defects::with_can_read_a_file_created_by_an_earlier_step` | 6.134 | 2.463 |
| `claudine-cli::error_guards::production_sources_pass_every_scan_backed_guard` | 5.158 | 2.476 |
| `claudine-cli::guarded_shell_values::a_false_task_guard_does_not_fail_the_late_value_barrier` | 5.503 | 2.642 |
| `claudine-cli::initialize_state_matrix::an_assigned_value_a_schema_declares_is_judged_at_launch` | 5.797 | 1.520 |
| `claudine-cli::initialize_state_matrix::compose_file_without_initialize` | 5.003 | 1.323 |
| `claudine-cli::initialize_state_matrix::inline_file_after_an_unrelated_set` | 5.225 | 1.506 |
| `claudine-cli::initialize_state_matrix::inline_file_after_appending_to_it` | 5.139 | 1.468 |
| `claudine-cli::initialize_state_matrix::inline_prologue_after_appending_to_it` | 5.554 | 1.494 |
| `claudine-cli::initialize_state_matrix::inline_prologue_after_creating_it` | 6.248 | 1.525 |
| `claudine-cli::initialize_state_matrix::inline_tolerated_file_after_a_set` | 5.595 | 1.509 |
| `claudine-cli::initialize_state_matrix::inline_tolerated_file_after_creating_it` | 6.065 | 1.475 |
| `claudine-cli::initialize_state_matrix::loop_compose_file_after_a_set` | 5.235 | 1.440 |
| `claudine-cli::initialize_state_matrix::loop_compose_file_after_an_unrelated_set` | 5.491 | 1.457 |
| `claudine-cli::initialize_state_matrix::loop_compose_tolerated_file_after_a_set` | 5.132 | 1.456 |
| `claudine-cli::initialize_state_matrix::loop_inline_file_after_a_set` | 5.227 | 1.511 |
| `claudine-cli::initialize_state_matrix::sequence_file_after_an_unrelated_set` | 5.509 | 1.359 |
| `claudine-cli::initialize_state_matrix::sequence_file_after_creating_it` | 5.623 | 1.424 |
| `claudine-cli::initialize_state_matrix::sequence_prologue_after_creating_it` | 5.062 | 1.391 |
| `claudine-cli::launch_refusal_blocks::a_required_model_names_the_documents_agent` | 5.100 | 2.344 |
| `claudine-cli::launch_refusal_blocks::sequence_tasks::a_required_model_names_the_task_and_its_prompts_agent` | 5.709 | 2.758 |
| `claudine-cli::launch_refusal_blocks::sequence_tasks::an_interactive_inline_refusal_names_the_sequence_that_set_it` | 5.645 | 2.906 |
| `claudine-cli::launch_refusal_blocks::sequence_tasks::a_provider_tail_mismatch_decided_at_launch_names_the_task` | 6.207 | 2.811 |
| `claudine-cli::section_value_origin::a_referenced_task_with_prologue_is_cited_at_its_supplier` | 5.036 | 2.574 |
| `claudine-cli::section_value_origin::a_task_with_section_is_cited_at_its_supplier` | 6.507 | 3.232 |

A final module-doc pass qualified the new mapper's cross-crate Diagnostic link. The gallery writer now removes rendered line-end padding; its original fixture files remain unchanged, and the final gallery will be regenerated after test execution.

Final integration gates passed: Claudine lint; Darkmatter L1 19,352 pass, 10 existing ignores, none at or above 5 s; Darkmatter lint including Zed's wasm32-wasip2 check; tier coverage for both areas (zero stranded); Darkmatter corpus/reference/render slice 100 pass; Claudine corpus/mapper/walker slice 63 pass; all four detached L2 capture modules 20 pass, including WezTerm auto-detected OSC 8 (0.435 s). The private mux server was cleaned up.

The root `just test biscuit-icon-cli` wrapper failed before test execution: its single specification with `--features image` was split into package words, producing an empty `--package` argument. Verification continues through the same shared canonical runner as `just _test_local_all 'biscuit-icon-cli --features image;'`; the explicit semicolon selects the intended single specification and preserves its declared feature contract. This runner issue does not change product behavior or require broad CI changes.

### Final verification and review artifacts

All required technical work is complete and ready for review. The feature remains active. No formatting, staging, or commit command was run by this agent; the separately observed Git process handled commits during validation.

- Claudine: `just test` 16,597 pass, 16 existing ignores; all loaded timing outliers cleared as recorded above. `just lint` passed, including transport guards and lifecycle documentation checks.
- Darkmatter: `just test` 19,352 pass, 10 existing ignores, no slow tests; `just lint` passed including the Zed WASM target.
- `just check-tier-coverage claudine darkmatter`: zero stranded tests.
- Final Darkmatter compose/render corpus and reference-report slice: 100 pass. Final Claudine corpus, mapper, walker, and actual inline-compose slice: 63 pass. These use the same canonical area builds as their full gates.
- `just test-l2 level2_typed_error_render_capture::`, `level2_invalid_file_reference_capture::`, `level2_malformed_frontmatter_capture::`, and `level2_schema_parse_capture::`: 20 pass through detached tmux/private headless WezTerm; WezTerm auto-detected location-link control executed. Generator selections have no matching capture tests and deliberately run zero; no required capture was skipped. The extra explicit-operation-miss module also passed its two controls earlier.
- Serial downstream checks: `just _test_local_all 'biscuit-icon-cli --features image;'` 99 pass; root `just test biscuit-speaks-cli` 105 pass; root `just test messenger-cli` 133 pass; root `just test playa-cli` 25 pass. None was slow. The root single-feature specification parser failure was bypassed using its same shared canonical runner, as recorded above.
- Guidance contracts: from `tools/`, `BISCUIT_TEST_NARROW='test(=active_ci_authority_matches_the_retirement_contract) | test(=no_reader_facing_document_or_recipe_names_a_retired_ci_entity)' just test`: 2 pass. `test-slice` does not support that area's single-package recipe, so its supported canonical narrowing variable was used.
- The larger downstream packages (`biscuit-terminal-cli`, `messenger`, `research`, `sniff-detection-cli`) contain no references to the changed report APIs; no unrelated suites were run. Claudine contract/generator and Darkmatter CLI/LSP are covered by their area gates.
- Linux evidence is recorded here. The changes retain existing portable path/resolution APIs and add no OS-specific implementation. Cross-OS execution remains with CI.

`corpus/gallery-after.md` was regenerated through the real `md`/`claudine` binaries and isolated fake Goose with the normal `gallery.py` invocation. All twelve cases completed without timeouts. Provider-launch flags and the two pre-existing whole-run color flags match the historical gallery; the migrated diagnostic entries themselves remain plain, as the process tests assert. Existing non-diagnostic run output retains its styling. The coarse gallery classifier now distinguishes a typed error box from a step-status icon, so no migrated document route is labeled a legacy error box. Rendered line-end padding is trimmed, and `git diff b67e96f85 --check` passes. Historical gallery and original Markdown sequence fixtures remain unchanged. Warning dry-run exits and the already-existing models field differ from the older historical capture as described above, without a new implementation change to those contracts.

Both caller-skill publications passed. Claudine publication retains its pre-existing research-summary warnings (`plugins.md` references undeclared `err`; empty `steering.md` is skipped). No required test or lint gate was skipped.

### New or renamed explicit test functions

The declared targets and CI-enabled features were checked by tier coverage and actual execution. Pure record/source ownership checks are F1/L1; shipped CLI behavior and corpus checks are F2/L1; the real-terminal capture modules are F3/L2. Existing controls retain their original fixtures, malformed inputs, provider effects, typed snapshots, and data assertions.

- `claudine/cli/src/output/error_walker/tests.rs::a_document_failure_is_one_entry_and_marked_reported`
- `claudine/cli/src/output/error_walker/tests.rs::a_frontmatter_wrapper_appends_no_yaml_block`
- `claudine/cli/src/output/error_walker/tests.rs::a_runtime_failure_naming_a_prompt_is_not_a_document_failure`
- `claudine/cli/src/output/error_walker/tests.rs::a_step_does_not_repeat_an_early_evaluation_entry`
- `claudine/cli/src/output/error_walker/tests.rs::a_wrapped_parse_failure_reports_darkmatters_record`
- `claudine/cli/src/output/error_walker/tests.rs::schema_parse_block_links_its_file_without_an_appendix`
- `claudine/cli/tests/l1/command_routing.rs::document_entries_stay_plain_on_a_pipe_even_with_force_color`
- `claudine/cli/tests/l1/compose_schema_cli.rs::compose_schema_grammar_error_keeps_its_authored_line_plain_on_a_pipe`
- `claudine/cli/tests/l1/effective_diagnostic_render.rs::an_early_document_entry_precedes_failure_and_finalize_once`
- `claudine/cli/tests/l1/effective_diagnostic_render.rs::inline_document_failure_uses_entries_but_provider_runtime_failure_keeps_its_output`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_01_undeclared_property`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_02_expression_parse_error`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_03_missing_file_transclusion`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_04_missing_prologue`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_05_frontmatter_yaml_syntax`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_06_unterminated_block`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_07_invalid_block_condition`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_08_required_input_missing`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_09_schema_type_mismatch`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_10_sequence_missing_prompt`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_10_sequence_missing_prompt_live`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_11_sequence_with_key_typo`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_11_sequence_with_key_typo_live`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_12_sequence_step_missing_name`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::corpus_12_sequence_step_missing_name_live`
- `claudine/cli/tests/l1/error_renderer_corpus.rs::normalization_joins_wrapped_paths_without_changing_source_lines`
- `claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs::piped_entry_keeps_guidance_without_the_yaml_appendix`
- `claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs::level1_pty_mismatch_draws_an_entry_without_an_unproven_yaml_excerpt`
- `claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs::level2_invalid_file_reference_excerpt_keeps_only_proven_line_in_tmux`
- `claudine/cli/tests/level2/level2_malformed_frontmatter_capture.rs::level2_malformed_frontmatter_renders_source_and_caret_in_tmux`
- `claudine/cli/tests/level2/level2_schema_parse_capture.rs::level2_schema_parse_renders_authored_line_in_tmux`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_childs_schema_failure_never_borrows_a_parent_documents_retained_line`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_drop_locates_native_and_quoted_authored_values_without_opening_a_file`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_dropped_value_is_located_only_when_the_document_wrote_it`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_live_reference_failure_keeps_its_typed_document_remedy_and_resolution_evidence`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_multi_problem_schema_failure_is_one_record_per_problem_in_order`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_prompt_failure_uses_its_retained_source_identity_without_a_caller_context`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_provider_advisory_keeps_its_code_and_authored_task_address`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_raw_schema_missing_input_is_named_by_its_pointer_without_type`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_retained_schema_parse_line_is_shown_without_inventing_a_column`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_sequence_missing_input_keeps_owner_order`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_supplied_prompt_value_names_its_supplier_and_shows_no_excerpt_of_the_document`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_transparent_wrapper_reports_the_failure_it_presents`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_typed_missing_input_matches_the_dry_runs_record_for_the_same_facts`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::a_typed_wrapper_of_a_darkmatter_failure_reports_darkmatters_record`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::an_inline_sequence_mismatch_keeps_the_conflicting_properties_and_sections_guidance`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::an_unreadable_prompt_keeps_its_file_location_without_an_excerpt`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::an_untyped_failure_is_a_defect_and_a_typed_one_keeps_its_claudine_code`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::document_classification_keeps_provider_and_execution_controls_on_their_own_output`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::report_mapping_uses_the_retained_authored_line_after_the_file_is_removed`
- `claudine/lib/src/composition/report_diagnostics/tests.rs::the_shared_warning_projection_keeps_the_message_hint_and_empty_control`
- `darkmatter/lib/tests/l1/diagnostic_excerpts.rs::a_host_fills_only_missing_report_excerpts_without_changing_report_data`

### Existing ignored and tier-excluded tests

These declarations predate this phase; none was newly ignored or retiered. The 16 Claudine ignores are manual performance/spike probes plus the explicitly invoked lookup-child helper. The 10 Darkmatter ignores are three raw measurement harnesses, a login-shell alias test, and six alias/scalar-projection cases awaiting their existing implementation work.

- `claudine/lib/src/pipeline_spike/tests.rs::pipeline_spike_c6_prewarm_batch`
- `claudine/lib/src/pipeline_spike/tests.rs::pipeline_spike_c7_literal_hint_prediction`
- `claudine/lib/src/doctor/path_tests.rs::child_reports_its_lookup`
- `claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs::pipeline_spike_c1_group_leg_state`
- `claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs::pipeline_spike_c3_container_snapshots`
- `claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs::pipeline_spike_a4_group_step`
- `claudine/cli/src/completion/schema_completion/tests/x2_spike.rs::x2_spike_alternative_walks`
- `claudine/cli/tests/l1/completion_perf.rs::perf_compose_empty_partial_meets_target`
- `claudine/cli/tests/l1/completion_perf.rs::perf_compose_long_prefix_meets_target`
- `claudine/cli/tests/l1/completion_perf.rs::perf_inline_compose_empty_partial_meets_target`
- `claudine/cli/tests/l1/completion_perf.rs::perf_enter_compose_partial_meets_target`
- `claudine/cli/tests/l1/compose_ttff_perf.rs::compose_emits_first_stderr_byte_within_budget`
- `claudine/cli/tests/l1/system_prompt_perf_bench.rs::bench_system_prompt_resolution_cold_and_warm`
- `claudine/cli/tests/l1/system_prompt_perf_bench.rs::bench_resolve_and_prepare_step_by_step`
- `claudine/cli/tests/l1/system_prompt_perf_bench.rs::bench_request_topology_probe_and_reuse`
- `claudine/cli/tests/l1/system_prompt_perf_bench.rs::bench_raw_darkmatter_compose_passes`
- `darkmatter/lib/src/markdown/render_tree/code_renderer.rs::f23_code_surface_raw_samples`
- `darkmatter/lib/src/markdown/render_tree/build_context.rs::f35_7_link_policy_raw_samples`
- `darkmatter/lib/src/markdown/compose/shell_expansion/alias.rs::resolve_alias_ll`
- `darkmatter/lib/src/layout/page/tests.rs::f35_6_rhythm_raw_samples`
- `darkmatter/dmls/src/diagnostics/frontmatter.rs::a_malformed_alias_target_is_parsed_once_and_reported_by_the_rejecting_alias`
- `darkmatter/dmls/tests/l1/lsp_session.rs::undeclared_properties_in_block_and_multi_line_expression_values_warn_at_their_own_ranges`
- `darkmatter/dmls/tests/l1/lsp_session.rs::tagged_anchored_and_aliased_expression_values_are_diagnosed_once_where_authored`
- `darkmatter/dmls/tests/l1/lsp_session.rs::an_aliased_dash_separated_key_fix_avoids_the_defining_scalars_quote`
- `darkmatter/dmls/tests/l1/lsp_session.rs::a_dash_separated_key_behind_an_unprovable_alias_offers_no_fix`
- `darkmatter/dmls/tests/l1/lsp_session.rs::aliases_are_analyzed_in_the_definition_the_yaml_parser_resolved`
- `biscuit-speaks/cli/tests/cli_test.rs::real_cli_speaks_with_kokoro_provider` is excluded from L1 by its existing real-resource tier. No real audio service was invoked.

The compiled corpus still names this active feature directory through `include_str!`; a later author-driven move must update those paths. No directory was moved in this phase.

### Review verification correction — 2026-12-03

The earlier L2 result must not be read as evidence that the warning-color assertion accepts both truecolor and indexed-color captures. Review ran the unchanged `just test-l2 level2_reference_report::` recipe and observed seven passing test results and one failure: `level2_entry_color_follows_severity_and_a_hint_wraps_between_words` rejected the warning's `Indexed(208)` foreground. The renderer's warning color is orange; the test's indexed-color predicate accepts yellow palette entries and omits 208. The failed run is recorded in `/tmp/one-error-review-l2-darkmatter.log`.

A diagnostic run with temporary logging, subsequently removed, captured all three severities from the same fixture: warning `Rgb(255, 105, 0)`, info `Rgb(43, 127, 255)`, and error `Rgb(251, 44, 54)`, with each marker matching every body bar. That truecolor run passed; it does not clear the observed indexed-color failure. Its WezTerm-only hyperlink check reported `skipping: requires WezTerm`, so that result is availability-gated rather than executed hyperlink evidence. Details are in `/tmp/one-error-review-l2-palette-full.log`. No production or test source change remains from the diagnostic run. The test defect is recorded in review-1 as R1-F3; this note corrects the scope of the implementation record's verification claim.

### Closing scope and report freshness

After the final gallery and completion metadata were saved, the requested working-tree scope command completed successfully: `packages: [claudine, claudine-cli, test-toolkit, darkmatter, darkmatter-cli]`, `change_class: package`. A separate NUL-safe inventory from the Phase 1 closing commit (`b67e96f85`) produced the same package set, including changes committed by the other process during this session. No required gate was skipped.

The first `just slow-tests fresh` correctly reported that the gallery script, gallery artifact, and three closing Markdown records changed after the last recorded downstream checks. The final freshness refresh uses the same small checks: root `just test playa-cli` and, in `tools`, `BISCUIT_TEST_NARROW='test(=active_ci_authority_matches_the_retirement_contract) | test(=no_reader_facing_document_or_recipe_names_a_retired_ci_entity)' just test`. These refresh the timing snapshot after metadata edits; they do not replace any of the full-area, targeted, terminal, or isolated timing evidence above. Final result files are `/tmp/phase2-closing-playa.log`, `/tmp/phase2-closing-tools.log`, and `/tmp/phase2-closing-fresh.log`.
