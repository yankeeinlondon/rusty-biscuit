---
kind: plan
total-phases: 4
created: 2026-12-07
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - darkmatter
    - claudine
    - claudine-cli
    - darkmatter-lsp
source_files_during_phase_2:
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/coordinator/active.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/control/tests.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/action_dispatch.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/mod.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/retry_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/tests/l1/agent_errors_fleet.rs
    - claudine/lib/tests/l1/lifecycle_control_flow_spike.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/actions.rs
    - darkmatter/lib/src/lifecycle/actions/tests.rs
    - darkmatter/lib/src/lifecycle/control.rs
    - darkmatter/lib/src/lifecycle/control/tests.rs
    - darkmatter/lib/src/lifecycle/duration.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/outcome.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/policy/tests.rs
    - darkmatter/lib/src/lifecycle/run.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/lifecycle/shape_rule.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-action.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-claudine.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-lifecycle.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence-types.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-sequence.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
    - darkmatter/lib/tests/l1/lifecycle_run_protocol.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/lifecycle.yaml
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - claudine/cli/tests/l1/recovery_delay_entry_points.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/recovery_delay.rs
    - darkmatter/lib/tests/l1/lifecycle_recovery_delay.rs
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume-setting/event.md
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/cli/src/commands/compose/loop_run.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/wrap/composition/mod.rs
    - claudine/cli/src/commands/wrap/exec/codex_app_server/launch.rs
    - claudine/cli/src/commands/wrap/exec/codex_app_server/tests.rs
    - claudine/cli/src/commands/wrap/flags.rs
    - claudine/cli/src/commands/wrap/harness_orch/launch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs
    - claudine/cli/src/commands/wrap/launch_plan.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/profile/antigravity.rs
    - claudine/cli/src/commands/wrap/profile/claude.rs
    - claudine/cli/src/commands/wrap/profile/codex.rs
    - claudine/cli/src/commands/wrap/profile/gemini.rs
    - claudine/cli/src/commands/wrap/profile/goose.rs
    - claudine/cli/src/commands/wrap/profile/kilo.rs
    - claudine/cli/src/commands/wrap/profile/kimi.rs
    - claudine/cli/src/commands/wrap/profile/mod.rs
    - claudine/cli/src/commands/wrap/profile/opencode.rs
    - claudine/cli/src/commands/wrap/profile/pi.rs
    - claudine/cli/src/commands/wrap/profile/qwen.rs
    - claudine/cli/src/commands/wrap/profile/tests/sandbox.rs
    - claudine/cli/src/commands/wrap/resume.rs
    - claudine/cli/src/commands/wrap/resume/tests.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/src/commands/wrap/wrapper_stages.rs
    - claudine/cli/src/commands/wrap/wrapper_stages/tests.rs
    - claudine/cli/tests/bin/fake_goose/main.rs
    - claudine/cli/tests/common/fake_claude.rs
    - claudine/cli/tests/common/mod.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/provider_overload_recovery.rs
    - claudine/cli/tests/l1/resume_settings.rs
    - claudine/cli/tests/l1/sequence_task_causes.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/agent_facts/tests.rs
    - claudine/lib/src/composition/lifecycle/runtime.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/stream/providers/claude.rs
    - claudine/lib/src/stream/providers/claude/tests.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/document_events.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/tests/l1/lifecycle_host_profile.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/user_event_migration.rs
    - darkmatter/lib/src/lifecycle/run_guard.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
docs_updated_during_phase_3:
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/non-interactive-sessions.md
    - claudine/docs/topics/testing.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/lsp/features.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/architecture.md
    - .claude/skills/darkmatter/lifecycle.md
source_files_during_phase_4:
    - claudine/cli/tests/l1/recovery_delay_entry_points.rs
    - claudine/cli/tests/real/main.rs
    - claudine/cli/tests/real/real_resume_permissions.rs
docs_updated_during_phase_4:
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source-code:
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/coordinator/active.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/control/tests.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/action_dispatch.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/mod.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/retry_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/sequence/task/container_regressions.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/tests/l1/agent_errors_fleet.rs
    - claudine/lib/tests/l1/lifecycle_control_flow_spike.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/actions.rs
    - darkmatter/lib/src/lifecycle/actions/tests.rs
    - darkmatter/lib/src/lifecycle/control.rs
    - darkmatter/lib/src/lifecycle/control/tests.rs
    - darkmatter/lib/src/lifecycle/duration.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/outcome.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/policy/tests.rs
    - darkmatter/lib/src/lifecycle/run.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/lifecycle/shape_rule.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-action.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-claudine.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-lifecycle.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence-types.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-sequence.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
    - darkmatter/lib/tests/l1/lifecycle_run_protocol.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/lifecycle.yaml
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - claudine/cli/tests/l1/recovery_delay_entry_points.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/recovery_delay.rs
    - darkmatter/lib/tests/l1/lifecycle_recovery_delay.rs
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume-setting/event.md
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/cli/src/commands/compose/loop_run.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/wrap/composition/mod.rs
    - claudine/cli/src/commands/wrap/exec/codex_app_server/launch.rs
    - claudine/cli/src/commands/wrap/exec/codex_app_server/tests.rs
    - claudine/cli/src/commands/wrap/flags.rs
    - claudine/cli/src/commands/wrap/harness_orch/launch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs
    - claudine/cli/src/commands/wrap/launch_plan.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/profile/antigravity.rs
    - claudine/cli/src/commands/wrap/profile/claude.rs
    - claudine/cli/src/commands/wrap/profile/codex.rs
    - claudine/cli/src/commands/wrap/profile/gemini.rs
    - claudine/cli/src/commands/wrap/profile/goose.rs
    - claudine/cli/src/commands/wrap/profile/kilo.rs
    - claudine/cli/src/commands/wrap/profile/kimi.rs
    - claudine/cli/src/commands/wrap/profile/mod.rs
    - claudine/cli/src/commands/wrap/profile/opencode.rs
    - claudine/cli/src/commands/wrap/profile/pi.rs
    - claudine/cli/src/commands/wrap/profile/qwen.rs
    - claudine/cli/src/commands/wrap/profile/tests/sandbox.rs
    - claudine/cli/src/commands/wrap/resume.rs
    - claudine/cli/src/commands/wrap/resume/tests.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/src/commands/wrap/wrapper_stages.rs
    - claudine/cli/src/commands/wrap/wrapper_stages/tests.rs
    - claudine/cli/tests/bin/fake_goose/main.rs
    - claudine/cli/tests/common/fake_claude.rs
    - claudine/cli/tests/common/mod.rs
    - claudine/cli/tests/l1/provider_overload_recovery.rs
    - claudine/cli/tests/l1/resume_settings.rs
    - claudine/cli/tests/l1/sequence_task_causes.rs
    - claudine/lib/src/composition/error/user_events/agent_facts/tests.rs
    - claudine/lib/src/composition/lifecycle/runtime.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/stream/providers/claude.rs
    - claudine/lib/src/stream/providers/claude/tests.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/document_events.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/tests/l1/lifecycle_host_profile.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/user_event_migration.rs
    - darkmatter/lib/src/lifecycle/run_guard.rs
    - claudine/cli/tests/real/main.rs
    - claudine/cli/tests/real/real_resume_permissions.rs
documentation:
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/non-interactive-sessions.md
    - claudine/docs/topics/testing.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/lsp/features.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/darkmatter/lifecycle.md
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/sequences.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - .claude/skills/claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-dmls/features.md
completed-phase: 4
implemented: true
---

# Preserve permissions and failure context during recovery

## Summary and Definition of Done

A prompt document can resume the session it opened with the same effective
permissions, write grants, and required launch settings. The refreshed launch
plan supplies both the compatibility check and the provider command. An
incompatible refresh or a setting the provider cannot preserve produces a
registered refusal before another provider starts. The resumed Claude and
Codex sessions each complete a permission-dependent write in an isolated
workspace and retain the opening session ID.

`retry` and `resume` share strict delay validation. An admitted resume can wait
with fixed or exponential backoff, and cancellation during the wait runs
cleanup without launching another attempt. A terminal Claude overload reaches
`failure` as a transient network error even when Claude exits zero. A sequence
can distinguish a transient prompt failure through `err.cause` while retaining
its `agent/exited` wrapper. Typed errors still reach the sequence under their
own code and with their task trail.

DMLS completes and validates the options, registered codes, and cause fields.
Provider-free tests, both opt-in provider tests, catalog checks, and both
areas' `just test` and `just lint` pass. The public docs and skills describe the
verified behavior, and `just publish-skills` completes. Record the baseline,
provider setting evidence, live versions, and validation results in
`implementation-log.md` beside this plan. [Functional specification](./spec.md)

### Refreshed on 2026-12-08 against the current tree

Every cited path and symbol was rechecked at `3b414a04b`, after
`2026-12-05-event-templates-own-their-messages` landed. The files, functions,
types, tests, fixtures, and recipes this plan names exist with the behavior it
describes, except as listed, and nothing it says to add exists yet. This fix
runs after `2026-12-06-one-state-passing-rule`, so treat that fix's result as
the starting tree too.

| Change in the tree | Effect on this plan |
| --- | --- |
| The event-template changes this plan was traced against are committed (through `d8db9f810`); the planning checkout held them uncommitted. | Rule 1 now names the committed baseline in place of the planning checkout. |
| A child event template must repeat every detail field of its parent with the same type, constraints, and presence (`PreparedTemplate::check_inherits`, reported as `schema/conflict`). `lifecycle/invalid-value` declares `reason` as a required closed enum and `property` and `event` as optional strings; `lifecycle/not-allowed` and its two children share one closed `reason` enum. | Rule 7 said the new duration code has three required string fields. It now says to repeat the parent's fields, extend the shared `reason` enum, and always send `property` and `event`. Rule 5 now says the same for `lifecycle/not-allowed/resume-setting`, which also needs a reason token. |
| `DurationSyntaxError` carries a typed `rule: DurationRule` and `unit`, and an event sends them as `duration_fault` and `unit`, never the `detail` sentence (`command/invalid-value` declares both). | Rules 6 and 7 now say to send those two facts for a malformed delay. |
| `located_diagnostic_guard.rs` in `claudine/lib/tests/l1/`, `claudine/cli/tests/l1/`, and `darkmatter/lib/tests/l1/` lists every construction of a located diagnostic by file and enclosing item, with counts. The tables name `composition/error/user_events.rs`, `composition/error/user_events/lifecycle_facts.rs`, and `commands/wrap/harness_orch/loop_control.rs`, which this plan edits. | Rule 13 now says to update the tables when a listed construction moves or a new one is added. |
| The type that owns `run_prompt_request` in `claudine/lib/src/composition/sequence/task/mod.rs` is `TaskExecution`, and the `agent/exited` detail of `SequenceTaskPromptFailed` is built in `composition/error/user_events/agent_facts.rs`. | Rule 12 named `TaskExecutor`; corrected, and the facts file is named. |
| `agent/exited` and `session/timed-out` both declare `exit_code`; only `task` and `target` are specific to the first and `limit_ms` to the second. | The Verify Editor Recovery task now uses `task` and `limit_ms` as the crossed-field witnesses. |
| `mcp/inject.rs` and `provider/qwen/data.rs` are under `claudine/lib/src/`, not beside the wrapper profiles. | Rule 4's Gemini and Qwen rows give the full paths. |

## Phase 1 — Establish the baseline

### Necessary Rules

1. **Use the current event-template baseline.** Build `claudine-cli` from
   the starting worktree with the event-template changes present and run
   the provider-free baseline probes against that binary. The historical
   reproduction uses dotted codes from an installed binary. Current
   `classify_attempt_phase` and `SequenceTaskPromptFailed` project
   `session/timed-out/wall-clock` and `agent/exited`. Use the current
   source and typed events for all assertions. The plan was traced at
   `e5c928477` with the event-template changes uncommitted; they are now
   committed, and the traces were rechecked at `3b414a04b`. The traces in
   this plan come from the worktree source, not the GitNexus index. The
   required live checks are acceptance tests after integration.
   Source inspection, checked-in provider research, and read-only CLI help
   settle the design, so there is no spike or wider measurement.

2. **Apply one launch plan.** In
   `claudine/cli/src/commands/wrap/harness_orch/loop_control.rs`, resolve the
   effective environment from `RebuiltLaunchIdentity.launch_env`, the captured
   base environment, and `MaterializedHarnessPrompt.env_overrides` in their
   current order. Give that same map to `session_key::session_compat_key`
   and `launch::build_harness_launch`. Compare the opener's key against the
   rebuilt canonical arguments, effective environment, `yolo`, `write_posture`,
   and existing facets before selecting resume-only delivery. Preserve the
   opener key across successful resumes. `DocumentIteration::resume_attempt`
   already carries it forward, and `retry_attempt` clears it. Keep the current
   environment patch, credential admission, captured system-prompt content,
   artifact lifetime, and lifecycle reread in `rebuild_launch_identity` and
   `execute_attempt_phase`. The existing key derives `permission_mode` from
   the applied bypass and grant posture. Keep that value and its mismatch
   diagnostic, including when the underlying request applied no bypass.

3. **Put provider argument policy in the wrapper profiles.** Add a required
   `WrapperProfile::resume_settings(&self) -> ResumeSettings` returning a
   profile-owned static description of the wrapper-injected options to replay,
   their arity, placement, and known unsupported settings. Define the types and
   projection in `wrap/resume.rs`. Consume the fresh argv's injected options
   as whole option/value groups using the producers' arities, including flags
   outside the replay list, so a model name or instruction value cannot be
   read as a flag. Support the emitted `--flag=value` and `--flag value` forms.
   Preserve repeated grants and repeated configuration options as complete
   groups. `ProviderTail` already separates its implicit and opaque portions
   without forwarding the Claudine separator. Extract its one contiguous run
   after the optional injected entrypoint prefix, preferring index zero when
   the caller supplied the entrypoint. Preserve the existing no-match recovery
   for legacy recorded input and keep the original tail once in authored order.
   Pass the actual tail through `LaunchPlanInputs::recorded_only` at the
   `wrapper_stages.rs` caller, since it currently supplies a default empty tail
   to `RebuiltLaunchIdentity`. Keep `SwitchContext::for_resume(...).check(...)`
   at the native command path and let `prompt_delivery` add the follow-up
   after assembly. Only suppress an injected option group already supplied by
   the resume entrypoint itself. The current `without_provider_tail` and its
   tests preserve user repetitions and a matching separate injection.

4. **Replay per-process settings from the resolved plan.** Use the following
   rules for Claudine injections. The row for a provider is implemented in its
   `claudine/cli/src/commands/wrap/profile/` file, with shared option handling in
   `resume.rs`. Keep overlays, environment-based settings, and native config
   files through the existing child environment and overlay ownership. Caller
   tool restrictions, model overrides, and provider flags stay in the tail.
   Replay wrapper model flags when present, except where the table explicitly
   names provider retention. The provider catalog's `ResumeSupport` continues
   to describe capability level. Evidence is in each profile's
   `build_resume_args`, `apply_*` methods, `write_grant::plan_write_grant`,
   `launch_plan::rebuild_mcp`, and the matching provider pages in
   `claudine/docs/research/providers/resume/` and `system-prompt/`.

   | Provider | Resume delivery and evidence |
   | --- | --- |
   | Claude | Replay `--dangerously-skip-permissions`, the `--permission-mode` and repeatable `--add-dir` grants, the model flag, and `--output-format` with `--verbose`. The `-r <id> --print` command accepts the native launch options. Preserve the provider's recorded system prompt in snapshot mode. With explicit snapshot `off`, or `--bare` without explicit snapshot `on`, replay the captured append or replace argument, including its file-backed spelling. Claude Code 2.1.337 help documents the snapshot behavior and its bare-mode default. |
   | Codex | Replay `--dangerously-bypass-approvals-and-sandbox`, model, JSON/output sink, and injected `-c` groups for captured `developer_instructions` and `model_instructions_file` overrides. Carry an injected `--sandbox <mode>` and each `--add-dir <dir>` between `exec` and `resume`, where Codex CLI 0.174.0 accepts them. Keep the forwarded tail after the session selector. Update `exec/codex_app_server/launch.rs::plan` to read that generated prefix before the resume selector and map the sandbox and bypass to the same `thread/resume` params as fresh `thread/start`. Keep the existing native `exec` fallback for `--add-dir`, which the mapper does not translate on fresh launches. Keep the opening and resumed transport selection aligned by testing both mapper branches. |
   | Gemini | Replay `--approval-mode=yolo`, the `--approval-mode` and `--include-directories` grants, model, output format, and `--allowed-mcp-server-names`. `profile/gemini.rs`, `claudine/lib/src/mcp/inject.rs`, and provider help/research describe the shared CLI surface, the server allowlist, and `GEMINI_SYSTEM_MD` delivery through the child environment. |
   | Qwen | Replay `--yolo`, `--approval-mode` and `--include-directories` grants, sandbox switch, model, output and input format when injected, and the captured append or replacement system prompt argument. `profile/qwen.rs`, `claudine/lib/src/provider/qwen/data.rs`, and the Qwen resume research describe call-time flag resolution over the restored transcript. |
   | Kimi | Retain the entrypoint's `--wire` once. Replay `--yolo`, model, the `--add-dir` write grant, and the `--agent-file` with its captured replacement prompt. Keep the native AFK write posture through the same wire mode. `profile/kimi.rs`, `write_grant.rs`, and the Kimi resume research document the selectors, run-mode overrides, and unsupported append behavior. |
   | Goose | Keep `GOOSE_MODE=auto` and any injected environment settings through the rebuilt environment. Explicit `run --resume --session-id` restores saved provider/model metadata. Replay `--system` for captured append instructions. The Goose catalog's output formats have no injected selector and its prompt adapter supplies `-t`. |
   | OpenCode | Under `run`, replay the injected `--dangerously-skip-permissions` when the opener applied it, model, `--format`, `--print-logs`, and `--log-level`. Keep the folded `OPENCODE_CONFIG_CONTENT` for MCP, append instructions, and permission/write overlays. The interactive profile reports bypass unapplied. Refuse an injected `--system <file>` replacement as `system_prompt`. The installed OpenCode 2.3.2 `run --help` exposes no such delivery, and `docs/research/providers/system-prompt/opencode.md` shows that selecting a custom agent replaces only one prompt layer and changes the agent. |
   | Kilo | Under `run`, replay `--auto` independently of bypass, replay `--dangerously-skip-permissions` when applied, and preserve model and `--format`. The profile's structured-stream producer injects `--auto` even under ordinary permissions. The interactive profile reports bypass unapplied. Preserve MCP through the existing Kilo config overlay. |
   | Pi | Replay `--approve` or `--no-approve`, the structured `--mode`, and the captured append or replacement system prompt. Preserve explicit model selection via its wrapper flag and let the active branch supply the model when none was set. Keep the existing print/RPC prompt delivery. The Pi resume research records model restoration and recalculation of launch resources and trust, and the Pi profile and catalog declare no bypass. |
   | Antigravity | Replay `--dangerously-skip-permissions`, `--mode` and `--add-dir` grants, the sandbox switch, model, and JSON output. The installed `agy --help` exposes these on the same command as `--conversation` and describes settings as invocation-scoped. The existing `prompt_delivery` supplies `--print`. |

   Codex documents `--add-dir` before the `resume` selector. The installed
   `exec` and `exec resume` help confirms the option split used above.
   [Codex non-interactive reference](https://learn.chatgpt.com/docs/non-interactive-mode)

5. **Keep the two resume refusals distinct.** Add
   `CompositionError::LifecycleResumeSettingUnsupported { source_path,
   provider, settings }` for `lifecycle/not-allowed/resume-setting`. Put
   the provider slug and a sorted unique list of stable setting names in
   `err.detail.provider` and `err.detail.settings`. Keep launch values and
   paths to setting artifacts out of the detail and message. The template
   is a child of `lifecycle/not-allowed`, and a child repeats every detail
   field of its parent with the same type, constraints, and presence
   (`PreparedTemplate::check_inherits`). Repeat the parent's `reason`,
   `property`, `action`, `event`, and `certain` as
   `lifecycle/not-allowed/resume` does, declare `provider` and `settings`
   as the child's own fields, and send one new `reason` token for this
   refusal. Add that token to the `reason` enum of the parent and of both
   existing children, since the three enums must stay identical. Run the
   compatibility comparison first, so a changed setting always yields
   `lifecycle/not-allowed/resume` and `err.detail.changed`. Send both through
   `error_routing.rs::route_incompatible_resume`, renamed `route_resume_refusal`,
   and preserve the inline rollback and terminal-error precedence of the
   existing post-`start` launch failure path. The cleanup stack's recovery
   controls returned by this cleanup route are discarded. Demonstrate a
   single-task sequence matching `lifecycle/not-allowed/resume` after the
   prompt's model changed. Its `failure` handler retries the sequence and
   opens a fresh session under the new model. For
   `lifecycle/not-allowed/resume-setting`, show how to replace the prompt
   document's resume handler with `retry` to open a fresh session with the
   original settings. Correct the caller skill's in-document retry-on-refusal
   example.
   `route_incompatible_resume` runs cleanup and returns the typed report,
   and the sequence container already dispatches its own retry.

6. **Give delay one validator and one typed payload.** In
   `darkmatter/lib/src/lifecycle/duration.rs`, add
   `parse_positive_duration(&str) -> Result<Duration, PositiveDurationError>`
   using `parse_duration_secs`, `Duration::try_from_secs_f64`, and a check
   for a nonzero converted value. Map the unsigned grammar's errors,
   including a leading minus, to `Malformed(DurationSyntaxError)`, a parsed
   zero to `NonPositive`, and overflow, nonfinite values, and positive values
   that round to zero to `OutOfRange`. `DurationSyntaxError` already carries
   the typed `rule: DurationRule` and `unit` that Rule 7 sends; keep them on
   the `Malformed` arm. Remove `control::parse_delay`'s silent
   zero fallback. Add `delay: Option<Expr>` and `backoff: Option<RetryBackoff>`
   to authored `LifecycleControlAction::Resume`. Both evaluated
   `StackControl::{Retry, Resume}` variants carry `delay: Duration` and
   `backoff: RetryBackoff`. Omission yields `Duration::ZERO` and fixed
   backoff. `delay` takes a string literal or an interpolation whose result
   is a string. Validate the authored `delay` and `backoff` fields before
   normalized defaults and text coercion can hide explicit null or the
   original scalar type. Reuse `parse_long_form`'s authored-source cursor
   and the existing parameter-type refusal for null and other types, and
   use literal enum validation for unknown or expression-valued `backoff`.
   The numeric value must be positive, finite, representable, and round to at
   least one nanosecond. Preserve `retry.with`, `resume.message`, short forms,
   placement rules, and the existing timeout and `defer` parsers.

7. **Locate invalid durations at the operand.** Share the positive-duration
   validator between `action_shape.rs::parse_lifecycle_control_long` and
   `executor.rs::resolve_control`. Test literal string expressions during
   preparation, even in untaken branches. Evaluate deferred expressions at
   handler time with their real value type before validating the string. Add
   `LifecycleError::LifecycleInvalidDuration { source_path, property, event,
   source: PositiveDurationError }` for preparation and project it through the same event-facts
   builder used by executor failures. Use `ActionLocation.path().field("delay")`
   for the runtime property and `signal.property_name()` for the event.
   `lifecycle/invalid-value/duration` is a child of `lifecycle/invalid-value`,
   and a child repeats every detail field of its parent with the same type,
   constraints, and presence (`PreparedTemplate::check_inherits`; see
   `darkmatter/docs/errors/user-events.md`). The parent declares `reason` as
   a required closed enum and `property` and `event` as optional strings, so
   the child cannot make them required strings. Repeat every parent field
   unchanged, add the reason tokens `malformed`, `non_positive`, and
   `out_of_range` to the `reason` enum of both templates, and have both
   producers always send `property` and `event`. For `malformed`, also send
   `duration_fault` (`DurationRule::token()`) and, for an unknown unit,
   `unit`, declared as the child's own fields the way `command/invalid-value`
   declares them; never send the parser's `detail` sentence. Give the
   correction in the template. Keep
   `lifecycle_evaluation`'s existing catch, location, and propagation contract.
   This stops the bad action before `StackControl` is returned, so the
   attempt counter and control budget never see it. `executor.rs` already
   treats evaluation failures as unsuppressible by `no_error`.

8. **Count resumes for the live session and retain the existing budget.**
   Add `delay: Duration` to `ControlDispatch::Resume`. Give
   `darkmatter::lifecycle::control::decide_control` and its transition input
   a zero-based count of completed resume transitions for this session,
   populated from the current `ProviderAttempt` in Claudine. Initialize it to
   zero on fresh attempts, increment on `resume_attempt`, and reset on retry,
   proxy, and new iteration. Containers pass zero because they cannot resume
   a provider session. Keep `ControlBudget::ceiling_for` and `max_attempts`
   semantics independent of this count, and reuse `compute_backoff_delay`
   for fixed and exponential delays with its existing saturation. The
   retry computation in `control.rs` and the container sleepers retain their
   current behavior after consuming the new typed delay.

9. **Cancel a pending resume before mutating attempt state.** In
   `control_dispatch.rs::dispatch_terminal_control`, check exhaustion,
   presence of the session, and `profile.supports_resume()` before waiting.
   Use a monotonic elapsed-time wait with bounded polling of
   `claudine::composition::lifecycle::cancellation::requested()`, including
   a check on entry and immediately before re-entry. Avoid constructing an
   absolute deadline from a potentially saturated duration. Expose a test
   waiter at that dispatch boundary so L1 can record durations and request
   cancellation without sleeping. Return explicit `Cancelled` outcomes
   through `TerminalControlAction` and `TerminalRecovery`, including from
   `finalize`. Run rollback and `run_cancelled_prompt_cleanup` before
   returning 130, with no handoff, result, or forwarded failed-exit cause.
   Add a once-only recovery cancellation transition to Darkmatter's
   `RunAccounting`/`LifecycleRunGuard` that allows `cancelled` after an
   already recorded terminal event while retaining `finalize_emitted` and
   `start_emitted`. A full guard reset would reopen `finalize` and lose shell
   access for cleanup. Preserve the existing ordinary cancellation and
   terminal precedence outside the wait. The invocation token sees both
   the interrupt coordinator and parent/sibling cancellation.

10. **Classify Claude's terminal overload at the stream boundary.** In
    `claudine/lib/src/stream/providers/claude.rs`, recognize the terminal
    assistant/error discriminator `overloaded` and Claude's
    `API Error: ... 529 Overloaded` text in an error result envelope.
    Take the structured discriminator even when the content field is absent.
    Treat terminal overload as
    semantic failure even at exit zero, while leaving interim `api_retry`
    frames and assistant prose on the normal path. Normalize the summary
    kind to `provider_overloaded`. In `IterationSummarySignals::from_summary`
    project it with the existing `from_signal(SignalEvent::ProviderOverloaded)`
    producer and HTTP 529, yielding `system/network/error-response`,
    `detail.reason=provider_overloaded`, and transient disposition. Keep the
    selected occurrence through `apply_observed_events` and
    `classify_attempt_phase`. The current Claude parser already sets
    `is_error` on assistant and result errors, but `from_summary` has no
    overload match and can select generic `agent/exited`. `classify_failure`
    and `classify_attempt_phase` already route semantic failure at exit zero
    and return exit 1 after unsuccessful recovery. Keep their verdict rules.

11. **Carry the final occurrence through the existing exit result.**
    Reuse `SingleCompositionOutcome.iteration_signals.event` in
    `claudine/cli/src/commands/wrap/composition/mod.rs`. Add
    `failed_exit_cause: EventAttachment` to the completed-document result
    and `PromptRunOutcome`, defaulting empty. Project it only for a final
    unsuccessful, non-interrupted status with a more specific occurrence
    than the generic child `agent/exited`. Use a named `CompletedDocumentRun`
    result in `compose/prep.rs::ActiveDocumentOutcome::Done`,
    `prepare_and_run_active_document`, `run_staged_single`, and
    `sequence/iterate.rs::{run_step_document,run_step_proxy_loop}` to carry
    status, output, and cause together. Use the final handoff result wholesale
    in `WrapperPromptRunner::run` and `run_one_step`. It supersedes the
    source attempt's status, output, and signals. Wire
    `WrapperPromptRunner::run_looping_document` through the same completed
    result and preserve the loop engine's typed errors via `Err`. Keep the
    existing `LoopInterrupted` and `LoopRateLimited` status conversions in
    `prepare_and_run_active_document`. An interrupted result has no cause.
    Attach the rate-limit occurrence to the status-75 result, reusing its
    delivery claim, and leave successful loop results empty.
    `looping/engine.rs` ends on any unhandled failed pass and already carries
    its typed error, so no parallel per-pass cause state is needed. The child
    already selects the terminal occurrence after
    retry/resume and returns typed preparation, launch, and authored errors
    separately. These routes need no new shared error store.

12. **Attach an occurrence once.** Add `cause: EventAttachment` to
    `CompositionError::SequenceTaskPromptFailed` and attach its occurrence
    in `composition/error/user_events.rs` via `EventOccurrence::with_cause`.
    Keep the authored task and prompt document in the outer `task` and
    `target` fields, and the final exit status in `exit_code`; those facts
    are built in `composition/error/user_events/agent_facts.rs`. The final
    provider document supplies the cause's location and facts. Use the same
    wrapper in `TaskExecution::run_prompt_request` for direct and inline
    prompt tasks, including the `prompt:` alias path. The legacy
    `run_one_step` document-body path remains a step without an executable
    task and uses its existing event projection with the final handoff's
    event. Keep `WrapperPromptRunner::launch_failure` and its task
    context for `Err`. `EventOccurrence` clones share the terminal-delivery
    claim and `finished()` already projects one level into `err.cause`.
    Pass the wrapper attachment through the existing task reports and
    container `failure` context. Render the outer verdict and preserve only
    one child emission. Leave `agent/exited`'s own disposition alone and
    use the cause's disposition in replay conditions.

13. **Use the shared lifecycle schema and event catalog for DMLS.** Extend
    `resume-long` in `darkmatter/schemas/partials/lifecycle.yaml` with the
    retry `delay` and `backoff` shapes. Walk resume delay in
    `validate.rs::walk_action` so call and expression validation sees it.
    Register both leaves in `user_events/classification_table.rs`, the
    Markdown templates under `darkmatter/user-events/lifecycle/`, and the
    producer contracts. Include the grammar and runtime duration producers
    and the Claudine refusal producer. Reuse `overlay/event_views.rs` for
    passive grammar validation and `overlay/error_codes.rs` for separate
    outer and cause typing. `LifecycleInvalidDuration` flows through
    `user_events/execution.rs::lifecycle_error` and Claudine's
    `error/lifecycle_authoring.rs` projection, using their authored-site
    location handling. The `located_diagnostic_guard.rs` tables in
    `claudine/lib/tests/l1/`, `claudine/cli/tests/l1/`, and
    `darkmatter/lib/tests/l1/` list every construction of a located
    diagnostic by file and enclosing item, with counts. When this work moves
    a listed construction or adds one, update the table in the same change
    and retain the captured site. Match the template schemas in completion and
    diagnostics. The generated inventory and shipped artifacts are produced
    by `just user-event-catalog --write` in Darkmatter and root
    `just shipped-schemas`; include the changed outputs in the implementation.

### Tasks

- [x] **Capture baseline evidence**
  - Build the starting Claudine CLI with `cargo build -p claudine-cli --features test-fixtures --color=never`. Use that binary and the `launch_recorder` Claude stub pattern in `claudine/cli/tests/l1/lifecycle_traces.rs` to capture the two-attempt argv, a wall-clock timeout inside a sequence, and Claude's zero-exit terminal overload. Seed `system/init` with `session-1`. End the overload probe's first launch with `assistant.error=overloaded` and `is_error: true` on the terminal result. Use scratch copies of the reproduction inputs with their timeouts shortened against the fake and assert the current catalog codes. Save the launch and event differences to the implementation log before changing behavior.
  - Put the eventual regression cases on the established L1 routes. During iteration use `just test-slice '<nextest filter>'` in the relevant area and run one slice at a time per host. Add real provider cases only to the real tier. Use the worktree's current changes as baseline and keep the shipped prompts and sequences outside the edit set.

## Phase 2 — Build shared recovery contracts

### Tasks

- [x] **Register recovery errors**
  - Add both error leaves, templates, typed detail, and producer contracts from Rules 5, 7, and 13. Retain `lifecycle/invalid-value` as a raisable base code when adding the new child. Extend the typed projections and source matching in `claudine/lib/src/composition/error/{mod.rs,lifecycle_authoring.rs,user_events.rs}` and `darkmatter/lib/src/user_events/execution.rs`. Generate and verify the user-event catalog. Producer tests assert the public code, source, detail, and template message.
- [x] **Validate recovery pacing**
  - Implement Rules 6–8 in the lifecycle action and executor types, short- and long-form constructors, policy/protocol inputs, and control dispatcher. Update every constructor of `StackControl::{Retry, Resume}` and every `LifecycleTransitionInput`, including the sequence container and CLI dispatch. Add the per-session counter to `coordinator/active.rs` in this phase so every caller compiles with the extended decision input. Preserve `coordinator::DocumentTransition` as a transition record carrying session and message, since it does not own the wait. Regenerate shipped schemas once the grammar and catalog changes are present.
  - Test through document preparation and lifecycle evaluation. The default for an invalid shape is a located error with no recovery action or result publication. Omitted `delay` is immediate, and omitted `backoff` is fixed. Walk the shared delay validator once with a valid control, omitted/null/wrong-type/empty values, `"2 mins"`, zero, negative, underflow-to-zero, overflow, and valid fractional and spelled-out unit forms. Use `"2s"`, `"0.5s"`, `"5 min"`, and `"1 hour"` as valid controls. Exercise a computed valid string, malformed string, null, and wrong type. Give each verb a control and one invalid wiring case (plus the required literal and computed cases for each). Cover fixed, exponential, omitted, unknown, empty, null, and computed `backoff` through the shared literal enum check. These are scalar fields. Markdown frontmatter and YAML sequence actions use the same lifecycle validators. Use a positive and located negative through each document entry point, and the existing loader conformance tests for duplicate keys, trailing content, and YAML syntax, since this change adds no loader. Check for values being dropped before validation, especially null and numeric text coercion.

## Phase 3 — Integrate provider and sequence behavior

### Wave 1

- [x] **Deliver resume settings**
  - Implement Rules 2–5 in `wrap/resume.rs`, the ten profiles, `harness_orch/{launch.rs,session_key.rs}`, `loop_control.rs::execute_attempt_phase`, and the Codex managed mapper. Keep the provider-free command matrix at the real `build_harness_launch` boundary with both the recorded and replayed launch plans. Cover CLI and document bypass, ordinary permissions, OpenCode/Kilo mode-specific behavior, Pi's unapplied request, Goose environment delivery, and inline grants. Assert forwarded ordering, duplicate authored flags, value boundaries, output/transport settings, and precise command paths including Codex's managed params and native fallback.
  - Use the existing `retry_resume.rs` incompatibility harness and lifecycle traces for a `yolo:` edit that changes effective permission. Assert `err.detail.changed[*].property == 'permission_mode'`, `failure` then one `finalize`, and a launch count of one. Add the OpenCode replacement refusal with a recognizable sentinel value, an unchanged canonical plan, `settings == ['system_prompt']`, no leaked value, and a launch count of one. Test a cleanup error's existing precedence.
- [x] **Preserve task causes**
  - Implement Rules 11–12 from the completed attempt through the public prompt runner and sequence reports. Update all `PromptRunOutcome` producers and fixture constructors, the staged and unstaged prep paths, `run_one_step`, the prompt runner's proxy and loop callers, and the container proxy consumer in `sequence/container.rs`. Use presence/content assertions for `EventAttachment`, whose `PartialEq` ignores metadata.
  - Add a provider-free sequence regression using `CliProcessFixture` and scratch versions of the timeout reproduction. Extend the compiled `claudine-fake-goose` test binary with an opt-in `FAKE_CLAUDE_EVENTS_DIR` fixture mode that emits `launch-<n>.jsonl` from that directory, flushes the session header, and uses the existing exit/hang plan. Install it as `claude` using `install_fake_provider`. Save argv and follow-up for assertions in the same mode. Assert the outer task/document/exit status, `err.cause.code`, transient disposition, typed cause detail, and the same cause in the report. Exercise direct and inline tasks, `prompt:` alias resolution, timeout followed by authorization failure on retry, proxy to a separately failing prompt, plain process exit, successful recovery, cancellation, and typed preparation/launch/authored errors with task trail. Count the original child diagnostic once and show that an authored `error` never matches the guarded example retry. Prove replay of a previously successful task with a bounded marker-based container retry.
- [x] **Verify editor recovery**
  - Following Rule 13, extend `darkmatter/dmls/tests/l1/{lifecycle_host_profile.rs,registered_error_codes.rs}`. Assert completion of `delay` and `backoff` under resume and `fixed`/`exponential` under `backoff`. Cover a malformed literal at the `delay` token, both new code completions, all declared detail fields, and an unknown detail field diagnostic. Narrow `err.detail` to `agent/exited` and `err.cause.detail` independently to `session/timed-out/wall-clock`. Complete `task` under `err.detail` and `limit_ms` under `err.cause.detail`, and reject each under the other. Both templates declare `exit_code`, so it cannot be the crossed field. Check the registered Claudine host view and YAML sequence kind using the already assembled host bundle.

- [x] **Classify Claude overloads**
  - Implement Rule 10 in the parser and `claudine/lib/src/composition/lifecycle/runtime.rs`. Test the registered `failure` inputs from structured Claude events, including a terminal result that reports failure despite process exit zero. A successful final result after an interim retry notice is the negative control. Wave 2 adds the wait and resume assertions.

### Wave 2

- [x] **Schedule cancellable resumes**
  - Implement Rules 8–9 in `harness_orch/loop_control/control_dispatch.rs`, the terminal recovery callers in `loop_control.rs`, `error_routing.rs`, and Darkmatter's guard accounting. This wave follows the launch change because both edit `loop_control.rs` and its recovery tests. Use existing finalize and blocked dispatch paths for cancellation cleanup boundaries.
  - Record no wait with omitted delay, fixed waits, and exponential waits of 2, 4, and 8 seconds for the same session. Include fresh retry resetting the resume delay index while retaining its documented budget semantics. Exhaustion, missing session, and unsupported provider return before the waiter is called. Assert wait before reread and next `start` using the test waiter to edit a lifecycle field. Test both invocation interrupt and parent token cancellation, including a wait entered from `finalize`. Verify no new attempt, no new `start`, exit 130, once-only `cancelled`, and a total of one `finalize`. Assert malformed computed delays spend neither retry nor resume budget.
  - Exercise the overload recovery through the shared wait path, using the compiled Claude fixture from Wave 1. The terminal overload exits zero. Use the waiter to observe the requested delay and capture the next launch's exact resume session ID. Show that a terminal overload without a session ID reaches the same classification and can dispatch a fresh retry. Run the combined Claudine L1 slice.

## Phase 4 — Verify and publish

### Tasks

- [x] **Verify real resume**
  - Add `claudine/cli/tests/real/real_resume_permissions.rs` and register it in `real/main.rs`. Follow the existing `CLAUDINE_CONTRACT_REAL` convention and the isolated native command setup in `real_inline_write_grant.rs`. Use the built Claudine binary, absolute native paths, an isolated Git project, and a sibling output directory under the test temp root. Reuse available provider authentication without interactive setup. Record both child CLI versions and test outcomes.
  - Use one `real_*` test per provider. The opening turn returns a provider-chosen number and performs no write. Use an authored `success` check for the missing file to raise a recoverable error and trigger a single resume. The follow-up requests the original number be written into the sibling directory, outside the launch workspace. Verify the same session ID on both attempts and exact file content against the opening reply, as well as successful completion. The fixture drives re-entry without an unpredictable timeout or service outage. Use bounded process timeouts and `--no-interactive` with `--yolo`. Check both session banners against the unique full ID of the provider transcript for this temp project. Assert the transcript has the opening response and resumed turn. `output::format_session_start` truncates the banners, while `docs/research/providers/resume/{claude,codex}.md` records the native JSONL stores and ID fields. Invoke `just test-real real_resume_permissions` in `claudine/`. For this explicit verification, treat missing executables, credentials, or skipped cases as missing acceptance evidence and record the concrete failure. Complete independent checks in the same session.
- [x] **Align public guidance**
  - Update `claudine/docs/topics/flow-control/{flow-control.md,flow-control-reference.md,sequences.md}`, `claudine/docs/topics/{composition.md,error-architecture.md}`, `darkmatter/docs/{errors/user-events.md,topics/lifecycle/error-handling.md}`, and the Claudine README link. Include the overload handler with a 2-minute base wait, invalid delay behavior on both controls, the wait/cancellation order, verified provider launch contracts, and the sequence fallback and guarded cause examples. Explain which earlier tasks can be replayed and that their external effects survive. Correct the existing caller-skill example that implies a resume refusal can retry from the same document's cleanup stack.
  - Update `.claude/skills/claudine/SKILL.md` and `claudine/docs/use-skills/use-claudine/lifecycle.md` from the current docs. Run `just publish-skills` in `claudine/` and check the published examples for preserved expressions and links.
- [x] **Close validation**
  - Run `just test` and `just lint` in `claudine/` and `darkmatter/` after integration. Run `just user-event-catalog --check` in Darkmatter and `just shipped-schemas --check` in each of `darkmatter/` and `claudine/`. Run `git diff --check`. Verify that the provider-free suite uses the current catalog and that live provider tests remain opt-in.
  - Record the four suites and catalog results, the baseline versus repaired command/event traces, and the setting-by-setting audit for each of the ten profiles, including provider-retained settings, command surface, or configured refusal. Record the actual non-interactive live results and any deviations from the spec for the review after implementation. Keep the fix in its active directory and finish with the implementation ready for review.