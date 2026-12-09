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
message-to-agent: |-
  Phase 1 left these for you:
  - Generated artifacts (claudine/lib/generated/shipped.json,
    globals.lifecycle.json) were already regenerated after the shared.yaml
    and event.md edits; regenerate again only if you change those sources
    (`just user-event-catalog --write` in darkmatter/, then
    `just shipped-schemas` at the root).
  - `yolo` is already inherited by called documents (shared.yaml), but launch
    intent is not yet aligned with it (your Rule 4-5 work).
  - The producer contract `claudine.provider_bypass_refusal` is declared in
    darkmatter/lib/src/user_events/producer_contracts.rs with owner
    `CompositionError::with_provider_bypass_requested` in
    claudine/lib/src/composition/error/user_events.rs; that helper does not
    exist yet (Rule 6). The template branch keyed on
    `err.detail.provider_bypass_requested == true` is live and tested.
  - `claudine::composition::PerSourcePolicy` now exists; resolve_*_shell_approvals
    take an `Option<PerSourcePolicy>`.
  - About 39 CLI L1 test files now write explicit shell rules with
    `crate::common::write_shell_permissions`; any new test that runs shell
    needs a rule, `--yolo` no longer approves anything.
  - Still says `--yolo` approves shell: claudine/docs/examples/sequence-containers.yaml
    (Phase 3 docs) and the historical headers under
    claudine/cli/tests/fixtures/lifecycle_traces/ (left as recorded).
  - The working tree also holds uncommitted edits from the separate fix
    2026-12-07-resume-keeps-permission-bypass (docs, skills, a few tests,
    claudine/docs/providers/dispatch-inventory.json); they are not ours.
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
