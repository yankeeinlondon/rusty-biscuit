---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-07-yolo-approves-no-shell-command/spec.md"
plan: "claudine/fixes/2026-12-07-yolo-approves-no-shell-command/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
  - "claudine/cli/src/commands/compose/prep.rs"
  - "claudine/cli/src/commands/sequence.rs"
  - "claudine/cli/src/commands/wrap/composition/mod.rs"
  - "claudine/cli/src/commands/wrap/composition/pipeline.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/mod.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/shell_options.rs"
  - "claudine/cli/src/commands/wrap/mod.rs"
  - "claudine/cli/src/commands/wrap/sequence/jit.rs"
  - "claudine/cli/src/commands/wrap/sequence/mod.rs"
  - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
  - "claudine/cli/tests/l1/agent_text_is_data.rs"
  - "claudine/cli/tests/l1/authored_site_context.rs"
  - "claudine/cli/tests/l1/compose_initialize_acceptance.rs"
  - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
  - "claudine/cli/tests/l1/container_prep_state.rs"
  - "claudine/cli/tests/l1/contextual_errors.rs"
  - "claudine/cli/tests/l1/current_pid.rs"
  - "claudine/cli/tests/l1/darkmatter_config_gate.rs"
  - "claudine/cli/tests/l1/document_environment_routes.rs"
  - "claudine/cli/tests/l1/dry_run_discovery_shapes.rs"
  - "claudine/cli/tests/l1/dry_run_launch_refusals.rs"
  - "claudine/cli/tests/l1/dry_run_root_probe.rs"
  - "claudine/cli/tests/l1/dry_run_with_defects.rs"
  - "claudine/cli/tests/l1/level1_lifecycle_shell_terminal_pty.rs"
  - "claudine/cli/tests/l1/lifecycle_edit_action.rs"
  - "claudine/cli/tests/l1/lifecycle_failure_causes.rs"
  - "claudine/cli/tests/l1/lifecycle_literal_escapes.rs"
  - "claudine/cli/tests/l1/lifecycle_prep.rs"
  - "claudine/cli/tests/l1/lifecycle_traces.rs"
  - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
  - "claudine/cli/tests/l1/loop_break.rs"
  - "claudine/cli/tests/l1/loop_primitives.rs"
  - "claudine/cli/tests/l1/loop_retry_passes.rs"
  - "claudine/cli/tests/l1/loop_startup_source.rs"
  - "claudine/cli/tests/l1/null_invocation_setter.rs"
  - "claudine/cli/tests/l1/sequence_containers.rs"
  - "claudine/cli/tests/l1/sequence_dry_run_parity.rs"
  - "claudine/cli/tests/l1/sequence_errors_cli.rs"
  - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
  - "claudine/cli/tests/l1/sequence_groups.rs"
  - "claudine/cli/tests/l1/sequence_initialize_include_preflight.rs"
  - "claudine/cli/tests/l1/sequence_referenced_state.rs"
  - "claudine/cli/tests/l1/sequence_shell_templates.rs"
  - "claudine/cli/tests/l1/sequence_sources_cli.rs"
  - "claudine/cli/tests/l1/sequence_task_providers.rs"
  - "claudine/cli/tests/l1/task_guards.rs"
  - "claudine/cli/tests/l1/unknown_member_identity.rs"
  - "claudine/cli/tests/l1/wrap_sequence_composition.rs"
  - "claudine/cli/tests/l1/wrap_sigint.rs"
  - "claudine/lib/generated/globals.lifecycle.json"
  - "claudine/lib/generated/shipped.json"
  - "claudine/lib/src/composition/mod.rs"
  - "claudine/lib/src/composition/preflight.rs"
  - "claudine/lib/src/composition/prepare.rs"
  - "claudine/lib/src/composition/sequence/preflight/mod.rs"
  - "claudine/lib/src/composition/sequence/preflight/tests.rs"
  - "claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs"
  - "claudine/lib/src/composition/sequence/task/templates.rs"
  - "claudine/lib/src/harness/shell.rs"
  - "claudine/lib/src/harness/shell/tests.rs"
  - "claudine/lib/tests/l1/sequence_schema.rs"
  - "claudine/registration/shared.yaml"
  - "darkmatter/lib/src/user_events/producer_contracts.rs"
  - "darkmatter/lib/tests/l1/user_event_runtime_producers.rs"
  - "darkmatter/user-events/shell/not-approved/event.md"
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
  - "claudine"
  - "claudine-cli"
  - "darkmatter"
  - "darkmatter-lsp"
decisions-for-review:
  - |-
    Generated schema artifacts (claudine/lib/generated/shipped.json and
    globals.lifecycle.json) were regenerated in Phase 1, not left for Phase 3.
    The plan said to publish generated files after the event template work.
    Leaving them stale failed about 80 tests that compare the embedded
    artifact with its sources, so Phase 1 could not pass its gates without
    regenerating. Side effect: `yolo` is now inherited by called documents at
    runtime before Phase 2 aligns launch intent with it. Alternative: hold the
    shared.yaml and event.md edits until Phase 3; that would move the Rule 4
    and Rule 7 tasks out of Phase 1. Reversing means reverting those two
    source edits and the regenerated files.
  - |-
    Per-source repository policy (Rule 10) keeps the caller's supplied options
    for the document that owns the run, and derives a fresh policy only for
    other source files (new public `PerSourcePolicy { invocation, owner }`).
    The plan described deriving a policy for every source. Deriving for the
    owner too overrode policies that library callers and tests pass in
    deliberately, and made one CLI unit test read the real home directory.
    Alternative: derive for every source and change those callers to stop
    supplying options. Reversing touches `source_approval_options` in
    claudine/lib/src/composition/preflight.rs and the tests that rely on the
    supplied policy.
  - |-
    The two-repository tests for Rule 10 live in the library graph tests
    (claudine/lib/src/composition/sequence/preflight/tests.rs, module
    `per_source_shell_policy`), not beside
    `each_source_decides_with_its_own_repository_permissions` in the CLI's
    shell_options.rs as the plan said. The graph and the resolver are
    library-internal, and the library is where the per-source decision is
    made; the CLI test only builds options. Alternative: expose graph
    construction to the CLI crate to place them there. Reversing is moving
    three tests.
  - |-
    During an open audit, commands are now grouped by source file, in the
    order each file's first byte command appears, followed by files that only
    have template sites. Each group is approved with that file's policy and
    the results are merged. This keeps the existing approval prompt order
    (checked by `level1_approval_order_pty`). Alternative: one pass over all
    commands with a policy lookup per command, which would keep the order
    exactly but needs a per-command policy in the shared validator. Reversing
    touches only `approve_commands_by_source`.
  - |-
    Three tests changed meaning, not only fixtures:
    `wrap_sequence_composition::sequence_yolo_approves_lifecycle_shell_during_preflight`
    asserted the defect, so it is renamed
    `sequence_lifecycle_shell_needs_a_rule_not_yolo_during_preflight` and now
    proves YOLO alone is refused and an exact rule succeeds;
    `darkmatter_config_gate::a_missing_user_file_is_created_at_its_defaults_and_reported_once`
    now runs a shell-free document, because writing a rule would create the
    very file it checks is missing; and
    `sequence_frozen_graph::deferred_sequence_resolves_from_the_task_file_at_its_turn`
    now uses a `stdout` action instead of a new shell command in a target
    found mid-run (that is now refused by design). Alternative for each: keep
    the original shape with a different approval route. Reversing is local
    to each test.
  - |-
    Each sequence step's preparation now binds `env.YOLO` to the document's
    effective `yolo` everywhere it composes a document through the step
    composer, including the pre-run validation probe and a root body step,
    not only where a provider identity is selected. The plan said to replace
    the value "before installing launch identity" and to keep the
    invocation-only seed for container work without a provider. Applying it
    to the probe keeps the commands the probe approves byte-identical to the
    ones the step later runs, and keeps the dry run (which predicts the same
    value for probe and root steps) in agreement. Alternative: only the
    identity-selecting path, which leaves a probe or root body reading
    `env.YOLO` with the flag alone. Reversing touches
    `compose_step_selecting` in claudine/cli/src/commands/wrap/sequence/jit.rs
    and the probe/root rows in `dry_run_launch_identity.rs`.
  - |-
    The command coordinator now reads a document's effective selection hints
    (one extra frontmatter-only composition) for every called document,
    meaning a proxy target, a document inside a sequence step, or one reached
    with handed inputs, and for a root whose `$schema` or `default-values`
    could supply `yolo`. Before, it did so only when a caller layer or default
    named `agent`, `model`, `interactive`, or `yolo`. This follows the plan's
    "use the raw authored hint only for a root without contributing layers or
    defaults" literally. Cost: one frontmatter composition per called
    document. Alternative: keep the key-presence test, which already caught
    inherited `yolo`, and accept that an interpolated or defaulted `yolo` is
    read raw. Reversing is the `called`/`local_defaults` condition in
    claudine/cli/src/commands/compose/prep.rs.
  - |-
    The dry run predicts `env.YOLO` from the effective hints, read inside the
    dry run's passive session so remote reads stay shared and no effectful
    function runs. When those hints cannot be read and the invocation did not
    request the bypass, `env.YOLO` is reported "not checked" rather than
    predicted `false`. A direct document whose `yolo` is malformed therefore
    shows its own selection error plus "not checked" for anything reading
    `env.YOLO`, where it used to fall back to the flag. Alternative: fall back
    to the flag's value. Reversing touches `launch_env` in
    claudine/cli/src/commands/document_check/preview.rs.
  - |-
    The plan allowed (but did not require) a pre-run sequence root probe with
    an already chosen target to mark its missing-approval refusal with the
    provider bypass fact. That was not added: the probe's refusal keeps the
    ordinary guidance, like the known-graph gate. Adding it later means a
    `mark_provider_bypass` call at the probe's `approve_document_shell` in
    `compose_step_selecting`, with the hints it already reads.
  - |-
    The internal `just pr` flow had a route the plan said did not exist: with
    a dirty working tree, the push stage is reached from `commit.md`, which
    authors `yolo: true`, so the push stage, its diagnosis, the interactive
    triage, and the fix stage would all have inherited the provider bypass
    (before this fix `yolo` never passed down). I added `yolo: null` next to
    the existing `agent: null` and `model: null` in that proxy's `with:` in
    prompts/_pr/dirty.md, so the dirty-tree route runs the push stage exactly
    as the clean-tree route does. Alternatives: author `yolo: false` in
    prompts/_pr/triage.md only (leaves push, diagnose, and fix inheriting the
    bypass), or leave the inheritance (the commit stage's bypass reaches an
    interactive triage). Reversing is deleting one line.
  - |-
    `with: { yolo: null }` on a call clears the value completely: the child's
    own authored `yolo` and the sender's state are both dropped, and only a
    fallback (`default-values`, a schema default) can fill it; with none, the
    bypass is off. The tests assert this as observed (root true, child true,
    `with.yolo: null` gives false; with a child `default-values` true it gives
    true). The plan's wording ("clears the immediate value ... so an ordinary
    fallback can fill it") matches this, but a reader could expect the
    child's own value to win after the call clears its input. That behavior
    comes from the shared null-setter path, not from code this fix added.
    Changing it would be a change to the shared state-passing rule and the
    two `with_null_*` rows in dry_run_launch_identity.rs.
  - |-
    The `dry_run_launch_identity` matrix rows (`cases!`) now run as two tests
    per row, `<row>::dry` and `<row>::real`, instead of one test that ran both
    back to back. The plan did not ask for this. It was done to bring
    Windows and WSL2 package-run times under the 5 s limit (for example
    `chained_task_matches` went from 9.9 s to 2.3 s + 3.5 s on Windows). The
    split renames every row in the module, including rows from older work, the
    same way an earlier attempt split `yolo_cases!` and this one split
    `yolo_shell_approval::sequence_*`. The alternative was to leave those older
    rows alone and report them as slow, since the slowness there predates this
    fix. Reverting means restoring the single `run_side` body and the
    one-test `cases!` macro; no assertion changed.
source_files_during_phase_2:
  - "claudine/cli/src/commands/compose/prep.rs"
  - "claudine/cli/src/commands/document_check/mod.rs"
  - "claudine/cli/src/commands/document_check/preview.rs"
  - "claudine/cli/src/commands/wrap/composition/runner.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/loop_control.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/mod.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/shell_options.rs"
  - "claudine/cli/src/commands/wrap/mod.rs"
  - "claudine/cli/src/commands/wrap/sequence/iterate.rs"
  - "claudine/cli/src/commands/wrap/sequence/jit.rs"
  - "claudine/cli/src/commands/wrap/sequence/mod.rs"
  - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
  - "claudine/cli/tests/l1/dry_run_launch_identity.rs"
  - "claudine/cli/tests/l1/main.rs"
  - "claudine/cli/tests/l1/provider_bypass_refusal.rs"
  - "claudine/lib/src/composition/error/user_events.rs"
  - "claudine/lib/src/composition/error/user_events/system_facts/tests.rs"
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
  - "claudine/cli/src/commands/wrap/harness_orch/shell_options.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/shell_options/tests.rs"
  - "claudine/cli/src/commands/wrap/sequence/jit.rs"
  - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
  - "claudine/cli/tests/bin/fake_goose/main.rs"
  - "claudine/cli/tests/common/review_screen.rs"
  - "claudine/cli/tests/l1/current_pid.rs"
  - "claudine/cli/tests/l1/dry_run_launch_identity.rs"
  - "claudine/cli/tests/l1/lifecycle_handoff_state.rs"
  - "claudine/cli/tests/l1/lifecycle_prep.rs"
  - "claudine/cli/tests/l1/lifecycle_shell_templates.rs"
  - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
  - "claudine/cli/tests/l1/main.rs"
  - "claudine/cli/tests/l1/provider_bypass_refusal.rs"
  - "claudine/cli/tests/l1/sequence_errors_cli.rs"
  - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
  - "claudine/cli/tests/l1/sequence_referenced_state.rs"
  - "claudine/cli/tests/l1/wrap_compose_preflight.rs"
  - "claudine/cli/tests/l1/yolo_shell_approval.rs"
  - "claudine/cli/tests/level2/level2_ac28_lifecycle_lazy_roots.rs"
  - "claudine/cli/tests/level2/level2_lifecycle_action_forms.rs"
  - "claudine/cli/tests/level2/level2_lifecycle_control.rs"
  - "claudine/cli/tests/level2/level2_lifecycle_foreground_handoff.rs"
  - "claudine/cli/tests/level2/level2_perf_capture.rs"
  - "claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs"
  - "claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs"
  - "claudine/cli/tests/level2/level2_wrap_ctrl_c_loop_wedge_tmux.rs"
  - "claudine/cli/tests/level3/level3_linux_sequence_ctrl_c.rs"
  - "claudine/cli/tests/level3/level3_sequence_ctrl_c.rs"
  - "claudine/cli/tests/level3/level3_windows_sequence_ctrl_c.rs"
  - "claudine/docs/examples/sequence-containers.yaml"
  - "claudine/lib/generated/shipped.json"
  - "claudine/lib/tests/l1/shell_permission_parity.rs"
  - "claudine/registration/shared.yaml"
  - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
  - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
  - "prompts/_pr/dirty.md"
  - "prompts/_prompt.md"
  - "prompts/_reviews/review-implementation.md"
  - "prompts/_reviews/suggestion-review.md"
  - "prompts/dependency-upgrade.md"
docs_updated_during_phase_3:
  - "claudine/README.md"
  - "claudine/cli/README.md"
  - "claudine/docs/cli/sequence.md"
  - "claudine/docs/topics/composition.md"
  - "claudine/docs/topics/flow-control/flow-control-reference.md"
  - "claudine/docs/topics/flow-control/flow-control.md"
  - "claudine/docs/topics/flow-control/sequences.md"
  - "claudine/docs/topics/frontmatter-properties.md"
  - "claudine/docs/topics/pre-flight-checks.md"
  - "claudine/docs/topics/schemas.md"
  - "claudine/docs/topics/traces-and-logging.md"
  - "claudine/docs/topics/wrapped-execution-switches.md"
  - "darkmatter/docs/topics/permissions.md"
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
  - ".claude/skills/claudine/SKILL.md"
  - ".claude/skills/claudine/cli-commands.md"
  - ".claude/skills/claudine/cli-reference.md"
  - "claudine/docs/use-skills/use-claudine/SKILL.md"
  - "claudine/docs/use-skills/use-claudine/cli.md"
  - "claudine/docs/use-skills/use-claudine/composition.md"
  - "claudine/docs/use-skills/use-claudine/lifecycle.md"
  - "claudine/docs/use-skills/use-claudine/sequences.md"
source_files_during_phase_4:
  - "claudine/cli/tests/l1/dry_run_launch_identity.rs"
  - "claudine/cli/tests/l1/sequence_ctrl_c_windows.rs"
  - "claudine/cli/tests/l1/yolo_shell_approval.rs"
docs_updated_during_phase_4: []
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
  - ".claude/skills/os/build-hosts.md"
source-code:
  - "claudine/cli/src/commands/compose/prep.rs"
  - "claudine/cli/src/commands/document_check/mod.rs"
  - "claudine/cli/src/commands/document_check/preview.rs"
  - "claudine/cli/src/commands/sequence.rs"
  - "claudine/cli/src/commands/wrap/composition/mod.rs"
  - "claudine/cli/src/commands/wrap/composition/pipeline.rs"
  - "claudine/cli/src/commands/wrap/composition/runner.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/loop_control.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/mod.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/shell_options.rs"
  - "claudine/cli/src/commands/wrap/harness_orch/shell_options/tests.rs"
  - "claudine/cli/src/commands/wrap/mod.rs"
  - "claudine/cli/src/commands/wrap/sequence/iterate.rs"
  - "claudine/cli/src/commands/wrap/sequence/jit.rs"
  - "claudine/cli/src/commands/wrap/sequence/mod.rs"
  - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
  - "claudine/cli/tests/bin/fake_goose/main.rs"
  - "claudine/cli/tests/common/review_screen.rs"
  - "claudine/cli/tests/l1/agent_text_is_data.rs"
  - "claudine/cli/tests/l1/authored_site_context.rs"
  - "claudine/cli/tests/l1/compose_initialize_acceptance.rs"
  - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
  - "claudine/cli/tests/l1/container_prep_state.rs"
  - "claudine/cli/tests/l1/contextual_errors.rs"
  - "claudine/cli/tests/l1/current_pid.rs"
  - "claudine/cli/tests/l1/darkmatter_config_gate.rs"
  - "claudine/cli/tests/l1/document_environment_routes.rs"
  - "claudine/cli/tests/l1/dry_run_discovery_shapes.rs"
  - "claudine/cli/tests/l1/dry_run_launch_identity.rs"
  - "claudine/cli/tests/l1/dry_run_launch_refusals.rs"
  - "claudine/cli/tests/l1/dry_run_root_probe.rs"
  - "claudine/cli/tests/l1/dry_run_with_defects.rs"
  - "claudine/cli/tests/l1/level1_lifecycle_shell_terminal_pty.rs"
  - "claudine/cli/tests/l1/lifecycle_edit_action.rs"
  - "claudine/cli/tests/l1/lifecycle_failure_causes.rs"
  - "claudine/cli/tests/l1/lifecycle_handoff_state.rs"
  - "claudine/cli/tests/l1/lifecycle_literal_escapes.rs"
  - "claudine/cli/tests/l1/lifecycle_prep.rs"
  - "claudine/cli/tests/l1/lifecycle_shell_templates.rs"
  - "claudine/cli/tests/l1/lifecycle_traces.rs"
  - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
  - "claudine/cli/tests/l1/loop_break.rs"
  - "claudine/cli/tests/l1/loop_primitives.rs"
  - "claudine/cli/tests/l1/loop_retry_passes.rs"
  - "claudine/cli/tests/l1/loop_startup_source.rs"
  - "claudine/cli/tests/l1/main.rs"
  - "claudine/cli/tests/l1/null_invocation_setter.rs"
  - "claudine/cli/tests/l1/sequence_containers.rs"
  - "claudine/cli/tests/l1/sequence_ctrl_c_windows.rs"
  - "claudine/cli/tests/l1/sequence_dry_run_parity.rs"
  - "claudine/cli/tests/l1/sequence_errors_cli.rs"
  - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
  - "claudine/cli/tests/l1/sequence_groups.rs"
  - "claudine/cli/tests/l1/sequence_initialize_include_preflight.rs"
  - "claudine/cli/tests/l1/sequence_referenced_state.rs"
  - "claudine/cli/tests/l1/sequence_shell_templates.rs"
  - "claudine/cli/tests/l1/sequence_sources_cli.rs"
  - "claudine/cli/tests/l1/sequence_task_providers.rs"
  - "claudine/cli/tests/l1/task_guards.rs"
  - "claudine/cli/tests/l1/unknown_member_identity.rs"
  - "claudine/cli/tests/l1/wrap_compose_preflight.rs"
  - "claudine/cli/tests/l1/wrap_sequence_composition.rs"
  - "claudine/cli/tests/l1/wrap_sigint.rs"
  - "claudine/cli/tests/l1/yolo_shell_approval.rs"
  - "claudine/cli/tests/level2/level2_ac28_lifecycle_lazy_roots.rs"
  - "claudine/cli/tests/level2/level2_lifecycle_action_forms.rs"
  - "claudine/cli/tests/level2/level2_lifecycle_control.rs"
  - "claudine/cli/tests/level2/level2_lifecycle_foreground_handoff.rs"
  - "claudine/cli/tests/level2/level2_perf_capture.rs"
  - "claudine/cli/tests/level2/level2_sequence_container_ctrl_c.rs"
  - "claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs"
  - "claudine/cli/tests/level2/level2_wrap_ctrl_c_loop_wedge_tmux.rs"
  - "claudine/cli/tests/level3/level3_linux_sequence_ctrl_c.rs"
  - "claudine/cli/tests/level3/level3_sequence_ctrl_c.rs"
  - "claudine/cli/tests/level3/level3_windows_sequence_ctrl_c.rs"
  - "claudine/docs/examples/sequence-containers.yaml"
  - "claudine/lib/generated/globals.lifecycle.json"
  - "claudine/lib/generated/shipped.json"
  - "claudine/lib/src/composition/error/user_events.rs"
  - "claudine/lib/src/composition/error/user_events/system_facts/tests.rs"
  - "claudine/lib/src/composition/mod.rs"
  - "claudine/lib/src/composition/preflight.rs"
  - "claudine/lib/src/composition/prepare.rs"
  - "claudine/lib/src/composition/sequence/preflight/mod.rs"
  - "claudine/lib/src/composition/sequence/preflight/tests.rs"
  - "claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs"
  - "claudine/lib/src/composition/sequence/task/templates.rs"
  - "claudine/lib/src/harness/shell.rs"
  - "claudine/lib/src/harness/shell/tests.rs"
  - "claudine/lib/tests/l1/sequence_schema.rs"
  - "claudine/lib/tests/l1/shell_permission_parity.rs"
  - "claudine/registration/shared.yaml"
  - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
  - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
  - "darkmatter/lib/src/user_events/producer_contracts.rs"
  - "darkmatter/lib/tests/l1/user_event_runtime_producers.rs"
  - "darkmatter/user-events/shell/not-approved/event.md"
  - "prompts/_pr/dirty.md"
  - "prompts/_prompt.md"
  - "prompts/_reviews/review-implementation.md"
  - "prompts/_reviews/suggestion-review.md"
  - "prompts/dependency-upgrade.md"
documentation:
  - ".claude/skills/os/build-hosts.md"
  - ".claude/skills/claudine/SKILL.md"
  - ".claude/skills/claudine/cli-commands.md"
  - ".claude/skills/claudine/cli-reference.md"
  - "claudine/README.md"
  - "claudine/cli/README.md"
  - "claudine/docs/cli/sequence.md"
  - "claudine/docs/topics/composition.md"
  - "claudine/docs/topics/flow-control/flow-control-reference.md"
  - "claudine/docs/topics/flow-control/flow-control.md"
  - "claudine/docs/topics/flow-control/sequences.md"
  - "claudine/docs/topics/frontmatter-properties.md"
  - "claudine/docs/topics/pre-flight-checks.md"
  - "claudine/docs/topics/schemas.md"
  - "claudine/docs/topics/traces-and-logging.md"
  - "claudine/docs/topics/wrapped-execution-switches.md"
  - "claudine/docs/use-skills/use-claudine/SKILL.md"
  - "claudine/docs/use-skills/use-claudine/cli.md"
  - "claudine/docs/use-skills/use-claudine/composition.md"
  - "claudine/docs/use-skills/use-claudine/lifecycle.md"
  - "claudine/docs/use-skills/use-claudine/sequences.md"
  - "darkmatter/docs/topics/permissions.md"
completed-phase: 4
implemented: true
---

# Implementation Log for 2026-12-07-yolo-approves-no-shell-command (4 phases)

## Phase 1

### Starting state

- The prerequisite `2026-12-06-one-state-passing-rule` is completed.
- The working tree already held uncommitted edits from the separate fix
  `2026-12-07-resume-keeps-permission-bypass` (docs, skills, a few Claudine
  tests). This phase did not touch them, and they are not part of this
  phase's file lists.

### Rule 2 — shell options no longer depend on YOLO

- Deleted `YoloApprovalHandler` and `apply_composition_shell_overrides` from
  `claudine/cli/src/commands/wrap/harness_orch/shell_options.rs` and their
  re-exports from `wrap/mod.rs`, `wrap/harness_orch/mod.rs`, and
  `wrap/composition/mod.rs`.
- The seven call sites now build options with
  `build_harness_shell_options[_with_cache]` directly: `sequence.rs`
  (`run_sequence_inner`), `compose/prep.rs`
  (`prepare_and_run_active_document`), `wrap/sequence/mod.rs`
  (`approve_preflight_graph`), `wrap/sequence/jit.rs`
  (`compose_step_selecting`), `wrap/sequence/task_run.rs`
  (`expand_sequence_source`, `validate`), and
  `wrap/composition/pipeline.rs` (`construct_lifecycle_runtime`).
- `approve_preflight_graph` lost its `&SharedComposeArgs` parameter; its root
  caller (`run_sequence_inner` path in `wrap/sequence/mod.rs`) and deferred
  caller (`admit_deferred_graph`) were updated. The handler is still the real
  `md` prompt, installed only when stdin and stderr are terminals.

### Rule 3 — the recorded approvals stay closed

- `admit_deferred_graph` passes `Some(&self.run.approved)` for every YOLO
  setting.
- `compose_step_selecting` closes its options on the incoming approvals and
  drops the handler when it is not the pre-run validation probe. The probe
  keeps open options and still accumulates approvals; Phase 1c's probe already
  folds each root step's lifecycle approvals into `run.approved`, so the live
  lifecycle audit finds them recorded.
- `claudine/lib/src/harness/shell.rs::validate_and_approve_command_at` checks
  `closed_approvals` right after the built-in blacklist: an exact hit is
  approved, a miss is `ShellApprovalUnavailable` before rules, cache, or
  handler are read. `approve_commands` already handled closed sets before it
  reaches this validator, so the change affects only direct callers (the
  sequence source runner and the harness passthrough audit).
- `Loader::load_markdown_sequence` registers a known shell source generator
  under `normalized_command_key` (strict word tokenizer, then
  `normalize_command`), the same key the runner looks up. An unparseable
  command keeps its raw bytes and its existing refusal.
- `claudine/cli/src/commands/sequence.rs::expand_shell_source` maps a closed
  miss (`ShellApprovalUnavailable` with `closed_approvals` set) to
  `CompositionError::SequenceShellResolution { approval_closed: true }` at
  `SequenceSite::at(source_file, "sequence")`, ahead of the existing
  `shell_approval_refusal` projection, which other verdicts keep. The root
  runner closure's relocation is unchanged. For a late generator found by a
  deferred target, the graph admission (`approve_commands`' closed check)
  refuses first with the same code and reason, which the CLI test observes;
  the runner mapping covers a closed miss that reaches the runner directly
  (in-process test below).

### Rule 10 — each source is judged by its own repository

- `resolve_graph_shell_approvals` and `resolve_document_shell_approvals`
  take an optional `PerSourcePolicy { invocation, owner }` (new public type
  in `composition/preflight.rs`, re-exported from `composition`). With one,
  and with an open window, `approve_commands_by_source` groups bytes and
  sites by authoring file (sources ordered by their first discovered command,
  then sources holding only sites), and runs the existing pass per file.
  `owner`, the document the supplied options were built for, keeps those
  options; every other file gets a clone whose `permissions` are what
  `CapturedPermissions::for_source` captures for it. Bytes are deduplicated
  within one file only. The handler, decision cache, and run rules are shared
  by the clones. A command without a file path (an unlocated lifecycle stack)
  uses the options as given. A closed set is still checked as a whole before
  any grouping.
- Two corrections found by the full run: grouping sites before bytes
  reordered the documented approval prompt order
  (`level1_approval_order_pty::level1_pty_a_sequence_front_loads_every_approval_in_order`),
  so sources follow command discovery; and re-deriving the owner's own
  permissions discarded the policy a library caller supplied (the lib
  `invocation_context::document_tests` and CLI `jit::tests` read the
  invocation's home instead, which for the jit tests is the real process
  home), so the owner keeps its supplied options.
- A source whose context cannot be built becomes
  `CompositionError::ResolutionContext`, or a located
  `SequenceRule::DocumentWithoutFolder` refusal at that file.
- Callers: `prepare.rs::approve_document_shell` passes
  `options.invocation_context` with the document as owner;
  `wrap/sequence/mod.rs::approve_preflight_graph` passes its invocation with
  the root source as owner. Existing library graph tests pass `None`.
- `sequence/task/templates.rs::prepare_primary_template` takes the filled
  exclusion check's `!` entries from the site's own file when the task holds
  the invocation (`TaskExecution::document`), else from the graph's recorded
  policy as before.
- The `located_diagnostic_guard.rs` tables needed no change: the guard counts
  `DiagnosticSource` constructions, and the new refusal carries a
  `SequenceSite`, which the guard does not count.

### Rule 4 — `yolo` passes to called documents (source only)

- `claudine/registration/shared.yaml` now declares
  `yolo: "boolean -> Request the provider's native permission bypass. This
  setting passes to called documents. --yolo and CLAUDINE_YOLO take
  precedence. Shell commands require separate approval."`
- The first full run failed 80 `shipped_artifacts` tests and two
  `host_catalog` freshness tests: the source digest of `shared.yaml` and the
  event template no longer matched the committed artifacts. I therefore ran
  the plan's Phase 3 generation now (`just user-event-catalog --write` in
  `darkmatter/`, then `just shipped-schemas` at the root), which regenerated
  `claudine/lib/generated/shipped.json` and
  `claudine/lib/generated/globals.lifecycle.json` (the lifecycle artifact now
  lists `provider_bypass_requested` under `shell/not-approved*`). Darkmatter's
  own generated catalog did not change. See the decision item.
- `claudine/lib/tests/l1/sequence_schema.rs` now lists `yolo` among the
  inheritable shared keys (`INHERITABLE`), so
  `claudine_document_controls_are_isolated` and
  `a_yaml_sequence_root_isolates_its_controls_and_accepts_default_values`
  assert that `yolo` passes down.

### Rule 7 — the refusal template and producer contract

- `darkmatter/user-events/shell/not-approved/event.md` declares the optional
  `provider_bypass_requested: boolean` and adds the
  `approval_required`/`true` block directly after the missing-approval
  explanation. The rule suggestions, terminal guidance, and exclusion remedy
  are unchanged.
- `darkmatter/lib/src/user_events/producer_contracts.rs` adds
  `claudine.provider_bypass_refusal` for `shell/not-approved/non-interactive`
  with the carried fields the plan lists. The helper that produces it
  (`CompositionError::with_provider_bypass_requested`) is Phase 2 work; its
  proof test lands there.

### Tests added (requirement → test)

| Requirement | Test |
| --- | --- |
| A recorded exact approval runs its command whatever the configuration says, and normalizes spacing/quoting | `claudine` `harness::shell::tests::a_recorded_exact_approval_runs_its_command_whatever_the_configuration_says` |
| A recorded miss is refused before rules, cache, or handler, with a matching prefix rule, a cached allow, and a handler that must stay unused; the blacklist still wins | `harness::shell::tests::a_recorded_set_refuses_a_command_it_lacks_before_rules_cache_or_handler` |
| Two known sites with the same bytes: only the first repository grants, the second is refused, nothing is recorded; owner-only control approves both | `composition::sequence::preflight::tests::per_source_shell_policy::the_same_bytes_in_a_repository_without_the_rule_are_refused` |
| Both repositories grant in both revisions: approved, deduplicated per source | `per_source_shell_policy::bytes_both_repositories_grant_in_both_revisions_are_approved_once_per_source` |
| Working-copy-only repository rule grants nothing | `per_source_shell_policy::a_rule_only_in_the_working_copy_grants_nothing` |
| The source runner maps a closed miss to `shell/failed` / `approval_closed` at the `sequence` value, despite a matching prefix rule | `claudine-cli` `commands::sequence::tests::a_closed_source_runner_refuses_a_command_its_recorded_approvals_lack` |
| A known nested shell source with extra whitespace runs from its recorded approval (F3, real CLI, fake Goose) | `claudine-cli` `sequence_frozen_graph::a_known_nested_shell_source_runs_from_its_recorded_approval_despite_extra_spacing` |
| A late shell source with a matching user prefix is refused before it runs, with and without `--yolo` (F3, argv recorder) | `sequence_frozen_graph::a_late_shell_source_is_refused_before_it_runs_despite_a_matching_rule::{no_request,yolo}` |
| Template guidance for the bypass fact, preserved rules and exclusion remedy, absent and `false` controls | `darkmatter` `user_event_runtime_producers::a_missing_approval_under_a_provider_bypass_request_says_yolo_approves_no_command` |
| Blacklist, denial, and dry-run refusals keep their own guidance | `user_event_runtime_producers::the_other_shell_refusals_keep_their_guidance_without_the_bypass_fact` |

The Input Robustness Matrix does not apply: no file format or configuration
loader changed. `yolo` keeps its existing boolean validator.

### Fixture migration (tests that relied on YOLO for shell approval)

The first full run (`just test --no-fail-fast`, 17,713 tests) failed 353
tests. 80 + 2 were the stale artifacts above, 2 were the schema isolation
expectation, 7 were my own grouping corrections above, and 261 in 39 CLI
test files had passed only because `--yolo` answered Claudine's shell
prompt. Those fixtures now carry explicit rules in the fixture home through
`crate::common::write_shell_permissions` (or a raw JSON-quoted
`~/.darkmatter.yaml` where a command contains a newline), as narrow as each
test needs: `exact` for fixed bytes, `prefix <program>` for templated
arguments. Commands that use redirection, `;`, `&&`, or loops are matched as
one whole key, so they take `exact` rules. `--yolo` stays where it was. No
assertion was weakened, and refusal tests got no rule for the command they
refuse. Three subagents did this over disjoint files (groups A, B, C).

Changes beyond adding a rule:

- `wrap_sequence_composition::sequence_yolo_approves_lifecycle_shell_during_preflight`
  asserted the defect itself. It is now
  `sequence_lifecycle_shell_needs_a_rule_not_yolo_during_preflight`: with
  `--yolo` alone the run fails with `shell/not-approved/non-interactive`
  before the provider stub launches and the marker is absent; with
  `exact touch <marker>` the same run succeeds.
- `sequence_frozen_graph::deferred_sequence_resolves_from_the_task_file_at_its_turn`
  ran a new shell command in a target found mid-run, which only YOLO's open
  window allowed; its child now reports with `start: [{stdout: …}]`, since the
  test is about where the target resolves from.
- `darkmatter_config_gate::a_missing_user_file_is_created_at_its_defaults_and_reported_once`
  is about a missing user file, so it now runs a document with no shell
  command rather than writing the file.
- `wrap_sigint.rs` `TerminalLifecycleFixture`'s `failure` shell was a YAML `|`
  block whose trailing newline no rule can spell; it is now a quoted scalar
  with the same command.
- `loop_break::an_unhandled_sibling_failure_beats_a_pending_break` had been
  passing by coincidence (the approval refusal also exits 1); with
  `exact exit 3` it checks the real failure again.
- Comments that said `--yolo`/`-y` stood in for shell approval were corrected
  in `sequence_sources_cli.rs`, `sequence_dry_run_parity.rs`,
  `sequence_shell_templates.rs`, `compose_initialize_acceptance.rs`,
  `compose_initialize_staged_boot.rs`, `dry_run_launch_refusals.rs`, and
  `wrap_sequence_composition.rs`.

Observations left for later phases:

- `claudine/docs/examples/sequence-containers.yaml` still tells readers to run
  it with `--yolo`, which no longer approves its `echo` tasks (Phase 3 docs).
- The historical capture headers under
  `claudine/cli/tests/fixtures/lifecycle_traces/` still say shell approval is
  granted by `--yolo`; the module treats those captures as historical, so
  they were left as recorded.
- In `sequence_dry_run_parity`, when preflight finds both a schema error and
  an unapproved shell, `finalize` reads `err.code` as
  `shell/not-approved/non-interactive` rather than the schema error. The
  fixture now approves the shell; the ordering itself predates this fix.

### Gates and test brackets

- **Bracket 1:** I ran targeted `just test-slice` filters over the changed modules and new tests, and they passed. `hug blast-radius` listed 69 dependents in claudine-cli and 84 in claudine, which is too wide to narrow, so I moved to Bracket 2.
- **Bracket 2, Claudine** (`just test --no-fail-fast` in `claudine/`):
  - The first run had 353 failures, grouped and fixed as described above.
  - The second run: 17,714 tests run, 17,714 passed, 16 skipped, none at or above 5.0 s.
  - `just lint`: exit 0.
- **Bracket 2, Darkmatter** (`just test --no-fail-fast` in `darkmatter/`):
  - 20,211 tests run, 20,211 passed, 10 skipped, none at or above 5.0 s.
  - `just lint`: exit 0, including the zed-dmls wasm check.
- **Bracket 3: skipped.** The new or changed public items (`PerSourcePolicy`, the extra parameter on `resolve_*_shell_approvals`, `ShellApprovalOptions.closed_approvals` handling, the producer contract, and the `shell/not-approved` template) have no users outside the claudine and darkmatter areas. A search of the other packages found none. Darkmatter's other dependents (biscuit-icon, playa, biscuit-terminal, biscuit-speaks CLIs) do not read shell approval or user-event templates.
- **Affected scope:** from the repository root, `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` reported:
  - `packages`: claudine, claudine-cli, darkmatter, test-toolkit, darkmatter-cli, darkmatter-lsp, simplified-schema
  - `change_class`: `package`

  So the gates were required. The working tree also holds the separate resume fix's edits, which add to that list.
- **Cross-OS check:** not needed in this phase. No `#[cfg]` code, no path handling, and no process spawning changed. The new owner comparison uses `biscuit_file::canonicalize_simplified`. Other operating systems are left to the final phase.

## Phase 2

### Starting state

Phase 1 was committed (`876d75b6e` era tree, clean working copy). The
producer contract `claudine.provider_bypass_refusal` and the template branch
existed; the helper it names did not.

### Rule 6 — the library helper

`CompositionError::with_provider_bypass_requested` (in
`claudine/lib/src/composition/error/user_events.rs`) returns any failure
unchanged unless its selected occurrence is
`shell/not-approved/non-interactive` with reason `approval_required`. A
qualifying failure is captured once (`capture_user_event`; a `CheckFailed`
captures its cause, since `capture_user_event` refuses the check wrapper), and
every matching retained record gets `provider_bypass_requested: true` through
`EventOccurrence::with_detail_fields`, then `document::refresh`. An already
captured failure (including through `WithFrontmatter`,
`LifecycleEvaluationAlreadyEmitted`, and `CheckFailed`) is updated in place,
so record order, location, authored excerpt, evidence, and delivery claim are
kept. The helper emits no prose.

Producer proofs added in
`claudine/lib/src/composition/error/user_events/system_facts/tests.rs`:

- `a_missing_approval_under_a_bypass_request_tells_every_reader_yolo_approved_nothing`:
  the unmarked refusal still passes `claudine.runtime_wrapper_facts` and has no
  YOLO sentence; the marked one passes `claudine.provider_bypass_refusal`, keeps
  every earlier fact, location, property sentence and remedy, adds the
  guidance, and the lifecycle `err.detail.provider_bypass_requested` is the
  JSON boolean `true`; marking twice keeps one capture.
- `a_marked_refusal_keeps_its_exclusion_and_rules`: Darkmatter's
  `ApprovalRequired` (through `ShellExpansionFailed`) keeps suggested rules and
  save target, and with an exclusion keeps the exclusion remedy and lists no
  approving rule.
- `a_bypass_request_leaves_every_other_refusal_unmarked`: blacklist, denial,
  changed text, and the closed window keep their detail and are not captured.

### Rules 4–5 — launch intent from effective state

Rule 4's schema change landed in Phase 1. What remained was making every
launch-facing read use the document's effective `yolo` (the invocation OR the
effective frontmatter value):

- `compose/prep.rs::prepare_and_run_active_document`: the frontmatter-only
  `read_selection_hints` now runs for every called document (a proxy target,
  a document inside a sequence step, or one reached with handed layers), and
  for a root whose `$schema`/`default-values` could supply `yolo`. Only a root
  that nothing layers over keeps its raw authored hints. The eager `AGENT`/
  `MODEL`/`YOLO` environment and the execution header already read
  `raw_hints.yolo_enabled(shared.yolo)`, so they now follow the effective value.
- `wrap/sequence/jit.rs::compose_step_selecting`: reads the step document's
  effective hints from the canonical `step_prepare_options` and replaces the
  invocation-only `YOLO` seed in the preparation's environment and prepared
  context with `hints.yolo_enabled(shared.yolo)`. The identity selector is
  wrapped so the full preparation's second selection (on the frontmatter
  every command has resolved) also sets `YOLO`. A read that cannot decide
  keeps the seed. This applies to the validation probe and the root body
  too, so the probe's discovered bytes match the executed bytes.
- `wrap/sequence/task_run.rs` (prompt task request) and
  `wrap/sequence/iterate.rs::build_body_request` (root body request) put
  `prepared.selection_hints.yolo_enabled(shared.yolo)` into the request's
  environment. `request.yolo` stays invocation-only, and
  `CompositionExecutionRequest::provider_yolo` already combines them.
- `document_check/preview.rs::passive_prepare_options`: builds the caller
  layers and passive context first, then runs `read_selection_hints` over
  those options (before the passive session is attached) and gives the
  result to `launch_env` for `Direct`, `RootStep`, `Probe`, and `Task`. An
  unreadable hint with no invocation request removes `YOLO` and declares
  `env.YOLO` written at launch (`PassiveSession::defer_written`), so a read of
  it is "not checked" rather than predicted false; invocation true is always
  known. This replaced the raw parse for direct documents and the flag-only
  value for sequence stages.

Confirmed by reading, no change needed: `target_launch.rs::rebuild_target_launch`
already evaluates `selection_hints.yolo_enabled(intent.cli_yolo)` on each fresh
materialization, so retry, resume, and adopted proxy targets use the reread's
effective value; provider support checks and the applied-mode report are
untouched. No allow/deny predicate reads `yolo`. Lexical container work keeps
the invocation-only seed from `step_env_overrides`, and known-graph shell
discovery still binds no provider identity.

Doc comments updated for the changed behavior: `LaunchStage` variants in
`document_check/mod.rs`, `root_step_env` in `wrap/sequence/mod.rs`, and
`compose_step_selecting` in `jit.rs`.

### Rule 6 — where the fact is attached

`wrap/harness_orch/shell_options.rs::mark_provider_bypass(requested, options, error)`
calls the library helper only when `requested` and the audit's options carry
no recorded set (`closed_approvals` is `None`). Call sites:

| Site | Intent used |
| --- | --- |
| `compose/prep.rs::eager_shell_preflight` | `LaunchBypass::resolved`: the eager target's `raw_hints.yolo_enabled(shared.yolo)` (false without a resolved target) |
| `compose/prep.rs::build_and_run_loop`, ordinary pass 1 `audit_loop_iteration_template` | `LaunchBypass::resolved` (later passes are frozen and unmarked) |
| `compose/prep.rs::build_and_run_loop`, staged pass 1 reread failure | `LaunchBypass::invocation` (body audit precedes the final frontmatter read) |
| `compose/prep.rs::run_staged_single` reread failure | `LaunchBypass::invocation` |
| `wrap/composition/runner.rs::run_composition_body` lifecycle audit | `request.provider_yolo()` |
| `harness_orch/loop_control.rs::preflight_fresh_document_phase` (seedless proxy) | `launch_intent.cli_yolo`, never on retry or resume |
| `loop_control.rs::bootstrap_adopted_document_phase` body audit | `launch_intent.cli_yolo` |
| `loop_control.rs::bootstrap_adopted_document_phase` full lifecycle audit | `stabilized.materialized.selection_hints.yolo_enabled(launch_intent.cli_yolo)` |

Not marked, by design: the root shell source, the known sequence graph
(`approve_preflight_graph`), closed sequence steps, retries, resumes, frozen
loop passes, and any refusal other than `approval_required`. The optional
"pre-run JIT root probe" marking the plan allowed was not added; that probe's
refusal keeps the ordinary guidance. No construction of a located diagnostic
moved or was added, so the `located_diagnostic_guard.rs` tables are unchanged.

### Tests added (requirement → test)

| Requirement | Test |
| --- | --- |
| Helper adds the boolean only for the open-window missing approval; producer contract holds; lifecycle `err` gets a JSON boolean; message keeps remedy | `composition::error::user_events::system_facts::tests::a_missing_approval_under_a_bypass_request_tells_every_reader_yolo_approved_nothing` |
| Exclusion and rule facts survive marking | `…::a_marked_refusal_keeps_its_exclusion_and_rules` |
| Other reasons (blacklist, denial, changed text, closed window) unchanged | `…::a_bypass_request_leaves_every_other_refusal_unmarked` |
| Launch boundary marks direct refusals under `--yolo`/`-y`, `CLAUDINE_YOLO`, authored `yolo: true`; absent control | `provider_bypass_refusal::{the_flag_marks_a_direct_refusal, the_environment_marks_a_direct_refusal, the_documents_own_yolo_marks_a_direct_refusal, no_request_leaves_a_direct_refusal_unmarked}` |
| Lifecycle audit marks the fact a `blocked` handler reads (and not without a request) | `provider_bypass_refusal::a_blocked_handler_reads_the_fact_from_the_lifecycle_audit` |
| Known-graph refusal keeps the ordinary guidance under `--yolo` and inherited `yolo: true` | `provider_bypass_refusal::a_known_graph_refusal_keeps_the_ordinary_guidance` |
| Live `env.YOLO` and dry-run prediction follow effective state: authored direct, inherited, authored null child, child false, child true under parent false, `with.yolo: false` over child true, invocation over child false, probe and root body authored | `dry_run_launch_identity::{direct_authored_yolo_matches, inherited_yolo_matches, no_yolo_differs, inherited_null_child_matches, child_false_outranks_inherited, child_true_outranks_parent_false, with_false_outranks_child, invocation_outranks_child_false, probe_authored_yolo_matches, body_step_authored_yolo_matches}` |

Fidelity: the helper tests are F2 in-process at the library's public error
API; the launch-boundary and parity tests are F3 (the real `claudine` binary
and compiled fake Goose, `test-fixtures`), since the behavior crosses the CLI
process boundary. Both new CLI files are L1 and compiled by `tests/l1/main.rs`
(`provider_bypass_refusal` behind `test-fixtures`, which CI enables).

Mutation checks: with `mark_provider_bypass` forced off, the four positive
`provider_bypass_refusal` rows failed and the two controls passed; with the
JIT replacement reverted to the invocation-only value,
`body_step_authored_yolo_matches` and `child_true_outranks_parent_false`
failed (the run stopped at two failures).

### Bracket 2, first full run: six dry-run observation failures (one cause)

`just test --no-fail-fast`: 17,733 run, 17,727 passed, 6 failed, all
`dry_run_shared_observations::{failed_preview_shares_schema_slot_reads_with_the_launch_verdict, one_request_per_url::{compose_schema_slot, inline_compose_schema_slot, inline_compose_load_data, sequence_schema_slot}}`
and `dry_run_source_effects::owner_values_with_values_and_prompt_frontmatter_call_no_effectful_function`.
One cause: the preview's new `read_selection_hints` ran without the dry run's
`PassiveSession`, so it fetched remote schema slots and `load_data` URLs again
(five requests instead of one) and could evaluate an effectful function.
Fix: attach the task's session to the options for that read, and skip the
read entirely when the invocation already requests the bypass. The 69 tests
of `dry_run_shared_observations`, `dry_run_source_effects`, and
`dry_run_launch_identity` then passed.

### Gates and test brackets

- **Bracket 1:** not narrowed. `hug blast-radius --base HEAD` in `claudine/cli`
  listed 45 changes and 106 dependents, but the changed code (compose
  preparation, sequence steps, dry-run preview, launch-boundary audits) is
  reached mostly by tests that spawn the `claudine` binary, which a symbol
  search cannot see, so the honest bracket is well over 200 tests. Targeted
  slices were run while iterating:
  `test(/^composition::error::user_events::system_facts::tests::/)` (13),
  `test(/^provider_bypass_refusal::/)` (6), `test(/^dry_run_launch_identity::/)`
  (42), and after the fix below
  `test(/^dry_run_shared_observations::/) | test(/^dry_run_source_effects::/) | test(/^dry_run_launch_identity::/)` (69).
- **Bracket 2:** `just test --no-fail-fast` in `claudine/`. First run: 17,733
  run, 6 failed (one cause, recorded above). After the fix: 17,733 run, 17,733
  passed, 16 skipped, none at or above 5 s (`🐢 L1 run recorded: 17733
  test(s), none at or above 5.0s`). `just lint` passed. `just
  check-tier-coverage claudine` reports nothing stranded. `git diff --check`
  is clean.
- **Bracket 3:** skipped for external dependents. The only seam change is the
  added public method `CompositionError::with_provider_bypass_requested`; no
  package outside the claudine area depends on the claudine library, and no
  test outside it calls the method. No existing public-surface test needed a
  new expected value.
- **Scope calculator:** `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
  gave `packages: [claudine, claudine-cli, test-toolkit, darkmatter]`,
  `change_class: package`, so the gates were required (and were run). For the
  two extra packages: `just test-slice 'package(darkmatter) & test(/^user_event_(runtime_producers|catalog)::/)'`
  from `darkmatter/` (67 passed, covering the producer contract that names the
  new owner) and `just test test-toolkit` from the root (591 passed).
- **Cross-OS check:** not needed in this phase. No `#[cfg]` code was added
  or changed, and no path handling, file-system access, or process spawning
  changed (the CLI tests spawn the binary through the existing fixture).
  Other operating systems are left to the final phase.
- **Skills:** no skill change in this phase; the Claudine repo skill and the
  `use-claudine` caller skill are updated by Phase 3's guide task.

## Phase 3

Phase 2 was still uncommitted when this phase started, so "the working tree
is this phase's changes" did not hold. A hash snapshot of every dirty file
was taken at the start, and the phase's file lists below are the files whose
content changed against that snapshot.

### Record Provider Mode

`claudine/cli/tests/bin/fake_goose/main.rs` gained opt-in
`FAKE_GOOSE_MODE_LOG`: every launch, in marker or `FAKE_DIR` mode, appends
the `GOOSE_MODE` it saw (empty line when unset) before doing anything else.
Existing outputs are unchanged.

One trap for readers of these tests: an inline compose with writeback gets
`GOOSE_MODE=auto` from the write grant (`wrap/write_grant.rs`) whether or not
YOLO was requested, so inline rows assert `auto` in every state and say why.

### Prove Shell Boundaries

- `claudine/cli/tests/l1/yolo_shell_approval.rs` (new, `test-fixtures`, 21
  tests) absorbed Phase 2's `provider_bypass_refusal.rs`, which was deleted
  (the Phase 2 entries above still name its tests; they are the record of
  that phase). Its `blocked`-handler and known-graph tests kept their names;
  the four direct-marking tests became the direct rows of the matrix.
    - Reproduction: `reproduction/sequence.yaml` (via `include_str!` in each
      test) under no flag, `--yolo`, and `CLAUDINE_YOLO=true`, each refused
      with exit 1 and no Git output under empty permissions, and run with
      exit 0 and `git version` under `exact git --version`.
    - Direct (`compose`, body `::shell`), inline (`inline-compose`, prompt
      directive, `FAKE_INLINE_DOCUMENT`), and referenced-document sequence
      (`set: $(…)` plus guarded lifecycle `shell`) rows under no request,
      `--yolo`/`-y`, `CLAUDINE_YOLO`, and authored `yolo: true`. Approved rows
      record each command once, launch once, and log `auto` only for bypass
      requests (inline: always, see above). Unapproved rows dispatch nothing.
      Direct and inline refusals carry the YOLO guidance exactly when
      requested; the sequence's known-graph refusal never does, and even its
      approved `set` does not run.
    - Staged `initialize` with frontmatter-only `yolo: true`: `initialize`
      runs once, the later `start` shell is refused with the guidance.
- `lifecycle_wrapper_identity.rs`: refused-source cases now assert the
  property is `sequence`, the bypass fact is absent, and the argv recorder
  never ran; new `--yolo` negative source substitution; the positive source
  control now uses the recorder with `exact argv-recorder step`.
- `sequence_frozen_graph.rs`: `a_deferred_target_cannot_run_an_unapproved_shell_or_initialize`
  runs with no flag and `--yolo` (root `failure` sees `shell/failed`,
  `approval_closed`, no bypass fact, neither target marker); new
  `a_known_nested_unapproved_command_refuses_the_graph_before_any_step` (both
  flag states; neither the prior step's marker nor the child command ran).
  Both are now gated on `test-fixtures` (the recorder needs it).
- `shell_options.rs`: four `ScriptedPrompt` tests run each case with the
  request off and on. The prompt text and choices are byte-identical, allow
  once is recorded and saves no rule, deny is `rejected`/`denied` and never
  marked, a matching `!` exclusion over `prefix git` is refused, and a
  blacklist hit is refused despite `prefix rm` without reaching the prompt.
  The marker is applied only after policy returns. An exclusion with a
  prompt installed is still promptable in this codebase, so that case runs
  without a prompt.
- Fixture migration: the three named L1 fixtures were already migrated in
  Phase 1. This phase dropped unneeded `--yolo` from the shell-timeout tests
  and fixed comments treating YOLO as a shell grant in
  `wrap_compose_preflight.rs`, `current_pid.rs`, `lifecycle_handoff_state.rs`,
  `sequence_errors_cli.rs`, and `claudine/lib/tests/l1/shell_permission_parity.rs`.
- L2/L3 fixtures still relied on YOLO for shell (a real terminal would now
  prompt instead). Migrated with fixture-home rules and `--yolo` dropped
  where it was only a shell grant: `common/review_screen.rs`, and the
  `level2_{ac28_lifecycle_lazy_roots,lifecycle_action_forms,wrap_ctrl_c_loop_wedge_tmux,perf_capture,lifecycle_foreground_handoff,sequence_task_stream_capture,sequence_container_ctrl_c,lifecycle_control}`
  and `level3_{linux_,windows_,}sequence_ctrl_c` modules. Lessons: a
  `template` rule runs without a shell, so a `cd …` command needs an
  `exact` rule; plain `printf` sequence tasks use `prefix printf`.
  `just test-l2` over the eight changed L2 modules (tmux only, no focused
  window): 49/49 pass. Not run here: L3 (needs focused terminals), the
  macOS and Windows L3 files (compile only on their OS), and the
  `prompt-tests`-gated `implement-plan` tests in `level2_lifecycle_control.rs`.

### Prove State Passing

- `dry_run_launch_identity.rs`: new `run_yolo` runner and 12 macro rows.
  Each row runs a matching-guard dry run (clean), an opposite-guard dry run
  (`body/empty`), and a live run (token in the prompt, `FAKE_GOOSE_MODE_LOG`
  `auto`/empty, one approved shell record); dry runs leave no launch, mode
  line, or shell record. Rows: YAML root true, nothing, authored null child,
  child false over inherited, child true over parent false, `with.yolo:
  false`, `with.yolo: null` (clears to false), `with.yolo: null` then
  `default-values` fills, invocation over child false, invocation over
  `with` false, sender-isolated schema, nested sequence to grandchild. Seven
  Phase 2 rows now live in the new runner and were removed with their
  helper; the direct, probe, and root-body rows stayed.
- **Defect found and fixed:** a sequence task with a lifecycle `shell` and a
  bypass from frontmatter (not the flag) failed live with `body/empty` while
  the dry run was clean. The task barrier (`WrapperPromptRunner::validate`
  in `task_run.rs`) composed the body with the invocation-only `YOLO`. It now
  binds the effective value; the binding was then extracted into
  `jit::bind_effective_yolo`, shared with `compose_step_selecting`, so the
  barrier and the launch cannot drift.
- `lifecycle_shell_templates.rs` / `lifecycle_prep.rs`: proxy (fake Goose)
  and prep (Claude stub) targets without `yolo` inherit the source's bypass;
  a target-only shell runs with a saved rule and is refused without one;
  direct previews of each document predict the inherited value. Recovery
  (fake Codex): a retry rereads an edited `yolo`; a compatible resume keeps
  an inherited bypass; a resume whose effective bypass changed is refused
  (`lifecycle/not-allowed/resume`, `permission_mode`) before launch 2.
  Recovery is triggered from `success` because the app-server fake applies
  its plan per process. `resume_settings.rs` already covered the authored
  versions.
- `sequence_referenced_state.rs::yolo_transclusion`: a `::file` child reads
  the `yolo` its includer received; an includer's `yolo: boolean(isolated)`
  stops it (the includer itself still reads `true`).
- `dry_run_launch_values.rs` wrong-type `yolo` controls are unchanged and pass.

### Prove Editor Contract

`darkmatter/dmls/tests/l1/registered_error_codes.rs`: under the exact
`shell/not-approved/non-interactive` guard the field completes as an
optional boolean, `== true` is accepted, `provider_bypass_request` is one
`undeclared_event_member`, and (with a `!= null` guard)
`keys(err.detail.provider_bypass_requested)` is one
`expression/arguments/invalid-type` with actual type `boolean`.
`claudine_schema_discovery.rs`: `yolo: true` hovers with the provider
request, propagation, and separate shell approval text; `yolo: maybe` and
`yolo: [true]` give located diagnostics at `/yolo`. 82/82 in the slice.

### Update Author Guides

Updated the Claudine README and CLI README, `pre-flight-checks.md` (YOLO vs
shell approval table, Mermaid diagram, saving approvals, unattended
example, `failure` selector, `blocked`/caller `failure` reachability,
`provider_bypass_requested`), `composition.md`, `frontmatter-properties.md`,
`wrapped-execution-switches.md`, `flow-control/{sequences,flow-control,flow-control-reference}.md`,
`cli/sequence.md`, plus sweep finds `schemas.md`, `traces-and-logging.md`,
and `docs/examples/sequence-containers.yaml` (comment only), Darkmatter's
`permissions.md`, the repo skill (`SKILL.md`, `cli-commands.md`,
`cli-reference.md`), and the caller-skill sources (`SKILL.md`, `cli.md`,
`composition.md`, `lifecycle.md`, `sequences.md`). Each caller-skill source
composes with `md compose --deny all`.

Drift found and resolved: `claudine/registration/shared.yaml`'s header said
every key but `agent`/`model` is isolated; it now names `yolo` too (and
`shipped.json` was regenerated for the new digest). The caller skill's
`composition.md` still pointed approvals at the removed whitelist files;
it now names `permissions.shell-commands`. Left as true-but-historical:
`docs/pipeline.md`'s "Approvals, `--yolo` … cannot allow them", a Darkmatter
test fixture's `shared.yaml` copy, and `timeline.md`.

### Migrate Internal Prompts

Edits: `yolo: false` authored in `prompts/_reviews/review-implementation.md`
and `prompts/_reviews/suggestion-review.md`; the stale "dry run still runs
shell" text corrected in `prompts/_prompt.md` (two places) and
`prompts/dependency-upgrade.md`; and `yolo: null` added to the push proxy's
`with:` in `prompts/_pr/dirty.md` (see decisions).

### Prompt migration inventory

#### Source policy (Rule 9)

Repository-root `.darkmatter.yaml` is byte-identical at `HEAD` and in the
working copy. `permissions.shell-commands` holds `prefix echo`,
`prefix sniff`, `prefix ll`, `prefix ls`, `prefix basename`, `prefix just`,
`prefix dirname`, `exact pwd`, `prefix hug`, `exact git add .`,
`prefix gitnexus`, `prefix git`, `prefix md`, so `prefix git`, `prefix just`,
`prefix sniff`, and `prefix echo` are confirmed and the shipped allowlist is
unchanged. `prompts/.darkmatter-shell-whitelist` (`prefix sniff`, `exact pwd`,
`prefix dirname`, `prefix basename`, `prefix tsx`) is a legacy file below the
policy root; `darkmatter/lib/src/config/migration.rs` reads that name only at
home and the repository root, so it grants nothing, `tsx` included.
Repository-rule coverage below is claimed only for checked-in source paths.

#### Caller graph (Just recipe → prompt → children)

| Recipe (file) | Launch | Prompt route | Static Claudine shell sites |
|---|---|---|---|
| `just fix` (`just/review.just`) | `claudine compose @prompts/_implement/implement-suggestions.md -y --<agent> --model …` | → `_no_formatting`, `_frontmatter_edits`, `_input-robustness`, `_headless-orchestration`, `_finish-before-exit`, `_os`, `_test-tiers` (→ `_testing-anti-patterns`), `_slow-tests-fail` | none |
| `just fix` | `claudine compose @prompts/_reviews/feature-review.md -y …` | → `_senior-reviewer`, `::file {{focus}}`, `_input-robustness`, `_writing-clearly`, `_test-tiers`, `_slow-tests-fail`, `_ready` | none |
| `just fix` (human-rulings branch, TTY only) | `claudine compose @prompts/_reviews/human-rulings.md -y -i …` | `human-rulings.md` (`interactive: true`), no includes | none |
| `just feature`, `just clarify` (`just/spec.just`) | `claudine compose @prompts/clarify.md --<agent> -y -i doc=…` | → `_set_spec_schema.md` | none |
| `just design` (`just/spec.just:135`) | `claudine compose @prompts/design.md --<agent> -y …` | **`prompts/design.md` does not exist** (existing gap; the recipe fails at resolution) | n/a |
| `just commit` (root `justfile`) | `claudine compose prompts/commit.md {{args}}`; under `CI` a direct `git commit -m "$message"` and no composition | `commit.md` → `::file {{lessons-learned}}` (`@.claudine/memory/commits.md`), `_headless-orchestration.md` | none (Git instructions are addressed to the provider) |
| `just commit` (`just/devops.just`, other areas) | `claudine compose prompts/commit.md {{args}}` | as above | none |
| `just commit` (`biscuit-file/justfile`, `queue/justfile`) | `claudine compose --opencode "@prompts/commit.md" --op commit --quiet --model …` | as above | none |
| `just pr` (root `justfile`) | `RUSTY_BISCUIT_PRE_PUSH=strict claudine compose prompts/pr.md {{args}}` | `pr.md` → proxy `_pr/dirty.md` → proxy `commit.md` (success overlay → proxy `_pr/push.md`); `pr.md` → proxy `_pr/push.md` (`::file ./_facts.md`) → proxy `_pr/open.md` or `_pr/diagnose.md` → `_pr/fix.md` or `_pr/triage.md` (→ `_pr/fix.md` → `commit.md`) | next table |
| Research fleets (`claudine/justfile`) | `claudine sequence docs/research/<t>/_fleet.md -y …` | under `claudine/docs/research`, outside the internal prompt trees | out of scope |

No Just recipe launches `implement.md`, `complete.yaml`, `review.md`,
`open-rulings.md`, `slow.md`, `format.md`, `blast-radius.md`,
`dependency-upgrade.md`, `_reviews/cycles.md`, or the other `_reviews/*`
audits; those are direct prompt invocations. The audited checked-in Just
launch paths require no new saved approvals, and the recipes keep their
explicit provider flags.

#### Static shell commands and coverage

| Source | Site | Command | Coverage |
|---|---|---|---|
| `prompts/_pr/dirty.md` | lifecycle `shell` | `git add .` | `exact git add .` / `prefix git` |
| `prompts/_pr/push.md` | frontmatter `$( )` | `git rev-list --count origin/{{base}}..HEAD` | `prefix git` |
| `prompts/_pr/_facts.md` | `::shell-block` | `git fetch --quiet origin {{base}}`, `git rev-list …`, `git log …` | `prefix git` |
| `prompts/_pr/_facts.md` | `::shell-block` | `just ci-local --plan` | `prefix just` |
| `prompts/_implement/implement-plan.md` (from `implement.md` and `_implement/implement-feature.md`) | lifecycle `shell` | `git add {{ctx.repo_root}}`, `just commit`, `git add ..`, `git commit -m "{{commit-message}}"` | `prefix git` / `prefix just` |
| `prompts/slow.md` | shell-valued `set` | `just slow-tests fresh`, `just slow-tests verify --baseline {{ baseline-state }}` | `prefix just` |
| `prompts/_reviews/summary-and-suggest.md` | `::shell` | `sniff repo recent-commits … --plain \|\| echo "…"` | `prefix sniff` + `prefix echo` |
| `prompts/_reviews/{sentrux,comprehensive-review,performance-review}.md` | `::shell` | `sniff repo packages --package-area …` | `prefix sniff` |
| `prompts/_reviews/cycles.md` | `::shell` | `tsx {{ctx.repo_root}}/.claudine/scripts/module-cycles.ts {{ctx.package_area_root}} --md` | **uncovered**: `exact` for the rendered invocation once, or the offered typed `template` shape for recurring use |
| `prompts/dependency-upgrade.md` | `::shell-block timeout=2100` | `python3 scripts/dependency-report/collect.py` | **uncovered**: `exact python3 scripts/dependency-report/collect.py` |
| `prompts/format.md` | lifecycle `shell` | `rust fmt --all` | **uncovered**: `exact rust fmt --all` |
| `prompts/format.md` | lifecycle `shell` | `cd {{ctx.repo_root}} && git add . && git commit -m "…"` | Git segments `prefix git`; **`cd` segment uncovered**, needs an eligible decision |
| `prompts/blast-radius.md` | `::shell` | `sniff docs --blast-radius \| rg "{{area}}"` | `sniff` covered; **`rg` uncovered**, needs a rule covering it |

`claudine/prompts/` and `darkmatter/prompts/` contribute no static
composition shell site (the `$(…)` hits in `_reviews/cycles.md` and
`_add/add-expressions.md` are prose).

#### Dynamic `::file` inputs

`commit.md` `::file {{lessons-learned}}`, `_reviews/feature-review.md`
`::file {{focus}}`, `_reviews/suggestion-review.md` `::file {{review}}`, and
`slow.md` `::file {{ summary }}` read a caller-chosen file, each judged by
its own source policy. The checked-in default `.claudine/memory/commits.md`
has no shell site.

#### Supervised targets (Rule 8)

`prompts/review.md` authors `yolo: true`; its `plan` and `review` routes
proxy to `_reviews/review-implementation.md` and
`_reviews/suggestion-review.md` with no override, so both would now inherit
the bypass. Each authors `yolo: false`. `_reviews/feature-review.md` and
`_reviews/review-spec-inline.md` already author `true`. `open-rulings.md` →
`_rulings/close-rulings.md` authors `true` and `interactive: true`.
`complete.yaml` authors no `yolo`, so its `_reviews/human-rulings.md` task
has no true-bearing sender.

#### Deviations from the plan's trace

- `_pr/diagnose.md` → `_pr/triage.md` did have a true-bearing sender: on
  `just pr` with a dirty tree, `_pr/dirty.md` proxies to `commit.md`
  (`yolo: true`), whose success overlay proxies to `_pr/push.md` from
  `commit.md`'s state, so the bypass reached `push.md` → `diagnose.md` →
  `triage.md` (`interactive: true`) and `fix.md`. Fixed with `yolo: null`
  beside the existing `agent: null`/`model: null` in that `with:`, so the
  dirty-tree route matches the clean-tree route (see decisions).
- `implement.md` also proxies to `_implement/implement-suggestions.md` and
  `_implement/implement-review.md`; both are shell-free.
- Three recipes define `commit` (root, `just/devops.just`, and the
  `biscuit-file`/`queue` overrides).

### Generate Contracts

`just user-event-catalog --write` (darkmatter) made no change; the root
`just shipped-schemas` regenerated `claudine/lib/generated/shipped.json` for
the new `shared.yaml` digest (header comment only). The lifecycle artifact
carries `provider_bypass_requested`, `shared.yaml`'s `yolo` has no isolation
modifier, and `just shipped-schemas --check` (claudine) and
`just user-event-catalog --check` pass.

### Verification

- Bracket 1 (slices, from `claudine/`): `yolo_shell_approval` (21),
  `shell_options` (9), `lifecycle_wrapper_identity`/`sequence_frozen_graph`/
  `sequence_errors_cli`/`wrap_compose_preflight` (120), `current_pid`/
  `lifecycle_handoff_state` (149), `shell_permission_parity` (9),
  `dry_run_launch_identity` (47), `dry_run_launch_values` (two halves,
  119 + 114), `lifecycle_prep`/`lifecycle_shell_templates`/
  `sequence_referenced_state::yolo_transclusion` (46),
  `sequence_referenced_state` (two halves), and after the final refactor
  and test move: shell_options + `test_placement` + `yolo_shell_approval` +
  `sequence_frozen_graph` (82), `dry_run_launch_identity` + transclusion +
  `lifecycle_prep` (66), `lifecycle_shell_templates` (27),
  `sequence_task_providers` + `wrap_sequence_composition` (124). All pass.
- Bracket 2: claudine `just test --no-fail-fast`, first run 17,771/17,772.
  The one failure was `test_placement::repository_test_placement`:
  `shell_options.rs` had 383 inline test lines (limit 300), so its test
  module moved to `shell_options/tests.rs` unchanged. Rerun in full:
  **17,772/17,772 pass, none at or above 5 s**. `just lint` passes;
  `just check-tier-coverage claudine` reports nothing stranded.
  `darkmatter-lsp`: the two edited modules (82) pass.
- Bracket 3: the seam changed only in non-code inputs. `shared.yaml` is
  read by `darkmatter-lsp` (`providers::frontmatter::sequence_tests`, plus
  the two edited modules): 113/113 pass. `shipped.json` changed only its
  digest and the claudine `--check` passes; no exported Rust signature
  changed (`bind_effective_yolo` is `pub(super)`). The scope calculator
  (`scripts/ci/affected_scope.py` over the dirty tree) also schedules the
  readers of those files, run narrowed: `simplified-schema` full L1
  (2,810, it embeds `shared.yaml`), `test-toolkit`
  `shipped_schemas_coordinator_contracts` (6), and darkmatter
  `claudine_schema_bundle`/`shipped_schema_corpus`/`base_schema_end_to_end`
  (60) and `schema_validate` (69). All pass.
- L2: `just test-l2` over the eight edited L2 modules, tmux only: 49/49.
  Not run: L3, macOS/Windows-only L3 files, `prompt-tests`-gated tests.
- Cross-OS: this phase changed no production `#[cfg]`, path, file-system,
  or spawning code. The only OS-specific edits are L3 test files that the L1
  `just cross-check` does not compile, so the check is left to the final
  phase, which must cover those files on macOS and Windows.
- No slow tests.

## Phase 4

- Started at `5e73198d7` with a clean tree: Phases 2 and 3 were committed
  (`3aed5e53b`) after the Phase 3 handoff message was written, so this
  phase's diff is only its own work.

### Focused checks

| Filter (from `claudine/` unless noted) | Result |
| --- | --- |
| `test(/^yolo_shell_approval::/) \| test(/^lifecycle_wrapper_identity::/) \| test(/^sequence_frozen_graph::/)` | 79 passed |
| `test(/^dry_run_launch_identity::/)` | 47 passed |
| `test(/^dry_run_launch_values::[a-m]/)` / `[^a-m]` | 186 + 47 passed (the module alone is 233 tests, over the 200 cap, so it ran as two halves) |
| `test(/^lifecycle_(prep\|shell_templates)::/)` | 44 passed |
| `shell_options` / `harness::shell::tests` / `system_facts::tests` | 41 passed |
| `darkmatter/`: `just user-event-catalog --check` | 158 templates, 172 classifications verified |
| `darkmatter/`: `user_event_(runtime_producers\|catalog\|templates)` | 98 passed |
| `darkmatter/`: DMLS `registered_error_codes\|claudine_schema_discovery\|user_event_templates` | 87 passed |

- `test-fixtures` ran the subprocess cases: the `yolo_shell_approval::sequence_*`
  rows launch the `fake_goose` fixture binary and passed (about 2 s each).
- Native and lifecycle refusal details: `system_facts::tests::a_missing_approval_under_a_bypass_request_tells_every_reader_yolo_approved_nothing`
  and `a_bypass_request_leaves_every_other_refusal_unmarked` cover the
  native detail; `yolo_shell_approval::a_blocked_handler_reads_the_fact_from_the_lifecycle_audit`
  covers the lifecycle handler reading `err.detail.provider_bypass_requested`.
- DMLS reads the field from the shipped catalog:
  `registered_error_codes::a_non_interactive_refusal_types_the_provider_bypass_fact`
  completes `err.detail.provider_bypass_requested` as `boolean | null` and
  flags a misspelling, which it could only do from the updated artifact.

### Production approval call graph (`rg`)

- `YoloApprovalHandler` and `apply_composition_shell_overrides`: zero
  references anywhere in source, tests, docs, or skills. The only hit is the
  closed review snapshot `2026-08-12-cli-or-lib`, a dated record that is not
  rewritten.
- `harness_orch/shell_options.rs` and `lib/src/harness/shell.rs` contain no
  `yolo` read at all, so open-graph and runner policy cannot depend on any
  YOLO setting. At the seven former override sites, every remaining `yolo`
  read feeds provider launch (`YOLO` env binding, execution header,
  `build_child_env_with_launch`) or the diagnostic fact
  `provider_bypass_requested`, never a `ShellOptions` field.
- Closed gates: `task_run.rs::admit_deferred_graph` passes
  `Some(&self.run.approved)` unconditionally; `jit.rs::compose_step_selecting`
  sets `closed_approvals` and clears the handler outside the validation
  probe; the lifecycle reread and late-source paths in `task_run.rs` take
  `request.approved_shell_commands` or `self.run.approved` as
  `closed_approvals`.
- Approved controls that pass: `yolo_shell_approval::reproduction_*_runs_an_approved_command`
  (exact root source under no request, flag, and environment),
  `lifecycle_shell_templates` (typed templates; exact approval refuses
  iteration two), and the `sequence_frozen_graph` children.

### Caller skill

- `just publish-skills` from `claudine/` published `use-claudine` to
  `~/.claude/skills/use-claudine` and refreshed the repo's
  `.claude/skills/claudine/summaries` with no Git diff.
- Published text checked: SKILL.md rule 5 and the "YOLO is only the
  provider's permission bypass" bullet; `composition.md` keeps the
  `yolo: true` sequence inheritance example (`yolo: false` child,
  `with: { yolo: false }` call, `yolo: boolean(isolated)`) and the
  "YOLO approves no shell command" table; `sequences.md`, `lifecycle.md`,
  and `cli.md` keep their YOLO lines.
- Pre-existing, not from this fix: composition rewrites the skill's own
  relative links (`[composition.md](composition.md)`) to repository-root
  paths (`claudine/docs/use-skills/use-claudine/composition.md`) in the
  installed copy, where they do not resolve. Every link in the file is
  rewritten the same way, including lines this fix never touched.

### Full gates on Linux

- `just test --no-fail-fast` from `claudine/`: 17772 run, 17772 passed,
  16 skipped (not selected by L1), 675 s. `🐢 L1 run recorded: 17772 test(s),
  none at or above 5.0s`, so no slow tests.
- `just lint` from `claudine/`: clean (exit 0).
- `git diff --check`: clean.
- No `cargo fmt`, no internal workflow, no commit.

### Test scope brackets

- Bracket 1: this phase changed no source, so its changed symbols are
  empty; the plan's focused slices (above) stand in for it and passed.
- Bracket 2: `claudine` area full L1 (both `claudine` and `claudine-cli`)
  passed above. The `darkmatter` and `darkmatter-lsp` edits of earlier
  phases were covered on this host by the focused darkmatter slices
  (98 + 87 tests) and are run in full by the cross-OS check below.
- Bracket 3: skipped. No source changed in this phase, and the seam the
  earlier phases changed (the `provider_bypass_requested` detail field and
  registration text) is read by `darkmatter-lsp`, whose tests ran above.

### Record Implementation (closing summary for review)

- **Prompt routes checked, uncovered commands and their migration, the two
  supervised target edits**: recorded in Phase 3 under "Migrate Internal
  Prompts" and "Prompt migration inventory" above. In short: `yolo: false`
  is authored in `prompts/_reviews/review-implementation.md` and
  `prompts/_reviews/suggestion-review.md`; the Git/Just/`sniff`/`echo`
  source prefixes cover every audited `just` launch path; the uncovered
  direct commands are `_reviews/cycles.md` (`tsx …/module-cycles.ts`),
  `dependency-upgrade.md` (`exact python3 scripts/dependency-report/collect.py`),
  `format.md` (`exact rust fmt --all` plus its `cd` segment), and
  `blast-radius.md` (`rg`); `just design` points at a `prompts/design.md`
  that does not exist (an existing gap, not fixed here).
- **Diagnostic behavior, open window** (before a sequence's first task, or
  any direct/inline compose): a missing approval is refused with the
  existing code (`shell/not-approved/non-interactive`, reason
  `approval_required`) and its rule suggestions, save target, and exclusion
  remedy. When the refusing launch boundary already knows the run requested
  YOLO (flag, `CLAUDINE_YOLO`, or effective frontmatter),
  `err.detail.provider_bypass_requested` is `true` and the message says YOLO
  covers only the provider's tool permissions. Earlier checks, including the
  known-graph audit and root sequence-source approval, keep the ordinary
  guidance and omit the field even when the invocation requests YOLO.
- **Diagnostic behavior, closed window** (a command first found after tasks
  started): refused as `shell/failed` with `err.detail.reason ==
  'approval_closed'` at the `sequence` value, before the target's
  `initialize` runs, even on a terminal, and with no bypass fact, since no
  approval can be granted there whatever YOLO says.
- **Known limitations for review**:
  - L3 tests (focused real terminals) and the `prompt-tests` L2
    implement-plan rows edited in Phase 3 were not run by this pipeline;
    they are compiled only by their own tiers/OS.
  - The L2 ac28 `format.md` test builds an exact rule from
    `fixture.repo.canonicalize()`; on macOS that may differ from
    `ctx.repo_root` (`/var` vs `/private/var`). L2 did not run here.
  - Installed caller-skill links are rewritten to repository-root paths by
    composition (pre-existing; see "Caller skill").

**Review correction, 2026-12-10:** The open-window summary previously said
every missing approval under YOLO carried the bypass fact and guidance. That
was too broad: early checks intentionally omit them. Verified by running
`just test-slice 'test(/^yolo_shell_approval::/) | test(/^dry_run_launch_identity::/) | test(/^sequence_frozen_graph::/) | test(/shell_options::tests::/)'`
from `claudine/` (191 passed, nextest run
`7f7293dd-a412-4dd6-96ac-f3da8e70a1e9`), including
`yolo_shell_approval::a_known_graph_refusal_keeps_the_ordinary_guidance` and
the refused sequence rows, and by inspecting the known-graph approval path.
The summary above now states the condition. This corrects the implementation
record; it does not change the spec or runtime behavior.

### Resumed attempt: cross-OS check and slow tests

The first Phase 4 attempt stopped after the Linux gates with two uncommitted
test edits and no cross-OS record. This attempt finished the phase.

- **Edits left by the first attempt, verified here:**
  - `sequence_ctrl_c_windows.rs` (Windows-only L1) used `--yolo` to get its
    `shell` steps past approval. Since YOLO no longer approves a command, it
    now writes an exact rule for each task command and the later step into
    the fixture home, and launches without `--yolo`. It passed on Windows
    (2.5 s).
  - `dry_run_launch_identity.rs`: each `yolo_cases!` row became three tests
    (`dry`, `dry_other`, `real`) instead of one test running all three
    sequentially. 71/71 passed in the module slice on Linux.
- **Cross-OS check (applies):** the plan changes process spawning, shell
  approval, `#[cfg(windows)]` tests, and diagnostics text. One process per
  OS ran `just cross-check <pkg> --os <os>` for `claudine`, `claudine-cli`,
  `darkmatter`, `darkmatter-lsp` in turn. Every package passed on every OS;
  no test failed anywhere.

  | Package | Windows (build-win) | WSL2 (build-wsl) | macOS (bolt) |
  | --- | --- | --- | --- |
  | `claudine` | 8122 passed, 5 slow | 8221 passed, 11 slow | 8221 passed, 0 slow |
  | `claudine-cli` | 7852 passed, 531 slow | 9258 passed, 228 slow | 9257 passed, 0 slow |
  | `darkmatter` | 14315 passed, 2 slow | 14382 passed, 0 slow | 14383 passed, 0 slow |
  | `darkmatter-lsp` | 2476 passed, 110 slow | 2480 passed, 160 slow (run while the guest disk was full; slow-test recording failed) | 2481 passed, 0 slow |

  Test counts differ by OS because of `#[cfg]`-gated tests.
- **Infrastructure incidents, not test failures:**
  - The WSL leg first waited on a clone lock that the first attempt's
    run left at 00:20 UTC. No process held it (only this run's waiter was
    alive on build-wsl), so the stale lock directory was removed.
  - The WSL guest's root filesystem then filled up (1.5 GB free of
    265 GB) and `claudine`, `claudine-cli`, and `darkmatter` failed on
    `No space left on device`. `darkmatter`'s 14382 tests had all passed
    before the failure, which came while the report was being copied.
    `just sweep build-wsl` freed about 35 GB and all three reran green.
  - The first macOS `claudine-cli` run lost its SSH connection to bolt at
    test 8434/9253 (`UNREACHABLE`, no failure before it). It was rerun in
    full and passed.
  - `just cross-check` cannot forward a nextest filterset: the root recipe
    and the remote recipes splice arguments unquoted, so `test(...)`
    breaks the shell on `(`. Positional name filters
    (`./scripts/cross-check.sh claudine-cli --os windows yolo_shell_approval::`)
    work. This is a defect in `cross-check`, not this fix, and was not
    changed.

### Slow tests

Linux recorded none at or above 5 s, before or after the changes below
(`just test`: 17796, then 17835 tests). macOS recorded none. The Windows and
WSL2 rigs are one physical machine, and their package runs overlapped, so
they competed for its CPU throughout.

- **This fix's tests, slow on Windows and WSL2: two groups, one attempt
  each, both under 5 s afterward.**
  - `yolo_shell_approval::sequence_{without_a_request,with_the_flag,with_the_environment,with_authored_yolo}`:
    Windows package run 6.6–7.8 s, Linux 3.0–3.1 s. Each test ran the
    refused and approved sequence runs back to back. Attempt 1 split each
    row into `::refused` and `::approved` tests with the same assertions.
    After: Linux 1.2–1.6 s; macOS package run 2.0–2.8 s; WSL2 package
    run 1.3–1.9 s; Windows alone 2.1–3.1 s.
  - `dry_run_launch_identity::*_matches` and `*_differs` rows (`cases!`),
    including this fix's `direct_authored_yolo_matches` and
    `probe_authored_yolo_matches` (Windows 5.3 and 4.8 s, WSL2 2.1 and 6.6 s)
    and older rows such as `chained_task_matches` (Windows 9.9 s). Each
    test ran a dry run and a real run back to back. Attempt 1 split every
    `cases!` row into `::dry` and `::real` tests, as the first attempt did
    for `yolo_cases!`. After, on Windows alone, the slowest test of the
    module is 4.56 s (`chained_task_matches` 2.3 + 3.5 s,
    `probe_authored_yolo_matches` 2.2 + 3.5 s). On Linux it is 1.1 + 1.7 s.
- **Slow in the package run only, under 5 s alone (load-sensitive, no
  change):** measured alone on Windows with
  `./scripts/cross-check.sh claudine --os windows <names>`:
  `composition::prepare::service::tests::a_composed_prompt_resolves_current_through_the_invocation`
  (9.6 s → 1.0 s alone; slow on Windows since at least 2026-11-07),
  `doctor::registration::tests::an_invalid_member_with_an_updated_digest_is_an_error::case_1_schema_library`
  (5.4 → 4.3), `claudine_schemas_embedded::a_blank_types_table_on_an_embedded_yaml_kind_keeps_the_profile`
  (5.1 → 3.8), `claudine_schemas_embedded::accepted_metadata_verdicts_agree_with_the_shipped_bundle_on_disk`
  (6.7 → 3.8), `claudine_schemas_matrix::a_non_string_top_level_trigger_key_is_an_error`
  (5.6 → 3.8). The 11 WSL2 `claudine` slow tests are the same schema and
  doctor family (5.1–7.6 s), none in code this fix touched.
- **Still slow, reported and not attempted further (the same cost runs through
  the whole module or package on Windows and WSL2, and older runs show it):**
  - `darkmatter-lsp` on Windows: 110 slow. Runs of other commits on this
    host recorded 93 and 114. One of them is this fix's
    `claudine_schema_discovery::a_non_boolean_yolo_is_reported_at_yolo`
    (Windows 6.3 s; macOS 2.3 s; WSL2 11.7 s while that guest's disk was
    full). All 47 tests in that module take 6–9 s on Windows, and most of
    that time is starting an LSP session. The test already shares one session across
    its three documents, so splitting it would add sessions, not remove
    them.
  - `claudine-cli` on Windows: 531 slow, and on WSL2: 228 slow. Windows runs of other
    commits today recorded 889–1022, and WSL2 runs recorded 939–1478. They
    are spread across older `dry_run_*` and container modules. That is the
    per-spawn cost of `claudine` on that machine, which predates this fix.
  - `darkmatter` on Windows: 2 slow at 5.2 s
    (`markdown::compose::tests::file_interpolate::toc_fragments::a_repeated_holder_checks_each_copy_against_its_own_target`,
    `schemas_named_type_memo::named_type_memo_reuses_every_path_past_256_files_and_reparses_only_an_edit`).
    Neither file was touched by this fix.

### Final gates on Linux (after every edit)

- `just test --no-fail-fast` from `claudine/`: 17835 run, 17835 passed,
  16 skipped; `🐢 none at or above 5.0s`.
- `just lint` from `claudine/`: clean. `just check-tier-coverage claudine`:
  0 stranded. `git diff --check`: clean.
- Focused slices after the splits: `test(/^yolo_shell_approval::/)` 25
  passed; `test(/^dry_run_launch_identity::/)` 106 passed.
- Test scope: bracket 1 is these two slices (the only changes in this attempt
  are test-module splits). Bracket 2 is the full `claudine` area run above.
  Bracket 3 was skipped because no exported signature, type, or output
  changed in this attempt; only test files were edited.

### Known limitations, updated

- The OS-only L3 files edited in Phase 3 (`level3_sequence_ctrl_c.rs` for
  macOS, `level3_windows_sequence_ctrl_c.rs` for Windows) now compile on
  their own OS: the cross-check archive builds every `claudine-cli` test
  binary with the CI features (`terminal-tests` included), 12 binaries on
  both rigs. Their tests were not run, because L3 needs focused real terminals.
- The `prompt-tests` rows in `level2_lifecycle_control.rs` now compile:
  `cargo check -p claudine-cli --test level2 --features terminal-tests,prompt-tests,test-fixtures`
  finished with no warnings. They were not run (`just test-prompts` is
  opt-in and reads the live `prompts/` tree).
- Still open: the L2 ac28 `format.md` exact rule built from
  `fixture.repo.canonicalize()` versus `ctx.repo_root` on macOS
  (`/var` vs `/private/var`) is unproven, because no L2 ran on macOS.
- `.claude/skills/os/build-hosts.md`: the "`BUILD_WIN` and `BUILD_WSL` are
  usually one machine" bullet now says that overlapping legs also inflate
  slow-test lists, and to measure a slow test alone before trying to fix it.
  This run's prompt asked for the legs to run concurrently, which the skill
  advises against; nothing failed, but the slow counts above are inflated by it.
