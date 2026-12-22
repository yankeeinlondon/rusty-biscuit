---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-07-resume-keeps-permission-bypass/spec.md
plan: claudine/fixes/2026-12-07-resume-keeps-permission-bypass/plan.md
implemented-by: claude/opus
started-phase: "1"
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
decisions-for-review:
    - |-
        A constant interpolation counts as the literal it produces, for both recovery parameters. `delay: "{{ '2 mins' }}"` is refused while the document is prepared, just as `delay: "2 mins"` is. `backoff: "{{ 'fixed' }}"` is accepted as `fixed`, and `backoff: "{{ 'linear' }}"` is refused. A `backoff` that reads state (`{{ mode }}`) is refused, because backoff is a literal choice. The spec only says computed backoff values are refused. The alternative is to refuse every interpolated backoff, constants included. That needs the parser to remember that a folded constant was written as a template, which it does not track today. Reversing this means adding that flag in `action_shape.rs::recovery_backoff` and changing one test row in `recovery_delay.rs`.
    - |-
        The new `lifecycle/invalid-value/duration` child repeats the parent's detail fields, as the catalog requires. It declares the fields its message never reads in `detail-usage`. A new producer contract, `lifecycle.invalid_value_family`, vouches for those fields. The alternatives were to read every inherited field in the template body, which produces a cluttered message, or to make `duration` a sibling leaf rather than a child of `invalid-value`, which breaks `when: "err.subtype == 'invalid-value'"` matching for delay errors. Reversing this means moving the template and editing the classification table, the catalog, and the producer contracts.
    - |-
        A computed delay that evaluates to something other than a string (null, a number, a list) is reported as the parent `lifecycle/invalid-value`, with a new value rule `not_a_string`. A computed string that is not a valid delay is reported as the `duration` child. The alternative is to put every bad delay under `duration` with an extra reason. That would mix type errors into the duration reasons that authors match on. Reversing this touches `executor.rs::resolve_delay`, the two templates, and the computed-delay test.
    - |-
        A literal number or boolean `delay` (for example `delay: 5`) is refused while the document is prepared, under `expression/arguments/invalid-value` with a new rule `delay_type`. A delay must name its unit, so a bare 5 is never read as five seconds. `null` and lists keep the existing `lifecycle/invalid-type` refusal, which applies to every action parameter. The alternative is to report these under the `duration` child as `malformed`. That would need a new `duration_fault` value for a value that is not text at all.
    - |-
        The duration event reports `property` (for example `failure[0].resume.delay`) and `event`, but no separate `action` field. The property path already names the verb. Adding `action` would be one more field in the producer, the template, and the contract.
    - |-
        Darkmatter's own `Run` protocol tracks the resume count but does not show it in its progress text. Nothing reads that text for resumes today. Adding it later is a one-line change in `run.rs`.
    - |-
        `compute_backoff_delay` now saturates at `Duration::MAX`, as its documentation already said. Before this, a large exponent capped the multiplier at about 4.3 billion and returned a finite delay. A zero base delay stays zero at any exponent. Only very long recovery chains could notice the difference.
    - |-
        Unsupported resume settings are found while the resumed launch is built. `build_harness_launch` returns a typed `UnsupportedResumeSettings` error, and the attempt loop turns it into `lifecycle/not-allowed/resume-setting`. The plan did not say where the check lives. The alternative is a separate check before the launch call, which would read the fresh argument list twice. Reversing this moves the check out of `launch.rs` and into `loop_control.rs::execute_attempt_phase`.
    - |-
        Both resume refusals now roll back an inline document's edits before cleanup runs, inside the renamed `route_resume_refusal`. Before this change, the changed-settings refusal did not roll back; the plan asked to keep the launch-failure path's rollback, and one route now serves both refusals. The alternative is to roll back only for the new setting refusal, which leaves the two refusals behaving differently. Reversing this means passing a flag into `route_resume_refusal`.
    - |-
        Some wrapper options are not replayed on resume. For Goose, `--model` is left out because `--session-id` restores the session's saved model. For Pi, `-p`/`--print` is left out, as before. For Claude, whether the system prompt was recorded is read only from the forwarded arguments, ignoring the help text's exception for cloud and background sessions. The plan's table did not settle these three points. Changing them means editing one `ResumeOption` row in the provider's profile file and its `resume_delivery` test.
    - |-
        When a recorded argument list is read back, the caller's forwarded arguments are looked for at position 0, then position 1 (after an injected entrypoint), before the existing whole-list recovery. The old search tried every position. Trying every position could match a wrapper value that happens to equal the start of the tail. Restoring the wider search is a change to one function in `wrap/resume.rs`.
    - |-
        The universal `--sandbox` switch now becomes `--sandbox workspace-write` for Codex. It used to inject a bare `--sandbox`, which Codex reads together with the next argument as its mode. The plan assumed a mode was present. `workspace-write` is the mode the write-grant path already pins. `read-only` would be the stricter choice; changing it is a one-word edit in `profile/codex.rs` and its test.
    - |-
        A Claude assistant frame that carries an `error` but no `message.content` now always produces a terminal error, not only for `overloaded`. A 529 'Overloaded' text in an error result overrides another error kind such as `server_error`. The plan asked only for the overload. Narrowing it back means checking for `overloaded` before the early return in `stream/providers/claude.rs`.
    - |-
        DMLS now shows the lifecycle parser's error in the editor only when it is a refused `delay` (`lifecycle/invalid-value/duration`). Its other refusals repeat what schema validation already reports. Because the parser stops at its first error, only the first bad delay in a document is flagged. Surfacing every parser error would duplicate diagnostics; the filter is in `darkmatter/dmls/src/diagnostics/frontmatter.rs`.
    - |-
        A task's failed-exit cause is withheld for a cancelled run, which is recognized by exit 130 or a `session/interrupted` occurrence rather than by the runner's interrupted flag. After a proxy handoff, a sequence step reports the final document's cause only; a handoff that ends in a plain exit therefore shows no event, only the exit message. The alternatives are to pass the interrupted flag into `SingleCompositionOutcome::completed()`, and to add a separate event field to `CompletedDocumentRun`.
    - |-
        `retry` waits through the same cancellable wait as `resume`. Its delay computation and timing are unchanged, but a cancellation now ends the wait at once instead of sleeping through it and cancelling at the next `start`. The plan said the retry computation keeps its current behavior; it did not settle whether the sleep itself should be cancellable. Reverting restores `std::thread::sleep` in the retry arm of `control_dispatch.rs`.
    - |-
        The test waiter for recovery waits is installed per thread (`#[cfg(test)]`) and per process (`CLAUDINE_TEST_RECOVERY_WAITS`, behind the `test-fixtures` feature and read from the request snapshot). `dispatch_terminal_control` keeps its signature. The alternative, a waiter argument, would have changed about 30 call sites. Switching means threading a waiter through `dispatch_terminal_control` and its callers.
    - |-
        A refused `resume` (`lifecycle/not-allowed/resume` or `lifecycle/not-allowed/resume-setting`) cannot be recovered by a `retry` in the same document. Its `failure` and `finalize` events still run and can read the refusal as `err`, but the code ignores any recovery directive there and the refusal becomes the run's result; an enclosing sequence can then `retry` the task, which opens a fresh session. The spec asks the docs for "an example of handling a resume refusal with `retry`", and the plan asks to correct the caller-skill example that implied a same-document retry. The docs now show the retry in the enclosing sequence, and the old same-document example is removed from four places (caller skill, `flow-control.md`, `error-architecture.md`, Darkmatter's `error-handling.md`). The alternative is to let the refused document's own `failure` handler run a `retry`, which would need a change to the refusal routing in `loop_control/error_routing.rs` and new tests, then the docs reverted to a same-document example.
    - |-
        A sequence or group `retry` with a `delay` still waits with an uninterruptible sleep (`sequence/container.rs`), so Ctrl-C during a container's retry wait is honored only after the wait ends. The spec's cancellable wait covers a document's own `retry`/`resume` wait, and it says container retry behavior is unchanged apart from delay validation, so this was left as it was. The intended documentation scope is the document-level wait; review on 2026-12-09 found that the reference's cancellation paragraph does not explicitly restrict its claim to prompt documents. Making the container wait cancellable means routing it through the shared recovery waiter and adding a cancellation test like the document-level one.
    - |-
        The live resume tests remove `MODEL` from the environment of the `claudine` process they start. An agent session on this host exports `MODEL=opus`; Claudine applied it to Codex, which refused it, and the Codex check failed before it reached resume. The Claude check pins `model: haiku` in its document, and the Codex check uses the Codex config's default model. The alternative is to pin a Codex model name in the test, which would break whenever the account's available models change.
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

# Implementation Log for 2026-12-07-resume-keeps-permission-bypass (4 phases)

## Phase 1

Phase 1 changes no source. It records the starting behavior that Phases 2–4
repair, so each later regression test can be compared with it.

### Starting tree

- `HEAD` is `cc41d265e` (Phase 6 close of `2026-12-06-one-state-passing-rule`).
  The working tree also holds that fix's uncommitted results (about 85
  modified or untracked paths under `claudine/`, `.claude/skills/`, and the
  fix's own review files). Per the plan's "Refreshed on 2026-12-08" note,
  that fix's result is the starting tree, so the probes ran against it as is.
- Binary: `cargo build -p claudine-cli --features test-fixtures --color=never`
  from the worktree root, giving `target/debug/claudine` (`claudine 0.1.0`).
- Installed provider CLIs on this host (recorded for Phase 4; not used by the
  probes): Claude Code `2.1.340`, `codex-cli 0.174.0`.

### How the probes ran

Each probe used an isolated scratch root under `/tmp/rkpb-probe/<probe>/`
with its own `HOME` (seeded `~/.claudine/config.yaml` and `~/.darkmatter.yaml`
as `{}`, the same seed `CliProcessFixture::seed_user_config` writes), a `bin/`
directory holding a `/bin/sh` `claude` stub, and the environment the L1 spawn
contract sets (`env -i`, `PATH=<bin>:/usr/bin:/bin`, `NO_COLOR=1`,
`PLAYA_DRY_RUN=1`, `CLAUDINE_RENDEZVOUS_REPORT=false`). The stub follows the
`launch_recorder` pattern from `claudine/cli/tests/common/launch_recorder.rs`
(used by `lifecycle_traces.rs`): it claims launch `n` with an atomic `mkdir`,
writes its argv and stdin, then runs per-launch behavior. Every launch emits
`{"type":"system","subtype":"init","session_id":"session-1","model":"claude-test"}`
first. The reproduction inputs were copied from `./reproduction/` into each
scratch `cwd`; only the copies were edited. No real provider was launched.

Observation: a frontmatter `timeout: 3s` fired at **5 s**
(`wall-clock budget exceeded after 5s`). The wall-clock rule is checked on the
watchdog's poll interval, `TimeoutConfig::interval`, which defaults to 5 s
(`claudine/cli/src/commands/wrap/exec/timeouts.rs`) and is read from
`CLAUDINE_WATCHDOG_INTERVAL`. Phase 3 tests that use a timeout as the re-entry
trigger should shorten that interval or use another trigger.

### Probe 1 — two-attempt argv (Defect 1)

Input: `resume.md` with `timeout: 30s` shortened to `3s`. Launch 0 emits init
then `exec sleep 60` (killed by the wall-clock budget); launch 1 emits init and
a success result, exit 0. Command: `claudine compose resume.md --yolo`.

| Launch | Recorded argv |
| --- | --- |
| 0 (fresh) | `--dangerously-skip-permissions --print --model haiku --append-system-prompt-file /tmp/.tmpXXXX --print --verbose --output-format stream-json` |
| 1 (resume) | `-r session-1 --print --verbose --output-format stream-json` |

Lost on resume: `--dangerously-skip-permissions`, `--model haiku`, and
`--append-system-prompt-file <file>`. Carried: only the
`carried_injections` allowlist in `claudine/cli/src/commands/wrap/resume.rs`
(`--json`, `--verbose`, `--print-logs`, `--approve`, `--no-approve`,
`--output-format`, `--format`, `--output-last-message`, `--log-level`,
`--mode`), which holds no permission flag. Events: `failure` fired with
`err.code = session/timed-out/wall-clock`, `err.disposition = transient`;
`resume` was admitted ("resuming session (attempt 2)"); the resumed launch
reported success; exit `0`.

Variants, same stub:

- `yolo: true` in frontmatter with no `--yolo` flag: identical argv to the
  table above (bypass applied on launch 0, dropped on launch 1), exit `0`.
- Ordinary permissions (`yolo: true` removed, no `--yolo`): launch 0 is
  `--print --model haiku --append-system-prompt-file <file> --print --verbose --output-format stream-json`,
  launch 1 is the same `-r session-1 --print --verbose --output-format stream-json`.
  So model and appended system prompt are dropped on resume regardless of
  permissions, and an ordinary launch does resume with ordinary permissions.

### Probe 2 — wall-clock timeout inside a sequence (Defect 3)

Input: `sequence.yaml` plus `task.md` with `timeout: 25s` shortened to `3s`;
every launch emits init then hangs. Command:
`claudine sequence sequence.yaml --yolo`. One launch (argv identical in shape
to Probe 1's launch 0). Output:

```text
ℹ task failure: code=session/timed-out/wall-clock disposition=transient
⤫ step 1/1 failed
■ Error: Agent Exited Unsuccessfully (agent/exited)
┃ The prompt `…/task.md` in step 1 (`agent-task`) ran, but the agent exited unsuccessfully.
┃ Its exit code was 1.
ℹ sequence failure: code=agent/exited disposition=correctable cause=
```

Exit `1`. The historical capture's `timeout.wall_clock` / `composition.failed`
are now `session/timed-out/wall-clock` / `agent/exited`; `err.cause.code` at
the sequence is empty, so the timeout occurrence is lost at the task boundary.

### Probe 3 — Claude terminal overload at exit 0 (Rule 10)

Input: a scratch `overload.md` (`agent: claude`, `yolo: true`) whose `failure`
handler logs `err.code`, `err.disposition`, and `err.detail` and then
`resume: "continue"`. Launch 0 emits init, then
`{"type":"assistant","error":"overloaded","message":{"content":[{"type":"text","text":"API Error: 529 {…overloaded_error…}"}]},"session_id":"session-1"}`
and a terminal `{"type":"result","subtype":"success","is_error":true,"result":"API Error: 529 {…}"}`,
and exits **0**. Launch 1 succeeds.

| Shape of launch 0 | `err.code` | `err.disposition` | `err.detail` |
| --- | --- | --- | --- |
| `assistant.error=overloaded` with content, plus `result.is_error=true` | `agent/exited` | `transient` | `reason: agent_failure` (plus `provider`, `model`, `session_id`, `exit_code: 0`, `provider_message`) |
| `result.is_error=true` with `API Error: 529 …` text only | `agent/exited` | `transient` | `{provider, model, session_id, exit_code: 0, provider_message: "API Error: 529 …", reason: agent_failure}` |
| `assistant.error=overloaded` with **no** content, plus bare `result.is_error=true` | `agent/exited` | `transient` | `{provider, model, session_id, exit_code: 0, reason: agent_failure}` |

In all three the semantic failure is already routed at exit 0, `failure` runs,
and `resume` relaunches with the same lossy argv as Probe 1 (`-r session-1
--print --verbose --output-format stream-json`). The overload is never
classified as `system/network/error-response` with
`reason: provider_overloaded`; it is the generic `agent/exited`. The
assistant frame without `message.content` is dropped before its `error` field
is read (the early `return` in the Claude parser's assistant handler), so only
the terminal result marks the failure.

Without a `failure` handler (`agent: claude`, no lifecycle), the same zero-exit
overload ends the run with one launch, `agent/exited` reported, and exit `1`.

### Baseline versus expected, for later phases

| Behavior | Baseline | Target |
| --- | --- | --- |
| Resumed Claude argv under bypass | no `--dangerously-skip-permissions`, no `--model`, no `--append-system-prompt-file` | permission, model, and (Rule 4) system-prompt settings replayed |
| Sequence `err.cause.code` after task timeout | empty | `session/timed-out/wall-clock`, outer code still `agent/exited` |
| Claude zero-exit overload | `agent/exited`, `reason: agent_failure`, transient | `system/network/error-response`, `reason: provider_overloaded`, transient |
| `resume` pacing | no `delay`/`backoff` | shared validated `delay`/`backoff` |

### Placement of later regression cases

Later regression cases go on the established L1 routes: the argv matrix at
the `build_harness_launch` boundary and `lifecycle_traces.rs`/`retry_resume.rs`
for Phase 3's launch work, the `launch_recorder`-style stub and the compiled
fake provider for sequence causes, and the `real` tier only for
`real_resume_permissions.rs` in Phase 4. Shipped prompts and sequences stay
outside the edit set.

### Requirement-to-test mapping

Phase 1 changes no behavior, so it adds no tests. The probes above are the
baseline each later regression test must reverse (see "Baseline versus
expected"). They ran from scratch copies under `/tmp/rkpb-probe/` and are not
checked in.

### Gates

- Scope check, run from the repository root after all edits:
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
  gave `packages: [claudine, claudine-cli, darkmatter, test-toolkit]`,
  `change_class: package`. The working tree still holds the uncommitted
  results of `2026-12-06-one-state-passing-rule`, so the gates ran. Scoped to
  this phase's two files alone (`plan.md`, `implementation-log.md`), the
  calculator selects one `{darkmatter, ubuntu-latest, L1}` cell, because
  `darkmatter/lib/tests/l1/shipped_schema_corpus.rs` reads every
  `claudine/fixes` frontmatter.
- `just test --no-fail-fast` in `claudine/`: 17614 run, 17614 passed,
  16 skipped (665.7 s). No test was marked SLOW.
- `just lint` in `claudine/`: passed.
- `just test-slice 'test(/^shipped_schema_corpus::/)'` in `darkmatter/`:
  27 passed. This covers the darkmatter cell that reads this fix's frontmatter.
- Test brackets: with no source change, bracket 1 (changed symbols) and
  bracket 3 (dependents) are empty. Bracket 2 is the full claudine run above.
- Cross-OS: this phase adds no OS-specific code and does not change path
  handling, file access, or process spawning, so the cross-OS check is left
  to the final phase.

## Phase 2

Phase 2 builds the shared contracts: the two new error leaves and the
validated, typed recovery delay. Nothing waits on a resume delay yet; the
cancellable wait is Phase 3 Wave 2 (the CLI dispatcher binds `delay: _`).

### What changed

- **Delay validator (Rule 6).** `darkmatter::lifecycle::duration` gained
  `parse_positive_duration` and `PositiveDurationError { Malformed, NonPositive,
  OutOfRange }`; `Malformed` keeps the grammar's `rule` and `unit`.
  `control::parse_delay` and its silent zero fallback are gone (also its
  re-export from `claudine::composition`).
- **Authored grammar.** `LifecycleControlAction::Resume` gained `delay` and
  `backoff`; `StackControl::{Retry,Resume}` now carry `delay: Duration` and
  `backoff`. A long-form literal delay is checked at preparation
  (`action_shape.rs::recovery_delay`), a number or boolean is refused with the
  new arguments rule `delay_type`, and `backoff` must be the literal `fixed`
  or `exponential` (a computed value is refused). `parse_long_form` judges
  `delay`/`backoff` by the authored value (`AuthoredSource::as_written`) so a
  completing schema cannot turn `delay: 5` into text first.
- **Handler-time check (Rule 7).** `StackExecutor::resolve_delay` evaluates a
  computed delay with its real type: a non-string is `lifecycle/invalid-value`
  with the new value rule `not_a_string`; a bad string is
  `LifecycleError::LifecycleInvalidDuration`, projected by Darkmatter's
  `lifecycle_error`. Either way the stack returns no control, so no budget is
  spent, and `no_error` cannot hide it.
- **Resume pacing input (Rule 8).** `decide_control` takes a zero-based
  `resumes` count and returns `ControlDispatch::Resume { message, delay }`
  from `compute_backoff_delay`. `LifecycleTransitionInput::resumes` carries it;
  Darkmatter's `Run` and Claudine's `ProviderAttempt::resumes()` count it
  (reset on retry, proxy, and new iteration; containers send 0).
- **Error leaves (Rules 5, 7, 13).** `lifecycle/invalid-value` is now raisable
  with child `duration`; `lifecycle/not-allowed` gained child
  `resume-setting`. Templates, classification table, `ACTIVE_CLASSIFICATIONS`,
  producer contracts, and the generated catalog, gallery, classification
  schema, and shipped schemas are updated. Claudine gained
  `CompositionError::{LifecycleInvalidDuration, LifecycleResumeSettingUnsupported}`
  with status blocks, codes, and facts; the refusal producer itself is wired in
  Phase 3.
- **Schema.** `resume-long` declares `delay: string` and
  `backoff: enum(fixed, exponential)`; `validate.rs::walk_action` walks a
  resume delay as an operand.
- **Backoff saturation (defect found).** `compute_backoff_delay` claimed to
  saturate at `Duration::MAX` but capped the multiplier at `u32::MAX`, so a
  long exponential chain returned a finite delay of about 490,000 years. It
  now saturates as documented, and a zero base stays zero.
- **Existing fixtures.** Four claudine fixtures used `retry.delay: "0s"`,
  which Rule 6 now refuses. They now omit `delay`, which means the same thing
  (retry immediately). The Darkmatter `recursive_schema_golden` goldens were
  re-blessed (`DARKMATTER_BLESS_RECURSIVE_GOLDEN=1`); the diff only adds
  `resume-long`'s `delay`/`backoff`.

### Departures from the plan

- A constant interpolation `backoff: "{{ 'fixed' }}"` is accepted as its
  literal, the same way `delay` is treated. Only an interpolation that reads
  state is refused (see decisions-for-review).
- The user-facing docs listed in the plan's Phase 4 doc task are left to that
  task. This phase made no `docs/` or skill changes.

### Requirement-to-test mapping

| Requirement | Test(s) |
| --- | --- |
| Omitted `delay` runs at once; omitted `backoff` is `fixed` (both verbs) | `recovery_delay::an_omitted_delay_resumes_and_retries_at_once_with_fixed_backoff` |
| Valid literal delays `2s`, `0.5s`, `5 min`, `1 hour`; both backoffs | `recovery_delay::valid_literal_delays_and_both_backoffs_reach_the_resume` |
| Retry control plus its wiring case `2 mins` | `recovery_delay::the_retry_control_and_its_invalid_wiring_case_share_the_validator` |
| Literal refusals: `2 mins` (the original input), empty, `-2s`, `2`, `1.2.3s`, `0s`, underflow `1e-10s`, overflow, `inf`; each located at its operand | `recovery_delay::every_refused_literal_delay_is_located_at_its_operand` |
| A delay in a branch that is not taken is still refused | `recovery_delay::a_literal_delay_in_an_untaken_branch_is_still_refused_when_prepared` |
| Wrong type: number, float, bool → `delay_type`; null, list → `lifecycle/invalid-type` | `recovery_delay::a_delay_of_the_wrong_type_is_refused_before_it_can_become_text` |
| Schema completion cannot turn `delay: 5` into text first | `recovery_delay::a_completed_schema_value_cannot_hide_the_authored_delay_type` |
| A constant interpolation is judged as its literal | `recovery_delay::a_constant_interpolation_is_judged_like_the_literal_it_is` |
| `backoff` enum on both verbs: unknown, empty, computed, number, bool, null; a constant is accepted | `recovery_delay::backoff_is_a_literal_enum_on_both_verbs` |
| Computed delay: valid, mixed text, malformed, zero, null, number, list; no control is returned and no budget spent | `recovery_delay::a_computed_delay_is_validated_with_its_real_type_when_the_handler_runs` |
| `no_error` does not hide a refused computed delay | `recovery_delay::no_error_cannot_hide_a_refused_computed_delay` |
| Exponential resume waits 2/4/8 s, fixed stays constant, saturation, resume count does not change the retry budget, resume needs a session | `darkmatter lifecycle::control::tests::*` |
| Resume count follows the live session and restarts with a new one | `coordinator::tests::the_resume_count_follows_the_live_session_and_restarts_with_a_new_one` |
| `lifecycle/not-allowed/resume-setting`: code, detail, location, template, and the selection rules | `execution_user_events::lifecycle_refusals::an_unsupported_resume_setting_names_the_provider_and_settings_and_no_value` |
| `lifecycle/invalid-value/duration` from preparation: code, detail, subtype selection | `execution_user_events::lifecycle_refusals::a_prepared_delay_refusal_is_the_duration_child_of_invalid_value` |
| Darkmatter producer facts and template per reason; validator walks the resume delay | `darkmatter::l1 lifecycle_recovery_delay::*` |
| Entry points (F3, spawned CLI, `--dry-run --json`, nothing launched): Markdown `compose` control plus `2 mins`; YAML `sequence` retry control plus `0s` | `claudine-cli::l1 recovery_delay_entry_points::*` |
| Catalog, schema, and template wiring | `user_events::classification::tests::generated_schema_is_shipped_and_valid`, `just user-event-catalog`, the gallery, `recursive_schema_golden::*` |

Input Robustness Matrix: `delay` and `backoff` are scalar fields, each with one
validator shared by both verbs. That validator's shapes are walked once on
`resume`, and `retry` keeps a control and a wiring case. Absent and null
differ: absent means the default, and null is refused. Numeric text is never
coerced to a delay, because the parser reads the authored value. No loader was
added, so document-shape coverage stays with the existing loader conformance
tests.

### Test brackets and gates (Linux)

- **Bracket 1:** the targeted slices above. A full `hug blast-radius` set was
  skipped: the change to `decide_control`'s signature and to `StackControl`
  reaches well over 200 tests, so the work went straight to bracket 2.
- **Bracket 2, first full runs:**
  - darkmatter: 20201 run, 8 failed. All 8 were `recursive_schema_golden`,
    fixed by re-blessing.
  - claudine: 17629 run, 7 failed, in two groups:
    - `certain` missing from two new test expectations;
    - four fixtures using the now-refused `delay: "0s"` (five tests).
- **Bracket 3:** skipped. The seam did change, but its only consumers are the
  claudine area, which bracket 2 ran in full. The only other match in the
  workspace, `queue`'s `parse_delay`, is an unrelated function of its own.
- `just lint` passes in darkmatter and claudine.
- `just user-event-catalog` passes (158 templates, 172 active
  classifications).
- `just shipped-schemas` reports every artifact current.
- `just check-tier-coverage darkmatter claudine` reports 0 stranded tests.
- `git diff --check` is clean.
- **Cross-OS:** not needed in this phase. No `#[cfg]`, path, file-system, or
  process-spawning code changed, so it is left to the final phase.
- **Bracket 2, final full runs after the fixes:**
  - claudine: 17629 run, 17629 passed (16 skipped by design).
  - darkmatter: 20201 run, 20201 passed (10 skipped by design).
  - Neither run had a test at or above 5 s, so there are no slow tests to
    report.
- No failures were already present before this phase.
- **Scope calculator:** `affected_scope.py` over this phase's changes lists
  `claudine`, `claudine-cli`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`,
  `simplified-schema`, and `test-toolkit`, with `change_class` `package`. The
  last two are scheduled because their tests read files this phase changed.
  Their own L1 suites both pass:
  - `simplified-schema`: 2810 passed.
  - `tools` (including `test-toolkit`): 591 passed and 4 skipped.
  - Neither suite has a slow test.

## Phase 3

- 2026-12-09: Phase 3 started from `5104d355a`, with Phase 2's changes still uncommitted in the working tree. The Wave 1 tasks share the Claudine CLI and library sources, so they ran in two batches to keep every slice build compiling: (1) resume settings, editor recovery, and Claude overload classification in parallel; (2) task-cause preservation. Wave 2 (cancellable resumes) ran after both.

### Wave 1

- **Deliver resume settings (Rules 2–5).** Built by one effective environment map shared by `session_compat_key` and `build_harness_launch`. The compatibility check now runs before the resume argv is assembled. The required `WrapperProfile::resume_settings()` with types in `wrap/resume.rs` reads the fresh argv back as whole option/value groups (`--f v` and `--f=v`), and each provider's replay row lives in its profile file. The Codex app-server mapper reads options on both sides of `resume`, and `--add-dir` still falls back to native `exec`. `route_incompatible_resume` is now `route_resume_refusal`, and both refusals use it. The setting refusal comes back from `build_harness_launch` as a typed `UnsupportedResumeSettings` that the caller turns into `LifecycleResumeSettingUnsupported`. Claude's snapshot rule was read from the installed Claude Code 2.1.340 `--help` (the plan cites 2.1.337). Tests: `launch_plan::tests::resume_delivery::*` (10, recorded and replayed plans at `build_harness_launch`), `resume::tests::*` (15), `codex_app_server::tests::a_resumed_launch_selects_the_same_transport_as_its_opener`, `retry_resume::a_resume_setting_refusal_routes_like_a_launch_failure_and_yields_to_a_cleanup_raise`, `wrapper_stages::tests::passthrough_launch_intent_records_the_forwarded_tail`, and end to end with the real binary `resume_settings::*` (CLI bypass, document bypass, ordinary permissions, `yolo:` edit → `permission_mode` in `err.detail.changed` with one `finalize` and one launch, OpenCode replacement refusal → `settings == ['system_prompt']` with no sentinel leak and one launch).
- **Found and fixed: Codex `--sandbox` had no mode.** `CodexWrapper::apply_sandbox` pushed a bare `--sandbox`, which Codex (`-s, --sandbox <SANDBOX_MODE>`) reads together with the next argument as its value; the app-server mapper treated it as `MissingValue` and fell back to native exec. The resume replay would copy the malformed pair, so the profile now injects `--sandbox workspace-write` (the mode the write-grant path already pins). Tests: `profile::tests::sandbox::{codex_sandbox_injects_the_flag_with_its_required_mode,codex_sandbox_keeps_a_caller_chosen_mode}`.
- **Classify Claude overloads (Rule 10).** An assistant frame with an `error` field is no longer dropped when `message.content` is absent. `overloaded`, or an error result whose text is Claude's `API Error … 529 … Overloaded`, sets the summary kind `provider_overloaded`. `from_summary` projects that through `from_signal(SignalEvent::ProviderOverloaded { status_code: Some(529) })` → `system/network/error-response`, `reason=provider_overloaded`, transient. The regression tests failed with `agent/exited` with the new branch disabled and pass with it. Tests: `composition::lifecycle::runtime::tests::claude_*` (6, including the `api_retry` then success negative control and the prose control), `stream::providers::claude::tests::an_error_frame_without_content_still_emits_one_terminal_error`.
- **Verify editor recovery (Rule 13).** Writing the tests exposed a DMLS gap: `GuardedStackCalls::for_document` discarded the host lifecycle parser's error, so `delay: "2 mins"` produced no editor diagnostic. DMLS now publishes `LifecycleInvalidDuration` (new editor code `LIFECYCLE_INVALID_DELAY`, reusing `dm.lifecycle.failure`) at the `delay` key, with facts built by `user_events::execution::lifecycle_error`. Tests: `lifecycle_host_profile::resume_pacing::*` (2, in Markdown and YAML sequence documents) and `registered_error_codes::recovery_codes::*` (3: code completion, every declared detail field plus an undeclared field diagnostic, and independent outer/cause narrowing with `task`/`limit_ms` crossed). DMLS docs `darkmatter/dmls/docs/diagnostics.md` and `darkmatter/docs/lsp/features.md` gained the new row.
- **Preserve task causes (Rules 11–12).** Added `CompletedDocumentRun` (status, output, `failed_exit_cause`), carried through `prep.rs`, `iterate.rs`, `task_run.rs`, and `container.rs`, and `SequenceTaskPromptFailed.cause` attached with `with_cause`, sharing the child's delivery claim so it prints once. The compiled `claudine-fake-goose` binary gained a Claude stream mode (`FAKE_CLAUDE_EVENTS_DIR`, `launch-<n>.jsonl`), wrapped by `tests/common/fake_claude.rs`. Tests: `sequence_task_causes::*` (14, covering direct, inline, and `prompt:` alias tasks; timeout then authorization on retry; proxy; plain exit; recovery; cancellation; loop rate-limit; marker-proven container replay; authored error not matching the guarded retry; launch and preparation errors keeping their code and trail) and two library tests in `composition::error::user_events::agent_facts::tests`.
- Wave 1 slices all passed. No new test reached 5 s; the slowest was about 2.7 s.
- Known and left alone: a `session/timed-out/wall-clock` cause carries no `session_id` even after the session header. This predates the change and sits in the timeout producer.

### Wave 2

- **Schedule cancellable resumes (Rules 8–9).** New `loop_control/recovery_wait.rs`: `wait_before_reentry` checks cancellation on entry and immediately before re-entry, and a zero delay never reaches the waiter. It measures elapsed time from a monotonic start, polling `cancellation::requested()` every 100 ms, and never adds the delay to a start instant, so `Duration::MAX` cannot overflow. `dispatch_terminal_control` checks exhaustion, the session, and `supports_resume()` before waiting, and returns `TerminalControlAction::Cancelled` / `TerminalRecovery::Cancelled` (including from `finalize`). `settle_cancelled_recovery` rolls back the inline document, runs `run_cancelled_prompt_cleanup` through `error_routing.rs::run_cancelled_recovery_cleanup`, and exits 130 with no handoff, result, or failed-exit cause. Darkmatter's `RunAccounting`/`LifecycleRunGuard` gained `admit_recovery_cancellation()`, which lets `cancelled` take an already-taken terminal slot once per iteration and keeps `start`/`finalize` recorded.
- Test seams: a per-thread `test_waiter` (`#[cfg(test)]`), and the process-level `CLAUDINE_TEST_RECOVERY_WAITS` (gated by `test-fixtures` and read from the request snapshot, so no context-guard entry was needed). The waiter records the requested duration and returns immediately, so no test sleeps through a real wait.
- Tests: `loop_control::tests::recovery_wait::*` (omitted delay never waits; fixed 2/2/2; exponential 2/4/8 for one session; a retry resets the delay index but not the resume budget; exhaustion, missing session and unsupported provider return before the waiter; interrupt and parent-token cancellation; cancellation already requested on entry; wait entered from `finalize` runs `cancelled` once and no second `finalize`), `provider_overload_recovery::*` (a zero-exit overload resumes `session-1` after the recorded 120 s request, and the waiter's edit to `start` takes effect, proving wait-before-reread; an overload without a session dispatches a fresh retry; an interrupt during the wait exits 130 with one launch and events `start, failure, cancelled, finalize`; a malformed computed delay spends no budget on either verb; a malformed literal is refused before launch), and `lifecycle::run_guard::tests::a_recovery_cancellation_*` (3).
- The overload handler in the end-to-end test uses `delay: "2 min"`. The plan's prose says `2 mins`, which the duration grammar refuses (it is the spec's own malformed example).

### Gates and verification

- **Bracket 1** (slices per changed module) ran inside each task; every slice passed (see the Wave 1 and Wave 2 entries).
- **Bracket 2** (full packages, Linux):
  - `just lint` was clean in `claudine/` and `darkmatter/`.
  - `just test --no-fail-fast` in `claudine/`: 17,697 run, 17,696 passed, 1 failed. The failure was `dispatch_inventory::dispatch_inventory_matches_committed_file`: this phase's new dispatch sites drifted the generated `claudine/docs/providers/dispatch-inventory.json` (2,008 sites, now 2,047). It was regenerated with `CLAUDINE_UPDATE_INVENTORY=1 just test-slice 'test(/^dispatch_inventory::/)'`, and that slice then passed 12/12.
  - `just test --no-fail-fast` in `darkmatter/` (darkmatter and darkmatter-lsp): 20,209 passed.
  - No test reached 5 s on Linux.
- **Bracket 3** was skipped. The exported changes are additive: a new `admit_recovery_cancellation` method on Darkmatter's run guard, plus Claudine types that only `claudine-cli` consumes. `claudine-cli` and `darkmatter-lsp`, the in-repo dependents that read the changed seams, ran in full above. No other package's public-surface test needed a new expected value.
- **Cross-OS check.** It was required because this phase changes spawned provider argv and adds file-system I/O to the fake provider binary. All four packages were run on each rig with `just cross-check <pkg> --os <os>`, the three OSes concurrently:

  | OS (rig) | claudine-cli | claudine | darkmatter | darkmatter-lsp |
  | --- | --- | --- | --- | --- |
  | macOS (bolt) | 9,162 passed | 8,213 passed | 14,381 passed | 2,477 passed |
  | Windows (build-win) | 7,764 passed | 8,114 passed | 14,313 passed | 2,472 passed |
  | WSL2 (build-wsl) | 9,163 passed | 8,213 passed | 14,380 passed | 2,476 passed |

  No failures on any OS.
- **Slow tests.** None on Linux or macOS. On the rigs: Windows 889 claudine-cli, 3 darkmatter, and 9 darkmatter-lsp tests were at or above 5 s; WSL had 1,207 claudine-cli and 8 claudine. The slowest were 11.0 s on Windows and 16.4 s on WSL, with each rig running four packages while all three ran at once. None of this phase's new or changed tests appear in either rig's slow record (checked against `slow-tests.jsonl` on each host for `resume_settings`, `sequence_task_causes`, `provider_overload_recovery`, `recovery_wait`, `resume_delivery`, `profile::tests::sandbox` and `wrap::resume::tests`). These are existing, load-dependent timings on the Windows and WSL rigs. They were not attempted in this phase and are reported here so they are not lost.

## Phase 4

- Added `claudine/cli/tests/real/real_resume_permissions.rs` (registered in
  `real/main.rs`), one `real_*` test per provider. The opening turn states
  `NUMBER: <5 digits>` and writes nothing; an authored `success` check for the
  missing file raises `error` (`lifecycle/failed`, `authored_error`), and the
  guarded `failure` handler resumes once asking for the number to be written
  to `<tmp>/out/number.txt`, a sibling of the isolated Git workspace
  `<tmp>/repo`. Assertions: exit 0, file content equals the stated number, two
  session banners with the same short ID, and exactly one provider transcript
  (found by a per-run marker under `~/.claude/projects` or `~/.codex/sessions`,
  honoring `CLAUDE_CONFIG_DIR`/`CODEX_HOME`) whose full ID starts with that
  short ID and which holds both the opening reply and the resumed turn.
- Public docs and skills are delegated to one documenter subagent (no file
  overlap with the test work).

### Live resume evidence (2026-12-09, Linux)

`just test-real real_resume_permissions` in `claudine/`, three runs:

| Run | Result |
| --- | --- |
| 1 | Claude passed. Codex failed before opening a usable turn: the host shell exports `MODEL=opus`, Claudine applied it, and Codex refused the Claude model name (`agent/exited`, exit 1). Not a resume defect. The test now removes `MODEL` from the child environment so each provider uses the document's model or its own default. |
| 2 | 2 passed (Claude 7.0 s, Codex 14.0 s). |
| 3 (`--success-output immediate`, for the evidence below) | 2 passed (Claude 7.4 s, Codex 14.7 s). |

| Provider | CLI version | Full session ID (from the transcript) | Stated and written number |
| --- | --- | --- | --- |
| Claude (`model: haiku`) | `2.1.340 (Claude Code)` | `bb38c136-ad86-4f95-a52c-c8605f8cad36` | `48213` |
| Codex (config default `gpt-6.2-sol`) | `codex-cli 0.174.0` | `01a25bf7-bd54-7073-958b-2a6e9ac6783a` | `67328` |

Both runs: exit 0, both banners showed the same short ID, the single marked
transcript held the opening `NUMBER:` reply and the resumed turn, and the
number was written to the sibling `out/` directory outside the launch
workspace. These are `real_` tier tests that call live services, so their
7–15 s durations are network time, not L1 slow tests.

### Public guidance

A documenter subagent updated the pages the plan lists, checking each claim
against the code:

- `claudine/docs/topics/flow-control/flow-control.md`: `retry` delay grammar
  and the `lifecycle/invalid-value/duration` refusal; `resume` `delay`/`backoff`,
  the overload handler (`delay: "2m"`, `backoff: exponential`,
  `max_attempts: 3`), `retry` when no session opened, launch-setting
  preservation with both refusal codes and a link to the re-entry contract.
- `flow-control-reference.md`: "Waiting before the next attempt" (eligibility
  check, wait, reread, `start`; Mermaid flow; cancellation leaves no new attempt,
  exit 130, one `cancelled`, no repeated `finalize`); a `retry` resets the
  resume delay index but not the resume budget.
- `composition.md`: "What a resumed session keeps" (per-provider table derived
  from `profile/*.rs`), "Recovering from a refused resume"; corrected two
  drifted statements (a resume re-adds more than transport flags; a refusal
  does not run `err`-aware recovery).
- `sequences.md`: `err.cause` on `agent/exited`, its outcome table, the guarded
  handler, and the replay warning.
- `error-architecture.md`: the `resume-setting` child and rule 8 on the
  exit-status wrapper.
- `flow-control/lifecycle.md`: routing row for `resume-setting`.
- `darkmatter/docs/errors/user-events.md`, `darkmatter/docs/topics/lifecycle/error-handling.md`:
  the two new codes and their detail; re-entry timing; the refusal example no
  longer retries in the same document; a link that climbed four levels is now
  a repo-root path.
- `claudine/README.md` "Recovery" paragraph; caller skills
  `use-claudine/{lifecycle.md,sequences.md}`; repo skill
  `.claude/skills/claudine/SKILL.md`.
- Drift found outside the list: `darkmatter/docs/use-skills/use-dmls/features.md`
  ("fields all three share" now "the parent and its children share").

**Drift resolved (code wins):** the caller skill, `flow-control.md`,
`error-architecture.md`, and Darkmatter's `error-handling.md` showed a
`retry` recovering a resume refusal in the same document.
`route_resume_refusal` (`loop_control/error_routing.rs`) returns the refusal
and ignores directives in that document's `failure`/`finalize`. The subagent
confirmed it with the built binary and a stub `opencode` (`--rsp`): in
`compose`, one launch and exit 1; in a `sequence`, the container's `retry: 1`
relaunched the task with a fresh session. All examples now recover in the
enclosing sequence (see decisions-for-review).

Other findings: the outer `agent/exited` has disposition `correctable`, so
docs guard on `err.cause.disposition`; a container `retry` delay is still an
uninterruptible sleep (decisions-for-review). The overload's full code is
`system/network/error-response`; the spec's type/subtype guard matches it.

Verification by the subagent: `../scripts/check-lifecycle-doc-facets.sh` passed;
`just publish-skills` in `claudine/` and `darkmatter/` succeeded, and the
published `use-claudine/{lifecycle.md,sequences.md}` keep their `{{ … }}`
examples; `just test-slice` over the doc-reading tests
(`trigger_spelling_guard`, both `shipped_schema_corpus` modules: 15/15;
`loop_gate_ambient::lifecycle_reference_loop_example_runs_as_written`: pass).
A published caller-skill link written as a repository path does not resolve
from `~/.claude/skills`; that predates this change.

### Validation

Scope: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
gave `packages: [claudine-cli, test-toolkit, darkmatter, darkmatter-cli]`,
`change_class: package` (claudine-cli for the test source; Darkmatter through
docs its tests read; test-toolkit only for its `archive-path-guard` lint
companion). So no gate was skipped.

| Gate (Linux) | Result |
| --- | --- |
| `just test --no-fail-fast` in `claudine/` | 17 697 passed, 0 failed, none ≥ 5 s |
| `just test --no-fail-fast` in `darkmatter/` (darkmatter, darkmatter-cli, darkmatter-lsp, zed-dmls-cli) | 20 209 passed, 0 failed, none ≥ 5 s |
| `just lint` in `claudine/` (run again after the test split) and `darkmatter/` | pass |
| `cargo clippy -p claudine-cli --features real-tests,daemon-tests --test real -- -D warnings` | pass (the real-tier binary is outside `just lint`) |
| `just user-event-catalog --check` (Darkmatter) | 158 templates, 172 classifications verified |
| `just shipped-schemas --check` in `darkmatter/` and `claudine/` | pass |
| `just check-tier-coverage claudine` | no stranded tests |
| `just archive-path-guard` in `tools/test-toolkit/` | 2 passed |
| `git diff --check` | clean |
| `just test-real real_resume_permissions` | 2 passed (see live evidence above) |

The provider-free suite reads the current catalog: `user-event-catalog --check`
and `shipped-schemas --check` passed on the tree `just test` ran. The live
tests stay opt-in: they return early unless `CLAUDINE_CONTRACT_REAL=1`, which
only `just test-real` sets, and the `real` binary needs the `real-tests`
feature.

Test-scope brackets: this phase's only compiled change was test code
(`real_resume_permissions.rs`, real tier; the split of one L1 test), so
bracket 1 was the new tests themselves (`just test-real`, and
`just test-slice 'test(/^recovery_delay_entry_points::/)'`, 3 passed). Bracket
2 was both areas' full `just test`. Bracket 3 was skipped: no library or CLI
source changed in this phase, so no exported seam changed.

### Cross-OS check

The plan as a whole changes process spawning and launch arguments, so the
check applies. Phase 3 cross-checked every package the plan's code touches on
macOS, Windows, and WSL2. After that, this phase changed only `claudine-cli`
test code and docs; doc-input cells are satisfied by an exact-tree run from
any host. So `claudine-cli` was rerun on each other OS, concurrently with
`just cross-check claudine-cli --os <os>`:

| OS | Tests run | Failed | ≥ 5 s |
| --- | --- | --- | --- |
| macOS (bolt) | 9 162 | 0 | 0 |
| Windows (build-win) | 7 764 | 0 | 943 |
| WSL2 (build-wsl) | 9 163 | 0 | 1 260 (the recipe printed no slow-test line; counted from the per-test times) |

### Slow tests (Windows, claudine-cli L1)

943 tests took 5 s or longer in the Windows package run, and none did on
Linux or macOS. They are almost all in modules this plan did not touch, led by
`dry_run_task_turn_writes` (159 tests, up to 10.2 s), `dry_run_initialized_files`
(93), `dry_run_body_mode` (80), `dry_run_later_state` (62),
`dry_run_root_probe` (47), `dry_run_body_sections` (41, up to 12.9 s), and
`research_sequence_artifacts` (40). Each of these spawns `claudine` at least
once per test, and process spawns on the Windows rig compete under a full
package run. They are outside this fix's scope, so no attempt was made on
them; they are reported here.

Two of this plan's own tests were slow there:

| Test | Package run | Alone | Attempts |
| --- | --- | --- | --- |
| `recovery_delay_entry_points::a_yaml_sequence_retry_delay_prepares_and_a_zero_one_is_located` | 6.47 s | 3.88 s | 1: split into `a_yaml_sequence_retry_delay_prepares` and `a_yaml_sequence_zero_retry_delay_is_located` (one spawn each, same assertions). Alone on Windows: 2.22 s and 2.33 s; on Linux 1.1 s each. Not re-measured in a full Windows package run. |
| `sequence_task_causes::a_direct_task_timeout_reaches_the_sequence_as_the_cause` | 5.20 s | 3.54 s | Analysis only, with no code change: the test uses a 1 s wall-clock timeout plus spawning `claudine` and the fake Claude. Fractional seconds are supported, so shortening the timeout remains an option; this record does not establish that no faster test can preserve the assertion. Still slow under Windows package load; its siblings with the same shape took 4.5 s. |

Review correction (2026-12-09): this row previously claimed that one second
was the minimum supported timeout and that shortening it would lose the
timeout assertion. Both statements were incorrect. A scratch copy of the
Claude fixture run through `target/debug/claudine compose doc.md --yolo`,
with `timeout: 0.2s` and `CLAUDINE_WATCHDOG_INTERVAL=0.05s`, launched the
fake provider, exited 1, and recorded `session/timed-out/wall-clock` in its
failure handler (0.63 s total on Linux). The duration grammar accepts a
decimal number of seconds. This verifies the shorter timeout's behavior;
it does not remeasure the Windows package run.

Review correction (2026-12-09): the container-delay decision previously said
the docs describe cancellation only for document-level waits. At that review,
the new "Waiting before the next attempt" section in the flow-control reference
did not state that restriction and followed a section covering containers.
A scratch one-task sequence with `retry: { max_attempts: 1, delay: "1.5s" }`
received SIGINT after its failure handler recorded a marker. It exited 130
with one provider launch, but only 1.486 s after the interrupt, confirming
that the container still slept through its delay. The documentation claim,
rather than the preserved container behavior, needed narrowing.

Review 2 record correction (2026-12-09): the present-tense description above
was stale after the repair of R1-F2. The reference now limits the order,
diagram, and cancellation paragraph to prompt documents and describes the
container sleep separately. Verified by reading the reference, both source
caller-skill pages, Darkmatter's re-entry guide, and the published
`use-claudine` lifecycle and sequence pages. No container runtime change was
required.

On WSL2 the pattern is the same: 1 260 tests at or above 5 s, led by
`dry_run_task_turn_writes` (185), `dry_run_initialized_files` (114),
`dry_run_body_mode` (105), and `dry_run_schema_key_occurrences` (75), none in
modules this phase changed. The only plan test among them was the YAML
recovery-delay test above (10.08 s in the package run). After the split, its
two halves took 2.21 s and 2.18 s alone on WSL2. `sequence_task_causes` stayed
under 5 s there (at most 2.6 s).

### Requirement-to-test mapping (Phase 4)

| Requirement | Test |
| --- | --- |
| Acceptance 2: the same Claude session performs a write that needs permission after `resume` (isolated workspace, write outside it, file content equals the opening reply, session continuity) | `real_resume_permissions::real_claude_resume_keeps_permission_bypass` (real tier, passed live) |
| Acceptance 2, for Codex | `real_resume_permissions::real_codex_resume_keeps_permission_bypass` (real tier, passed live) |
| Strict delay at the YAML sequence entry point (control and located refusal), unchanged behavior, now split | `recovery_delay_entry_points::{a_yaml_sequence_retry_delay_prepares, a_yaml_sequence_zero_retry_delay_is_located}` |
| Docs that tests read still hold | the full `claudine` and `darkmatter` `just test` runs |
