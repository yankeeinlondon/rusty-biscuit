---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-11-26-markdown-sequence-states/spec.md"
plan: "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1: []
docs_updated_during_phase_1:
    - claudine/features/2026-11-26-markdown-sequence-states/plan.md
docs_created_during_phase_1:
    - claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
    - claudine/features/2026-11-26-markdown-sequence-states/baseline/capture.sh
    - claudine/features/2026-11-26-markdown-sequence-states/baseline/before/
skills_files_updated_during_phase_1: []
packages:
    - "claudine"
    - "claudine-cli"
    - "darkmatter"
    - "darkmatter-cli"
    - "darkmatter-lsp"
decisions-for-review:
    - |-
      The fleet baseline is stored in the feature folder, under
      `baseline/before/`, with the script that made it
      (`baseline/capture.sh`). The plan allowed either the log or
      "temporary evidence referenced by the log". A temporary folder outside
      the repository would not survive until Phase 5, which reruns the same
      commands and compares. The alternative is to inline everything in this
      log, which would add about 300 KB of JSON and prompt previews to it. If
      the reviewer wants the evidence gone, delete `baseline/` after Phase 5;
      nothing else reads it.
    - |-
      The plan asked for the "ordered task tree, provider selection,
      prompt-source paths, outputs and findings, as exposed by the report".
      The `--dry-run --json` envelope carries only `file`, `outcome`,
      `diagnostics`, and `summary`; a passing fleet has an empty
      `diagnostics` list and shows no tasks. So each fleet also gets a second
      run without `--json`. Its stderr report (`*.report.txt`) holds the
      counts, and its stdout (`*.preview.txt`) holds every task's composed
      prompt in task order. Together these are the ordered task record.
      Providers appear in the JSON only when they are a finding. Phase 5 can
      compare all four files. Adding a task tree to the JSON envelope instead
      would have changed behavior in a baseline-only phase.
    - |-
      Compare the old and new command-line binaries on the same day because
      several research prompts print today's date. This keeps the plan's rule
      to normalize only machine-specific roots and generated IDs. The original
      reports stay available, and a local copy of the old binary supports the
      paired comparison. Allowing expected date substitutions would make the
      comparison possible from the saved reports alone, but would add an
      exception to that rule. If review chooses substitutions, only the
      comparison needs to change.
    - |-
      A YAML document with an executable reference can use the state
      descriptor when exactly one installed host supplies it. The plan
      required using the installed registration because YAML does not
      select a Markdown trigger. With competing descriptors, the editor
      leaves dispatch unchecked. Selecting one based on the target kind
      can be more specific but needs an ownership rule for unkinded YAML
      roots. If review chooses that rule, only YAML descriptor selection
      and its tests need to change.
    - |-
      The root-probe matrix keeps the Markdown invocation document that
      owns each body and diagnostic. Its executable rows are in a whole
      YAML file read through the legacy wrapper route. The plan generally
      moves mixed fixtures to YAML invocations with separate Markdown
      prompts. Doing that here would move the root body probe off the
      Markdown invocation and change what its position and location
      assertions prove. Choosing that layout in review would require a
      replacement Markdown invocation matrix alongside the new YAML cases.
source_files_during_phase_2:
    - "claudine/cli/src/commands/compose/mod.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/sequence.rs"
    - "claudine/cli/src/commands/wrap/sequence/phase1c.rs"
    - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/rows.yaml"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/rows.yaml"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/review.md"
    - "claudine/cli/tests/fixtures/check/codes/sequence_undefined/control/prompt.md"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/error_guards.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/generated/shipped.json"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/mod.rs"
    - "claudine/lib/src/composition/error/render/sequence.rs"
    - "claudine/lib/src/composition/registration/published.rs"
    - "claudine/lib/src/composition/runtime_state.rs"
    - "claudine/lib/src/composition/sequence/caller_values.rs"
    - "claudine/lib/src/composition/sequence/document.rs"
    - "claudine/lib/src/composition/sequence/expr.rs"
    - "claudine/lib/src/composition/sequence/formal.rs"
    - "claudine/lib/src/composition/sequence/grammar.rs"
    - "claudine/lib/src/composition/sequence/mod.rs"
    - "claudine/lib/src/composition/sequence/normalize.rs"
    - "claudine/lib/src/composition/sequence/preflight/check.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs.rs"
    - "claudine/lib/src/composition/sequence/preflight/mod.rs"
    - "claudine/lib/src/composition/sequence/preflight/shape.rs"
    - "claudine/lib/src/composition/sequence/removed.rs"
    - "claudine/lib/src/composition/sequence/source.rs"
    - "claudine/lib/src/composition/sequence/states.rs"
    - "claudine/lib/src/composition/sequence/task/mod.rs"
    - "claudine/lib/src/composition/sequence/task/sequence.rs"
    - "claudine/lib/src/diagnostics/mod.rs"
    - "claudine/lib/src/diagnostics/registry.rs"
    - "claudine/lib/src/diagnostics/registry/codes.rs"
    - "claudine/lib/tests/l1/claudine_schemas.rs"
    - "claudine/lib/tests/l1/claudine_schemas_embedded.rs"
    - "claudine/lib/tests/l1/list_sequence_routes.rs"
    - "claudine/lib/tests/l1/registration_formats.rs"
    - "claudine/lib/tests/l1/registration_inventory.rs"
    - "claudine/lib/tests/l1/sequence_list_parity.rs"
    - "claudine/lib/tests/l1/sequence_schema.rs"
    - "claudine/registration/markdown-sequence-state.yaml"
    - "claudine/registration/sequence-document.yaml"
    - "claudine/registration/sequence.yaml"
    - "darkmatter/cli/src/output/mod.rs"
    - "darkmatter/dmls/tests/l1/expression_call_diagnostics.rs"
    - "darkmatter/lib/generated/shipped.json"
    - "darkmatter/lib/src/config/registration.rs"
    - "darkmatter/lib/src/config/registration/bundle.rs"
    - "darkmatter/lib/src/config/registration/manifest.rs"
    - "darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs"
    - "darkmatter/lib/src/markdown/compose/context/report.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/lists/mod.rs"
    - "darkmatter/lib/src/markdown/lists/render.rs"
    - "darkmatter/lib/tests/l1/diagnostic_projection.rs"
    - "darkmatter/lib/tests/l1/report_diagnostics.rs"
    - "darkmatter/lib/tests/l1/shared_diagnostics.rs"
    - "darkmatter/schemas/darkmatter-host.yaml"
docs_updated_during_phase_2:
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/flow-control/lifecycle.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/schemas.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "darkmatter/docs/topics/host-registration.md"
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - ".claude/skills/claudine/SKILL.md"
source_files_during_phase_3:
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/site.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/sequence/data.rs"
    - "claudine/lib/src/composition/sequence/formal.rs"
    - "claudine/lib/src/composition/sequence/grammar.rs"
    - "claudine/lib/src/composition/sequence/preflight/check.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs.rs"
    - "claudine/lib/src/composition/sequence/preflight/mod.rs"
    - "claudine/lib/src/composition/sequence/source.rs"
    - "claudine/lib/src/composition/sequence/states.rs"
    - "claudine/lib/src/composition/sequence/tests.rs"
    - "claudine/lib/tests/l1/list_sequence_routes.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/observed.rs"
    - "darkmatter/dmls/src/diagnostics/yaml_document.rs"
    - "darkmatter/dmls/src/overlay/error_codes.rs"
    - "darkmatter/dmls/src/overlay/event_views.rs"
    - "darkmatter/dmls/src/overlay/hosts.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/sequence_states.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/overlay/yaml_document.rs"
    - "darkmatter/dmls/src/providers/dsl.rs"
    - "darkmatter/dmls/src/providers/frontmatter.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/slot_jobs.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/lib/src/markdown/lists/mod.rs"
    - "darkmatter/lib/src/markdown/lists/reference.rs"
    - "darkmatter/lib/src/markdown/schemas/slots/observe.rs"
    - "darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs"
    - "darkmatter/lib/tests/l1/list_yaml_validation.rs"
docs_updated_during_phase_3:
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "darkmatter/docs/topics/host-registration.md"
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/SKILL.md"
source_files_during_phase_4:
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/wrap/sequence/review/tests.rs"
    - "claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.yaml"
    - "claudine/cli/tests/l1/agent_text_is_data.rs"
    - "claudine/cli/tests/l1/compose_caller_file_provenance.rs"
    - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
    - "claudine/cli/tests/l1/ctx_per_run.rs"
    - "claudine/cli/tests/l1/current_pid.rs"
    - "claudine/cli/tests/l1/document_environment_routes.rs"
    - "claudine/cli/tests/l1/dry_run_authored_trails.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_body_sections.rs"
    - "claudine/cli/tests/l1/dry_run_body_source.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_collection_deferrals.rs"
    - "claudine/cli/tests/l1/dry_run_discovery_shapes.rs"
    - "claudine/cli/tests/l1/dry_run_dropped_optionals.rs"
    - "claudine/cli/tests/l1/dry_run_duration_flags.rs"
    - "claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs"
    - "claudine/cli/tests/l1/dry_run_file_choices.rs"
    - "claudine/cli/tests/l1/dry_run_group_scope.rs"
    - "claudine/cli/tests/l1/dry_run_independent_references.rs"
    - "claudine/cli/tests/l1/dry_run_initialized_files.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_interactive_session.rs"
    - "claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs"
    - "claudine/cli/tests/l1/dry_run_later_state.rs"
    - "claudine/cli/tests/l1/dry_run_launch_hints.rs"
    - "claudine/cli/tests/l1/dry_run_launch_identity.rs"
    - "claudine/cli/tests/l1/dry_run_launch_refusals.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/dry_run_loop_caps.rs"
    - "claudine/cli/tests/l1/dry_run_missing_inputs.rs"
    - "claudine/cli/tests/l1/dry_run_network_approval.rs"
    - "claudine/cli/tests/l1/dry_run_occurrence_matrix.rs"
    - "claudine/cli/tests/l1/dry_run_one_row_per_cause.rs"
    - "claudine/cli/tests/l1/dry_run_recovered_warnings.rs"
    - "claudine/cli/tests/l1/dry_run_recovery_wrappers.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_root_probe.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/dry_run_schema_reference_template.rs"
    - "claudine/cli/tests/l1/dry_run_shared_observations.rs"
    - "claudine/cli/tests/l1/dry_run_source_effects.rs"
    - "claudine/cli/tests/l1/dry_run_task_turn_writes.rs"
    - "claudine/cli/tests/l1/dry_run_with_defects.rs"
    - "claudine/cli/tests/l1/group_branch_lifetime.rs"
    - "claudine/cli/tests/l1/guarded_shell_values.rs"
    - "claudine/cli/tests/l1/handoff_owners.rs"
    - "claudine/cli/tests/l1/inline_completion_lifecycle.rs"
    - "claudine/cli/tests/l1/inline_prompt_shell_preflight.rs"
    - "claudine/cli/tests/l1/invalid_trigger_warnings.rs"
    - "claudine/cli/tests/l1/launch_network_slots.rs"
    - "claudine/cli/tests/l1/launch_refusal_blocks.rs"
    - "claudine/cli/tests/l1/launch_trigger_schemas.rs"
    - "claudine/cli/tests/l1/level1_approval_order_pty.rs"
    - "claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs"
    - "claudine/cli/tests/l1/lifecycle_edit_action.rs"
    - "claudine/cli/tests/l1/lifecycle_message_drain.rs"
    - "claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs"
    - "claudine/cli/tests/l1/lifecycle_mutation_lifetime.rs"
    - "claudine/cli/tests/l1/lifecycle_mutation_root.rs"
    - "claudine/cli/tests/l1/lifecycle_prep.rs"
    - "claudine/cli/tests/l1/lifecycle_refusal_reports.rs"
    - "claudine/cli/tests/l1/lifecycle_traces.rs"
    - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
    - "claudine/cli/tests/l1/loop_break.rs"
    - "claudine/cli/tests/l1/loop_primitives.rs"
    - "claudine/cli/tests/l1/loop_retry_passes.rs"
    - "claudine/cli/tests/l1/loop_startup_source.rs"
    - "claudine/cli/tests/l1/preflight_execution_parity.rs"
    - "claudine/cli/tests/l1/provider_tail_launch.rs"
    - "claudine/cli/tests/l1/provider_tail_notice.rs"
    - "claudine/cli/tests/l1/provider_tail_ownership.rs"
    - "claudine/cli/tests/l1/section_value_origin.rs"
    - "claudine/cli/tests/l1/sequence_cli.rs"
    - "claudine/cli/tests/l1/sequence_containers.rs"
    - "claudine/cli/tests/l1/sequence_ctrl_c_windows.rs"
    - "claudine/cli/tests/l1/sequence_deep_cancelled.rs"
    - "claudine/cli/tests/l1/sequence_dry_run.rs"
    - "claudine/cli/tests/l1/sequence_dry_run_parity.rs"
    - "claudine/cli/tests/l1/sequence_errors_cli.rs"
    - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/l1/sequence_groups.rs"
    - "claudine/cli/tests/l1/sequence_initialize_include_preflight.rs"
    - "claudine/cli/tests/l1/sequence_jit.rs"
    - "claudine/cli/tests/l1/sequence_live_empty_prompt.rs"
    - "claudine/cli/tests/l1/sequence_perf.rs"
    - "claudine/cli/tests/l1/sequence_planned_model.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_referenced_state.rs"
    - "claudine/cli/tests/l1/sequence_shell_templates.rs"
    - "claudine/cli/tests/l1/sequence_sources_cli.rs"
    - "claudine/cli/tests/l1/sequence_task_providers.rs"
    - "claudine/cli/tests/l1/setter_after_switch.rs"
    - "claudine/cli/tests/l1/setter_over_task_with.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap"
    - "claudine/cli/tests/l1/supplied_launch_origin.rs"
    - "claudine/cli/tests/l1/supplied_value_origin.rs"
    - "claudine/cli/tests/l1/task_guards.rs"
    - "claudine/cli/tests/l1/tts_prewarm.rs"
    - "claudine/cli/tests/l1/unknown_member_identity.rs"
    - "claudine/cli/tests/l1/with_file_provenance.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/cli/tests/l1/wrap_sequence_composition.rs"
    - "claudine/cli/tests/level2/level2_file_resolution_capture.rs"
    - "claudine/cli/tests/level2/level2_ownership_prompt_capture.rs"
    - "claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs"
    - "claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs"
    - "claudine/lib/src/composition/sequence/declarations/tests.rs"
    - "claudine/lib/src/composition/sequence/document/tests.rs"
    - "claudine/lib/src/composition/sequence/formal/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/providers/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests/scaling.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs"
    - "claudine/lib/src/composition/sequence/task/container_regressions.rs"
    - "claudine/lib/src/composition/sequence/task/tests.rs"
    - "claudine/lib/src/composition/sequence/task/tests/authoring_documents.rs"
    - "claudine/lib/src/composition/sequence/task/tests/branch_admission.rs"
    - "claudine/lib/src/composition/sequence/task/tests/container_state.rs"
    - "claudine/lib/src/composition/sequence/task/tests/group_freshness.rs"
    - "claudine/lib/src/composition/sequence/task/tests/inline_check.rs"
    - "claudine/lib/src/composition/sequence/task/tests/leg_views.rs"
    - "claudine/lib/src/composition/sequence/task/tests/nested_source.rs"
    - "claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs"
    - "claudine/lib/src/composition/sequence/task/tests/referenced_documents.rs"
    - "claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs"
    - "claudine/lib/src/composition/sequence/task/tests/stale_admission.rs"
    - "claudine/lib/src/composition/sequence/tests.rs"
    - "claudine/lib/src/diagnostics/registry.rs"
    - "claudine/lib/tests/fixtures/schema_keys/sequence.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-group.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-seq.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-group.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-seq.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-kinds.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-published-outputs.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-sibling-cancellation.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-teardown-migration.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-tolerant-group.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-loops-looping-prompt-step.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-loops-task-guard.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/group-execution.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/group-misspelled-max-parallel.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level1-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level1-valid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level2-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level2-valid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level3-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level3-valid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level4-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/root-fail-fast.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/step-data.yaml"
    - "claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs"
    - "claudine/lib/tests/l1/claudine_schemas.rs"
    - "claudine/lib/tests/l1/claudine_schemas_embedded.rs"
    - "claudine/lib/tests/l1/container_schema_recursion.rs"
    - "claudine/lib/tests/l1/registration_inventory.rs"
    - "claudine/lib/tests/l1/schema_key_parity.rs"
    - "claudine/lib/tests/l1/sequence_schema.rs"
    - "claudine/lib/tests/l1/shared_type_validation_baseline.rs"
    - "darkmatter/cli/tests/l1/claudine_schema_bundle.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs"
    - "darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs"
docs_updated_during_phase_4:
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/getting-started/index.md"
    - "claudine/docs/topics/flow-control/lifecycle.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "claudine/features/2026-11-18-ergonomic-sequences/plan.md"
    - "claudine/features/2026-11-18-ergonomic-sequences/spec.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "darkmatter/docs/research/parsing/_fleet_future.md"
docs_created_during_phase_4:
    - "claudine/docs/examples/sequence-containers.yaml"
skills_files_updated_during_phase_4:
    - ".claude/skills/claudine/SKILL.md"
    - "claudine/docs/use-skills/use-claudine/sequences.md"
source_files_during_phase_5:
    - "claudine/cli/tests/fixtures/sequence-states/forbidden-actions.yaml"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/lib/src/composition/sequence/preflight/check.rs"
    - "claudine/lib/tests/l1/list_sequence_routes.rs"
    - "darkmatter/dmls/src/diagnostics/observed.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
docs_updated_during_phase_5:
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/spec.md"
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - ".claude/skills/claudine/SKILL.md"
source-code:
    - "claudine/cli/src/commands/compose/mod.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/sequence.rs"
    - "claudine/cli/src/commands/wrap/sequence/phase1c.rs"
    - "claudine/cli/src/commands/wrap/sequence/review/tests.rs"
    - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/rows.yaml"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/rows.yaml"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/review.md"
    - "claudine/cli/tests/fixtures/check/codes/sequence_undefined/control/prompt.md"
    - "claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-not-opted-in.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-root-sequence.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-with-handler.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/cancelled-without-handler.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-group-leg.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/retry-in-initialize-root-sequence.yaml"
    - "claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.trace"
    - "claudine/cli/tests/fixtures/lifecycle_traces/sequence-nested-group.yaml"
    - "claudine/cli/tests/fixtures/sequence-states/forbidden-actions.yaml"
    - "claudine/cli/tests/l1/agent_text_is_data.rs"
    - "claudine/cli/tests/l1/compose_caller_file_provenance.rs"
    - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
    - "claudine/cli/tests/l1/ctx_per_run.rs"
    - "claudine/cli/tests/l1/current_pid.rs"
    - "claudine/cli/tests/l1/document_environment_routes.rs"
    - "claudine/cli/tests/l1/dry_run_authored_trails.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_body_sections.rs"
    - "claudine/cli/tests/l1/dry_run_body_source.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_collection_deferrals.rs"
    - "claudine/cli/tests/l1/dry_run_discovery_shapes.rs"
    - "claudine/cli/tests/l1/dry_run_dropped_optionals.rs"
    - "claudine/cli/tests/l1/dry_run_duration_flags.rs"
    - "claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs"
    - "claudine/cli/tests/l1/dry_run_file_choices.rs"
    - "claudine/cli/tests/l1/dry_run_group_scope.rs"
    - "claudine/cli/tests/l1/dry_run_independent_references.rs"
    - "claudine/cli/tests/l1/dry_run_initialized_files.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_interactive_session.rs"
    - "claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs"
    - "claudine/cli/tests/l1/dry_run_later_state.rs"
    - "claudine/cli/tests/l1/dry_run_launch_hints.rs"
    - "claudine/cli/tests/l1/dry_run_launch_identity.rs"
    - "claudine/cli/tests/l1/dry_run_launch_refusals.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/dry_run_loop_caps.rs"
    - "claudine/cli/tests/l1/dry_run_missing_inputs.rs"
    - "claudine/cli/tests/l1/dry_run_network_approval.rs"
    - "claudine/cli/tests/l1/dry_run_occurrence_matrix.rs"
    - "claudine/cli/tests/l1/dry_run_one_row_per_cause.rs"
    - "claudine/cli/tests/l1/dry_run_recovered_warnings.rs"
    - "claudine/cli/tests/l1/dry_run_recovery_wrappers.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_root_probe.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/dry_run_schema_reference_template.rs"
    - "claudine/cli/tests/l1/dry_run_shared_observations.rs"
    - "claudine/cli/tests/l1/dry_run_source_effects.rs"
    - "claudine/cli/tests/l1/dry_run_task_turn_writes.rs"
    - "claudine/cli/tests/l1/dry_run_with_defects.rs"
    - "claudine/cli/tests/l1/error_guards.rs"
    - "claudine/cli/tests/l1/group_branch_lifetime.rs"
    - "claudine/cli/tests/l1/guarded_shell_values.rs"
    - "claudine/cli/tests/l1/handoff_owners.rs"
    - "claudine/cli/tests/l1/inline_completion_lifecycle.rs"
    - "claudine/cli/tests/l1/inline_prompt_shell_preflight.rs"
    - "claudine/cli/tests/l1/invalid_trigger_warnings.rs"
    - "claudine/cli/tests/l1/launch_network_slots.rs"
    - "claudine/cli/tests/l1/launch_refusal_blocks.rs"
    - "claudine/cli/tests/l1/launch_trigger_schemas.rs"
    - "claudine/cli/tests/l1/level1_approval_order_pty.rs"
    - "claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs"
    - "claudine/cli/tests/l1/lifecycle_edit_action.rs"
    - "claudine/cli/tests/l1/lifecycle_message_drain.rs"
    - "claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs"
    - "claudine/cli/tests/l1/lifecycle_mutation_lifetime.rs"
    - "claudine/cli/tests/l1/lifecycle_mutation_root.rs"
    - "claudine/cli/tests/l1/lifecycle_prep.rs"
    - "claudine/cli/tests/l1/lifecycle_refusal_reports.rs"
    - "claudine/cli/tests/l1/lifecycle_traces.rs"
    - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
    - "claudine/cli/tests/l1/loop_break.rs"
    - "claudine/cli/tests/l1/loop_primitives.rs"
    - "claudine/cli/tests/l1/loop_retry_passes.rs"
    - "claudine/cli/tests/l1/loop_startup_source.rs"
    - "claudine/cli/tests/l1/preflight_execution_parity.rs"
    - "claudine/cli/tests/l1/provider_tail_launch.rs"
    - "claudine/cli/tests/l1/provider_tail_notice.rs"
    - "claudine/cli/tests/l1/provider_tail_ownership.rs"
    - "claudine/cli/tests/l1/section_value_origin.rs"
    - "claudine/cli/tests/l1/sequence_cli.rs"
    - "claudine/cli/tests/l1/sequence_containers.rs"
    - "claudine/cli/tests/l1/sequence_ctrl_c_windows.rs"
    - "claudine/cli/tests/l1/sequence_deep_cancelled.rs"
    - "claudine/cli/tests/l1/sequence_dry_run.rs"
    - "claudine/cli/tests/l1/sequence_dry_run_parity.rs"
    - "claudine/cli/tests/l1/sequence_errors_cli.rs"
    - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/l1/sequence_groups.rs"
    - "claudine/cli/tests/l1/sequence_initialize_include_preflight.rs"
    - "claudine/cli/tests/l1/sequence_jit.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/cli/tests/l1/sequence_live_empty_prompt.rs"
    - "claudine/cli/tests/l1/sequence_perf.rs"
    - "claudine/cli/tests/l1/sequence_planned_model.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_referenced_state.rs"
    - "claudine/cli/tests/l1/sequence_shell_templates.rs"
    - "claudine/cli/tests/l1/sequence_sources_cli.rs"
    - "claudine/cli/tests/l1/sequence_task_providers.rs"
    - "claudine/cli/tests/l1/setter_after_switch.rs"
    - "claudine/cli/tests/l1/setter_over_task_with.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap"
    - "claudine/cli/tests/l1/supplied_launch_origin.rs"
    - "claudine/cli/tests/l1/supplied_value_origin.rs"
    - "claudine/cli/tests/l1/task_guards.rs"
    - "claudine/cli/tests/l1/tts_prewarm.rs"
    - "claudine/cli/tests/l1/unknown_member_identity.rs"
    - "claudine/cli/tests/l1/with_file_provenance.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/cli/tests/l1/wrap_sequence_composition.rs"
    - "claudine/cli/tests/level2/level2_file_resolution_capture.rs"
    - "claudine/cli/tests/level2/level2_ownership_prompt_capture.rs"
    - "claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/generated/shipped.json"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/mod.rs"
    - "claudine/lib/src/composition/error/render/sequence.rs"
    - "claudine/lib/src/composition/error/site.rs"
    - "claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/registration/published.rs"
    - "claudine/lib/src/composition/runtime_state.rs"
    - "claudine/lib/src/composition/sequence/caller_values.rs"
    - "claudine/lib/src/composition/sequence/data.rs"
    - "claudine/lib/src/composition/sequence/declarations/tests.rs"
    - "claudine/lib/src/composition/sequence/document.rs"
    - "claudine/lib/src/composition/sequence/document/tests.rs"
    - "claudine/lib/src/composition/sequence/expr.rs"
    - "claudine/lib/src/composition/sequence/formal.rs"
    - "claudine/lib/src/composition/sequence/formal/tests.rs"
    - "claudine/lib/src/composition/sequence/grammar.rs"
    - "claudine/lib/src/composition/sequence/mod.rs"
    - "claudine/lib/src/composition/sequence/normalize.rs"
    - "claudine/lib/src/composition/sequence/preflight/check.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/mod.rs"
    - "claudine/lib/src/composition/sequence/preflight/providers/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs"
    - "claudine/lib/src/composition/sequence/preflight/shape.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests/scaling.rs"
    - "claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs"
    - "claudine/lib/src/composition/sequence/removed.rs"
    - "claudine/lib/src/composition/sequence/source.rs"
    - "claudine/lib/src/composition/sequence/states.rs"
    - "claudine/lib/src/composition/sequence/task/container_regressions.rs"
    - "claudine/lib/src/composition/sequence/task/mod.rs"
    - "claudine/lib/src/composition/sequence/task/sequence.rs"
    - "claudine/lib/src/composition/sequence/task/tests.rs"
    - "claudine/lib/src/composition/sequence/task/tests/authoring_documents.rs"
    - "claudine/lib/src/composition/sequence/task/tests/branch_admission.rs"
    - "claudine/lib/src/composition/sequence/task/tests/container_state.rs"
    - "claudine/lib/src/composition/sequence/task/tests/group_freshness.rs"
    - "claudine/lib/src/composition/sequence/task/tests/inline_check.rs"
    - "claudine/lib/src/composition/sequence/task/tests/leg_views.rs"
    - "claudine/lib/src/composition/sequence/task/tests/nested_source.rs"
    - "claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs"
    - "claudine/lib/src/composition/sequence/task/tests/referenced_documents.rs"
    - "claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs"
    - "claudine/lib/src/composition/sequence/task/tests/stale_admission.rs"
    - "claudine/lib/src/composition/sequence/tests.rs"
    - "claudine/lib/src/diagnostics/mod.rs"
    - "claudine/lib/src/diagnostics/registry.rs"
    - "claudine/lib/src/diagnostics/registry/codes.rs"
    - "claudine/lib/tests/fixtures/schema_keys/sequence.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-group.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-group-seq.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-group.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/containers-depth4-seq-seq.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-kinds.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-published-outputs.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-sibling-cancellation.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-teardown-migration.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-containers-tolerant-group.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-loops-looping-prompt-step.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/example-loops-task-guard.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/group-execution.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/group-misspelled-max-parallel.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level1-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level1-valid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level2-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level2-valid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level3-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level3-valid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/level4-invalid.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/root-fail-fast.yaml"
    - "claudine/lib/tests/fixtures/sequence-schema/step-data.yaml"
    - "claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs"
    - "claudine/lib/tests/l1/claudine_schemas.rs"
    - "claudine/lib/tests/l1/claudine_schemas_embedded.rs"
    - "claudine/lib/tests/l1/container_schema_recursion.rs"
    - "claudine/lib/tests/l1/list_sequence_routes.rs"
    - "claudine/lib/tests/l1/registration_formats.rs"
    - "claudine/lib/tests/l1/registration_inventory.rs"
    - "claudine/lib/tests/l1/schema_key_parity.rs"
    - "claudine/lib/tests/l1/sequence_list_parity.rs"
    - "claudine/lib/tests/l1/sequence_schema.rs"
    - "claudine/lib/tests/l1/shared_type_validation_baseline.rs"
    - "claudine/registration/markdown-sequence-state.yaml"
    - "claudine/registration/sequence-document.yaml"
    - "claudine/registration/sequence.yaml"
    - "darkmatter/cli/src/output/mod.rs"
    - "darkmatter/cli/tests/l1/claudine_schema_bundle.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/observed.rs"
    - "darkmatter/dmls/src/diagnostics/yaml_document.rs"
    - "darkmatter/dmls/src/overlay/error_codes.rs"
    - "darkmatter/dmls/src/overlay/event_views.rs"
    - "darkmatter/dmls/src/overlay/hosts.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/sequence_states.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/overlay/yaml_document.rs"
    - "darkmatter/dmls/src/providers/dsl.rs"
    - "darkmatter/dmls/src/providers/frontmatter.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/slot_jobs.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs"
    - "darkmatter/dmls/tests/l1/expression_call_diagnostics.rs"
    - "darkmatter/lib/generated/shipped.json"
    - "darkmatter/lib/src/config/registration.rs"
    - "darkmatter/lib/src/config/registration/bundle.rs"
    - "darkmatter/lib/src/config/registration/manifest.rs"
    - "darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs"
    - "darkmatter/lib/src/markdown/compose/context/report.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/lists/mod.rs"
    - "darkmatter/lib/src/markdown/lists/reference.rs"
    - "darkmatter/lib/src/markdown/lists/render.rs"
    - "darkmatter/lib/src/markdown/schemas/slots/observe.rs"
    - "darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs"
    - "darkmatter/lib/tests/l1/diagnostic_projection.rs"
    - "darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs"
    - "darkmatter/lib/tests/l1/list_yaml_validation.rs"
    - "darkmatter/lib/tests/l1/report_diagnostics.rs"
    - "darkmatter/lib/tests/l1/shared_diagnostics.rs"
    - "darkmatter/schemas/darkmatter-host.yaml"
documentation:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/SKILL.md"
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/examples/sequence-containers.yaml"
    - "claudine/docs/getting-started/index.md"
    - "claudine/docs/topics/flow-control/lifecycle.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "claudine/docs/topics/schemas.md"
    - "claudine/docs/use-skills/use-claudine/sequences.md"
    - "claudine/features/2026-11-18-ergonomic-sequences/plan.md"
    - "claudine/features/2026-11-18-ergonomic-sequences/spec.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/baseline/before/"
    - "claudine/features/2026-11-26-markdown-sequence-states/baseline/capture.sh"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/spec.md"
    - "darkmatter/docs/research/parsing/_fleet_future.md"
    - "darkmatter/docs/topics/host-registration.md"
completed-phase: 5
implemented: true
---

# Implementation Log for 2026-11-26-markdown-sequence-states (5 phases)

## Phase 1

Phase 1 sets the baseline. It captures the shipped fleets' dry-run plans
before any change, and maps the fixture corpus that Phase 4 migrates. It
changes no source code, test, schema, doc page, or skill.

### Starting state

- `HEAD f3ca95ceb`. The worktree already held uncommitted edits that are not
  this feature's:
    - `darkmatter/lib/src/markdown/lists/authority.rs`
    - the `2026-11-26-list-documents` docs, log, and reviews
  They come from the list-documents review cycle. The baseline binary was
  built with them, and `baseline/before/revision.txt` records the exact
  dirty set.

### Capture Fleet Plans

- Build:
  `cargo build --locked -p claudine-cli --features test-fixtures --bins`
  (1 min 8 s, exit 0).
- Capture: `baseline/capture.sh <claudine> <claudine-fake-goose> <out>`,
  run from the repository root. The fleets read repository-root `@…`
  references, so the launch directory has to be the checkout. The run is
  otherwise hermetic:
    - `env -i`, with a temporary `HOME`/`USERPROFILE`
    - `PATH` = a stub folder plus `/usr/bin:/bin`. The stub folder holds
      copies of `claudine-fake-goose` named for every provider, so
      selection finds an executable. Nothing launches in a dry run.
    - `NO_COLOR=1`, `CLAUDINE_RENDEZVOUS_REPORT=false`, `PLAYA_DRY_RUN=1`, and
      a private `PLAYA_SPOOL_DIR`
- Each fleet runs twice:
    - `claudine sequence <fleet> --dry-run --json [research_prompt=<value>]`
      writes `*.raw.json`, with stderr in `*.stderr`
    - `claudine sequence <fleet> --dry-run [research_prompt=<value>]` writes
      `*.preview.txt` (stdout) and `*.report.txt` (stderr)
- The `research_prompt` setter is read from each fleet's
  `initialize[0].set.research_prompt` with `md get`. All 22 research fleets
  set it. Exact command lines are in `baseline/before/commands.txt`, and exit
  codes in `status.txt` (`--json`) and `status-human.txt` (human). The two
  agree.
- Normalization: the checkout root becomes `<repo>`, the temporary home
  `<home>`, and the temporary work folder `<work>`. No run IDs appear in
  either output. A second full capture into a scratch folder was
  byte-identical to the first, so a later comparison needs no further
  normalization.
- Coverage: 27 fleets, which is the full `research_sequence_artifacts.rs`
  fleet list (22 `_fleet.md`) plus `biscuit-tui/docs/style-guide/_style-guide.md`,
  `biscuit-terminal/docs/research/{multiplexing,terminals}/_fleet.md`,
  `darkmatter/docs/research/parsing/overview.md`, and
  `biscuit-tui/docs/components/_build.md`. The parsing folder's `_fleet.md`
  is empty and was not run, as the plan says.

#### Baseline results (pre-change)

| Fleet | Exit | Errors / warnings / not run | Previewed | Codes |
| --- | --- | --- | --- | --- |
| research: hooks, local_runners, acp, agent-logging, agent-models, agent-permissions, mcp, memory, model-config, non-interactive-sessions, plugins, resume, signals, skills, slash-commands, subagents, system-prompt, usage (18) | 0 | 0 / 0 / 0 | all (10 each; local_runners 5) | — |
| research: agent-cli | 2 | 20 / 0 / 69 | 10 of 10 | `composition.failed`, `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| research: agent-errors | 2 | 10 / 0 / 40 | 0 of 10 | `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| research: reasoning-level | 2 | 20 / 0 / 60 | 10 of 10 | `composition.failed`, `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| research: steering | 2 | 10 / 0 / 30 | 0 of 10 | `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| biscuit-terminal multiplexing | 2 | 12 / 0 / 23 | 0 of 12 | `composition.failed`, `composition.no_executable`, `dm.check.not_checked` |
| biscuit-terminal terminals | 2 | 32 / 0 / 32 | 32 of 32 | `composition.no_executable`, `composition.provider_unresolved`, `dm.check.not_checked` |
| biscuit-tui components `_build.md` | 2 | 6 / 0 / 6 | 6 of 6 | `composition.no_executable`, `composition.provider_unresolved`, `dm.check.not_checked` |
| biscuit-tui style guide | 2 | 19 / 36 / 18 | 0 of 18 | `composition.no_executable`, `composition.provider_unresolved`, `composition.selection_key_as_data`, `dm.directive.parse_failure`, `dm.check.not_checked` |
| darkmatter parsing `overview.md` | 2 | 4 / 0 / 4 | 4 of 4 | `composition.no_executable`, `composition.provider_unresolved`, `dm.check.not_checked` |

What the baseline shows:

- **The five state-roster fleets fail today with `composition.no_executable`.**
  These are terminals, multiplexing, components, style-guide, and parsing.
  Their rows are state rows with no action, so the current runner refuses
  them. Their whole `kind: sequence` references, or the components fleet's
  unkinded `sequence:` wrapper, keep the existing executable route. This
  feature preserves those refusals; separate state-list fixtures exercise
  the new Markdown route.

  Review correction, 2026-12-02: this paragraph originally predicted that
  the feature would make these five fleets runnable and change their plans.
  That was incorrect. Direct runs of the current `target/debug/claudine
  sequence <fleet> --dry-run --json`, using an isolated home and compiled
  provider stubs, returned exit 2 and retained `composition.no_executable`
  for all five. Their diagnostic-code sets match the saved baseline and
  the compatibility ruling recorded later in this log.
- **Four research fleets fail today with `dm.expression.evaluation_failure`**
  (agent-cli, agent-errors, reasoning-level, steering). These are
  pre-existing failures in the row prompt `_research.md`, not in sequence
  planning:
    - a lifecycle shell reads `seq.slug` in the
      `claudine.approval.lifecycle-shell` scope, which raises
      `claudine.preflight-unavailable`
    - in agent-cli and reasoning-level there is also `composition.failed`:
      "cannot select a provider from `agent` because it reads `env.AGENT`"

  Phase 5 should see the same codes and counts there. They are outside this
  feature's scope.
- **The other 18 research fleets pass.** Phase 5 must reproduce their
  preview text exactly.

### Map Fixture Coverage

This maps the Phase 4 corpus to the tests that read it, with the outcome
each test asserts. "AB" marks an action-bearing Markdown sequence: one whose
frontmatter `sequence:` rows carry `prompt`/`shell`/`side_effect`/`group`/`task`/`sequence`.
Each AB fixture moves to YAML in Phase 4 and must keep the outcome listed.
Inline counts come from a string-literal heuristic and are approximate.

#### Runnable container example

- `claudine/docs/examples/sequence-containers.md` (AB, `kind: sequence`):
    - `sequence_containers.rs::shipped_container_example_runs_through_the_normal_sequence_command`
      expects exit 0 and stdout `["outer",["inner"],{"lint":"clean"}]`.
    - `sequence_containers.rs::shipped_container_example_corpus_has_parseable_lifecycles`
      walks only `docs/examples/**/*.md` and requires `count > 0`. It needs a
      YAML-aware walk after the move.
    - `claudine_schema_shipped_corpus.rs::example_sequence_containers` expects
      it selected by composition plus sequence-document, schema Valid, and
      the parser to accept it.

#### Review loop

- `claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.md` (AB):
    - its only reader is `claudine_schema_shipped_corpus.rs::frozen_cli_review_loop`
    - that test expects `CLAUDINE_AND_SEQUENCE` selected, schema Invalid with
      only `"" "spec" is a required property` (an authored `$schema`
      parameter), and the parser to accept it
    - no CLI test executes it
- `claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.md` (AB):
    - `sequence_schema.rs::every_sequence_example_of_the_container_and_loop_specs_is_valid`
      expects it Valid; the harness writes `review-spec.md`
    - `sequence_schema.rs::sequence_schema_fixtures_are_all_named` compares
      file stems

#### Lifecycle traces

These are in `claudine/cli/tests/fixtures/lifecycle_traces/`. Every case
runs as `sequence --claude --yolo`.

- The CLI harness is `claudine/cli/tests/l1/lifecycle_traces.rs`: one
  `scenarios!` row per case. It compares `trace.log` plus the exit code line
  by line with `<id>.trace`, and checks that the `# scenario:`/`# doc:`
  headers match the files.
- The Darkmatter replay is `darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs`.
  It reads only the `.trace` files. The documents are transcribed by hand in
  `mod worlds`, where the `.md` names are labels only.

| Case | Rows | Expected (unchanged after the move) |
| --- | --- | --- |
| `sequence-nested-group` (+ `.step.md`) | prompt `first` → group `checks` (legs `leg-a`/`leg-b`, nested sequences with one shell each) → shell `last` | full init/start/success/finalize trace, leg order a then b, `err none`, exit 0 |
| `cancelled-root-sequence` | shell `interrupt` → shell `later` | `seq:cancelled`/`seq:finalize` `err provider.interrupted`, `later` never runs, exit 130 |
| `cancelled-not-opted-in` | group `checks` (fail_fast; `opted` nested sequence with no handler, `bad` exits 1) → `later` | `opted` completes, `checks:failure`/`seq:failure` `composition.failed`, exit 1 |
| `cancelled-with-handler` | as above, `opted` declares `cancelled` | `opted:cancelled` and finalize `composition.cancelled`, then `composition.failed`, exit 1 |
| `cancelled-without-handler` | `opted` has `cancelled: []` and a nested `inner` | `inner:finalize`/`opted:finalize` `composition.cancelled`, no cancelled events, exit 1 |
| `retry-in-initialize-group-leg` | group leg `initialize` has `retry: 1` → `later` | `leg:initialize` → `leg:failure` `composition.failed` → finalize → `checks:failure` → `seq:failure`, exit 1 |
| `retry-in-initialize-root-sequence` | root `initialize` has `retry: 1`; shell `only` | only `seq:initialize`, exit 1 |

Phase 4 must update these guards too:
- `every_trace_fixture_has_exactly_one_test` accepts only `<id>.md` or
  `<id>.<role>.md|.template`
- each trace's `# doc:` header names the entry file
- `every_recorded_trace_has_a_replay` requires one replay per `.trace` stem

#### Sequence schema corpus and key parity

- `claudine/lib/tests/fixtures/sequence-schema/` holds 28 files; 24 are AB.
  The 4 that are not are the trigger-shape controls `sequence-{absent,null,number,mapping}`,
  which stay Markdown.
- Readers:
    - `sequence_schema.rs` checks trigger selection and Valid/Invalid with
      exact `(pointer, message)` problems
    - `container_schema_recursion.rs` reads the 4 `containers-depth4-*` files
    - `darkmatter/cli/tests/l1/claudine_schema_bundle.rs` reads
      `example-containers-kinds`, `level3-valid`, `group-execution`,
      `root-fail-fast`, `sequence-mapping`, and the depth-4 controls
    - `darkmatter/dmls/tests/l1/claudine_schema_discovery.rs` expects no
      diagnostics on `example-containers-kinds`/`step-data`, and the removed
      keys reported at `/sequence/0/group` and the root
    - AB fixtures: `both-triggers-malformed-with`, `containers-depth4-*` (4),
      `example-containers-*` (5), `example-loops-*` (3), `group-execution`,
      `group-misspelled-max-parallel`, `level{1,2,3}-{valid,invalid}`,
      `level4-invalid`, `root-fail-fast`, `step-data`
- `claudine_schema_shipped_corpus.rs::every_shipped_document_has_one_test`
  inventories `.md` only; it must gain the two moved YAML documents. The
  only AB documents in that corpus are `sequence-containers.md` and
  `review-loop.md`. Every research `_fleet.md` uses a reference, not rows.
- `claudine/lib/tests/fixtures/claudine-schemas/`: only
  `prompt-with-malformed-sequence.md` is AB.
- `claudine/lib/tests/fixtures/schema_keys/sequence.md` (AB) has
  `expected.json` with 8 findings (4 `dm.schema.removed_key`, 2
  `unknown_key`, 2 `near_miss_key`), located by line and column in the
  Markdown file. It has three consumers that compare them exactly:
    - `schema_key_parity.rs::the_embedded_bundle_reports_the_parity_findings_for_lf_and_crlf`
    - `dry_run_schema_key_occurrences.rs::the_cli_reports_the_{direct,nested,referenced}_parity_fixture_findings`
    - dmls `claudine_schema_key_parity.rs::utf{8,16}_{lf,crlf}_publishes_the_runtime_findings`

  A YAML move changes every position, so `expected.json` must be
  regenerated, and the three must still agree with each other.

#### Inline fixtures (CLI L1, `claudine/cli/tests/l1/`)

| Module | Tests with AB docs (approx.) | Assertion class to preserve |
| --- | --- | --- |
| `sequence_containers.rs` | 19 | exit, stdout values, finalize counts, proxy output, no audio |
| `sequence_dry_run_parity.rs` | 1 | live and dry-run report the same code |
| `dry_run_root_independent.rs` | 10 | exit plus JSON codes (`sequence_shape`, `sequence_undefined`, `lifecycle_invalid`, `dm.reference.*`, `dm.shell.failure`) |
| `sequence_cli.rs` | 8 | exit and step/state text |
| `sequence_errors_cli.rs` | 16 | pre-launch refusal: exit plus message |
| `sequence_frozen_graph.rs` | 1 | child order frozen across mid-run edits |
| `sequence_grammar_matrix.rs` | 1 | per-format loop/when/duplicate-key matrix |
| `sequence_groups.rs` | 20 | group outputs, removed-grammar messages |
| `sequence_jit.rs` | 4 | JIT order, dry-run text |
| `sequence_perf.rs` | 1 | `--perf` report |
| `sequence_shell_templates.rs` | 24 | shell approval by position, recorded runs |
| `sequence_sources_cli.rs` | 3 | steps produced; `no_executable`/`missing_properties`/`dm.list.state` |
| `sequence_task_providers.rs` | 23 | per-task provider, `provider_not_installed` |
| `guarded_shell_values.rs` | 2 | recorded runs and argv |
| `task_guards.rs` | 10 | what ran or was published; `unknown_current_member` |
| `preflight_execution_parity.rs` | 1 | approved bytes equal executed bytes |
| `loop_retry_passes.rs` | 3 | per-pass outputs after retry |
| `with_file_provenance.rs` | 2 | relative `with:` paths seen by the stub |
| `dry_run_schema_key_occurrences.rs` | 24 | `dm.schema.*` rows with file:line:col |
| `dry_run_check.rs` (code fixtures) | 29 | JSON codes plus insta snapshots |

That is about 250 AB inline documents in about 200 tests. In the code
fixtures (`cli/tests/fixtures/check/codes/`), only
`sequence_undefined/control/prompt.md` is AB
(`sequence: [{name: summarize, prompt: ./ask.md}]`). It expects no
`composition.sequence_undefined` and exit 0. All other code fixtures are
already `seq.yaml`.

#### Library suites (`claudine/lib/src/composition/sequence/`)

Most Markdown sources here are built with `write_source(…, &[("sequence", json!([...]))], body)`.

| File | AB Markdown docs (approx.) | Assertions |
| --- | --- | --- |
| `tests.rs` | 0 (state-only or references; `markdown_and_sequence_yaml_fields_matrix` renders both forms) | plan equality, `CompositionError` variants |
| `preflight/tests.rs` | 38 | graph shell commands and approvals, `err_for` variants |
| `preflight/tests/check_tree.rs` | 28 (27 tests) | check-tree rows and codes |
| `preflight/tests/scoped_graph.rs` | 16 (11 tests) | scoped graph contents |
| `task/tests.rs` | 7 | task outcomes and outputs |
| `task/container_regressions.rs` | 3 | container outcomes |
| `task/tests/referenced_owner_schema.rs` | 1 | owner schema verdicts |

### Gates

- No source code changed. The phase adds only the log, the capture script,
  and the evidence under `baseline/`. The scope check is recorded below.

### Baseline and fixture audit

- The saved evidence contains the 22 research fleets named by
  `research_sequence_artifacts.rs` and all five additional fleets in the
  plan. Each has a parseable JSON report, human report, prompt preview,
  captured stderr, and matching exit status in both modes. Eighteen fleets
  exited 0 and nine exited 2.
- Rebuilt the CLI and stubs on Linux at `276e10992` with
  `cargo build --color=never --locked -p claudine-cli --features test-fixtures --bins`
  (3 min 15 s, exit 0). Ran `baseline/capture.sh` into a fresh temporary
  directory. Of the 111 files compared, excluding the revision record,
  91 matched byte for byte. The other 20 were prompt previews whose only
  difference was `ctx.today` rendering December 2 in place of December 1.
  The original reports remain the dated record. Phase 5 can use the local
  binary and stub in `target/sequence-states-phase-1/` to replay both versions
  on the same day.
- For the Phase 5 comparison, the spec's compatibility decision applies to
  all five non-research cases in the table. The style guide, multiplexers,
  terminals, and parsing fleets reference whole `kind: sequence` files. The
  components fleet references an unkinded file with a `sequence` key. Their
  current findings are part of the baseline. Use separate state-list fixtures
  to prove the new route.
- The shipped container corpus walker checks that the example contributes a
  root lifecycle and shell commands to preflight. Preserve both assertions
  when moving the executable example to YAML.
- The compatibility exercise uses the normal `sequence --dry-run` CLI with
  shipped documents, the real filesystem and native provider stubs. This is
  an L1 check with F2 coverage of the CLI and document boundary. Phase 1 adds
  no automated test or parser change. The fixture map above identifies the
  existing tests that will prove the migration in Phase 4.

### Linux verification

- Scope was calculated from the worktree with
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`.
  It returned `packages: ["darkmatter"]`, `source_packages: []`, and
  `change_class: "package"`. The plan and log are inputs to two existing
  Darkmatter feature-corpus tests. This requires the Claudine test and lint
  gates plus the two selected Darkmatter tests. Phase 1 changes no package
  code or public symbols.
- `just check-tier-coverage claudine` passed with zero stranded tests.
- `just test` from `claudine/` passed all 16,179 selected tests in 13 min 16 s
  including compilation. Nextest reported 584.455 s for the tests and the
  recipe recorded zero at or above 5 s. The longest test took 4.187 s.
  The shipped fleet graph cases confirmed per-row prompt resolution, and the
  shipped container example checks confirmed the output and preflight graph
  that Phase 4 will preserve.
- The Claudine L1 listing contains 16 existing ignored tests. The CLI
  measurements are `x2_spike_alternative_walks`,
  `compose_emits_first_stderr_byte_within_budget`,
  `perf_compose_empty_partial_meets_target`, `perf_compose_long_prefix_meets_target`,
  `perf_enter_compose_partial_meets_target`, `perf_inline_compose_empty_partial_meets_target`,
  `bench_raw_darkmatter_compose_passes`, `bench_request_topology_probe_and_reuse`,
  `bench_resolve_and_prepare_step_by_step`, and
  `bench_system_prompt_resolution_cold_and_warm`. The library measurements are
  `pipeline_spike_a4_group_step`, `pipeline_spike_c1_group_leg_state`,
  `pipeline_spike_c3_container_snapshots`, `pipeline_spike_c6_prewarm_batch`,
  and `pipeline_spike_c7_literal_hint_prediction`. `child_reports_its_lookup`
  is invoked as a subprocess fixture by the lookup tests.
- `just lint` from `claudine/` passed. Its transport guard selected 15 tests,
  all passed below 5 s. The lifecycle documentation check and Clippy passed.
- Ran `just _test darkmatter --features effects-instrumentation,work-counters --test l1`
  from `darkmatter/` with `BISCUIT_TEST_NARROW` set to the resolved plan's
  exact filter. Both selected tests passed. The other 7,249 cases were
  excluded by the scope of this run.
  - `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively::claudine_features`
    parsed the Claudine feature corpus's inline schemas in 0.072 s.
  - `shipped_schema_corpus::shipped_markdown_named_type_references_resolve::claudine_features`
    resolved the corpus's named-type references in 0.062 s.
- `md get` read back every Phase 1 metadata field and the log's handoff
  and review decisions. Both Phase 1 plan items are checked off.

## Phase 2

### Verification design

- Typed refusal contract (L1, F2 across the CLI): extend the code fixture
  matrix with plain and JSON pairs for a row with an authored action, a
  sequence without a prompt source, and a dispatched list. Check the
  registered detail shapes and authored sites in the Rust projections.
- Markdown schema (L1, F2 across the shipped schema): compare Markdown
  rows with YAML task rows through the embedded schema and the normal
  sequence command. Exercise string shorthand, named mappings, empty
  lists, missing and null values, native wrong types, and quoted strings.
- Source planning (L1, F2 across filesystem loaders): use public planning
  controls for strict authored names versus foreign names and scalar
  coercion, whole lists, whole executable wrappers, explicit selections,
  and computed rows. Exercise null and malformed rows, forbidden keys on
  rows and templates, and source positions. Use the existing loader
  coverage for duplicate keys and trailing invalid data.
- Sequence execution (L1, F2 across the CLI and provider process): run
  direct and YAML-called Markdown sequences with the existing fake
  provider in each action mode. Compare outputs, inherited and isolated
  inputs, initialization order, and the absence of unintended launches.
  Use the same fixtures to prove whole-list consumption and refusal.

The three diagnostic fixture pairs passed in plain and JSON, and the
registration tests verified that the published format 4 descriptor matches
the catalog and that format 3 still loads without it. The schema generator
updated the Darkmatter and Claudine shipped definitions and Claudine's
lifecycle artifact. Splitting the state schema exposed a dependency on the
Markdown trigger for executable key advice and retired task fields. Both
runtime catalogs now use the whole-YAML sequence kind as their source.

The shipped Markdown state-schema test passed with open mappings, string
shorthand, explicit empty rows, a quoted numeric name, and rejected native
numbers in both the source and row positions. The YAML key-advice catalog
still uses the executable task and group definitions.

The called inline acceptance test found that passing a prepared `prompt`
into row composition could erase its `seq` reads before the row existed.
The runner now carries the authored Markdown and layers the caller inputs
over it for each row. Both inline tests supply provider write-back
fixtures and check the second write after two independent launches.

### Targeted verification

The final Claudine slice passed all 60 selected L1 tests. The longest
selected test took 1.573 seconds.

- Typed codes, nullable details and authored sites were checked by the
  `dry_run_check::codes` finding and control cases for
  `markdown_row_action`, `markdown_sequence_without_action` and
  `list_not_runnable`. The JSON finding also checks the numeric row and
  name. The corresponding terminal snapshots check the fix and location.
  `error_guards::production_sources_pass_every_scan_backed_guard` passed
  after the new variants were added to its diagnostic detail corpus.
- Shipped schema and metadata were checked by
  `sequence_schema::shipped_markdown_state_schema_accepts_open_rows_and_keeps_native_types`,
  `registration_formats::registration_formats_setup_in_a_fresh_home_writes_format_3_and_keeps_it`,
  and `registration_formats::registration_formats_explicit_publication_installs_format_4_with_the_sequence_list_kind`.
- Public plan and graph controls were
  `markdown_state_sources_keep_foreign_naming_and_reject_projected_actions`,
  `markdown_state_keys_are_checked_before_template_values`,
  `yaml_dispatch_refuses_a_whole_list_and_markdown_can_read_it`,
  `markdown_compatibility_preserves_yaml_task_templates_without_an_owner_action`,
  `markdown_sequence_calls_share_one_preflight_action`,
  `yaml_dispatch_checks_the_resolved_list_kind_before_each_action_shape`,
  and `direct_list_dispatch_reports_its_kind_before_row_structure`
  in `list_sequence_routes`. The existing `sequence_list_parity` module
  also verified renderer compatibility, slot approval, and recovery with
  original source rows.
- Fake-provider execution was checked by
  `direct_markdown_sequence_runs_a_null_prompt_as_compose`,
  `direct_markdown_sequence_runs_its_inline_prompt`,
  `yaml_prompt_call_runs_a_markdown_sequence_with_filtered_caller_inputs`,
  and `yaml_sequence_call_runs_an_inline_markdown_sequence_after_its_initialize`
  in the CLI's `sequence_list_parity` module. They check composed prompt
  text, two successive inline writes, one child initialization and one
  nested output array. The prompt-call test also checks that a parent's
  runtime write to an isolated key does not reach the child.
- Lifecycle timing was checked by
  `markdown_row_action_precedes_initialize_and_provider_launch` and
  `markdown_expression_row_refusal_reaches_blocked_after_initialize` in the
  same module. The latter reads `err.detail.row` and `err.detail.property`
  through the handler and checks the absence of a start event or launch.
- `just check-tier-coverage claudine` passed with zero stranded tests.
  The standalone graph-routing test now uses a detached fixture to
  remove its dependency on repository configuration.
- The separate `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles`
  slice passed all 23 tests, including the inventory guard. The initial
  focused slice passed 60 tests, for 83 targeted passes in total.
- Root `just shipped-schemas` regenerated both shipped bundles and the
  Claudine lifecycle artifact. Claudine-area `just lint` passed.

### Full suite

The scope calculator returned `change_class: package` with packages
`claudine`, `claudine-cli`, `darkmatter`, `darkmatter-cli`,
`darkmatter-lsp`, `test-toolkit`, and `simplified-schema`. The required
`just test` selected 16,197 L1 tests and stopped after 798. It recorded
791 passes, seven failures, 16 tier exclusions, and no tests at or above
five seconds. Fail-fast left 15,399 selected tests unrun.

Each failure also reproduced alone with `composition.markdown_row_action`
at the fixture's first executable key. These tests load executable rows
from `seq.md` and require the executable fixture migration scheduled in
Phase 4. The affected tests in
`composition::lifecycle::prewarm::sequence::tests` were:

- `container_events_are_collected_with_their_lexical_frontmatter`
- `nested_container_submissions_share_the_sequence_frontmatter`
- `task_stacks_resolve_with_the_tasks_captured_inputs`
- `a_disabled_handle_walks_nothing`
- `every_early_phrase_of_three_prompts_is_queued_before_any_step_runs`
- `task_stacks_use_task_playback_and_prompt_lifecycles_use_the_user_configuration`
- `task_inputs_unresolved_values_and_captures_are_left_late`

The full test gate exited 100. Phase 2 implementation is recorded in the
plan, and its full verification remains incomplete. The dependent-package
sweep requires a green primary suite and was skipped. Linux verification
reused the existing platform-neutral reference and file identity helpers.
The broader input matrix and editor parity are Phase 3 work.

## Phase 3

The worktree already contained the Phase 2 implementation. Phase 3 tracks its
edits relative to that starting state. The behavior-to-test map starts with
public API regressions for passive row identity, retained authored findings
during deferral, and expression inputs replaced by `initialize`. The editor
tests exercise the LSP protocol with the shipped schema and lifecycle members
installed in a format 4 registration. The input matrix uses public planning
and whole-YAML validation in process. These are L1 tests. The CLI and language
server checks cross the invocation and registration boundary with the real
consumers.

### Verification map

- Passive row identity, authored order, and matching live detail and source
  use `passive_inline_action_errors_share_one_authored_row` and
  `markdown_state_actions_each_report_once_and_keep_the_valid_sibling_preview`.
  The latter uses the CLI's JSON report and verifies the exit status and
  inert initializer. The existing dry-run snapshots cover the three
  registered codes on their separate CLI routes.
- `passive_keeps_authored_findings_when_a_list_template_defers` and
  `passive_formal_list_preserves_template_and_row_refusals` cover
  independent findings on a whole list, including null and malformed
  action values. `passive_root_expression_waits_for_initialize_set`,
  `passive_initializer_file_reference_defers_without_writing`, and
  `passive_shell_source_is_inert` exercise the unavailable inputs.
  `markdown_expression_row_refusal_reaches_blocked_after_initialize`
  covers the live lifecycle route, including the absence of launches.
- The editor's `markdown_states_*` tests exercise the real language
  server with shipped registration files and a verified format 4
  manifest. They cover inline rows, YAML dispatch, raw selectors,
  state and YAML task completion, lifecycle codes and typed detail,
  source and owner ranges, and re-observation of a changed unsaved
  buffer. `dmls_has_no_claudine_dependency` verifies the crate boundary.
- `markdown_state_source_shape_matrix_uses_public_planning` covers
  omitted, null, scalar, mapping, mixed-invalid, all-invalid, and empty
  sequence values. The same test covers absent and null action markers,
  malformed and empty prompt declarations, prologue-only input, and
  explicit state null blocking a template default. The foreign name
  and selected rows cases are in `list_sequence_routes`.
  `an_empty_shell_result_is_a_valid_zero_row_plan` covers the empty
  shell control through the public resolver's runner boundary.
- Claudine's `loader_matrix` and duplicate-key cases own library loader
  admission for YAML, Markdown, JSON/JSON5, and JSONL/NDJSON. Darkmatter's
  `the_builtin_list_loader_admits_one_yaml_document_and_preserves_null`
  covers the distinct whole-YAML admission boundary.
  `list_declarations_keep_absent_and_empty_mappings_distinct_from_null`
  and the existing `list_yaml_validation` cases cover declared shapes,
  missing and null rows, the explicit empty list, and malformed members.

The changed input reads keep native YAML null in the parsed value and
check mapping and array shapes before traversing them. The editor only
projects observations of documents that its parsers admit. A failed parse
has no typed row observation. JSON/JSON5 and line-delimited observations
also check authored member counts before accepting a JSON map because
conversion would collapse duplicate keys. The focused Claudine run
passed all 67 tests. The first Darkmatter run passed all 29 tests.

### Package gates

The requested affected-scope command reported `change_class: package`
and packages `claudine`, `claudine-cli`, `darkmatter`,
`darkmatter-cli`, `darkmatter-lsp`, `test-toolkit`, and
`simplified-schema`. The command evaluated the entire worktree,
including the Phase 2 changes already present at the start.

Claudine's full `just test` exited 100. It ran 798 of 16,206 selected
tests, with 791 passes and seven failures before nextest stopped.
No test that ran reached 5 seconds. Nextest left 15,408 tests unrun
after the failures and excluded 16 tests in the canonical L1 scope.
All seven failures reproduced individually with `just test-slice`
and the exact test name. Each fixture writes an executable action into
a Markdown state row, which the Phase 2 admission rejects before the
prewarm assertions can run. These are the same failures reported in
the Phase 2 handoff. Phase 4 owns the executable fixture migration.

Within `composition::lifecycle::prewarm::sequence::tests`, the
failing tests were

- `a_disabled_handle_walks_nothing`
- `container_events_are_collected_with_their_lexical_frontmatter`
- `every_early_phrase_of_three_prompts_is_queued_before_any_step_runs`
- `nested_container_submissions_share_the_sequence_frontmatter`
- `task_stacks_resolve_with_the_tasks_captured_inputs`
- `task_stacks_use_task_playback_and_prompt_lifecycles_use_the_user_configuration`
- `task_inputs_unresolved_values_and_captures_are_left_late`

The affected Rust source files are enumerated in this document's
`source_files_during_phase_3` metadata. The spec needed no frontmatter
changes. Implementation verification runs on Linux. The changes reuse
the existing guarded file resolution, portable path identities, and
headless protocol fixtures. They add no native OS APIs or process paths.

### Final focused results

- Claudine's final focused slice passed 67 tests. The added
  `passive_yaml_call_retains_the_markdown_rows_and_their_authored_ordinals`
  passed separately through a YAML task calling a Markdown sequence.
  The boxed-error adjustment in the matrix test passed an exact rerun.
- Darkmatter's final focused slice passed 51 tests, including
  `markdown_states_projects_a_literal_map_action_at_the_operator`.
  It confirmed the projected key points to the Markdown operator and
  keeps the original data row as related information. The slice also
  passed the existing list editor and lifecycle error regressions.
- Claudine's `just lint` passed after the matrix test adjustment.
  All 15 diagnostic transport guards passed within that recipe.
- The downstream package sweep requires successful direct-package
  gates. The full Claudine test failure prevented that sweep.
  The targeted checks for the directly changed Darkmatter packages ran.
- `just check-tier-coverage claudine darkmatter` passed for both
  areas with zero stranded tests.

Phase 3's three implementation tasks are checked in the plan. The
required full Linux test gate remains blocked by the executable
fixture migration. The feature cannot be reported as passing that
gate.

## Phase 4

- Migrate executable fixtures through the same public boundaries their assertions cover. The subprocess traces and container example exercise Claudine's normal entry point with authored files (L1, F2 for the CLI/filesystem contract). Darkmatter independently replays the trace expectations (L1, F1 for the lifecycle policy with scripted host outcomes).
- Preserve the TTS prewarm assertions on early candidates, before-launch ordering, no-launch rejection, and provider settings. The existing L1 subprocess tests use the original prompts and recorder with the executable sequence moved to YAML (F2 for CLI orchestration, F1 for synthesized provider behavior).
- Keep executable schema, key-location, and dispatch assertions on the YAML contract through the installed-schema consumers and Claudine CLI. Keep state authoring, Markdown trigger selection, and early refusals on the Markdown contract. No input reader changes are planned in this phase. The existing input robustness matrices remain in force.
- Updated the author guides and both Claudine skills with state-only Markdown, whole-list rendering, executable YAML calls, selection, the wrapper exception, and the authored versus computed refusal boundary. The lifecycle example uses `composition.markdown_row_action` and `err.detail.property` on a computed row. The downstream ergonomic spec and held plan now distinguish source classification from task dispatch, use schema isolation for called Markdown, scope executable options to task authors, and refuse executable whole-list targets. The hold and research-fleet migration are intact. The parsing research sketch is labeled proposed.
- Ran root `just shipped-schemas` and `just shipped-schemas --check` from Simplified Schema, Darkmatter, and Claudine. All generated bytes, including the lifecycle catalog, were already current. Ran `just publish-skills` in Claudine and Darkmatter using the checkout's `md`. The caller skill retains literal expressions and current canonical references. Claudine's unrelated research summary for plugins emitted its existing undeclared-`err` warning, and publication skipped the empty steering summary.
- The worktree's HEAD advanced from `1454e611a` through four externally created commits during the run. No staging or commits were performed by this session. The phase inventory uses the original starting commit and the current working tree so it includes changes already captured externally.
- The focused Claudine command `just test-slice 'test(/^(sequence_containers|lifecycle_traces|tts_prewarm|registration_formats)::/)'` passed all 104 L1 tests without a slow test. It covered the seven migrated lifecycle traces, the prewarm failures reported by Phases 2 and 3, both installed registration variants and their manifest, and the normal CLI run of the shipped container example with its native output array.
- The installed format 4 suite exercised explicit republishing from format 3, manifest and registered sequence-list inspection, idempotent setup, recovery from a damaged member, and the persisted reads under both formats. Darkmatter's 44-test CLI and DMLS slice passed, including installed bundle discovery and whole-YAML key parity.
- The `sequence_undefined` control was already migrated by Phase 2. It contains a named Markdown state and a real body, while the finding still omits `sequence:`. The new CLI checks `sequence_sources_cli::an_actionless_markdown_sequence_is_refused_at_its_declaration` and `sequence_sources_cli::a_yaml_step_without_an_executable_is_refused` separately pin the two file contracts. They include the original actionless source and the corresponding bodyless executable case. The existing `sequence_list_parity` regressions continue to cover no-launch refusal and preflight error handling.
- The 117-test Claudine schema slice passed. It covers the real shipped YAML example and frozen review loop, the shipped corpus inventory, whole-document syntax and schema, prepared contract parity, and Markdown matching and refusal. The deepest recursion matrix took 12.279 seconds in the combined run and 12.644 seconds alone. Eight tests now cover the same four container shapes and two phases, each in 1.890–2.099 seconds. Four other cancellation schema cases now share one prepared contract per test, taking about 1.1 seconds alone after the earlier 5.929–6.257 seconds in the slice.
- The real CLI probes for shell actions, task guards, execution parity, and retry pass state remain in their existing modules. The complete focused slices covered 422 cases, with 16 additional isolated passes. Library coverage includes a 160-test sequence unit slice, a 174-test task slice, and 34 provider prediction and preparation tests. Invalid commands and malformed operands use their original value shapes. Tests that isolate a later parser use an unkinded executable YAML owner so the formal schema does not preempt the target error. The named task/schema controls exercise the shipped whole-YAML contract.
- The additional lifecycle slice passed 164 tests, and the later-state and dry-run fixture slices passed 312. The library preflight and passive walk slices passed 360 tests. These covered the existing preflight shape, address and effect assertions on the YAML task routes and retained direct Markdown state probes.
- Individual process-ID reruns preserved the same child identity and before-approval refusal. The looping root probe used the workflow's own inline prompt so the arithmetic refusal still tests the unbound loop value. The root-probe matrix moved task rows into a whole YAML wrapper where the test depends on a Markdown invocation body and its source offsets.
- The group-branch fixture adds its previously absent value to the YAML workflow with `append_line`. Each branch still exercises the same memory versus on-disk distinction, with the original default value supplied when the property is absent.
- The Linux tier audit reported zero stranded tests. The Windows-only cancellation fixture uses the same harness and relative references with a YAML execution document. There were no production OS, process-control, or path-handling changes. Local verification uses the Linux L1 tier, with real-terminal tiers and Windows execution outside this run.
- The 302-test CLI behavior slices and 448-test CLI diagnostics slices passed without a slow test. `launch_trigger_schemas::an_executable_sequence_rejects_a_task_operation_of_the_wrong_type` keeps the original array-valued operation, checks its authored pointer, and verifies zero launches. `dry_run_schema_key_occurrences::a_called_markdown_sequence_locates_the_action_and_marks_both_calls_unchecked` verifies that two callers produce one located row-action problem and two scoped task deferrals. Both use L1 CLI subprocesses (F2).
- The paired dry and live cases in `dry_run_inline_prompt_declarations::sequence_null_leaves_the_chained_prompt_available` cover the root, referenced task, and standalone composition. The `a_bodyless_root_still_needs_an_action` cases cover absent and null prompts on both file contracts. Malformed arrays still cover wrong-type diagnostics, body preview, and the live lifecycle cause. The `dry_run_with_defects` fixtures now run independently to keep each test within the L1 budget.
- The seven corrected root-independent cases passed in isolation and kept the two-error checks, Markdown selection trail, and task deferrals. The invocation configuration and launch identity controls likewise passed isolated reruns. The affected-scope probe reported the Claudine contract adapter as the direct dependent. Its L1 tests are part of the Claudine area gate.
- The 86-test body-section slice passed with a longest test of 3.145 seconds. YAML tasks own lifecycle changes and Markdown prompts own the body text. Selected Markdown rows retain the stale-reference reread coverage. The tests check dry-run non-mutation, live prompt content, and authored attribution. The independent controls retain the difference between no authored action and an authored action that composes to empty text.
- The one area-wide Linux run, `just test --no-fail-fast`, executed 16,225 L1 tests in 627.272 seconds. It reported 16,192 passes and 33 failures. The timing report recorded zero at or above 5.0 seconds. The gate exposed additional fixtures and diagnostic expectations that predated the Markdown state contract, including the shared provider-review helper, approval ordering, supplier provenance, and static prompt preflight. Each failure was rerun by its exact name after correction.
- `just lint` passed. Its transport and error guard slice also passed all 15 tests, with none at or above five seconds.
- All 33 failing cases were cleared through exact L1 reruns. The nested launch-value case now checks the independent preview error alongside the schema failure and still checks that the live run starts no provider. The preflight supplier case exposed a report projection defect on both Markdown and YAML. The root schema finding now carries the existing lifecycle supplier phrasing, with the original Markdown input and a YAML case asserting the invalid field and value, the supplier, and no launch. Child owner reports do not infer a supplier from parent assignments. The final diagnostic slice passed all 98 tests.
- The full Linux L1 invocation excluded 16 existing ignored tests. They were the subprocess fixture `child_reports_its_lookup`, the measurement spikes `pipeline_spike_c1_group_leg_state`, `pipeline_spike_c3_container_snapshots`, `pipeline_spike_a4_group_step`, `pipeline_spike_c6_prewarm_batch`, `pipeline_spike_c7_literal_hint_prediction`, and `x2_spike_alternative_walks`, and the performance probes `perf_compose_empty_partial_meets_target`, `perf_compose_long_prefix_meets_target`, `perf_inline_compose_empty_partial_meets_target`, `perf_enter_compose_partial_meets_target`, `compose_emits_first_stderr_byte_within_budget`, `bench_system_prompt_resolution_cold_and_warm`, `bench_resolve_and_prepare_step_by_step`, `bench_request_topology_probe_and_reuse`, and `bench_raw_darkmatter_compose_passes`. The existing L2, live-provider and native Windows tiers were outside this Linux L1 run.
- The final `just check-tier-coverage claudine` found zero stranded tests. Darkmatter's `just test-slice 'test(/^lifecycle_boundary::replay::/)'` passed all 48 tests. Together with the 44 CLI and DMLS schema tests, this covers the changed Darkmatter consumers. The Claudine contract adapter ran through the area gate. The shipped research inputs remained as authored and their full-run tests passed.
- The final seven-test supplier slice and scoped `just _lint claudine-cli` passed after restricting attribution to the root's own schema. The single full L1 run and the subsequent exact and scoped results are separate evidence. The full area gate runs again in Phase 5.
- The affected-scope check with `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` classified the work as `package`. It found `claudine`, `claudine-cli`, `test-toolkit` (the archive-path lint companion), and `darkmatter` in the remaining worktree edits, with `claudine-contract` as a direct dependent. The metadata inventory includes the Darkmatter CLI and language server tests captured by the external commits.


## Phase 5

- Started end-to-end verification on Linux. The worktree already carried Phase 4 source and fixture changes, some committed separately and some uncommitted. The previous phase's inventory remains the record of those changes.
- The public runtime proof uses the normal Claudine CLI, a temporary filesystem, and fake providers (L1, F2 at the CLI and workflow/filesystem boundaries). The passive proof checks JSON diagnostics and side-effect markers at the same boundary. The headless editor proof uses the DMLS protocol and the same authored fixture shapes (L1, F2). Provider wire behavior is outside this phase's parity claim.

- Diagnostic parity passed. The same YAML list fixture reaches the live `blocked` handler, the passive JSON envelope, and the headless DMLS session without evaluating the failing template. It verifies four authored keys including explicit null, an optional row/name absent on template keys and present on row keys, primary key coordinates, and the related owner location. The in-process route test distinguishes consuming a malformed list (`dm.list.invalid_root`) from dispatching it (`composition.list_not_runnable`) and checks detail, position, related site, and absence of tasks.
- Targeted editor coverage passed (8 tests). It includes clearing stale findings after an unsaved edit, raw selected data and projected action keys, typed lifecycle completions, an empty actionless sequence, computed rows unavailable to the editor, and Darkmatter's own list diagnostic. The targeted CLI and library diagnostic slice (4 tests), the shared live/passive fixture pair (2 tests), and the shell deferral/refusal test (1 test) passed. The declared body that renders empty reports `dm.compose.empty_body` through the existing live/dry invocation cases. The prologue-only and inline-prompt controls each launch both state rows.
- Timing follows the existing lifecycle contract. An authored inline refusal fires no events. A computed root refusal runs `initialize`, `blocked`, and `finalize` without a row or provider launch. A called computed refusal enters the child, runs its `blocked` and `finalize`, and reaches the parent's `failure` with the original typed code. An explicit error or failed action in a blocked handler can trigger its scope's failure cleanup; a successful blocked handler does not. Blank authored shorthand remains subject to the shared list name rule and reports the typed invalid-name finding. Blank lines in line-delimited sources remain separators.
- The first fleet replay exposed a Phase 3 regression. The passive checker marked initializer assignments unavailable before it knew whether a Markdown file invoked an executable workflow. That turned all 22 research roster reports into deferred task lists and erased their previews. The synthetic fleet regression demonstrated the defect first. The checker now makes its existing whole-reference classification before applying those deferrals, so legacy workflow previews use the supplied inputs. The Markdown computed-row deferral control still passes.

- Runtime parity passed. `inline_list_and_load_data_share_prepared_rows_and_live_results` compares all shared row fields and native outputs with an explicit file-read policy, a caller file setter with decoys beside the owner and list, an initialize write, dependent defaults, duplicate names that collide with an authored suffix, native and quoted numbers, and a null that suppresses the default. The quoted number is still a string in the published row after schema validation. Every recorded launch uses Goose in both forms. Each YAML call route exercises both list forms, ordinary inheritance, and isolated inputs. The prompt route also tests explicit `with` and native nested outputs. The retry/loop case changes the list on disk on its first failed launch and confirms that the remaining attempts keep the admitted row order, identifiers, and template values.
- Replayed the 27 baseline commands with `bash baseline/capture.sh "$PWD/target/debug/claudine" "$PWD/target/debug/claudine-fake-echo" <out-dir>` from the repository root, using the verified local binary. Every normalized JSON field, human report, stderr file, command, and exit code matched the Phase 1 capture. All 27 rendered previews matched after normalizing the rendered current date from December 1 and December 2 in the two captures. Both report modes had 18 successful checks and the same 9 pre-existing refusals. The research artifact tests, authored fleet inputs and rosters, and baseline capture remained intact. The shipped YAML container example returned `["outer", ["inner"], {"lint": "clean"}]` through the normal CLI.
- Pre-existing dry-run refusal inputs in both captures are `claudine/docs/research/providers/agent-cli/_fleet.md`, `claudine/docs/research/providers/agent-errors/_fleet.md`, `claudine/docs/research/providers/reasoning-level/_fleet.md`, `claudine/docs/research/providers/steering/_fleet.md`, `biscuit-tui/docs/style-guide/_style-guide.md`, `biscuit-terminal/docs/research/multiplexing/_fleet.md`, `biscuit-terminal/docs/research/terminals/_fleet.md`, `darkmatter/docs/research/parsing/overview.md`, `biscuit-tui/docs/components/_build.md`.

| Requirement | Targeted L1 coverage |
| --- | --- |
| Inline, whole-list and `load_data` results, source-relative preparation, input types and provider selection | `sequence_list_parity::inline_list_and_load_data_share_prepared_rows_and_live_results` |
| Both state forms through both YAML calls with inherited, isolated and explicit inputs | `sequence_list_parity::yaml_prompt_call_runs_a_markdown_sequence_with_filtered_caller_inputs` and `sequence_list_parity::yaml_sequence_call_runs_an_inline_markdown_sequence_after_its_initialize`, both with `case_1_inline` and `case_2_whole_list` |
| Frozen state and template values through retry and loop | `sequence_list_parity::a_retried_loop_uses_the_first_list_order_and_template_values` |
| Authored root refusal and initialized computation at the lifecycle boundaries | `sequence_list_parity::markdown_row_action_precedes_initialize_and_provider_launch`, `sequence_list_parity::markdown_expression_row_refusal_reaches_blocked_after_initialize`, and new `sequence_list_parity::a_called_computed_state_failure_stops_the_parent_before_the_next_row` |
| Prologue-only and inline prompts run, and authored bodies can render empty | New `sequence_list_parity::prologue_only_markdown_sequence_launches_a_body_for_each_row`, existing `sequence_list_parity::direct_markdown_sequence_runs_its_inline_prompt` and `sequence_live_empty_prompt::a_mixed_empty_body_is_generic_in_the_{live_failure,dry_finding}::case_3_invocation` |
| Real fleet preview with the initializer's caller input supplied | `sequence_list_parity::a_whole_yaml_workflow_keeps_the_supplied_research_prompt_in_its_dry_run`, unchanged `research_sequence_artifacts`, and the Phase 1 baseline replay |
| Shared authored keys, detail and locations across the real commands and DMLS | `sequence_list_parity::whole_list_template_refusal_reaches_live_blocked_with_the_authored_site`, `dry_run_check::whole_list_state_actions_keep_their_typed_sites_in_the_passive_report`, and `claudine_schema_discovery::markdown_states_observes_all_authored_actions_without_evaluating_templates` |
| Malformed consumed list, executable rejection, computed and selected data, and stale edits | Extended `list_sequence_routes::direct_list_dispatch_reports_its_kind_before_row_structure` and `claudine_schema_discovery::markdown_states_reports_authored_null_action_and_missing_action`, with the existing `list_sequence_routes` and `claudine_schema_discovery::markdown_states_*` controls |
| Passive source deferral and unapproved live shell source are inert | `sequence_list_parity::a_passive_or_unapproved_shell_source_never_launches_the_source`, and existing `list_sequence_routes::passive_root_expression_waits_for_initialize_set` |
| Migrated executable example publishes nested ordered outputs | Existing `sequence_containers::shipped_container_example_runs_through_the_normal_sequence_command` |

### Package gates

- Linux x86-64, Rust 1.98.1, nextest 0.9.140. `NEXTEST_TEST_THREADS=8 just test --no-fail-fast` in `claudine/` ran 16,236 L1 tests in 17m 29s. All passed and none reached 5.0s. The full gate includes unchanged research artifact tests, both registration formats, Claudine schema freshness, and the migrated lifecycle traces. `just lint` in `claudine/` passed, including all 15 transport guards.
- Darkmatter's scoped checks passed serially using the ordinary L1 build. The library slice selected 110 tests from `list_yaml_validation`, `diagnostic_projection`, `report_diagnostics`, `shared_diagnostics`, `lifecycle_boundary::replay` and the exact shipped artifact freshness test. Its CLI slice selected all 11 tests in `claudine_schema_bundle`. The final editor slice selected 36 tests in `claudine_schema_discovery`, `claudine_schema_key_parity`, the malformed-list editor case, and the observed diagnostic position test. No selected case was slow. `BISCUIT_TEST_NARROW='test(=shipped_artifacts::shipped_artifact_is_fresh)' just _test simplified-schema --features work-counters,terminal` passed in `simplified-schema/`. Broader tests in those packages were outside the targeted scope.
- The root `just test` shortcut rejected the library, CLI and Simplified Schema single-package selectors before running tests because the runner split one package-with-features specification into multiple arguments. The area slices and package recipe above recovered those checks. The root `just test darkmatter/dmls` selector worked and passed its initial 35-case editor slice.
- Darkmatter lint first flagged a `BTreeSet<Uri>` and production functions after a test module, both from the editor integration. The router now sorts and deduplicates the same URIs in a vector, keeping publication order and uniqueness. The existing repeat-edit and multi-finding tests exercise that path. The observed-diagnostics test module moved intact to the end of its file. The final DMLS slice passed after these changes, and the repeated `just lint` in `darkmatter/` passed, including the Zed WASM compile check. Claudine has no DMLS dependency, so the editor-only lint fixes did not invalidate Claudine's gate.
- `just check-tier-coverage claudine darkmatter` passed with zero stranded tests. `just slow-tests fresh` passed before completion metadata was written. The final diff preserved fleet data, the generated action catalog and older bundle readability. Tested source classifications cover direct and referenced executable YAML, inline Markdown states, whole lists, raw selections and projections, and deferred expression and shell sources. Claudine, Darkmatter, and Simplified Schema all passed their shipped artifact freshness tests.
- From the repository root, `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` reported `change_class: package` and `packages: [claudine, claudine-cli, darkmatter-lsp, test-toolkit, darkmatter]`. The whole-area Claudine gates were required. The scope calculator identifies `claudine-contract` as the reverse dependency, and it ran in the Claudine area gate.

The 16 skipped tests in the full Claudine run are the existing ignored fixtures and performance probes.

- `claudine` / `composition::sequence::task::tests::pipeline_spike::pipeline_spike_a4_group_step`
- `claudine` / `composition::sequence::task::tests::pipeline_spike::pipeline_spike_c1_group_leg_state`
- `claudine` / `composition::sequence::task::tests::pipeline_spike::pipeline_spike_c3_container_snapshots`
- `claudine` / `doctor::path::tests::child_reports_its_lookup`
- `claudine` / `pipeline_spike::tests::prediction::pipeline_spike_c7_literal_hint_prediction`
- `claudine` / `pipeline_spike::tests::prewarm::pipeline_spike_c6_prewarm_batch`
- `claudine-cli::l1` / `completion_perf::perf_compose_empty_partial_meets_target`
- `claudine-cli::l1` / `completion_perf::perf_compose_long_prefix_meets_target`
- `claudine-cli::l1` / `completion_perf::perf_enter_compose_partial_meets_target`
- `claudine-cli::l1` / `completion_perf::perf_inline_compose_empty_partial_meets_target`
- `claudine-cli::l1` / `compose_ttff_perf::compose_emits_first_stderr_byte_within_budget`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_raw_darkmatter_compose_passes`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_request_topology_probe_and_reuse`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_resolve_and_prepare_step_by_step`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_system_prompt_resolution_cold_and_warm`
- `claudine-cli::bin/claudine` / `completion::schema_completion::tests::x2_spike::x2_spike_alternative_walks`
