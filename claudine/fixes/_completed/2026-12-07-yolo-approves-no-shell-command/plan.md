---
kind: plan
total-phases: 4
created: 2026-12-07
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/wrap/composition/mod.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/shell_options.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_initialize_acceptance.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/container_prep_state.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/darkmatter_config_gate.rs
    - claudine/cli/tests/l1/document_environment_routes.rs
    - claudine/cli/tests/l1/dry_run_discovery_shapes.rs
    - claudine/cli/tests/l1/dry_run_launch_refusals.rs
    - claudine/cli/tests/l1/dry_run_root_probe.rs
    - claudine/cli/tests/l1/dry_run_with_defects.rs
    - claudine/cli/tests/l1/level1_lifecycle_shell_terminal_pty.rs
    - claudine/cli/tests/l1/lifecycle_edit_action.rs
    - claudine/cli/tests/l1/lifecycle_failure_causes.rs
    - claudine/cli/tests/l1/lifecycle_literal_escapes.rs
    - claudine/cli/tests/l1/lifecycle_prep.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/loop_break.rs
    - claudine/cli/tests/l1/loop_primitives.rs
    - claudine/cli/tests/l1/loop_retry_passes.rs
    - claudine/cli/tests/l1/loop_startup_source.rs
    - claudine/cli/tests/l1/null_invocation_setter.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_dry_run_parity.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_groups.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/task_guards.rs
    - claudine/cli/tests/l1/unknown_member_identity.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/cli/tests/l1/wrap_sigint.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/harness/shell.rs
    - claudine/lib/src/harness/shell/tests.rs
    - claudine/lib/tests/l1/sequence_schema.rs
    - claudine/registration/shared.yaml
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/user-events/shell/not-approved/event.md
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - claudine
    - claudine-cli
    - darkmatter
    - darkmatter-lsp
source_files_during_phase_2:
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/wrap/composition/runner.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/shell_options.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/l1/dry_run_launch_identity.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/provider_bypass_refusal.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/system_facts/tests.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - claudine/cli/src/commands/wrap/harness_orch/shell_options.rs
    - claudine/cli/src/commands/wrap/harness_orch/shell_options/tests.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/bin/fake_goose/main.rs
    - claudine/cli/tests/common/review_screen.rs
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/dry_run_launch_identity.rs
    - claudine/cli/tests/l1/lifecycle_handoff_state.rs
    - claudine/cli/tests/l1/lifecycle_prep.rs
    - claudine/cli/tests/l1/lifecycle_shell_templates.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/provider_bypass_refusal.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/wrap_compose_preflight.rs
    - claudine/cli/tests/l1/yolo_shell_approval.rs
    - claudine/cli/tests/level2/level2_ac28_lifecycle_lazy_roots.rs
    - claudine/cli/tests/level2/level2_lifecycle_action_forms.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_lifecycle_foreground_handoff.rs
    - claudine/cli/tests/level2/level2_perf_capture.rs
    - claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs
    - claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs
    - claudine/cli/tests/level2/level2_wrap_ctrl_c_loop_wedge_tmux.rs
    - claudine/cli/tests/level3/level3_linux_sequence_ctrl_c.rs
    - claudine/cli/tests/level3/level3_sequence_ctrl_c.rs
    - claudine/cli/tests/level3/level3_windows_sequence_ctrl_c.rs
    - claudine/docs/examples/sequence-containers.yaml
    - claudine/lib/generated/shipped.json
    - claudine/lib/tests/l1/shell_permission_parity.rs
    - claudine/registration/shared.yaml
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - prompts/_pr/dirty.md
    - prompts/_prompt.md
    - prompts/_reviews/review-implementation.md
    - prompts/_reviews/suggestion-review.md
    - prompts/dependency-upgrade.md
docs_updated_during_phase_3:
    - claudine/README.md
    - claudine/cli/README.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/traces-and-logging.md
    - claudine/docs/topics/wrapped-execution-switches.md
    - darkmatter/docs/topics/permissions.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/cli-reference.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_4:
    - claudine/cli/tests/l1/dry_run_launch_identity.rs
    - claudine/cli/tests/l1/sequence_ctrl_c_windows.rs
    - claudine/cli/tests/l1/yolo_shell_approval.rs
docs_updated_during_phase_4: []
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/os/build-hosts.md
source-code:
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/sequence.rs
    - claudine/cli/src/commands/wrap/composition/mod.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/runner.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/shell_options.rs
    - claudine/cli/src/commands/wrap/harness_orch/shell_options/tests.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/bin/fake_goose/main.rs
    - claudine/cli/tests/common/review_screen.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_initialize_acceptance.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/container_prep_state.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/darkmatter_config_gate.rs
    - claudine/cli/tests/l1/document_environment_routes.rs
    - claudine/cli/tests/l1/dry_run_discovery_shapes.rs
    - claudine/cli/tests/l1/dry_run_launch_identity.rs
    - claudine/cli/tests/l1/dry_run_launch_refusals.rs
    - claudine/cli/tests/l1/dry_run_root_probe.rs
    - claudine/cli/tests/l1/dry_run_with_defects.rs
    - claudine/cli/tests/l1/level1_lifecycle_shell_terminal_pty.rs
    - claudine/cli/tests/l1/lifecycle_edit_action.rs
    - claudine/cli/tests/l1/lifecycle_failure_causes.rs
    - claudine/cli/tests/l1/lifecycle_handoff_state.rs
    - claudine/cli/tests/l1/lifecycle_literal_escapes.rs
    - claudine/cli/tests/l1/lifecycle_prep.rs
    - claudine/cli/tests/l1/lifecycle_shell_templates.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/loop_break.rs
    - claudine/cli/tests/l1/loop_primitives.rs
    - claudine/cli/tests/l1/loop_retry_passes.rs
    - claudine/cli/tests/l1/loop_startup_source.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/null_invocation_setter.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_ctrl_c_windows.rs
    - claudine/cli/tests/l1/sequence_dry_run_parity.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_groups.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/task_guards.rs
    - claudine/cli/tests/l1/unknown_member_identity.rs
    - claudine/cli/tests/l1/wrap_compose_preflight.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/cli/tests/l1/wrap_sigint.rs
    - claudine/cli/tests/l1/yolo_shell_approval.rs
    - claudine/cli/tests/level2/level2_ac28_lifecycle_lazy_roots.rs
    - claudine/cli/tests/level2/level2_lifecycle_action_forms.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_lifecycle_foreground_handoff.rs
    - claudine/cli/tests/level2/level2_perf_capture.rs
    - claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs
    - claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs
    - claudine/cli/tests/level2/level2_wrap_ctrl_c_loop_wedge_tmux.rs
    - claudine/cli/tests/level3/level3_linux_sequence_ctrl_c.rs
    - claudine/cli/tests/level3/level3_sequence_ctrl_c.rs
    - claudine/cli/tests/level3/level3_windows_sequence_ctrl_c.rs
    - claudine/docs/examples/sequence-containers.yaml
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/system_facts/tests.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/harness/shell.rs
    - claudine/lib/src/harness/shell/tests.rs
    - claudine/lib/tests/l1/sequence_schema.rs
    - claudine/lib/tests/l1/shell_permission_parity.rs
    - claudine/registration/shared.yaml
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/user-events/shell/not-approved/event.md
    - prompts/_pr/dirty.md
    - prompts/_prompt.md
    - prompts/_reviews/review-implementation.md
    - prompts/_reviews/suggestion-review.md
    - prompts/dependency-upgrade.md
documentation:
    - .claude/skills/os/build-hosts.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/cli-reference.md
    - claudine/README.md
    - claudine/cli/README.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/traces-and-logging.md
    - claudine/docs/topics/wrapped-execution-switches.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/topics/permissions.md
completed-phase: 4
implemented: true
---

# Separate provider bypass from shell approval

## Summary and Definition of Done

Claudine routes `--yolo`, `-y`, `CLAUDINE_YOLO=true`, and effective frontmatter
`yolo: true` to provider launch. All Claudine shell sites use the normal
approval policy. A sequence's known commands are audited before its tasks
start, and subsequent discoveries use the recorded approvals. An unapproved
command runs neither itself nor its dependent provider. The reproduction exits
1 under normal, flag, and environment invocations, and each invocation exits
0 with `exact git --version` saved.

The shared state-passing rule supplies `yolo` to called documents, including
nested sequences, lifecycle calls, and local transclusions. Effective launch
intent respects call overrides, authored booleans, and sender isolation.
Live launches and passive previews agree on the request, while provider
reporting still reflects what the provider applied.

The existing refusal codes, reasons, and remedies survive. A known provider
bypass request appears as the optional boolean
`err.detail.provider_bypass_requested` on an open-window missing approval.
Terminal output, structured diagnostics, lifecycle handlers, and DMLS use
the same published contract. The implementation log records affected prompts,
permission rules, and recipe migration. The updated documentation, generated
schemas, published caller skill, and verification results are ready for review.

### Refreshed on 2026-12-08 against the current tree

Every cited path and symbol was rechecked at `3b414a04b`, after
`2026-12-05-event-templates-own-their-messages` landed. The files, functions,
types, tests, fixtures, prompts, and recipes this plan names exist with the
behavior it describes, and nothing it says to add exists yet. The seven
`apply_composition_shell_overrides` call sites and three re-exports in Rule 2
were recounted and match. These points changed.

| Change in the tree | Effect on this plan |
| --- | --- |
| `commands/sequence.rs::expand_shell_source` now projects an approval refusal through `composition::preflight::shell_approval_refusal` into `SequenceShellCause::Refused` on `SequenceShellFailed`. The root runner closure in `run_sequence_inner` then places a refused root command at the `sequence` value and calls `locate_sequence_refusal`. | Rule 3 now names that projection as the one other verdicts keep, and says the closed miss is mapped ahead of it and the root's relocation stays as it is. |
| `CompositionError::ShellApprovalUnavailable` and `ShellCommandDenied` carry `authored`, the command's proven opener, set from `CommandLocation::authored()` in `composition/preflight.rs`; reports cut the authored excerpt from it. | Rule 6 now lists the captured site among what the enrichment preserves. Rule 10 now says each per-source pass keeps its command's own location and `authored` span. |
| `located_diagnostic_guard.rs` in `claudine/lib/tests/l1/` and `claudine/cli/tests/l1/` lists every construction of a located diagnostic by file and enclosing item, with counts. The tables name `composition/preflight.rs`, `composition/error/user_events.rs`, `commands/compose/prep.rs`, `commands/document_check/preview.rs`, and `commands/wrap/harness_orch/loop_control.rs`, which this plan edits. | Rule 6 now says to update the tables when a listed construction moves or a new one is added. |

## Phase 1 — Remove shell approval bypasses

### Necessary Rules

1. **Build on the shared state-passing fix.** Schedule this plan after
   `2026-12-06-one-state-passing-rule`, including its live and passive caller
   migrations. Its spec is currently finalized and its implementation is pending.
   Consume its shared caller layers, sender isolation, and canonical preparation.
   This plan supersedes only its decision to isolate `yolo` globally and its
   prediction about the review router's permission default. Do not edit that
   specification or plan. The resume replay change in
   `2026-12-07-resume-keeps-permission-bypass` owns provider replay and
   compatibility checks. This fix uses their launch intent and preserves both contracts.

2. **Keep shell options independent of provider launch.** Delete
   `YoloApprovalHandler` and `apply_composition_shell_overrides` from
   `claudine/cli/src/commands/wrap/harness_orch/shell_options.rs` and remove
   their re-exports from `wrap/{mod.rs,harness_orch/mod.rs,composition/mod.rs}`.
   Use the existing builders directly at these seven sites under
   `claudine/cli/src/commands/`:

   | File | Site |
   | --- | --- |
   | `sequence.rs` | `run_sequence_inner` builds policy for the root source substitution |
   | `compose/prep.rs` | `prepare_and_run_active_document` builds document policy |
   | `wrap/sequence/mod.rs` | `approve_preflight_graph` audits the known graph |
   | `wrap/sequence/jit.rs` | `compose_step_selecting` audits step preparation |
   | `wrap/sequence/task_run.rs` | `WrapperPromptRunner::expand_sequence_source` builds policy for a nested source |
   | `wrap/sequence/task_run.rs` | `WrapperPromptRunner::validate` checks a known prompt's late lifecycle values |
   | `wrap/composition/pipeline.rs` | `construct_lifecycle_runtime` builds harness lifecycle policy |

   Remove the `&SharedComposeArgs` parameter from `approve_preflight_graph`
   and its root and deferred callers. The function reads it only to install
   the override. Keep source-derived `CapturedPermissions`, existing cache
   ownership, and the real prompt from `prompt_handler`, gated by stdin and
   stderr terminals regardless of the provider's session mode.
   `harness/shell.rs` and Darkmatter's `PermissionPolicy` already enforce
   blacklist, matching exclusions, user allow rules or agreement of committed
   and working repository rules, then cached decisions and eligible prompts.
   Preserve the policy and prompt choices. Retain the existing independent
   approval pass for `proxy` and `prep` where the caller opens one.

3. **Freeze the sequence graph and late sources.** In
   `wrap/sequence/task_run.rs::admit_deferred_graph`, pass
   `Some(&self.run.approved)` unconditionally. In
   `wrap/sequence/jit.rs::compose_step_selecting`, set `closed_approvals` to
   the incoming approvals and clear the handler for live execution. Keep the
   pre-run `validation_probe` on the open options so it can accumulate
   approvals. The JIT body already uses `pre_approved_commands`, but its later
   lifecycle audit currently receives the open options. The root graph check
   and `preflight.rs::approve_commands` already enforce the recorded typed
   shapes and bytes and issue `SequenceShellResolution` for an uncovered site.
   Keep that error and the root's existing retained plan on retry.

   For the single-command sequence source runner, enforce
   `ShellApprovalOptions::closed_approvals` after the built-in blacklist in
   `claudine/lib/src/harness/shell.rs::validate_and_approve_command_at`. With
   a recorded set, authorize the normalized exact key and return the existing
   `ShellApprovalUnavailable` for a miss before reading rules, cache, or
   handler. `claudine/cli/src/commands/sequence.rs::expand_shell_source`
   maps that closed miss directly to `CompositionError::SequenceShellResolution`
   with `approval_closed: true` and `SequenceSite::at(source_file, "sequence")`.
   Map it ahead of the existing projection, which turns an approval refusal
   into `SequenceShellCause::Refused` on `SequenceShellFailed` through
   `composition::preflight::shell_approval_refusal`. Other runner verdicts
   retain that projection, and the root runner closure in
   `run_sequence_inner` keeps placing a refused root command at its
   `sequence` value with `locate_sequence_refusal`. The nested
   runner already supplies `closed_approvals`, but this command validator
   never reads it today. `Loader::load_markdown_sequence` registers the
   known generator as resolved bytes. Normalize those bytes before
   registering them through the same strict word tokenizer and
   `normalize_command` that runtime uses, so spacing or quoting cannot
   miss the recorded key. Unparseable commands retain the existing refusal.
   A root shell source starts with open policy
   and must earn approval before producing the graph. Neither a configured
   prefix nor a later handler opens a recorded-only pass. The late target's
   initializer runs only after `admit_deferred_graph` succeeds.

4. **Use effective state for provider intent.** In
   `claudine/registration/shared.yaml::common-attributes.yolo`, use
   `boolean -> Request the provider's native permission bypass. This setting passes to called documents. --yolo and CLAUDINE_YOLO take precedence. Shell commands require separate approval.`
   Keep the existing parse contract and all other isolation declarations.
   Precedence is invocation true, immediate `with.yolo`, the child's defined
   value, then sender state at the call. An authored child null yields to
   inherited state. An explicit `with.yolo: null` clears the immediate
   value through the shared setter path, so an ordinary fallback can fill it.
   Preserve a sender's own `yolo: boolean(isolated)` on outbound calls,
   including transclusion. These decisions follow `canonical_compose_options`
   and the prerequisite's rules for underlays and explicit nulls.
   Keep `EffectiveSelectionHints::yolo_enabled` and
   `CompositionExecutionRequest::provider_yolo` in
   `claudine/lib/src/composition/types.rs` as the invocation OR effective
   value. Keep `request.yolo` and `LaunchRebuildIntent::cli_yolo` invocation-only.
   `target_launch.rs::rebuild_target_launch` already evaluates the hint from
   the fresh materialization, and the provider profile reports the applied
   result. No provider flag, environment, capability, or session-key changes
   are required. This changes schema metadata and state propagation, with
   no new format loader or field validator. Use the existing boolean
   validation and exercise its public launch outcomes.

5. **Project launch intent consistently in live and dry preparations.**
   `compose/prep.rs::prepare_and_run_active_document` already uses
   `read_selection_hints` and `install_agent_env_for_composition`. Feed the
   canonical shared caller layers into the existing effective read whenever
   preparing a called document. Use the raw authored hint only for a root
   without contributing layers or defaults. In
   `wrap/sequence/jit.rs::compose_step_selecting`, resolve the document's
   effective hints from the canonical `step_prepare_options` before installing
   launch identity. Replace the invocation-only `YOLO` value in that
   preparation's environment and prepared context with
   `hints.yolo_enabled(ctx.shared.yolo)`. Use the hints supplied at
   `WrapperPromptRunner::run`'s `select_identity` callback for the
   final before-body identity. Propagate the composed request value to the
   request environment in `task_run.rs` and `iterate.rs::build_body_request`.
   `phase1c.rs` and the live root body already call JIT for the invocation
   document. Keep the invocation-only seed from `step_env_overrides` for
   lexical container work without a provider, and keep the known-graph shell
   discovery free of provider bindings.

   In `document_check/preview.rs::passive_prepare_options`, build the caller
   layers and passive context first, then use the existing frontmatter-only
   `read_selection_hints` over those options for `launch_env` on
   `Direct`, `RootStep`, `Probe`, and `Task`. This replaces the raw parse
   for direct documents and the flag-only preview for sequence tasks.
   Preserve normal `AGENT`, `MODEL`, and operation handling and the no-launch
   approval discovery pass. Unresolved effective hints with no invocation
   bypass leave `env.YOLO` unchecked through the existing
   `PassiveSession::defer_written` launch deferral, rather than predicting false.
   Invocation true is known even when the passive hint reader cannot finish.
   Use the existing passive phase boundaries and never expand shell, traverse
   a runtime proxy, or execute a provider to predict a setting.

6. **Attach a diagnostic fact at the launch boundary.** Add
   `CompositionError::with_provider_bypass_requested(self) -> Self` in
   `claudine/lib/src/composition/error/user_events.rs`. Use the existing
   `failure_diagnostics`/captured-record path and enrich the retained
   `EventOccurrence` through `with_detail_fields` only for exact code
   `shell/not-approved/non-interactive` and exact reason `approval_required`.
   Carry the resulting occurrence in `CompositionError::Captured` as
   `capture_user_event` does. Preserve all ordered records, original causes,
   source or trail, evidence and delivery claim, and the captured authored
   site and excerpt a refusal's `authored` span gave its record. For an already captured
   refusal update the retained record without capturing the error again.
   The existing occurrence also carries any declared exclusion, rule
   suggestions, and save target. Use its typed fields unchanged. The helper
   has no work for another refusal and emits no prose.

   Attach before a launch-boundary error is rendered or turned into
   `LifecycleErrorInfo`. In `compose/prep.rs` use the already resolved
   target and the intent used for its eager environment/header at
   `eager_shell_preflight`; for the first ordinary loop's
   `audit_loop_iteration_template`, use the same established request. In
   `wrap/composition/runner.rs::run_composition_body`, use the chosen launch's
   `request.provider_yolo()` at the lifecycle audit. For staged initial
   rereads at `run_staged_single`, first staged loop pass, and
   `bootstrap_adopted_document_phase`, body audit precedes the final
   frontmatter read. Use a known invocation-true request for the active
   provider target there, and leave document-only intent absent until it is
   resolved. At the staged full lifecycle audit in
   `bootstrap_adopted_document_phase`, use
   `stabilized.materialized.selection_hints.yolo_enabled(control.launch_intent.cli_yolo)`.
   A seedless proxy's early body audit in `loop_control.rs::preflight_fresh_document_phase`
   follows the same invocation-only rule. Pass the known request into that
   phase from its caller in `prepare_attempt_phase` alongside the existing
   `proxy_pending` state. `prep` and surfaced `proxy` use
   the normal document coordinator. The root shell source and known graph
   gates precede launch selection and keep the ordinary refusal. A pre-run
   JIT root probe with an already chosen target can use the hints it resolved
   for launch identity. Closed sequence steps, retries, resumes, and later
   frozen loop audits receive no enrichment. Use each caller's existing open
   or closed phase, including an explicitly inherited closed sequence set.
   The absence of a handler alone cannot distinguish an open nonterminal
   gate from a frozen one. Pass no intent into `ShellApprovalOptions`, the
   policy, or the shell runner. Do not read frontmatter solely to decorate an error.
   The `located_diagnostic_guard.rs` tables in `claudine/lib/tests/l1/` and
   `claudine/cli/tests/l1/` list every construction of a located diagnostic
   by file and enclosing item, with counts. When this work moves a listed
   construction or adds one, update the table in the same change.

7. **Publish one optional typed field.** In
   `darkmatter/user-events/shell/not-approved/event.md`, add optional
   `provider_bypass_requested: boolean` and an `approval_required`/true
   block directly after the existing missing-approval explanation. Use
   “YOLO applies to the provider's tool permissions. Claudine requires
   separate approval for this command.” Keep the current rule suggestions,
   terminal guidance, and exclusion remedy. Add a narrowly scoped
   `claudine.provider_bypass_refusal` entry in
   `darkmatter/lib/src/user_events/producer_contracts.rs` for the Claudine
   helper on `shell/not-approved/non-interactive`. List `provider_bypass_requested`
   and the carried fields `reason`, `command`, `property`, `via`, `certain`,
   `suggested_rules`, `suggested_rules[].rules`, `save_target`,
   `exclusion.file`, `exclusion.revision`, and `exclusion.entry`.
   `check_occurrence` validates every observed path on the augmented capture.
   The original producers retain their declarations and proofs. Use the catalog
   generator followed by root schema generation for the shipped editor view.
   No new error code or hand-maintained DMLS field list is required.
   `darkmatter/dmls/tests/l1/claudine_schema_discovery.rs::BUNDLE` already
   loads the live `shared.yaml` and generated lifecycle artifact for its
   registered-host fixture.

8. **Pin the supervised review children.** Author `yolo: false` in
   `prompts/_reviews/review-implementation.md` and
   `prompts/_reviews/suggestion-review.md`. The `prompts/review.md`
   routes for plan-only and review input reach these children with no
   permission override. The prerequisite's audit identifies their current
   supervised provider permission posture. Its other review targets already
   author true. The interactive `open-rulings.md` handoff reaches
   `_rulings/close-rulings.md`, which authors true explicitly. The
   `complete.yaml` route to `_reviews/human-rulings.md` and
   `_pr/diagnose.md` route to `_pr/triage.md` have no true-bearing sender
   on their authored routes. Keep every existing authored true, including
   explicitly interactive documents. Transcluded prompt fragments run no
   independent provider. Keep the verified provider flags in Just recipes.

9. **Use source policy for prompt migration.** Compare repository-root
   `.darkmatter.yaml` at `HEAD` and in the working copy. Both hold
   `prefix git`, `prefix just`, `prefix sniff`, and `prefix echo`.
   `prompts/.darkmatter-shell-whitelist` is a legacy file below the
   repository policy root, so it supplies no active `tsx` approval.
   Preserve the shipped allowlist. Document the commands and the migration
   from the inventory in Phase 3. Read-only source traces establish the
   policy and launch paths, and the spec provides the baseline outcomes.
   Schedule no spike, live provider experiment, or real-terminal run.

10. **Judge each source's repository policy.** The single-document builders
    already use `CapturedPermissions::for_source`. The combined graph and
    composition discovery audits still feed all commands through a single
    owner's captured options. Evidence is
    `claudine/lib/src/composition/preflight.rs::{resolve_graph_shell_approvals,resolve_document_shell_approvals,resolve_approvals,approve_commands}`,
    where commands and candidates retain their own source paths but
    `approve_discovered_commands_with` deduplicates by bytes before applying
    the owner policy. For open audits with an invocation, group commands and
    candidates by their authored source in first-discovery order and call
    the existing approval pass for each source, deduplicating only within it.
    Each pass keeps its command's own `CommandLocation`, so a refusal still
    carries that site's line, property, and `authored` span.
    Clone the existing options for each source and replace only
    `permissions` using `InvocationContext::derive_source` and
    `CapturedPermissions::for_source`. Inline-generated body sites retain
    their published document owner, and an unlocated site uses the existing
    document context. Propagate a source context failure as a located
    resolution error. Share the handler, explicit decision cache, and
    run rules across the passes. Merge successful exact and shape grants
    into the existing preapproval set; a graph that fails any source never
    dispatches. Leave standalone callers without an invocation on their
    explicitly supplied policy. Supply the optional invocation from
    `prepare.rs::approve_document_shell` to
    `resolve_document_shell_approvals` and from
    `wrap/sequence/mod.rs::approve_preflight_graph` to
    `resolve_graph_shell_approvals`. Update existing library graph tests
    to pass no invocation. Keep the closed check on the recorded set before
    open-audit source grouping. In `sequence/task/templates.rs::prepare_primary_template`,
    use the task site's source policy for the filled exclusion check when
    the task has a captured invocation, retaining the explicit graph policy
    for library callers without one. The graph still provides the template
    membership check. Other lifecycle template execution already derives
    exclusions from the document context in
    `composition/lifecycle/executor.rs::shell_exclusions`.

### Wave 1

- [x] **Remove Shell Overrides**
  - Implement Rules 2–3 and 10, including the recorded exact source gate. Update
    affected symbol docs and comments. Verify the graph still retains
    known nested and group approvals and the recorded sets travel unchanged
    to deferred execution.
  - Extend the existing harness command tests with a recorded exact hit
    independent of configuration and a recorded miss with a matching
    configured prefix and a scripted handler that must remain unused.
    Add or extend the nested shell-source control in `sequence_frozen_graph.rs`
    to record a known generator with extra whitespace exactly once.
    Add a late generator with a matching user prefix to verify refusal
    before it runs.
  - Extend the two-repository fixture beside
    `each_source_decides_with_its_own_repository_permissions` in
    `shell_options.rs`. Pass two known sites with the same command bytes
    and only the first repository granting the command, then prove the
    second source is refused and no graph command launches. Add the control
    where both repositories grant it in both policy revisions and a
    working-copy-only refusal. Use the existing fixture Git initialization
    helper in temporary directories.
- [x] **Declare Provider Intent**
  - Implement Rule 4's `shared.yaml` change after the prerequisite. Edit
    its authored definition only. Publish generated files after the event
    template work is integrated.
- [x] **Declare Refusal Detail**
  - Implement Rule 7's Markdown template and producer declaration. Preserve
    the existing code and cause contracts. Add a template-level test in
    `darkmatter/lib/tests/l1/user_event_runtime_producers.rs` beside
    `an_unapproved_command_keeps_the_rules_and_the_exclusion_that_decide_it`
    covering the new guidance and preserved exclusion remedy, and an absent
    fact control. Verify the existing blacklist, changed text, denial, dry-run,
    and closed-window guidance keeps its established branch.

## Phase 2 — Integrate launch and diagnostic state

- [x] **Align Launch Intent**
  - Implement Rules 4–5 through the existing preparation, identity selector,
    and launch rebuild. Confirm fresh retry, resume, and proxy reads consume
    the effective value. Keep the existing provider outcomes, including
    unsupported modes. Do not put `yolo` on an allow/deny predicate.
- [x] **Capture Refusal Intent**
  - Implement Rule 6 after launch projections are in place. Add a producer
    proof alongside Claudine's existing shell error proofs in
    `claudine/lib/src/composition/error/user_events/system_facts/tests.rs`.
    Check the real augmented occurrence against the new producer contract,
    while checking the original detail against its original producer. Assert
    the matching lifecycle `err` publishes a JSON boolean and its template
    message keeps the normal remedy. Cover absent and excluded cases,
    including preservation of carried exclusion, and the other-reason control.

## Phase 3 — Prove behavior and update author guidance

- [x] **Record Provider Mode**
  - Add opt-in `FAKE_GOOSE_MODE_LOG` to
    `claudine/cli/tests/bin/fake_goose/main.rs`. Append the observed
    `GOOSE_MODE` per launch before the fixture chooses its mode, using an
    empty line for an unset value. Preserve existing fixture outputs. Both
    live test tasks in Wave 2 use this seam.

### Wave 2

- [x] **Prove Shell Boundaries**
  - Add `claudine/cli/tests/l1/yolo_shell_approval.rs` to the consolidated
    `l1/main.rs` behind `test-fixtures`. Copy the checked-in
    `reproduction/sequence.yaml` with a direct `include_str!` into
    `CliProcessFixture`'s non-repository workspace. Use the fixture's
    `host_path` for Git and closed stdin. Run the no-flag, `--yolo`, and
    environment rows with empty permissions and again with
    `exact git --version` from `write_shell_permissions`. Require exit 1
    and the approval classification with no version output for each first
    row, then exit 0 and Git version output for each positive row.
  - In the same module run direct, inline, and referenced document sequence
    launches with no request, `--yolo` (use `-y` in one row),
    `CLAUDINE_YOLO=true`, and frontmatter true independently. For each
    row compare an approved command with an unapproved command. Use
    `install_argv_recorder("argv-recorder")` and `ARGV_RECORDER_FILE`
    for the command. Use the compiled fake Goose and its opt-in
    `FAKE_GOOSE_MODE_LOG` from the fixture task to observe the launch.
    Use `FAKE_INLINE_DOCUMENT` for the real inline writeback. The positive
    rows record one command, one provider launch, and `GOOSE_MODE=auto`
    only for bypass requests. The unapproved rows record neither dispatch.
    Use a body `::shell` for direct, a generated prompt directive for
    inline, and a referenced prompt with guarded lifecycle `shell` and
    shell-valued `set` for the sequence. Add a staged `initialize` case
    with a frontmatter-only request and a later lifecycle `shell` refusal.
    Assert the known open-window guidance for direct and staged requests.
    Assert the ordinary guidance for the earlier known-graph refusal.
  - Update `lifecycle_wrapper_identity.rs` with a `--yolo` negative source
    substitution using the argv recorder and a targeted exact approval in
    the positive source control. Assert the original code, reason, property,
    missing provider fact, and no command marker. In
    `sequence_frozen_graph.rs`, add a known nested task containing an
    unapproved command after a prior step with a file marker. Require the
    prior step and child command markers to be absent. Parameterize
    `a_deferred_target_cannot_run_an_unapproved_shell_or_initialize`
    for no flag and `--yolo`. Use a command marker and a root failure
    handler to assert `shell/failed` and `approval_closed`, absent bypass
    fact, and both target markers absent. The in-process recorded-set case
    from Wave 1 proves that even an installed handler cannot reopen it.
  - In `wrap/harness_orch/shell_options.rs` extend the existing
    `ScriptedPrompt` tests via `approve_with_io`. Use a launch-boundary
    missing-approval projection only after returning from policy. Run the
    same ordinary audit with script answers for allow once and denial under
    both request states. Assert identical offered choices, recording of the
    selected allow, rejection of denial, and no saved rule for allow once.
    Keep the existing exact and shape prompt cases. Exercise a matching
    exclusion over an otherwise allowed command and a built-in blacklist hit
    despite configured approval. Use no TTY or real provider. Preserve the
    policy-layer tests for committed/working agreement.
  - During the consolidated suite, replace fixtures' implicit shell grants
    with explicit fixture-home rules for the authored commands they exercise.
    Start with `sequence_sources_cli.rs::a_shell_expanded_source_becomes_a_classified_list`
    (`exact echo alpha,beta`), the shell-timeout tests in
    `sequence_errors_cli.rs` (`exact printf ok`), and the failure-handler
    timeout witness in `lifecycle_wrapper_identity.rs` (`exact echo hi`).
    Use exact rules for fixed bytes and typed fixture rules for late values.
    Retain YOLO in provider tests and the explicit regression cases. Replace
    comments treating the flag as a shell grant, including
    `wrap_compose_preflight.rs`'s dry-run case.

- [x] **Prove State Passing**
  - Extend `claudine/cli/tests/l1/dry_run_launch_identity.rs` with paired
    live and dry sequence fixtures. Use the fake Goose permission log from
    the shell case for live proof. Put a conditional token based on
    `env.YOLO` in each previewed prompt and assert its predicted value
    alongside the matching live launch. Cover the YAML root's authored true,
    a referenced child with no value and one with authored null, a child
    authoring false, immediate `with.yolo: false` and `with.yolo: null`
    over child true, child
    true under parent false, and invocation true over child or call false.
    Cover a sender with its own isolated schema, and a nested sequence
    passing received true to a grandchild. Keep preview phases separate
    from unbound approval discovery and assert zero dry-run shell or
    provider effects. Keep the existing direct and inline wrong-type
    `yolo` controls in `dry_run_launch_values.rs` to verify located
    validation and zero effects.
  - Add live proxy and prep cases in `lifecycle_shell_templates.rs` and
    `lifecycle_prep.rs`. A true source passes intent to a target without
    the property. A matching rule enables a target-only shell command,
    and without that rule it is refused. Preview the active documents
    directly for passive parity, since dry run does not follow runtime
    handoffs. Add a `::file` case to the shared inheritance coverage using
    child body interpolation of the value and a sender-isolated control.
    Use `lifecycle_shell_templates.rs`'s existing fake Codex recovery cases
    to prove a retry rereads a changed authored setting, a compatible
    resume consumes the fresh effective setting, and a changed effective
    permission during resume still refuses before a second launch. Borrow
    the existing argv and session witnesses from the recovery fixtures.

- [x] **Prove Editor Contract**
  - In `darkmatter/dmls/tests/l1/registered_error_codes.rs`, extend the
    `Session` and registered-host tests for an exact
    `shell/not-approved/non-interactive` guard. Assert the field completes
    as optional boolean, a boolean operand is accepted, a misspelled member is
    rejected, and `keys(err.detail.provider_bypass_requested)` produces
    `expression/arguments/invalid-type` with actual type `boolean`. In the
    call test extend the exact code guard with a non-null check on the field,
    following `a_guarded_nested_number_uses_the_shared_passive_call_check`.
    Use the test's existing registered code fixture and typed argument
    witness, with no editor process or window.
  - In `claudine_schema_discovery.rs`, use the live installed bundle
    fixture and the existing frontmatter hover request. Open a document with
    `yolo: true` and assert its hover describes the provider permission
    request, propagation, and the separate shell approval. Assert a
    non-coercible `yolo` value still yields its normal located diagnostic.

- [x] **Update Author Guides**
  - Update `claudine/README.md` and
    `claudine/docs/topics/{pre-flight-checks,composition,frontmatter-properties,wrapped-execution-switches}.md`,
    `claudine/docs/topics/flow-control/{sequences,flow-control,flow-control-reference}.md`,
    and `claudine/docs/cli/sequence.md`. Put the comparison table,
    unattended config example, and instructions for saving approvals in
    `pre-flight-checks.md`. Add the supervised-task example to the
    composition, frontmatter, and sequences guides. Include this
    specification's `failure` selector on code and reason, using
    `err.detail.command`, in the preflight guide. Explain that an ordinary
    preflight refusal can reach `blocked` and a failed call can reach its
    caller's `failure` with the same identity. Update sequence preview
    documentation for effective launch intent and keep dry run passive.
  - Correct `darkmatter/docs/topics/permissions.md` and its non-research
    references to YOLO as a shell grant. Update
    `.claude/skills/claudine/{SKILL,cli-commands,cli-reference}.md` and the
    canonical `claudine/docs/use-skills/use-claudine/{SKILL,cli,composition,sequences}.md`
    passages. Refresh any matching behavior docs or comments revealed by
    Rule 2's caller trace without revising historical specs.

- [x] **Migrate Internal Prompts**
  - Make the two authored false edits in Rule 8. Write
    `implementation-log.md` beside the plan. Record the caller graph,
    paths, the commands and shape rules below, and coverage from source
    policy. Dynamic `::file` inputs such as `lessons-learned`, `review`,
    and `focus` inherit the target file's own policy. Only claim
    repository-rule coverage for the checked-in source paths.
  - Record `just fix`'s unattended implementation and review branches in
    `just/review.just`. The checked-in bodies and fragments reached by
    `_implement/implement-suggestions.md` and `_reviews/feature-review.md`
    add no static Claudine shell command. Its interactive human-rulings
    branch also has no static shell command. `just feature` and
    `just clarify` call `clarify.md` and its shell-free
    `_set_spec_schema.md` include. `just design` references the already
    missing `prompts/design.md`; show that existing gap in the log.
    Keep the recipe's explicit provider flags.
  - Record the root and shared `just commit` recipes, plus the
    biscuit-file and queue local commit recipes. `commit.md` has no
    authored Claudine shell command in its checked-in composition path.
    Git instructions addressed to the provider and the direct CI commit
    branch of the root recipe are separate execution paths.
    `just pr` adds `git add .` through `_pr/dirty.md`, the
    `git rev-list` substitution in `_pr/push.md`, and the `git fetch`,
    `git rev-list`, `git log`, and `just ci-local --plan` commands in
    its `_pr/_facts.md` fragment. The source Git/Just prefixes cover them.
    The audited checked-in Just launch paths require no new saved approvals.
    Research-only fleet recipes point under `docs/research`, outside the
    internal prompt trees requested here.
  - Record `implement.md` → `_implement/implement-plan.md` and
    `_implement/implement-feature.md` → that same target. Its
    `git add {{ctx.repo_root}}`, `just commit`, `git add ..`, and
    `git commit -m "{{commit-message}}"` are covered by the Git/Just
    prefixes at the source. `slow.md`'s shell-valued
    `just slow-tests fresh` and `just slow-tests verify --baseline …`
    are covered by the Just prefix.
  - Record uncovered direct prompt invocations. The
    `_reviews/cycles.md` command needs a saved approval covering its
    rendered `tsx` invocation. Use exact approval for one invocation and
    the offered typed shape for recurring calls. The
    `dependency-upgrade.md` collector needs
    `exact python3 scripts/dependency-report/collect.py`.
    `format.md` needs `exact rust fmt --all` and an eligible decision
    for its `cd` segment. Its Git segments have repository coverage.
    `blast-radius.md` needs approval covering `rg` in the pipeline,
    while its `sniff` segment is covered. The
    `_reviews/{summary-and-suggest,sentrux,comprehensive-review,performance-review}.md`
    shell sites have source coverage through `sniff` and `echo`.
    `claudine/prompts/` and `darkmatter/prompts/` contribute no
    static composition shell site. Correct the stale description of dry-run
    execution in `prompts/_prompt.md` and `prompts/dependency-upgrade.md`
    while leaving the collector on live composition. Preserve all permission
    configuration and runtime prompt routing.

### Publish Generated Inputs

- [x] **Generate Contracts**
  - Run `just user-event-catalog --write` from `darkmatter/`, followed by
    `just shipped-schemas` at the repository root. Review generated changes
    for the event field and Claudine registration description. Verify the
    lifecycle artifact contains the detail field and the shipped trigger's
    `yolo` has no isolation modifier. Run `just shipped-schemas --check`
    from `claudine/` to verify its artifacts.

## Phase 4 — Verify and hand off

- [x] **Run Focused Checks**
  - From `claudine/`, run these `just test-slice` filters in order.
    Confirm `test-fixtures` ran the new subprocess cases.
    - `test(/^yolo_shell_approval::/) | test(/^lifecycle_wrapper_identity::/) | test(/^sequence_frozen_graph::/)`
    - `test(/^dry_run_launch_(identity|values)::/)`
    - `test(/^lifecycle_(prep|shell_templates)::/)`
    - `test(/^commands::wrap::harness_orch::shell_options::/) | test(/^harness::shell::tests::/) | test(/^composition::error::user_events::system_facts::tests::/)`
  - From `darkmatter/`, run `just user-event-catalog --check`, then
    `just test-slice 'package(darkmatter) & test(/^user_event_(runtime_producers|catalog|templates)::/)'`
    and `just test-slice 'package(darkmatter-lsp) & test(/^(registered_error_codes|claudine_schema_discovery|user_event_templates)::/)'`.
    Inspect the native and lifecycle refusal details
    and confirm the DMLS tests use the updated generated artifact.
- [x] **Verify Full Suite**
  - Run `just test --no-fail-fast` and `just lint` from `claudine/`.
    Diagnose failures and rerun affected slices, then repeat the affected
    full gate before reporting it as passing. Use `git diff --check`.
    Do not run `cargo fmt`, execute an internal workflow, or commit.
  - Inspect the production approval call graph with `rg`. The deleted
    handler and helper have zero source references. Open graph and runner
    policy is independent of every YOLO setting. Recorded graph, late
    source, and lifecycle reread gates remain closed. Approved commands,
    especially exact root sources and typed sequence templates, have
    passing controls.
- [x] **Publish Caller Skill**
  - Run `just publish-skills` from `claudine/`. Read the published
    `use-claudine` text and verify that shell approval guidance and the
    inheritance example survive composition. Review generated skill diffs
    alongside the canonical source.
- [x] **Record Implementation**
  - Finish `implementation-log.md` with checked prompt routes, uncovered
    direct prompt commands and their migration, the two supervised target
    edits, diagnostic behavior for open and closed windows, and test and
    lint outcomes. Keep evidence of scope and known limitations for the
    final review. Check off completed plan tasks and leave the fix in its
    active directory.